import { useLocation, useNavigate } from "@solidjs/router";
import type { JSX } from "@solidjs/web";
import { createEffect, createMemo, createSignal, onSettled, Show } from "solid-js";
import { useConsole } from "~/board/console-context";
import { createFeed, type Feed } from "~/board/feed";
import { useFilterSearch, useFilters } from "~/board/filters";
import { messagePath, moveCursor, parseSelection } from "~/board/selection";
import { FeedPane } from "~/components/feed-pane";
import { SEARCH_ID } from "~/components/filter-bar";
import { MembersPane } from "~/components/members-pane";
import { TopBar } from "~/components/top-bar";
import { isPageKeyTaken } from "~/lib/page-keys";
import { cx } from "~/ui/cx";

/**
 * The console: the top bar above three panes, members, feed and inspector. The inspector is what
 * the router puts in `children`, so each thing that can be selected gets its own address.
 *
 * Below 1100 px the inspector is a drawer over the feed; below 760 px the members are one too,
 * opened from the top bar. Each pane scrolls on its own; the page itself never does.
 */
export function Shell(props: { children?: JSX.Element }) {
	const { api, board } = useConsole();
	const filters = useFilters();
	const feed = createFeed(api, board, filters);
	const [membersOpen, setMembersOpen] = createSignal(false);
	usePageKeys(feed, membersOpen, () => setMembersOpen(false));

	// Choosing something closes the members drawer: what was chosen opens beside it.
	const location = useLocation();
	createEffect(
		() => location.pathname,
		() => {
			setMembersOpen(false);
		},
	);
	return (
		<div class="flex h-dvh flex-col">
			<TopBar membersOpen={membersOpen()} onToggleMembers={() => setMembersOpen((open) => !open)} />
			<main class="grid min-h-0 flex-1 grid-cols-1 split:grid-cols-[17.5rem_minmax(0,1fr)] wide:grid-cols-[17.5rem_minmax(0,1fr)_26rem]">
				<Show when={membersOpen()}>
					<div
						aria-hidden="true"
						class="fixed inset-0 z-20 bg-[rgb(0_0_0/0.4)] split:hidden"
						onClick={() => setMembersOpen(false)}
					/>
				</Show>
				<MembersPane
					class={cx(
						"split:border-r split:border-line",
						membersOpen()
							? "max-split:fixed max-split:inset-y-0 max-split:left-0 max-split:z-30 max-split:w-[min(20rem,90vw)] max-split:shadow-2xl max-split:motion-safe:animate-[drawer-in-left_150ms_ease-out]"
							: "max-split:hidden",
					)}
				/>
				<FeedPane feed={feed} filters={filters} class="wide:border-r wide:border-line" />
				{props.children}
			</main>
		</div>
	);
}

/**
 * The console's keys: `j` and `k` move the cursor down and up the feed, `Enter` inspects the
 * message it is on, `Escape` closes the inspector (or the members drawer, when that is what is
 * open) and `/` goes to the search box. None act in a
 * field or with a modifier held. `j` and `k` move over whatever the feed shows, and `j` past the
 * last message asks for older ones.
 */
function usePageKeys(feed: Feed, membersOpen: () => boolean, closeMembers: () => void) {
	const { cursor, setCursor } = useConsole();
	const search = useFilterSearch();
	const location = useLocation();
	const navigate = useNavigate();
	const selection = createMemo(() => parseSelection(location.pathname));

	// What is inspected is where the cursor is, so `j` goes on from there.
	createEffect(
		() => selection(),
		(current) => {
			if (current.kind === "message") setCursor(current.id);
		},
	);
	// A cursor that moved is kept in view.
	createEffect(
		() => cursor(),
		(id) => {
			if (id === null) return;
			document
				.querySelector(`[data-message="${CSS.escape(id)}"]`)
				?.scrollIntoView({ block: "nearest" });
		},
	);

	onSettled(() => {
		const onKey = (event: KeyboardEvent) => {
			if (isPageKeyTaken(event)) return;
			if (event.key === "j" || event.key === "k") {
				const ids = feed.messages().map((message) => message.id);
				if (event.key === "j" && cursor() === ids.at(-1)) feed.loadMore();
				setCursor(moveCursor(ids, cursor(), event.key));
				event.preventDefault();
			} else if (event.key === "Enter") {
				const id = cursor();
				if (id === null) return;
				event.preventDefault();
				navigate(messagePath(id) + search());
			} else if (event.key === "Escape" && membersOpen()) {
				event.preventDefault();
				closeMembers();
			} else if (event.key === "Escape" && selection().kind !== "none") {
				event.preventDefault();
				navigate(`/${search()}`);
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
