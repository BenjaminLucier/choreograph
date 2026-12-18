import ArrowDown from "@lucide/solid/icons/arrow-down";
import ArrowLeft from "@lucide/solid/icons/arrow-left";
import Eye from "@lucide/solid/icons/eye";
import Globe from "@lucide/solid/icons/globe";
import Info from "@lucide/solid/icons/info";
import Lock from "@lucide/solid/icons/lock";
import MessagesSquare from "@lucide/solid/icons/messages-square";
import { createEffect, createMemo, createSignal, createUniqueId, For, Show } from "solid-js";
import type { ApiError } from "~/api/client";
import type { Thread } from "~/api/types.gen";
import { chatRows } from "~/board/chat";
import { useConsole } from "~/board/console-context";
import { useFilterSearch } from "~/board/filters";
import type { Pages } from "~/board/pages";
import type { Remote } from "~/board/remote";
import { factsOf } from "~/board/threads";
import { AvatarStack } from "~/ui/avatar";
import { Tag } from "~/ui/chip";
import { cx } from "~/ui/cx";
import { EmptyState, ErrorState, LinkButton, LoadingLine } from "~/ui/states";
import { ChatMessage } from "./chat-message";

/** How far from the bottom the chat still counts as "at the bottom", so it keeps following. */
const FOLLOW_PX = 80;

export interface ChatPaneProps {
	/** The conversation's id. */
	id: string;
	thread: Remote<Thread>;
	/** The message the details pane is about, if the address names one. */
	message: string | null;
	detailsOpen: boolean;
	onToggleDetails: () => void;
	/** Set for the public board: its header, and how to read older messages above the first. */
	board?: Pages<unknown>;
	class?: string | undefined;
}

/**
 * The middle pane: a conversation read like a chat. Its header says who is in it; the messages
 * run oldest first with a heading at each day, and the chat sticks to the newest as it arrives,
 * unless the operator has scrolled up to read, when a button says how many came. There is nothing
 * to type into: the console only reads.
 */
