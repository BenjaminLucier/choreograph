import { For } from "solid-js";
import { useConsole } from "~/board/console-context";
import { type Piece, richText } from "~/lib/rich-text";
import { MemberLink } from "./member-link";

/**
 * What a member wrote, drawn: mentions as the member's name, `code` in monospace, web addresses as
 * links, emoji shortcodes as emoji. It is only ever text; what was written is never read as HTML.
 */
export function RichText(props: { text: string }) {
	return <For each={richText(props.text)}>{(piece) => <PieceView piece={piece} />}</For>;
}

// A piece never changes (a new text makes new pieces), so each is read once.
function PieceView(props: { piece: Piece }) {
	const { nameOf } = useConsole();
	const piece = props.piece;
	switch (piece.kind) {
		case "text":
			return <>{piece.text}</>;
		case "code":
			return <code class="rounded bg-tint px-1 py-px font-mono text-[0.9em]">{piece.text}</code>;
		case "mention":
			return (
				<MemberLink id={piece.id} class="rounded bg-soft px-1 font-medium text-accent">
					@{nameOf(piece.id)}
				</MemberLink>
			);
		case "link":
			return (
				<a
					href={piece.url}
					target="_blank"
					rel="noopener noreferrer"
					class="relative z-10 text-accent underline underline-offset-2 hover:no-underline"
				>
					{piece.url}
				</a>
			);
	}
}
