import { describe, expect, it } from "vitest";
import { memberPath, messagePath, moveCursor, parseSelection } from "./selection";

describe("parseSelection", () => {
	it("reads a message and a thread from the path", () => {
		expect(parseSelection("/messages/msg_1")).toEqual({ kind: "message", id: "msg_1" });
		expect(parseSelection("/threads/msg_2/")).toEqual({ kind: "thread", id: "msg_2" });
		expect(parseSelection("/members/m_aaaaaa")).toEqual({ kind: "member", id: "m_aaaaaa" });
		expect(parseSelection(messagePath("a b/c"))).toEqual({ kind: "message", id: "a b/c" });
	});

	it("selects nothing for any other path", () => {
		for (const path of [
			"/",
			"/members",
			"/members/m_1/x",
			"/messages",
			"/messages/",
			"/messages/a/b",
			"/messages/%E0",
		]) {
			expect(parseSelection(path)).toEqual({ kind: "none" });
		}
	});
});

describe("memberPath", () => {
	it("makes an address parseSelection reads back", () => {
		expect(parseSelection(memberPath("m_aaaaaa"))).toEqual({ kind: "member", id: "m_aaaaaa" });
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

	it("has nowhere to go in an empty feed", () => {
		expect(moveCursor([], null, "j")).toBeNull();
	});
});
