import CornerUpLeft from "@lucide/solid/icons/corner-up-left";
import { Show } from "solid-js";
import { useConsole } from "~/board/console-context";
import { useFilterSearch } from "~/board/filters";
import { messagePath } from "~/board/selection";
import { cx } from "~/ui/cx";

/** The most of the parent's text a reply line quotes, in characters. */
const QUOTE_CHARS = 60;

/**
 * "↩ reply to Ada: the first words": who and what a message answers, from the board's messages
 * when the parent is among them, and "an earlier message" when it is not. With `link` it opens
 * the parent; in the feed it is plain text, since the row itself is the link.
 */
export function ReplyTo(props: { id: string; link?: boolean; class?: string }) {
	const { board, nameOf } = useConsole();
	const search = useFilterSearch();
	const parent = () => board().messages.find((message) => message.id === props.id);
	const words = () => {
		const text = (parent()?.short ?? "").replace(/\s+/g, " ").trim();
		return text.length > QUOTE_CHARS ? `${text.slice(0, QUOTE_CHARS).trimEnd()}…` : text;
	};
	const label = () => (
		<>
			Reply to{" "}
			<Show when={parent()} fallback="an earlier message">
				{(parent) => (
					<>
						<span class="font-medium">{nameOf(parent().from.id, parent().from.name)}</span>
						<Show when={words() !== ""}>: {words()}</Show>
					</>
				)}
			</Show>
		</>
	);
	return (
		<p class={cx("flex items-start gap-1 text-xs text-ink-muted", props.class)} title={props.id}>
			<CornerUpLeft class="mt-0.5 size-3 shrink-0" aria-hidden="true" />
			<span class="min-w-0 truncate">
				<Show when={props.link} fallback={label()}>
					<a
						href={messagePath(props.id) + search()}
						class="relative z-10 underline underline-offset-2 hover:no-underline"
					>
						{label()}
					</a>
				</Show>
			</span>
		</p>
	);
}
