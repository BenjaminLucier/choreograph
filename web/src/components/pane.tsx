import type { JSX } from "@solidjs/web";
import { createUniqueId } from "solid-js";
import { cx } from "~/ui/cx";

export interface PaneProps {
	id?: string | undefined;
	title: string;
	/** A quiet figure beside the title, such as how many there are. */
	count?: number | undefined;
	class?: string | undefined;
	/** At the right end of the header: a close button, a legend. */
	actions?: JSX.Element;
	/** Controls under the header that stay put while the content scrolls. */
	toolbar?: JSX.Element;
	/** Under the content, outside the scroll. */
	footer?: JSX.Element;
	/** Classes for the scrolling part. */
	bodyClass?: string | undefined;
	children?: JSX.Element;
}

/**
 * One of the three panes: a titled region whose header and toolbar stay put while its content
 * scrolls on its own, so the panes never drag each other along.
 */
export function Pane(props: PaneProps) {
	const heading = createUniqueId();
	return (
		<section
			id={props.id}
			aria-labelledby={heading}
			class={cx("flex min-h-0 min-w-0 flex-col bg-surface", props.class)}
		>
			<div class="flex h-10 shrink-0 items-center gap-2 border-b border-line px-4">
				<h2 id={heading} class="flex items-baseline gap-2 text-sm font-semibold">
					{props.title}
					{props.count !== undefined && (
						<span class="font-normal text-ink-muted tabular-nums">{props.count}</span>
					)}
				</h2>
				<div class="ml-auto flex items-center gap-1">{props.actions}</div>
			</div>
			{props.toolbar && (
				<div class="shrink-0 border-b border-line bg-page px-3 py-2">{props.toolbar}</div>
			)}
			<div class={cx("min-h-0 flex-1 scrollbar-flush overflow-y-auto", props.bodyClass)}>
				{props.children}
			</div>
			{props.footer}
		</section>
	);
}

/** A pane that is a drawer from the right below the width where the inspector has no room. */
export const drawerRight =
	"max-wide:fixed max-wide:inset-y-0 max-wide:right-0 max-wide:z-30 max-wide:w-[min(26rem,100vw)] max-wide:border-l max-wide:border-line-strong max-wide:shadow-2xl max-wide:motion-safe:animate-[drawer-in_150ms_ease-out]";
