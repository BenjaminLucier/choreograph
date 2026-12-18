import { describe, expect, it } from "vitest";
import type { Message, StreamEvent } from "~/api/types.gen";
import { apply, type BoardState, emptyBoard, MAX_MESSAGES, SNAPSHOT_MESSAGES } from "./state";

const message = (id: string, extra: Partial<Message> = {}): Message => ({
	id,
	from: { id: "m_aaaaaa", name: "Ada" },
	short: `short ${id}`,
	tags: [],
	to: null,
	replyTo: null,
	thread: id,
	sentAt: "2026-12-17T17:00:00Z",
	...extra,
});

const overview = { activeMembers: 1, pendingMessages: 2, messagesLastDay: 3 };

const snapshot = (messages: Message[] = []): StreamEvent => ({
	type: "snapshot",
	members: [{ id: "m_aaaaaa", name: "Ada", authority: false, lastSeen: null, status: ["idle"] }],
	overview,
	messages,
});

const run = (events: StreamEvent[], from: BoardState = emptyBoard) => events.reduce(apply, from);

describe("the board", () => {
	it("is not complete when the snapshot is full, so older messages may exist", () => {
		const full = Array.from({ length: SNAPSHOT_MESSAGES }, (_, n) => message(`msg_${n}`));
		expect(run([snapshot(full)]).complete).toBe(false);
		expect(emptyBoard.complete).toBe(false);
	});

	it("is loaded once the snapshot arrives, with everything the snapshot holds", () => {
		const board = run([snapshot([message("msg_2"), message("msg_1")])]);
		expect(board.loaded).toBe(true);
		expect(board.members.map((member) => member.id)).toEqual(["m_aaaaaa"]);
		expect(board.messages.map((m) => m.id)).toEqual(["msg_2", "msg_1"]);
		expect(board.overview).toEqual(overview);
		// Fewer than the snapshot can hold: this is everything.
		expect(board.complete).toBe(true);
	});

	it("puts a new message first and keeps one that arrives twice where it is", () => {
		const board = run([
			snapshot([message("msg_1")]),
			{ type: "message", ...message("msg_2") },
			{ type: "message", ...message("msg_1", { short: "again" }) },
		]);
		expect(board.messages.map((m) => m.id)).toEqual(["msg_2", "msg_1"]);
		expect(board.messages[1]?.short).toBe("again");
		expect("type" in (board.messages[0] ?? {})).toBe(false);
	});

	it("forgets the oldest messages past the limit", () => {
		let board = run([snapshot()]);
		for (let n = 0; n < MAX_MESSAGES + 5; n++) {
			board = apply(board, { type: "message", ...message(`msg_${n}`) });
		}
		expect(board.messages).toHaveLength(MAX_MESSAGES);
		expect(board.messages[0]?.id).toBe(`msg_${MAX_MESSAGES + 4}`);
	});

	it("updates a member and keeps its status, and makes one it has not heard of", () => {
		const board = run([
			snapshot(),
			{
				type: "member",
				id: "m_aaaaaa",
				name: "Ada L.",
				authority: true,
				lastSeen: "2026-12-17T17:01:00Z",
			},
			{ type: "status", id: "m_bbbbbb", status: ["reading"] },
		]);
		const ada = board.members.find((member) => member.id === "m_aaaaaa");
		expect(ada).toMatchObject({ name: "Ada L.", authority: true, status: ["idle"] });
		expect(board.members.find((member) => member.id === "m_bbbbbb")).toMatchObject({
			name: null,
			status: ["reading"],
		});
	});

	it("records who acknowledged a message, with the emoji", () => {
		const board = run([
			snapshot([message("msg_1")]),
			{ type: "acknowledged", id: "m_bbbbbb", ids: ["msg_1"], emoji: "👀" },
			{ type: "acknowledged", id: "m_cccccc", ids: ["msg_1"], emoji: null },
		]);
		expect(board.acknowledgements["msg_1"]).toEqual({ m_bbbbbb: "👀", m_cccccc: null });
	});

	it("starts the acknowledgements again when a new snapshot arrives", () => {
		const board = run([
			snapshot([message("msg_1")]),
			{ type: "acknowledged", id: "m_bbbbbb", ids: ["msg_1"], emoji: "👀" },
			snapshot([message("msg_1")]),
		]);
		expect(board.acknowledgements).toEqual({});
	});

	it("takes the newest overview", () => {
		const board = run([
			snapshot(),
			{ type: "overview", overview: { ...overview, pendingMessages: 9 } },
		]);
		expect(board.overview?.pendingMessages).toBe(9);
	});

	it("never changes the state it was given", () => {
		const before = run([snapshot([message("msg_1")])]);
		const frozen = JSON.stringify(before);
		apply(before, { type: "message", ...message("msg_2") });
		apply(before, { type: "status", id: "m_aaaaaa", status: [] });
		expect(JSON.stringify(before)).toBe(frozen);
	});

	it("counts up with every snapshot, message and acknowledgement, and with nothing else", () => {
		const start = run([snapshot()]);
		expect(start.revision).toBe(1);
		const after = run(
			[
				{ type: "message", ...message("msg_1") },
				{ type: "acknowledged", id: "m_aaaaaa", ids: ["msg_1"], emoji: null },
			],
			start,
		);
		expect(after.revision).toBe(3);
		const quiet = run(
			[
				{ type: "status", id: "m_aaaaaa", status: ["busy"] },
				{ type: "overview", overview },
			],
			after,
		);
		expect(quiet.revision).toBe(3);
	});
});
