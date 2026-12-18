import type { LucideIcon } from "@lucide/solid";
import { createUniqueId, For } from "solid-js";

export interface SegmentedOption<T extends string> {
	value: T;
	label: string;
	icon: LucideIcon;
}

export interface SegmentedProps<T extends string> {
	/** The group's name, read by screen readers. */
	label: string;
	value: T;
	onChange: (value: T) => void;
	options: readonly SegmentedOption<T>[];
}

/**
 * A set where exactly one is chosen: a `radiogroup` of native radios, each drawn as a pill around
 * its hidden input. The browser gives the set one tab stop and arrow keys that move the choice.
 */
export function Segmented<T extends string>(props: SegmentedProps<T>) {
	const name = createUniqueId();
	return (
		<div
			role="radiogroup"
			aria-label={props.label}
			class="inline-flex rounded-md border border-line-strong bg-surface p-0.5"
		>
			<For each={props.options}>
				{(option) => {
					const Icon = option.icon;
					return (
						<label class="inline-flex h-7 cursor-pointer items-center gap-1.5 rounded px-2 text-ink-muted select-none hover:text-ink has-checked:bg-tint has-checked:text-ink has-focus-visible:outline-2 has-focus-visible:outline-offset-1 has-focus-visible:outline-accent">
							<input
								type="radio"
								class="sr-only"
								name={name}
								value={option.value}
								checked={props.value === option.value}
								onChange={(event) => {
									if (event.currentTarget.checked) props.onChange(option.value);
								}}
							/>
							<Icon class="size-4" aria-hidden="true" />
							<span>{option.label}</span>
						</label>
					);
				}}
			</For>
		</div>
	);
}
