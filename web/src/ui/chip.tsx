import type { JSX } from "@solidjs/web";

/** A tag, drawn as a quiet chip. */
export function Tag(props: { children: string }) {
	return (
		<span class="inline-flex items-center rounded bg-tint px-1.5 py-px text-xs text-ink-muted">
			#{props.children}
		</span>
	);
}

/** Any other small label that belongs with a row's text. */
export function Chip(props: { children?: JSX.Element }) {
	return (
		<span class="inline-flex items-center gap-1 rounded bg-tint px-1.5 py-px text-xs text-ink-muted">
			{props.children}
		</span>
	);
}
