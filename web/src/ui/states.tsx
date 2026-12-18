import type { LucideIcon } from "@lucide/solid";
import CircleX from "@lucide/solid/icons/circle-x";
import WifiOff from "@lucide/solid/icons/wifi-off";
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
	icon?: LucideIcon;
	/** What to do about it, when there is something to do. */
	action?: JSX.Element;
	class?: string | undefined;
}

export function EmptyState(props: EmptyStateProps) {
	const Icon = props.icon;
	return (
		<div
			class={cx(
				"mx-auto flex max-w-72 flex-col items-center gap-2 px-2 py-10 text-center",
				props.class,
			)}
		>
			{Icon && (
				<span class="mb-1 inline-flex size-10 items-center justify-center rounded-full bg-tint text-ink-muted">
					<Icon class="size-5" aria-hidden="true" />
				</span>
			)}
			<p class="text-lg font-semibold text-pretty text-ink">{props.message}</p>
			<Show when={props.description}>
				<p class="text-pretty text-ink-muted">{props.description}</p>
			</Show>
			<Show when={props.action}>
				<div class="mt-1">{props.action}</div>
			</Show>
		</div>
	);
}

export interface ErrorStateProps {
	/** What happened, specifically. */
	message: string;
	/** Whether anything is at risk, and what happens next. */
	description?: JSX.Element;
	icon?: LucideIcon;
	class?: string | undefined;
}

/** A failure the pane can't go on from, in place of the content that failed. */
export function ErrorState(props: ErrorStateProps) {
	const Icon = props.icon ?? CircleX;
	return (
		<div
			role="alert"
			class={cx(
				"mx-auto flex max-w-72 flex-col items-center gap-2 px-2 py-10 text-center",
				props.class,
			)}
		>
			<span class="mb-1 inline-flex size-10 items-center justify-center rounded-full bg-tint text-warn">
				<Icon class="size-5" aria-hidden="true" />
			</span>
			<p class="text-lg font-semibold text-pretty text-ink">{props.message}</p>
			<Show when={props.description}>
				<p class="text-pretty text-ink-muted">{props.description}</p>
			</Show>
		</div>
	);
}

/** A plain text-looking button: "Try again", "Clear filters". */
export function LinkButton(props: { onClick: () => void; children: JSX.Element }) {
	return (
		<button
			type="button"
			class="rounded font-medium text-accent underline underline-offset-2 hover:no-underline"
			onClick={props.onClick}
		>
			{props.children}
		</button>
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
		<p role="status" class={cx("min-h-[1lh] px-3 py-3 text-ink-muted", props.class)}>
			<Show when={shown()}>{`Loading ${props.what}…`}</Show>
		</p>
	);
}

/** Shown in a pane that has nothing to show yet because the board can't be reached. */
export function Unreachable() {
	return (
		<ErrorState
			icon={WifiOff}
			message="Can't reach the board."
			description="Is choreography serve running? This page keeps trying, and nothing is lost: the board keeps everything while it is away."
		/>
	);
}
