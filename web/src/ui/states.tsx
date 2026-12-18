import type { JSX } from "@solidjs/web";
import { createSignal, onCleanup, Show } from "solid-js";
import { cx } from "./cx";

// The screen states every pane shares, so each says its piece in the same shape: an empty
// collection, a failure, a wait. What they say is the caller's; these only draw it.

export interface EmptyStateProps {
	/** What is empty, in the board's words: "No members yet." */
	message: JSX.Element;
	/** A quieter line: why the pane exists and how to fill it. */
	description?: JSX.Element;
	class?: string | undefined;
}

export function EmptyState(props: EmptyStateProps) {
	return (
		<div class={cx("flex flex-col items-start gap-1.5 text-ink-muted", props.class)}>
			<p class="text-pretty font-medium text-ink">{props.message}</p>
			<Show when={props.description}>
				<p class="text-pretty">{props.description}</p>
			</Show>
		</div>
	);
}

export interface ErrorStateProps {
	/** What happened, specifically. */
	message: string;
	/** Whether anything is at risk, and what happens next. */
	description?: JSX.Element;
	class?: string | undefined;
}

/** A failure the pane can't go on from, in place of the content that failed. */
export function ErrorState(props: ErrorStateProps) {
	return (
		<div role="alert" class={cx("flex flex-col items-start gap-1.5", props.class)}>
			<p class="text-pretty font-medium text-warn">{props.message}</p>
			<Show when={props.description}>
				<p class="text-pretty text-ink-muted">{props.description}</p>
			</Show>
		</div>
	);
}

/** Loads that finish sooner than this show nothing: a flash of "Loading…" reads as a glitch. */
const QUIET_MS = 300;

export interface LoadingLineProps {
	/** The thing loading, for "Loading {what}…". */
	what: string;
	class?: string | undefined;
}

/** The one waiting line: a polite live region that keeps its height so nothing shifts. */
export function LoadingLine(props: LoadingLineProps) {
	const [shown, setShown] = createSignal(false);
	const timer = setTimeout(() => setShown(true), QUIET_MS);
	onCleanup(() => clearTimeout(timer));
	return (
		<p role="status" class={cx("min-h-[1lh] text-ink-muted", props.class)}>
			<Show when={shown()}>{`Loading ${props.what}…`}</Show>
		</p>
	);
}
