import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { type Connection, type EventSourceLike, openStream, parseEvent } from "./stream";

class FakeSource implements EventSourceLike {
	readyState = 0;
	onopen: ((event: Event) => void) | null = null;
	onerror: ((event: Event) => void) | null = null;
	onmessage: ((event: MessageEvent<string>) => void) | null = null;
	closed = false;
	close() {
		this.closed = true;
		this.readyState = 2;
	}
	say(data: string) {
		this.onmessage?.({ data } as MessageEvent<string>);
	}
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

function watch() {
	const sources: FakeSource[] = [];
	const connections: Connection[] = [];
	const events: unknown[] = [];
	const stop = openStream(
		{ onEvent: (event) => events.push(event), onConnection: (c) => connections.push(c) },
		{
			retryMs: 1000,
			create: () => {
				const source = new FakeSource();
				sources.push(source);
				return source;
			},
		},
	);
	return { sources, connections, events, stop };
}

describe("the stream", () => {
	it("is connecting, then connected once the source opens, and passes on what the board says", () => {
		const { sources, connections, events } = watch();
		expect(connections).toEqual(["connecting"]);
		sources[0]?.onopen?.(new Event("open"));
		sources[0]?.say(JSON.stringify({ type: "overview", overview: {} }));
		sources[0]?.say("not json");
		sources[0]?.say(JSON.stringify({ type: "surprise" }));
		expect(connections).toEqual(["connecting", "connected"]);
		expect(events).toEqual([{ type: "overview", overview: {} }]);
	});

	it("says reconnecting while the browser retries by itself, without making a new source", () => {
		const { sources, connections } = watch();
		sources[0]?.onopen?.(new Event("open"));
		sources[0]?.onerror?.(new Event("error"));
		vi.advanceTimersByTime(60_000);
		expect(connections.at(-1)).toBe("reconnecting");
		expect(sources).toHaveLength(1);
	});

	it("makes a new source after a growing wait when the browser gives up", () => {
		const { sources, connections } = watch();
		for (const wait of [1000, 2000, 4000]) {
			const last = sources.at(-1);
			if (last) last.readyState = 2;
			last?.onerror?.(new Event("error"));
			const before = sources.length;
			vi.advanceTimersByTime(wait - 1);
			expect(sources).toHaveLength(before);
			vi.advanceTimersByTime(1);
			expect(sources).toHaveLength(before + 1);
		}
		sources.at(-1)?.onopen?.(new Event("open"));
		expect(connections.at(-1)).toBe("connected");
	});

	it("stops for good when asked: the source is closed and no new one is made", () => {
		const { sources, stop } = watch();
		const first = sources[0];
		first?.onerror?.(new Event("error"));
		stop();
		vi.advanceTimersByTime(60_000);
		expect(first?.closed).toBe(true);
		expect(sources).toHaveLength(1);
	});
});

describe("parsing what the board sends", () => {
	it("keeps the events it knows and drops the rest", () => {
		expect(parseEvent('{"type":"status","id":"m_aaaaaa","status":[]}')).toMatchObject({
			type: "status",
		});
		expect(parseEvent('{"type":"nope"}')).toBeUndefined();
		expect(parseEvent("[]")).toBeUndefined();
		expect(parseEvent("null")).toBeUndefined();
		expect(parseEvent("")).toBeUndefined();
	});
});
