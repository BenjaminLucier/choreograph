import { describe, expect, it } from "vitest";
import { isFiltered, noFilters, parseFilters, toPageQuery, toSearch, withFilters } from "./filters";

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
