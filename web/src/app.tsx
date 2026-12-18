import type { JSX } from "@solidjs/web";
import { FeedPane } from "~/components/feed-pane";
import { MembersPane } from "~/components/members-pane";
import { OverviewStrip } from "~/components/overview-strip";

/**
 * The console: the overview strip above three panes, members, feed and inspector. The inspector is
 * what the router puts in `children`, so each thing that can be selected gets its own address.
 */
export function Shell(props: { children?: JSX.Element }) {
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
