import Globe from "@lucide/solid/icons/globe";
import MessagesSquare from "@lucide/solid/icons/messages-square";
import SearchX from "@lucide/solid/icons/search-x";
import { useLocation, useNavigate } from "@solidjs/router";
import { For, onSettled, Show } from "solid-js";
import type { ApiError } from "~/api/client";
import type { ThreadSummary } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import { type Filters, isFiltered } from "~/board/filters";
import type { Pages } from "~/board/pages";
import { BOARD_PATH, parseSelection } from "~/board/selection";
import { EmptyState, ErrorState, LinkButton, LoadingLine, Unreachable } from "~/ui/states";
import { Pane } from "./pane";
import { ThreadFilters } from "./thread-filters";
import { ThreadItem } from "./thread-item";

/** The left pane: every conversation, the one that moved last first, with search and filters. */
export function ConversationList(props: {
	threads: Pages<ThreadSummary>;
	filters: () => Filters;
	class?: string | undefined;
}) {
	const { board, connection } = useConsole();
	const navigate = useNavigate();
	const location = useLocation();
	const threads = () => props.threads;
	const filtered = () => isFiltered(props.filters());
	return (
		<Pane
			id="conversations"
			title="Conversations"
			count={board().loaded ? threads().items().length : undefined}
			class={props.class}
			toolbar={
				<div class="flex flex-col gap-2">
					<BoardItem />
					<ThreadFilters filters={props.filters} />
				</div>
			}
		>
			<Show
				when={board().loaded}
				fallback={
					<Show
						when={connection() === "reconnecting"}
						fallback={<LoadingLine what="conversations" />}
					>
						<Unreachable />
					</Show>
				}
			>
				<Show when={!threads().loading()} fallback={<LoadingLine what="conversations" />}>
					<Show
						when={threads().items().length > 0}
						fallback={
							<Show
								when={threads().failure()}
								fallback={
									<Show
										when={filtered()}
										fallback={
											<EmptyState
												icon={MessagesSquare}
												message="No conversations yet."
												description="When members start talking, each thread shows up here with the one that moved last first, private ones included. Pick one to read it."
											/>
										}
									>
										<EmptyState
											icon={SearchX}
											message="No conversations match"
											description="Nothing has been said that fits all of these at once."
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
								{(failure) => (
									<Failed failure={failure()} what="conversations" retry={threads().retry} />
								)}
							</Show>
						}
					>
						<ol class="divide-y divide-line" aria-label="Conversations, latest first">
							<For each={threads().items()} keyed={(thread) => thread.id}>
								{(thread) => <ThreadItem thread={thread()} />}
							</For>
						</ol>
						<ListEnd pages={threads()} what="conversations" />
					</Show>
				</Show>
			</Show>
		</Pane>
	);
}

/** The home of the board, pinned above the conversations: every public message in one stream. */
function BoardItem() {
	const location = useLocation();
	const current = () => parseSelection(location.pathname).kind === "board";
	return (
		<a
			href={BOARD_PATH}
			aria-current={current() ? "page" : undefined}
			class="flex items-center gap-3 rounded-lg border border-line bg-surface px-3 py-2 hover:bg-tint aria-[current=page]:border-accent aria-[current=page]:bg-soft"
		>
			<span
				aria-hidden="true"
				class="inline-flex size-9 shrink-0 items-center justify-center rounded-full bg-soft text-accent"
			>
				<Globe class="size-5" />
			</span>
			<span class="min-w-0">
				<span class="block font-semibold">Public board</span>
				<span class="block truncate text-xs text-ink-muted">
					Everything said in the open, in one stream
				</span>
			</span>
		</a>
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

/** Under the last row: more on the way, a failure, a way to ask, or the end. */
export function ListEnd(props: { pages: PageControls; what: string }) {
	return (
		<div class="border-t border-line px-4 py-3 text-center text-xs text-ink-muted">
			<Show
				when={props.pages.failure()}
				fallback={
					<Show when={props.pages.hasMore()} fallback={<p>No older {props.what}</p>}>
						<Show
							when={props.pages.loadingMore()}
							fallback={<Sentinel load={props.pages.loadMore} />}
						>
							<LoadingLine what={`older ${props.what}`} />
						</Show>
					</Show>
				}
			>
				{(failure) => (
					<Failed failure={failure()} what={`older ${props.what}`} retry={props.pages.retry} />
				)}
			</Show>
		</div>
	);
}

/** What the end of a list needs of it. */
export type PageControls = Pick<
	Pages<unknown>,
	"failure" | "hasMore" | "loadingMore" | "loadMore" | "retry"
>;

/** Asks for the next page when it scrolls into view, and again if it is still in view after. */
function Sentinel(props: { load: () => void }) {
	let element: HTMLDivElement | undefined;
	let observer: IntersectionObserver | undefined;
	onSettled(() => {
		observer = new IntersectionObserver((entries) => {
			if (entries.some((entry) => entry.isIntersecting)) props.load();
		});
		if (element) observer.observe(element);
		return () => observer?.disconnect();
	});
	return <div ref={element} data-list-end class="h-px" aria-hidden="true" />;
}
