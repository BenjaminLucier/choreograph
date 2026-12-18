import type { JSX } from "@solidjs/web";
import { createUniqueId } from "solid-js";
import { cx } from "~/ui/cx";

export interface PaneProps {
	title: string;
	/** A quiet figure beside the title, such as how many there are. */
	count?: number | undefined;
	class?: string | undefined;
	children?: JSX.Element;
}

/**
 * One of the three panes: a titled region that scrolls on its own beside the others, and with the
 * page below the width where they stack.
 */
export function Pane(props: PaneProps) {
	const heading = createUniqueId();
	return (
		<section
			aria-labelledby={heading}
			class={cx("flex min-h-0 flex-col border-line max-lg:border-b", props.class)}
		>
			<h2
				id={heading}
				class="flex items-baseline gap-2 border-b border-line px-4 py-2.5 text-xs font-semibold tracking-wide text-ink-muted uppercase"
			>
				{props.title}
				{props.count !== undefined && (
					<span class="font-normal text-ink-faint tabular-nums">{props.count}</span>
				)}
			</h2>
			<div class="min-h-0 flex-1 p-3 lg:scrollbar-subtle lg:overflow-y-auto">{props.children}</div>
		</section>
	);
}
