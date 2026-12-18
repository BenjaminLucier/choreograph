import { useLocation, useNavigate } from "@solidjs/router";
import { createEffect, createMemo, createSignal, onSettled, Show } from "solid-js";
import type { Message, Thread, ThreadSummary } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import { noFilters, toPageQuery, useFilterSearch, useFilters, withFilters } from "~/board/filters";
import { createPages, type Pages } from "~/board/pages";
import { createRemote, type Remote } from "~/board/remote";
import { moveCursor, parseSelection, threadPath } from "~/board/selection";
import { createThreadList } from "~/board/threads";
import { isPageKeyTaken } from "~/lib/page-keys";
import { cx } from "~/ui/cx";
import { ChatPane, NoConversation } from "./chat-pane";
import { ConversationList } from "./conversation-list";
import { DetailsPane } from "./details-pane";
import { SEARCH_ID } from "./thread-filters";

/**
 * The conversations: the list on the left, the open conversation as a chat in the middle and its
 * details on the right. Below 1100 px the details are a drawer over the chat, opened from its
 * header; below 760 px the list and the chat take turns, the chat with a way back.
 */
export function Conversations() {
	const { api, board } = useConsole();
	const location = useLocation();
	const navigate = useNavigate();
	const search = useFilterSearch();
	const filters = useFilters();
	const threads = createThreadList(api, board, filters);
	const selection = createMemo(() => parseSelection(location.pathname));
	const open = createMemo(() => {
		const current = selection();
		return current.kind === "thread" ? current : null;
	});
	// The conversation's id alone: the chat stays mounted while only the selected message changes.
	const openId = createMemo(() => open()?.id ?? null);
	const thread = createRemote(
		(id) => api.thread(id),
		() => open()?.id ?? null,
		() => board().revision,
	);

	// The public board: every public message, read as one chat. Only asked for while it is open.
	const onBoard = createMemo(() => selection().kind === "board");
	const publicOnly = withFilters(noFilters, { visibility: "public" });
	const boardPages = createPages<Message>({
		fetch: (cursor, limit) => api.messages(toPageQuery(publicOnly, cursor, limit)),
		idOf: (message) => message.id,
		key: () => "board",
		revision: () => board().revision,
		ready: () => board().loaded && onBoard(),
	});
	const boardMessages = createMemo(() =>
		boardPages
			.items()
			.toReversed()
			.map((message) => ({ ...message, acknowledgements: [] })),
	);
	const boardThread: Remote<Thread> = {
		data: () =>
			onBoard() && !boardPages.loading() && board().loaded
				? { id: "board", messages: boardMessages() }
				: undefined,
		loading: boardPages.loading,
		failure: boardPages.failure,
		retry: boardPages.retry,
	};

	// The drawer: closed when another conversation opens, open when a message is selected.
	const [detailsOpen, setDetailsOpen] = createSignal(false);
	createEffect(
		() => open()?.id ?? null,
		() => {
			setDetailsOpen(false);
		},
	);
	createEffect(
		() => open()?.message ?? null,
		(message) => {
			if (message !== null) setDetailsOpen(true);
		},
	);

	// Closing the details lets go of the selected message too: the two are one thing to look at.
	const closeDetails = () => {
		setDetailsOpen(false);
		const current = open();
		if (current?.message) navigate(threadPath(current.id) + search());
	};
	usePageKeys(threads, detailsOpen, closeDetails);

	return (
		<main class="grid min-h-0 flex-1 grid-cols-1 split:grid-cols-[21rem_minmax(0,1fr)] wide:grid-cols-[22rem_minmax(0,1fr)_24rem]">
			<ConversationList
				threads={threads}
				filters={filters}
				class={cx("split:border-r split:border-line", (open() || onBoard()) && "max-split:hidden")}
			/>
			<Show
				when={onBoard()}
				fallback={
					<Show when={openId()} keyed fallback={<NoConversation class="max-split:hidden" />}>
						{(id) => (
							<ChatPane
								id={id}
								message={open()?.message ?? null}
								thread={thread}
								detailsOpen={detailsOpen()}
								onToggleDetails={() => setDetailsOpen((was) => !was)}
							/>
						)}
					</Show>
				}
			>
				<ChatPane
					id="board"
					message={null}
					thread={boardThread}
					board={boardPages}
					detailsOpen={detailsOpen()}
					onToggleDetails={() => setDetailsOpen((was) => !was)}
				/>
			</Show>
			<DetailsPane
				board={onBoard()}
				thread={open()?.id ?? null}
				data={thread.data}
				message={open()?.message ?? null}
				open={detailsOpen()}
				onClose={closeDetails}
			/>
		</main>
	);
}

/**
 * The conversations' keys: `j` and `k` open the next and the previous conversation, `Escape`
 * closes the details drawer, then lets go of the selected message, then the conversation, and `/`
 * goes to the search box. None act in a field or with a modifier held.
 */
function usePageKeys(
	threads: Pages<ThreadSummary>,
	detailsOpen: () => boolean,
	closeDetails: () => void,
) {
	const search = useFilterSearch();
	const location = useLocation();
	const navigate = useNavigate();
	onSettled(() => {
		const onKey = (event: KeyboardEvent) => {
			if (isPageKeyTaken(event)) return;
			const current = parseSelection(location.pathname);
			const id = current.kind === "thread" ? current.id : null;
			if (event.key === "j" || event.key === "k") {
				const ids = threads.items().map((thread) => thread.id);
				if (event.key === "j" && id === ids.at(-1)) threads.loadMore();
				const next = moveCursor(ids, id, event.key);
				event.preventDefault();
				if (next !== null && next !== id) navigate(threadPath(next) + search());
			} else if (event.key === "Escape") {
				if (detailsOpen()) {
					event.preventDefault();
					closeDetails();
				} else if (current.kind === "thread" && current.message !== null) {
					event.preventDefault();
					navigate(threadPath(current.id) + search());
				} else if (current.kind === "thread" || current.kind === "board") {
					event.preventDefault();
					navigate(`/${search()}`);
				}
			} else if (event.key === "/") {
				const box = document.getElementById(SEARCH_ID);
				if (!(box instanceof HTMLInputElement)) return;
				event.preventDefault();
				box.focus();
				box.select();
			}
		};
		window.addEventListener("keydown", onKey);
		return () => window.removeEventListener("keydown", onKey);
	});
}
