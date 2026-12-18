import type { JSX } from "@solidjs/web";
import { cva, type VariantProps } from "cva";

export const badgeStyles = cva({
	base: "inline-flex items-center gap-1 rounded-full border px-1.5 py-px text-xs font-medium whitespace-nowrap",
	variants: {
		tone: {
			plain: "border-line-strong text-ink-muted",
			accent: "border-accent text-accent",
		},
	},
	defaultVariants: { tone: "plain" },
});

export interface BadgeProps extends VariantProps<typeof badgeStyles> {
	children?: JSX.Element;
}

export function Badge(props: BadgeProps) {
	return <span class={badgeStyles({ tone: props.tone })}>{props.children}</span>;
}
