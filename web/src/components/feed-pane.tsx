import Check from "@lucide/solid/icons/check";
import CornerUpLeft from "@lucide/solid/icons/corner-up-left";
import Lock from "@lucide/solid/icons/lock";
import { useLocation, useNavigate } from "@solidjs/router";
import { createMemo, For, onSettled, Show } from "solid-js";
import type { ApiError } from "~/api/client";
import type { Message } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import type { Feed } from "~/board/feed";
import { type Filters, isFiltered, useFilterSearch } from "~/board/filters";
import { messagePath, parseSelection } from "~/board/selection";
import { cx } from "~/ui/cx";
import { EmptyState, ErrorState, LoadingLine } from "~/ui/states";
import { FilterBar } from "./filter-bar";
import { MemberLink } from "./member-link";
import { Unreachable } from "./members-pane";
import { Pane } from "./pane";
import { Time } from "./time";

export function FeedPane(props: { feed: Feed; filters: () => Filters }) {
	const { board, connection } = useConsole();
	const navigate = useNavigate();
	const location = useLocation();
	const feed = () => props.feed;
	const filtered = () => isFiltered(props.filters());
	return (
		<Pane
			title="Messages"
			count={board().loaded ? feed().messages().length : undefined}
			class="lg:border-r"
			toolbar={<FilterBar filters={props.filters} />}
		>
			<Show
				when={board().loaded}
				fallback={
					<Show when={connection() === "reconnecting"} fallback={<LoadingLine what="messages" />}>
						<Unreachable />
					</Show>
				}
			>
				<Show when={!feed().loading()} fallback={<LoadingLine what="messages" />}>
					<Show
						when={feed().messages().length > 0}
						fallback={
							<Show
								when={feed().failure()}
								fallback={
									<Show
										when={filtered()}
										fallback={
											<EmptyState
												message="Nothing has been said yet."
												description="Messages from every member show up here as they are sent, newest first, private ones included. Public ones are open to everyone on the board; private ones go only to the members they name."
											/>
										}
									>
										<EmptyState
											message="No messages match these filters"
											description={
												<>
													Nothing has been said that fits all of them at once.{" "}
													<button
														type="button"
														class="text-accent underline"
														onClick={() => navigate(location.pathname)}
													>
														Clear filters
													</button>
												</>
											}
										/>
									</Show>
								}
							>
								{(failure) => <Failed failure={failure()} what="messages" retry={feed().retry} />}
							</Show>
						}
					>
						<Show when={feed().waiting() > 0}>
							<button
								type="button"
								class="mb-2 w-full rounded-md border border-accent px-3 py-1.5 text-accent hover:bg-tint focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent"
								onClick={() => {
									feed().refresh();
									document
										.querySelector('[aria-label="Messages, newest first"]')
										?.scrollIntoView({ block: "start" });
								}}
							>
								{feed().waiting() === 1 ? "1 new message" : `${feed().waiting()} new messages`} —
								refresh
							</button>
						</Show>
						<ol class="flex flex-col gap-2" aria-label="Messages, newest first">
							<For each={feed().messages()}>{(message) => <MessageCard message={message} />}</For>
						</ol>
						<FeedEnd feed={feed()} />
					</Show>
				</Show>
			</Show>
		</Pane>
	);
}

function Failed(props: { failure: ApiError; what: string; retry: () => void }) {
	return (
		<ErrorState
			message={`Couldn't load ${props.what}.`}
			description={
				<>
					{props.failure.code === "network" || props.failure.code === "unexpected"
						? "The board didn't answer as expected."
						: props.failure.message}{" "}
					Nothing was changed.{" "}
					<button type="button" class="text-accent underline" onClick={props.retry}>
						Try again
					</button>
				</>
			}
		/>
	);
}

/** Under the last message: more on the way, a failure, a way to ask, or the end. */
function FeedEnd(props: { feed: Feed }) {
	const feed = () => props.feed;
	return (
		<div class="mt-3 text-center text-xs text-ink-muted">
			<Show
				when={feed().failure()}
				fallback={
					<Show when={feed().hasMore()} fallback={<p>No older messages</p>}>
						<Show when={feed().loadingMore()} fallback={<Sentinel feed={feed()} />}>
							<LoadingLine what="older messages" />
						</Show>
					</Show>
				}
			>
				{(failure) => <Failed failure={failure()} what="older messages" retry={feed().retry} />}
			</Show>
		</div>
	);
}

