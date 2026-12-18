import { describe, expect, it } from "vitest";
import type { Message } from "~/api/types.gen";
import {
	isFiltered,
	matchesLive,
	needsBoard,
	noFilters,
	parseFilters,
	toPageQuery,
	toSearch,
	withFilters,
} from "./filters";

const message = (extra: Partial<Message> = {}): Message => ({
	id: "msg_1",
	from: { id: "m_aaaaaa", name: "Ada" },
	short: "hello",
	tags: ["billing", "ops"],
	to: null,
	replyTo: null,
	thread: "msg_1",
	sentAt: "2026-12-17T17:00:00Z",
	...extra,
});

describe("the filters in an address", () => {
	it("reads every part and writes them back in one order", () => {
		const filters = parseFilters(
			"?q=late%20invoice&pending=true&private=false&from=m_aaaaaa&tag=ops",
		);
		expect(filters).toEqual({
			tag: "ops",
			from: "m_aaaaaa",
			visibility: "public",
			pending: true,
			q: "late invoice",
		});
		expect(toSearch(filters)).toBe(
			"?tag=ops&from=m_aaaaaa&private=false&pending=true&q=late+invoice",
		);
	});

	it("is no filters for an empty address, and ignores what it can't read", () => {
		expect(parseFilters("")).toEqual(noFilters);
		expect(toSearch(noFilters)).toBe("");
		expect(isFiltered(noFilters)).toBe(false);
		expect(parseFilters("?private=maybe&pending=yes&other=1&tag=&q=%20")).toEqual(noFilters);
		expect(parseFilters(`?q=${"w".repeat(300)}`).q).toHaveLength(200);
	});

	it("round-trips whatever words and tags hold", () => {
		const filters = withFilters(noFilters, { q: `a&b=c "quoted" 100% ü`, tag: "a b/c" });
		expect(parseFilters(toSearch(filters))).toEqual(filters);
		expect(isFiltered(filters)).toBe(true);
	});

	it("asks for a page with the cursor and the size last", () => {
		expect(toPageQuery(noFilters, null)).toBe("limit=50");
		expect(toPageQuery(withFilters(noFilters, { tag: "ops", q: "x" }), "abc_-", 200)).toBe(
			"tag=ops&q=x&cursor=abc_-&limit=200",
		);
	});
});

describe("a message sent now", () => {
	it("is judged on tag, author and privacy, and left to the board for words and pending", () => {
		expect(matchesLive(noFilters, message())).toBe(true);
		expect(matchesLive(withFilters(noFilters, { tag: "ops" }), message())).toBe(true);
		expect(matchesLive(withFilters(noFilters, { tag: "other" }), message())).toBe(false);
		expect(matchesLive(withFilters(noFilters, { from: "m_bbbbbb" }), message())).toBe(false);
		expect(matchesLive(withFilters(noFilters, { visibility: "private" }), message())).toBe(false);
		expect(
			matchesLive(withFilters(noFilters, { visibility: "private" }), message({ to: ["m_b"] })),
		).toBe(true);
		expect(
			matchesLive(withFilters(noFilters, { visibility: "public" }), message({ to: ["m_b"] })),
		).toBe(false);
		expect(needsBoard(withFilters(noFilters, { tag: "ops" }))).toBe(false);
		expect(needsBoard(withFilters(noFilters, { q: "x" }))).toBe(true);
		expect(needsBoard(withFilters(noFilters, { pending: true }))).toBe(true);
	});
});
