import type { StreamEvent } from "~/api/types.gen";

/** Where the board's events come from. */
export const EVENTS_URL = "/api/events";

/** What the console says about its link to the board. */
export type Connection = "connecting" | "connected" | "reconnecting";

/** The part of `EventSource` the console uses, so tests can stand in for it. */
export interface EventSourceLike {
	readonly readyState: number;
	onopen: ((event: Event) => void) | null;
	onerror: ((event: Event) => void) | null;
	onmessage: ((event: MessageEvent<string>) => void) | null;
	close(): void;
}

/** `EventSource.CLOSED`: the browser gave up and will not retry by itself. */
const CLOSED = 2;

export interface StreamOptions {
	url?: string;
	/** Makes the source; the browser's `EventSource` by default. */
	create?: (url: string) => EventSourceLike;
	/** The first wait before a new source replaces one the browser gave up on. */
	retryMs?: number;
}

export interface StreamHandlers {
	onEvent: (event: StreamEvent) => void;
	onConnection: (connection: Connection) => void;
}

const longestRetryMs = 10_000;

/**
 * Listens to the board until the returned function is called. The browser retries a dropped
 * connection by itself; when it gives up, a new source is made after a growing wait. Every new
 * connection starts with a fresh snapshot, so nothing is replayed here.
 */
export function openStream(handlers: StreamHandlers, options: StreamOptions = {}): () => void {
	const url = options.url ?? EVENTS_URL;
	const create = options.create ?? ((target) => new EventSource(target));
	const firstRetryMs = options.retryMs ?? 1000;
	let source: EventSourceLike | undefined;
	let timer: ReturnType<typeof setTimeout> | undefined;
	let retryMs = firstRetryMs;
	let stopped = false;

	const start = () => {
		const current = create(url);
		source = current;
		current.onopen = () => {
			retryMs = firstRetryMs;
			handlers.onConnection("connected");
		};
		current.onmessage = (message) => {
			const event = parseEvent(message.data);
			if (event) handlers.onEvent(event);
		};
		current.onerror = () => {
			if (stopped) return;
			handlers.onConnection("reconnecting");
			if (current.readyState !== CLOSED) return;
			current.close();
			timer = setTimeout(start, retryMs);
			retryMs = Math.min(retryMs * 2, longestRetryMs);
		};
	};
	handlers.onConnection("connecting");
	start();

	return () => {
		stopped = true;
		clearTimeout(timer);
		source?.close();
	};
}

const kinds = new Set<string>([
	"snapshot",
	"overview",
	"member",
	"status",
	"message",
	"acknowledged",
]);

/** What the board sent, or `undefined` for anything that isn't one of its events. */
export function parseEvent(data: string): StreamEvent | undefined {
	let value: unknown;
	try {
		value = JSON.parse(data);
	} catch {
		return undefined;
	}
	if (typeof value !== "object" || value === null || !("type" in value)) return undefined;
	if (typeof value.type !== "string" || !kinds.has(value.type)) return undefined;
	return value as StreamEvent;
}