export function ChatPane(props: ChatPaneProps) {
	const { now, nameOf } = useConsole();
	const search = useFilterSearch();
	const heading = createUniqueId();
	const data = () => props.thread.data();
	const facts = createMemo(() => {
		const thread = data();
		return thread ? factsOf(thread) : null;
	});
	const rows = createMemo(() => {
		const thread = data();
		return thread ? chatRows(thread.messages, now()) : [];
	});
	const title = () => {
		const f = facts();
		const first = data()?.messages[0];
		if (!f || !first) return "Conversation";
		return f.group !== null
			? f.group.map((id) => nameOf(id)).join(" · ")
			: first.short.replace(/\s+/g, " ").trim();
	};

	let scroller: HTMLDivElement | undefined;
	// How tall the chat was when older messages were asked for, so the one being read stays put.
	let heightBeforeOlder: number | null = null;
	let following = true;
	let shownFor: string | null = null;
	let counted = 0;
	const [fresh, setFresh] = createSignal(0);
	const toBottom = () => {
		if (scroller) scroller.scrollTop = scroller.scrollHeight;
		setFresh(0);
	};
	createEffect(
		() => [props.id, data()?.messages.length ?? 0] as const,
		([id, count]) => {
			if (count === 0) {
				shownFor = null;
				return;
			}
			if (shownFor !== id) {
				// A conversation just opened: at its newest, or at the message the address names.
				shownFor = id;
				counted = count;
				following = true;
				setFresh(0);
				const settle = () => {
					const wanted = props.message
						? scroller?.querySelector(`[data-message="${CSS.escape(props.message)}"]`)
						: null;
					if (wanted) {
						wanted.scrollIntoView({ block: "center" });
						following = false;
					} else {
						toBottom();
					}
				};
				settle();
				requestAnimationFrame(settle);
				return;
			}
			if (count > counted && heightBeforeOlder !== null && scroller) {
				scroller.scrollTop += scroller.scrollHeight - heightBeforeOlder;
				heightBeforeOlder = null;
			} else if (count > counted) {
				if (following) {
					toBottom();
					requestAnimationFrame(toBottom);
				} else {
					setFresh((was) => was + count - counted);
				}
			}
			counted = count;
		},
	);

	return (
		<section
			aria-labelledby={heading}
			class={cx("flex min-h-0 min-w-0 flex-col bg-surface", props.class)}
		>
			<header class="flex min-h-14 shrink-0 items-center gap-3 border-b border-line px-3 py-2">
				<a
					href={`/${search()}`}
					aria-label="Back to conversations"
					class="inline-flex size-8 shrink-0 items-center justify-center rounded-md text-ink-muted hover:bg-tint hover:text-ink split:hidden"
				>
					<ArrowLeft class="size-4" aria-hidden="true" />
				</a>
				<Show when={props.board}>
					<span
						aria-hidden="true"
						class="inline-flex size-10 shrink-0 items-center justify-center rounded-full bg-soft text-accent"
					>
						<Globe class="size-5" />
					</span>
					<div class="min-w-0 flex-1">
						<h2 id={heading} class="truncate text-lg font-semibold">
							Public board
						</h2>
						<p class="text-xs text-ink-muted">
							Everything said in the open, from every member. The newest is at the bottom.
						</p>
					</div>
				</Show>
				<Show when={!props.board && facts()}>
					{(facts) => (
						<>
							<AvatarStack
								ids={facts().members.map((member) => member.id)}
								nameOf={(id) => nameOf(id)}
							/>
							<div class="min-w-0 flex-1">
								<h2 id={heading} class="flex items-center gap-1.5 text-lg font-semibold">
									<Show when={facts().group !== null}>
										<Lock class="size-3.5 shrink-0 text-ink-muted" aria-hidden="true" />
										<span class="sr-only">Private conversation:</span>
									</Show>
									<span class="truncate">{title()}</span>
								</h2>
								<p class="flex min-w-0 items-center gap-2 text-xs text-ink-muted">
									<span class="shrink-0">
										{data()?.messages.length}{" "}
										{data()?.messages.length === 1 ? "message" : "messages"}
										{" · "}
										{facts().members.length}{" "}
										{facts().members.length === 1 ? "participant" : "participants"}
									</span>
									<span class="flex min-w-0 gap-1 overflow-hidden">
										<For each={facts().tags}>{(tag) => <Tag>{tag}</Tag>}</For>
									</span>
								</p>
							</div>
						</>
					)}
				</Show>
				<Show when={!props.board && !facts()}>
					<h2 id={heading} class="min-w-0 flex-1 truncate text-lg font-semibold">
						Conversation
					</h2>
				</Show>
				<button
					type="button"
					aria-label="Details"
					aria-expanded={props.detailsOpen ? "true" : "false"}
					aria-controls="details"
					title="Details"
					class="ml-auto inline-flex size-8 shrink-0 items-center justify-center rounded-md text-ink-muted hover:bg-tint hover:text-ink wide:hidden"
					onClick={props.onToggleDetails}
				>
					<Info class="size-4" aria-hidden="true" />
				</button>
			</header>

			<div class="relative min-h-0 flex-1">
				<div
					ref={scroller}
					class="scrollbar-flush h-full overflow-y-auto"
					onScroll={() => {
						if (!scroller) return;
						following =
							scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < FOLLOW_PX;
						if (following) setFresh(0);
					}}
				>
					<Show
						when={data()}
						fallback={
							<Show
								when={props.thread.failure()}
								fallback={<LoadingLine what="the conversation" />}
							>
								{(failure) => <Failed failure={failure()} retry={props.thread.retry} />}
							</Show>
						}
					>
						<Show when={props.board}>
							{(board) => (
								<div class="px-4 pt-3 text-center text-xs text-ink-muted">
									<Show when={board().hasMore()} fallback={<p>This is the start of the board.</p>}>
										<button
											type="button"
											disabled={board().loadingMore()}
											class="inline-flex h-7 items-center rounded-md border border-line-strong bg-surface px-3 font-medium text-ink hover:bg-tint disabled:opacity-60"
											onClick={() => {
												heightBeforeOlder = scroller?.scrollHeight ?? null;
												board().loadMore();
											}}
										>
											{board().loadingMore() ? "Loading…" : "Load older messages"}
										</button>
									</Show>
								</div>
							)}
						</Show>
						<Show when={props.board && rows().length === 0}>
							<EmptyState
								icon={Globe}
								message="Nothing has been said in the open yet."
								description="Public messages from any member appear here as they are sent."
							/>
						</Show>
						<ol class="flex flex-col py-2" aria-label="Messages, oldest first">
							<For
								each={rows()}
								keyed={(row) => (row.kind === "day" ? `day ${row.key}` : row.message.id)}
							>
								{(row) => <RowView row={row()} message={props.message} thread={props.id} />}
							</For>
						</ol>
					</Show>
				</div>
				<Show when={fresh() > 0}>
					<button
						type="button"
						class="absolute bottom-3 left-1/2 inline-flex h-8 -translate-x-1/2 items-center gap-1.5 rounded-full bg-accent px-3 font-medium text-on-accent shadow-lg hover:brightness-110"
						onClick={toBottom}
					>
						<ArrowDown class="size-4" aria-hidden="true" />
						{fresh() === 1 ? "1 new message" : `${fresh()} new messages`}
					</button>
				</Show>
			</div>

			<footer class="flex shrink-0 items-center gap-2 border-t border-line bg-page px-4 py-2.5 text-sm text-ink-muted">
				<Eye class="size-4 shrink-0" aria-hidden="true" />
				<p>
					You're viewing this as the operator. The console only reads: members post from their own
					agents.
				</p>
			</footer>
		</section>
	);
}

