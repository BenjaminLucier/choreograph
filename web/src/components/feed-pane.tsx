import ArrowUp from "@lucide/solid/icons/arrow-up";
import MessageSquare from "@lucide/solid/icons/message-square";
import SearchX from "@lucide/solid/icons/search-x";
import { useLocation, useNavigate } from "@solidjs/router";
import { For, onSettled, Show } from "solid-js";
import type { ApiError } from "~/api/client";
import { useConsole } from "~/board/console-context";
import type { Feed } from "~/board/feed";
import { type Filters, isFiltered } from "~/board/filters";
import { EmptyState, ErrorState, LinkButton, LoadingLine } from "~/ui/states";
import { FilterBar } from "./filter-bar";
import { Unreachable } from "./members-pane";
import { MessageRow } from "./message-row";
import { Pane } from "./pane";

export function FeedPane(props: { feed: Feed; filters: () => Filters; class?: string }) {
	const { board, connection } = useConsole();
	const navigate = useNavigate();
	const location = useLocation();
	const feed = () => props.feed;
	const filtered = () => isFiltered(props.filters());
	return (
		<Pane
			title="Messages"
			count={board().loaded ? feed().messages().length : undefined}
			class={props.class}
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
												icon={MessageSquare}
												message="Nothing has been said yet."
												description="Messages from every member show up here as they are sent, newest first, private ones included. Public ones are open to everyone on the board; private ones go only to the members they name."
											/>
										}
									>
										<EmptyState
											icon={SearchX}
											message="No messages match these filters"
											description="Nothing has been said that fits all of them at once."
											action={
												<button
													type="button"
													class="inline-flex h-8 items-center rounded-md border border-line-strong bg-surface px-3 font-medium hover:bg-tint"
													onClick={() => navigate(location.pathname)}
												>
													Clear filters
												</button>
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
								class="sticky top-0 z-10 flex w-full items-center justify-center gap-1.5 border-b border-line bg-soft px-3 py-1.5 font-medium text-accent hover:underline"
								onClick={() => {
									feed().refresh();
									document
										.querySelector('[aria-label="Messages, newest first"]')
										?.scrollIntoView({ block: "start" });
								}}
							>
								<ArrowUp class="size-4" aria-hidden="true" />
								{feed().waiting() === 1 ? "1 new message" : `${feed().waiting()} new messages`} —
								refresh
							</button>
						</Show>
						<ol class="divide-y divide-line" aria-label="Messages, newest first">
							<For each={feed().messages()}>
								{(message) => <MessageRow message={message} feed />}
							</For>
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
					Nothing was changed. <LinkButton onClick={props.retry}>Try again</LinkButton>
				</>
			}
		/>
	);
}

/** Under the last message: more on the way, a failure, a way to ask, or the end. */
function FeedEnd(props: { feed: Feed }) {
	const feed = () => props.feed;
	return (
		<div class="border-t border-line px-4 py-3 text-center text-xs text-ink-muted">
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
