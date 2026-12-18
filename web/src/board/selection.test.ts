import { describe, expect, it } from "vitest";
import {
	MEMBERS_PATH,
	memberPath,
	messagePath,
	moveCursor,
	parseSelection,
	sectionOf,
	threadPath,
} from "./selection";

describe("parseSelection", () => {
	it("reads a conversation, and a message in it, from the path", () => {
		expect(parseSelection("/threads/msg_2/")).toEqual({
			kind: "thread",
			id: "msg_2",
			message: null,
		});
		expect(parseSelection("/threads/msg_2/messages/msg_5")).toEqual({
			kind: "thread",
			id: "msg_2",
			message: "msg_5",
		});
		expect(parseSelection(messagePath("a b/c", "d/e"))).toEqual({
			kind: "thread",
			id: "a b/c",
			message: "d/e",
		});
	});

	it("reads the public board", () => {
		expect(parseSelection("/board")).toEqual({ kind: "board" });
		expect(parseSelection("/board/")).toEqual({ kind: "board" });
		expect(parseSelection("/board/x")).toEqual({ kind: "none" });
		expect(sectionOf(parseSelection("/board"))).toBe("conversations");
	});

	it("reads the member directory, a member and each of its pages", () => {
		expect(parseSelection("/members")).toEqual({ kind: "members" });
		expect(parseSelection("/members/")).toEqual({ kind: "members" });
		expect(parseSelection("/members/m_aaaaaa")).toEqual({
			kind: "member",
			id: "m_aaaaaa",
			tab: "overview",
		});
		expect(parseSelection("/members/m_aaaaaa/messages")).toEqual({
			kind: "member",
			id: "m_aaaaaa",
			tab: "messages",
		});
		expect(parseSelection("/members/m_aaaaaa/conversations/")).toEqual({
			kind: "member",
			id: "m_aaaaaa",
			tab: "conversations",
		});
	});

	it("keeps reading an address from before conversations, to send it on", () => {
		expect(parseSelection("/messages/msg_1")).toEqual({ kind: "message", id: "msg_1" });
	});

	it("selects nothing for any other path", () => {
		for (const path of [
			"/",
			"/threads",
			"/threads/msg_1/messages",
			"/threads/msg_1/other/msg_2",
			"/threads/%E0",
			"/members/m_1/x",
			"/members/m_1/messages/extra",
			"/members/%E0",
			"/messages",
			"/messages/a/b",
			"/messages/%E0",
		]) {
			expect(parseSelection(path)).toEqual({ kind: "none" });
		}
	});
});

describe("the paths", () => {
	it("make addresses parseSelection reads back", () => {
		expect(parseSelection(threadPath("msg_1"))).toEqual({
			kind: "thread",
			id: "msg_1",
			message: null,
		});
		expect(parseSelection(memberPath("m_aaaaaa"))).toEqual({
			kind: "member",
			id: "m_aaaaaa",
			tab: "overview",
		});
		expect(parseSelection(memberPath("m_aaaaaa", "messages"))).toEqual({
			kind: "member",
			id: "m_aaaaaa",
			tab: "messages",
		});
		expect(parseSelection(MEMBERS_PATH)).toEqual({ kind: "members" });
	});

	it("put the members and their pages under the members section, and the rest under conversations", () => {
		expect(sectionOf(parseSelection("/"))).toBe("conversations");
		expect(sectionOf(parseSelection("/threads/msg_1"))).toBe("conversations");
		expect(sectionOf(parseSelection("/messages/msg_1"))).toBe("conversations");
		expect(sectionOf(parseSelection("/members"))).toBe("members");
		expect(sectionOf(parseSelection("/members/m_1/messages"))).toBe("members");
	});
});

describe("moveCursor", () => {
	const ids = ["a", "b", "c"];
	it("starts at the top on j and the bottom on k", () => {
		expect(moveCursor(ids, null, "j")).toBe("a");
		expect(moveCursor(ids, null, "k")).toBe("c");
		expect(moveCursor(ids, "gone", "j")).toBe("a");
	});

	it("moves one and stops at the ends", () => {
		expect(moveCursor(ids, "a", "j")).toBe("b");
		expect(moveCursor(ids, "c", "j")).toBe("c");
		expect(moveCursor(ids, "b", "k")).toBe("a");
		expect(moveCursor(ids, "a", "k")).toBe("a");
	});

	it("has nowhere to go in an empty list", () => {
		expect(moveCursor([], null, "j")).toBeNull();
	});
});
