import type { JSX } from "@solidjs/web";
import { createUniqueId } from "solid-js";
import { cx } from "./cx";

/** A titled part of an inspector: a small uppercase label over its content. */
export function Section(props: {
	title: string;
	/** Let the content run edge to edge of an inspector padded by 1rem; the title keeps the inset. */
	bleed?: boolean;
	class?: string;
	children?: JSX.Element;
}) {
	const heading = createUniqueId();
	return (
		<section
			aria-labelledby={heading}
			class={cx("flex flex-col gap-2", props.bleed && "-mx-4", props.class)}
		>
			<h3
				id={heading}
				class={cx(
					"text-xs font-semibold tracking-wide text-ink-muted uppercase",
					props.bleed && "px-4",
				)}
			>
				{props.title}
			</h3>
			{props.children}
		</section>
	);
}

/** Label and value pairs, as a definition list in two columns. */
export function Facts(props: { children?: JSX.Element }) {
	return (
		<dl class="grid grid-cols-[5rem_minmax(0,1fr)] items-baseline gap-x-3 gap-y-2">
			{props.children}
		</dl>
	);
}

export function Fact(props: { label: string; children?: JSX.Element }) {
	return (
		<>
			<dt class="text-ink-muted">{props.label}</dt>
			<dd class="min-w-0 [overflow-wrap:anywhere]">{props.children}</dd>
		</>
	);
}

/** The muted word for "there is nothing here". */
export function None(props: { children: JSX.Element }) {
	return <span class="text-ink-faint">{props.children}</span>;
}