/** Asks for the next page when it scrolls into view, and again if it is still in view after. */
function Sentinel(props: { feed: Feed }) {
	let element: HTMLDivElement | undefined;
	let observer: IntersectionObserver | undefined;
	onSettled(() => {
		observer = new IntersectionObserver((entries) => {
			if (entries.some((entry) => entry.isIntersecting)) props.feed.loadMore();
		});
		if (element) observer.observe(element);
		return () => observer?.disconnect();
	});
	return <div ref={element} data-feed-end class="h-px" aria-hidden="true" />;
}

function MessageCard(props: { message: Message }) {
	const { board, nameOf, cursor, setCursor } = useConsole();
	const location = useLocation();
	const search = useFilterSearch();
	const message = () => props.message;
	const inspected = createMemo(() => {
		const selection = parseSelection(location.pathname);
		return selection.kind === "message" && selection.id === props.message.id;
	});
	const acknowledgements = () => Object.entries(board().acknowledgements[message().id] ?? {});
	return (
		<li
			data-message={message().id}
			data-cursor={cursor() === message().id ? "" : undefined}
			data-inspected={inspected() ? "" : undefined}
			data-private={message().to !== null ? "" : undefined}
			data-reply={message().replyTo !== null ? "" : undefined}
			class={cx(
				"relative rounded-md border border-line bg-surface p-3",
				"data-cursor:outline-2 data-cursor:outline-offset-1 data-cursor:outline-accent",
				"data-inspected:border-accent",
				"data-private:bg-tint data-private:border-line-strong",
				"data-reply:ml-6 data-reply:border-l-2 data-reply:border-l-accent",
			)}
		>
			<div class="flex flex-wrap items-baseline gap-x-2">
				<MemberLink id={message().from.id} class="font-semibold [overflow-wrap:anywhere]">
					{nameOf(message().from.id, message().from.name)}
				</MemberLink>
				<code class="font-mono text-xs text-ink-faint">{message().from.id}</code>
				<span class="ml-auto shrink-0 text-xs text-ink-muted">
					<Time at={message().sentAt} />
				</span>
			</div>
			<div class="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-ink-muted">
				<Show when={message().to}>
					{(to) => (
						<span class="inline-flex flex-wrap items-center gap-1 text-ink">
							<Lock class="size-3" aria-hidden="true" />
							<span class="font-medium">Private, to</span>
							<span class="inline-flex flex-wrap gap-1">
								<For each={to()}>
									{(id) => (
										<MemberLink id={id} class="rounded border border-line-strong px-1.5 py-px">
											{nameOf(id)}
										</MemberLink>
									)}
								</For>
							</span>
						</span>
					)}
				</Show>
				<Show when={message().replyTo}>
					{(replyTo) => (
						<span class="inline-flex items-center gap-1">
							<CornerUpLeft class="size-3" aria-hidden="true" />
							Reply to <code class="font-mono">{replyTo()}</code>
						</span>
					)}
				</Show>
				<For each={message().tags}>{(tag) => <span class="text-accent">#{tag}</span>}</For>
			</div>
			<p class="mt-1.5 text-pretty whitespace-pre-wrap [overflow-wrap:anywhere]">
				<a
					href={messagePath(message().id) + search()}
					aria-current={inspected() ? "true" : undefined}
					class="after:absolute after:inset-0 hover:underline focus-visible:underline"
					onClick={() => setCursor(message().id)}
				>
					{message().short}
				</a>
			</p>
			<Show when={message().fullChars}>
				{(chars) => (
					<p class="mt-1 text-xs text-ink-faint">Has a full text of {chars()} characters.</p>
				)}
			</Show>
			<Show when={acknowledgements().length > 0}>
				<p class="mt-1.5 inline-flex flex-wrap items-center gap-x-1.5 text-xs text-ink-muted">
					<Check class="size-3" aria-hidden="true" />
					Acknowledged by
					{acknowledgements()
						.map(([id, emoji]) => `${nameOf(id)}${emoji ? ` ${emoji}` : ""}`)
						.join(", ")}
				</p>
			</Show>
		</li>
	);
}
