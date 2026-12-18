import { useLocation, useNavigate } from "@solidjs/router";
import type { JSX } from "@solidjs/web";
import { createEffect, createMemo, onSettled } from "solid-js";
import { useConsole } from "~/board/console-context";
import { messagePath, moveCursor, parseSelection } from "~/board/selection";
import { FeedPane } from "~/components/feed-pane";
import { MembersPane } from "~/components/members-pane";
import { OverviewStrip } from "~/components/overview-strip";
import { isPageKeyTaken } from "~/lib/page-keys";

/**
 * The console: the overview strip above three panes, members, feed and inspector. The inspector is
 * what the router puts in `children`, so each thing that can be selected gets its own address.
 */
export function Shell(props: { children?: JSX.Element }) {
	usePageKeys();
	return (
		<div class="flex min-h-dvh flex-col lg:h-dvh">
			<OverviewStrip />
			<main class="grid min-h-0 flex-1 grid-cols-1 lg:grid-cols-[19rem_minmax(0,1fr)_23rem]">
				<MembersPane />
				<FeedPane />
				{props.children}
			</main>
		</div>
	);
}

/**
 * The console's keys: `j` and `k` move the cursor down and up the feed, `Enter` inspects the
 * message it is on, `Escape` closes the inspector. None act in a field or with a modifier held.
 */
function usePageKeys() {
	const { board, cursor, setCursor } = useConsole();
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
				const ids = board().messages.map((message) => message.id);
				setCursor(moveCursor(ids, cursor(), event.key));
				event.preventDefault();
			} else if (event.key === "Enter") {
				const id = cursor();
				if (id === null) return;
				event.preventDefault();
				navigate(messagePath(id));
			} else if (event.key === "Escape" && selection().kind !== "none") {
				event.preventDefault();
				navigate("/");
			}
		};
		window.addEventListener("keydown", onKey);
		return () => window.removeEventListener("keydown", onKey);
	});
}
