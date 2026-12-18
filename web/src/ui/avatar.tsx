import { cva, type VariantProps } from "cva";
import { hueOf, initialsOf } from "~/lib/identity";

const avatarStyles = cva({
	base: "avatar inline-flex shrink-0 items-center justify-center rounded-full font-semibold select-none",
	variants: {
		size: {
			sm: "size-5 text-[0.5625rem]",
			md: "size-7 text-xs",
			lg: "size-10 text-lg",
		},
	},
	defaultVariants: { size: "md" },
});

export interface AvatarProps extends VariantProps<typeof avatarStyles> {
	/** The member's public id: its colour comes from this. */
	id: string;
	name?: string | null;
}

/**
 * A member's face: initials on a colour that is the same wherever the member shows up. Drawn
 * only; the name beside it is what screen readers get.
 */
export function Avatar(props: AvatarProps) {
	return (
		<span
			aria-hidden="true"
			class={avatarStyles({ size: props.size })}
			style={{ "--h": String(hueOf(props.id)) }}
		>
			{initialsOf(props.name ?? null, props.id)}
		</span>
	);
}
