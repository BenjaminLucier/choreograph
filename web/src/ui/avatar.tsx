import { cva, type VariantProps } from "cva";
import { hueOf, initialsOf } from "~/lib/identity";

const avatarStyles = cva({
	base: "avatar inline-flex shrink-0 items-center justify-center rounded-full font-semibold select-none",
	variants: {
		size: {
			sm: "size-5 text-[0.5625rem]",
			md: "size-7 text-xs",
			stack: "size-6 text-[0.625rem]",
			lg: "size-10 text-lg",
			xl: "size-16 text-2xl",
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

export interface AvatarStackProps {
	/** Public ids, in the order they should read; the first is the most prominent. */
	ids: readonly string[];
	/** What to call each, by id; the one beside the stack is what screen readers get. */
	nameOf: (id: string) => string;
}

/**
 * A conversation's face: one member's avatar, or two overlapping for a pair, with a count when
 * there are more. Drawn only, like the avatar.
 */
export function AvatarStack(props: AvatarStackProps) {
	const [first, second] = [props.ids[0], props.ids[1]];
	const extra = () => props.ids.length - 2;
	return (
		<span class="relative inline-flex size-10 shrink-0" aria-hidden="true">
			{first !== undefined && second === undefined && (
				<Avatar id={first} name={props.nameOf(first)} size="lg" />
			)}
			{first !== undefined && second !== undefined && (
				<>
					<span class="absolute top-0 left-0 inline-flex rounded-full ring-2 ring-surface">
						<Avatar id={first} name={props.nameOf(first)} size="stack" />
					</span>
					<span class="absolute right-0 bottom-0 inline-flex rounded-full ring-2 ring-surface">
						<Avatar id={second} name={props.nameOf(second)} size="stack" />
					</span>
					{extra() > 0 && (
						<span class="absolute -top-1 -right-1 inline-flex min-w-4 items-center justify-center rounded-full bg-ink px-1 text-[0.625rem] leading-4 font-semibold text-page">
							+{extra()}
						</span>
					)}
				</>
			)}
		</span>
	);
}
