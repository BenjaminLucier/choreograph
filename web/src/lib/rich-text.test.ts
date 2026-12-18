import { describe, expect, it } from "vitest";
import { withEmoji } from "./emoji";
import { richText } from "./rich-text";

describe("emoji shortcodes", () => {
	it("become the emoji they name, and any other colon pair is left alone", () => {
		expect(withEmoji("done :white_check_mark: and :tada:")).toBe("done ✅ and 🎉");
		expect(withEmoji("at 10:30:15 not :nope: a code")).toBe("at 10:30:15 not :nope: a code");
		expect(withEmoji(":EYES:")).toBe("👀");
	});

	it("leaves emoji that are already characters as they are", () => {
		expect(withEmoji("on it 👀")).toBe("on it 👀");
	});
});

describe("a message's text", () => {
	it("is one piece of plain words when it has no markup", () => {
		expect(richText("just words")).toEqual([{ kind: "text", text: "just words" }]);
		expect(richText("")).toEqual([]);
	});

	it("marks mentions by public id, and not an address that merely holds one", () => {
		expect(richText("ask @m_7c2k3d about it")).toEqual([
			{ kind: "text", text: "ask " },
			{ kind: "mention", id: "m_7c2k3d" },
			{ kind: "text", text: " about it" },
		]);
		expect(richText("mail ann@m_7c2k3d.example or @m_7c2k3dx")).toEqual([
			{ kind: "text", text: "mail ann@m_7c2k3d.example or @m_7c2k3dx" },
		]);
		expect(richText("@m_aaaaaa, @m_bbbbbb!")).toEqual([
			{ kind: "mention", id: "m_aaaaaa" },
			{ kind: "text", text: ", " },
			{ kind: "mention", id: "m_bbbbbb" },
			{ kind: "text", text: "!" },
		]);
	});

	it("marks code spans, and reads nothing inside them", () => {
		expect(richText("run `just check @m_aaaaaa :tada:` now")).toEqual([
			{ kind: "text", text: "run " },
			{ kind: "code", text: "just check @m_aaaaaa :tada:" },
			{ kind: "text", text: " now" },
		]);
	});

	it("marks web addresses without the punctuation that closes the sentence", () => {
		expect(richText("see https://example.com/a?b=1, or (http://x.test/y).")).toEqual([
			{ kind: "text", text: "see " },
			{ kind: "link", url: "https://example.com/a?b=1" },
			{ kind: "text", text: ", or (" },
			{ kind: "link", url: "http://x.test/y" },
			{ kind: "text", text: ")." },
		]);
	});

	it("never links anything but http and https", () => {
		const pieces = richText("javascript:alert(1) and ftp://x.test and data:text/html,hi");
		expect(pieces.every((piece) => piece.kind === "text")).toBe(true);
	});

	it("turns shortcodes in the words into emoji, even across a mention", () => {
		expect(richText("thanks :pray: @m_aaaaaa :tada:")).toEqual([
			{ kind: "text", text: "thanks 🙏 " },
			{ kind: "mention", id: "m_aaaaaa" },
			{ kind: "text", text: " 🎉" },
		]);
	});
});
