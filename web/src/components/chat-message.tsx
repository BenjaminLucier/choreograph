import CornerUpLeft from "@lucide/solid/icons/corner-up-left";
import FileText from "@lucide/solid/icons/file-text";
import Lock from "@lucide/solid/icons/lock";
import { useNavigate } from "@solidjs/router";
import { createSignal, For, Show } from "solid-js";
import type { ThreadMessage } from "~/api/types.gen";
import type { ChatRow } from "~/board/chat";
import { useConsole } from "~/board/console-context";
import { createRemote } from "~/board/remote";
import { messagePath, threadPath } from "~/board/selection";
import { compactCount } from "~/lib/format";
import { Avatar } from "~/ui/avatar";
import { Tag } from "~/ui/chip";
import { LoadingLine } from "~/ui/states";
import { MemberLink } from "./member-link";
import { Reactions } from "./reactions";
import { RichText } from "./rich-text";
import { ClockTime } from "./time";

export interface ChatMessageProps {
	message: ThreadMessage;
	/** Carried on from the message above, so without its own avatar and name. */
	run: boolean;
	quote: Extract<ChatRow, { kind: "message" }>["quote"];
	/** The message the details pane is about. */
	selected: boolean;
	/** The conversation's id, for the addresses this row makes. */
	thread: string;
}

/**
 * One message in the chat: who said it and when, what it answers, the words as they were written,
 * the full text on request, its tags and the acknowledgements it got. The time is the link that
 * selects it for the details pane (stretched over the row); names and mentions open members above that.
 */
export function ChatMessage(props: ChatMessageProps) {
	const { nameOf } = useConsole();
	const message = () => props.message;
	const name = () => nameOf(message().from.id, message().from.name);
	const href = () =>
		props.selected ? threadPath(message().thread) : messagePath(message().thread, message().id);
	return (
		<li
			data-message={message().id}
			data-selected={props.selected ? "" : undefined}
			data-run={props.run ? "" : undefined}
			data-private={message().to !== null ? "" : undefined}
			class="group relative flex gap-3 px-4 pt-2 pb-1 hover:bg-tint data-run:pt-0 data-selected:bg-soft data-selected:shadow-[inset_3px_0_0_var(--color-accent)]"
		>
			<div class="w-10 shrink-0 pt-0.5 text-right">
				<Show
					when={!props.run}
					fallback={
						<a
							href={href()}
							aria-current={props.selected ? "true" : undefined}
							class="text-[0.6875rem] leading-6 text-ink-muted opacity-0 outline-none after:absolute after:inset-0 group-hover:opacity-100 focus-visible:opacity-100"
						>
							<ClockTime at={message().sentAt} />
						</a>
					}
				>
					<span class="inline-flex">
						<Avatar id={message().from.id} name={name()} size="lg" />
					</span>
				</Show>
			</div>
			<div class="min-w-0 flex-1">
				<Show when={!props.run}>
					<div class="flex items-baseline gap-2">
						<MemberLink id={message().from.id} class="min-w-0 truncate font-semibold">
							{name()}
						</MemberLink>
						<Show when={message().to}>
							<span class="inline-flex items-center gap-1 text-xs text-ink-muted">
								<Lock class="size-3" aria-hidden="true" />
								Private
							</span>
						</Show>
						<a
							href={href()}
							aria-current={props.selected ? "true" : undefined}
							class="text-xs text-ink-muted outline-none after:absolute after:inset-0 hover:underline focus-visible:underline"
						>
							<ClockTime at={message().sentAt} />
						</a>
					</div>
				</Show>
				<Show when={props.quote}>{(quote) => <Quote quote={quote()} thread={props.thread} />}</Show>
				<p class="text-pretty whitespace-pre-wrap [overflow-wrap:anywhere]">
					<RichText text={message().short} />
				</p>
				<Show when={message().fullChars}>
					{(chars) => <FullText id={message().id} chars={chars()} />}
				</Show>
				<Show when={message().tags.length > 0}>
					<ul class="mt-1 flex flex-wrap gap-1" aria-label="Tags">
						<For each={message().tags}>
							{(tag) => (
								<li>
									<Tag>{tag}</Tag>
								</li>
							)}
						</For>
					</ul>
				</Show>
				<Reactions message={message()} />
			</div>
		</li>
	);
}

/** What the message answers, as a chat quotes it: a bar, who, and the first words. */
function Quote(props: { quote: ThreadMessage | "earlier"; thread: string }) {
	const { nameOf } = useConsole();
	const navigate = useNavigate();
	const parent = () => (props.quote === "earlier" ? null : props.quote);
	return (
		<Show
			when={parent()}
			fallback={
				<p class="mb-0.5 flex items-center gap-1 text-xs text-ink-muted">
					<CornerUpLeft class="size-3" aria-hidden="true" />
					Reply to an earlier message
				</p>
			}
		>
			{(parent) => (
				<button
					type="button"
					class="relative z-10 mb-0.5 flex max-w-full items-center gap-1.5 rounded border-l-2 border-line-strong py-0.5 pr-2 pl-2 text-left text-xs text-ink-muted hover:bg-tint hover:text-ink"
					onClick={() => {
						navigate(messagePath(props.thread, parent().id));
						document
							.querySelector(`[data-message="${CSS.escape(parent().id)}"]`)
							?.scrollIntoView({ block: "center" });
					}}
				>
					<CornerUpLeft class="size-3 shrink-0" aria-hidden="true" />
					<span class="shrink-0 font-medium">{nameOf(parent().from.id, parent().from.name)}</span>
					<span class="truncate">{parent().short.replace(/\s+/g, " ")}</span>
					<span class="sr-only">Show the message this answers</span>
				</button>
			)}
		</Show>
	);
}

/** The long text behind a message's one line, read from the board only when asked for. */
function FullText(props: { id: string; chars: number }) {
	const { api } = useConsole();
	const [open, setOpen] = createSignal(false);
	const detail = createRemote(
		(id) => api.message(id),
		() => (open() ? props.id : null),
	);
	return (
		<div class="relative z-10 mt-1">
			<button
				type="button"
				aria-expanded={open() ? "true" : "false"}
				class="inline-flex h-6 items-center gap-1.5 rounded-md border border-line-strong bg-surface px-2 text-xs font-medium text-ink-muted hover:bg-tint hover:text-ink"
				onClick={() => setOpen((was) => !was)}
			>
				<FileText class="size-3.5" aria-hidden="true" />
				{open() ? "Hide full text" : `Show full text · ${compactCount(props.chars)} characters`}
			</button>
			<Show when={open()}>
				<Show
					when={detail.data()}
					fallback={
						<Show
							when={detail.failure()}
							fallback={<LoadingLine what="the full text" class="px-0" />}
						>
							<p role="alert" class="mt-1 text-xs text-warn">
								Couldn't load the full text.{" "}
								<button type="button" class="underline" onClick={detail.retry}>
									Try again
								</button>
							</p>
						</Show>
					}
				>
					{(data) => (
						<div class="mt-1.5 rounded-md border border-line bg-page p-3 text-pretty whitespace-pre-wrap [overflow-wrap:anywhere]">
							<RichText text={data().full ?? data().short} />
						</div>
					)}
				</Show>
			</Show>
		</div>
	);
}
