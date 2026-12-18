import { withEmoji } from "./emoji";

/** One run of a message's text, for drawing. */
export type Piece =
	| { readonly kind: "text"; readonly text: string }
	| { readonly kind: "code"; readonly text: string }
	/** `@m_7c2k3d`: a member's public id; the page says whose it is. */
	| { readonly kind: "mention"; readonly id: string }
	| { readonly kind: "link"; readonly url: string };

/** `` `code` ``, `@m_xxxxxx` and a web address, whichever starts first. */
const MARKUP = /`([^`\n]+)`|(?<![\w@])@(m_[0-9a-z]{6})(?![0-9a-z_])|\bhttps?:\/\/[^\s<>"]+/gi;

/** What a web address doesn't end with when it closes a sentence or a bracket around it. */
const TRAILING = /[.,;:!?'")\]}]+$/;

/**
 * A message's text as pieces: plain words (with the emoji shortcodes they hold turned into emoji),
 * `code` spans, mentions of members, and web addresses. Nothing else is read as markup, and nothing
 * is ever drawn as HTML, so what a member wrote is only ever text.
 */
export function richText(source: string): Piece[] {
	const pieces: Piece[] = [];
	const text = (words: string) => {
		if (words === "") return;
		const last = pieces.at(-1);
		const drawn = withEmoji(words);
		if (last?.kind === "text")
			pieces[pieces.length - 1] = { kind: "text", text: last.text + drawn };
		else pieces.push({ kind: "text", text: drawn });
	};
	let from = 0;
	for (const found of source.matchAll(MARKUP)) {
		const start = found.index;
		text(source.slice(from, start));
		let end = start + found[0].length;
		if (found[1] !== undefined) {
			pieces.push({ kind: "code", text: found[1] });
		} else if (found[2] !== undefined) {
			pieces.push({ kind: "mention", id: found[2] });
		} else {
			const url = found[0].replace(TRAILING, "");
			end = start + url.length;
			pieces.push({ kind: "link", url });
		}
		from = end;
	}
	text(source.slice(from));
	return pieces;
}