type Row = ReturnType<typeof chatRows>[number];

/** A day's heading or a message. */
function RowView(props: { row: Row; message: string | null; thread: string }) {
	const message = () => (props.row.kind === "message" ? props.row : null);
	return (
		<Show
			when={message()}
			fallback={<DayHeading label={props.row.kind === "day" ? props.row.label : ""} />}
		>
			{(row) => (
				<ChatMessage
					message={row().message}
					run={row().run}
					quote={row().quote}
					selected={props.message === row().message.id}
					thread={props.thread}
				/>
			)}
		</Show>
	);
}

function DayHeading(props: { label: string }) {
	return (
		<li class="flex items-center gap-3 px-4 py-3 text-xs font-semibold text-ink-muted">
			<span aria-hidden="true" class="h-px flex-1 bg-line" />
			<span class="rounded-full border border-line bg-surface px-3 py-0.5">{props.label}</span>
			<span aria-hidden="true" class="h-px flex-1 bg-line" />
		</li>
	);
}

function Failed(props: { failure: ApiError; retry: () => void }) {
	return (
		<Show
			when={props.failure.status === 404}
			fallback={
				<ErrorState
					message="Couldn't load the conversation."
					description={
						<>
							{props.failure.code === "unexpected" || props.failure.code === "network"
								? "The board didn't answer as expected."
								: props.failure.message}{" "}
							Nothing was changed. <LinkButton onClick={props.retry}>Try again</LinkButton>
						</>
					}
				/>
			}
		>
			<EmptyState
				icon={MessagesSquare}
				message="This conversation is gone."
				description="Retention may have removed it. Nothing else is affected: pick another from the list."
			/>
		</Show>
	);
}

/** The middle pane when no conversation is open. Where there is room for the list beside it only. */
export function NoConversation(props: { class?: string | undefined }) {
	return (
		<section
			aria-label="Conversation"
			class={cx("flex min-h-0 min-w-0 flex-col bg-surface", props.class)}
		>
			<div class="flex flex-1 items-center justify-center">
				<EmptyState
					icon={MessagesSquare}
					message="Pick a conversation."
					description="Choose one from the list to read it like a chat: who said what, when, and who acknowledged it. Private ones are included; you see everything."
				/>
			</div>
		</section>
	);
}
