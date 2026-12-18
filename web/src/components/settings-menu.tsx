import Monitor from "@lucide/solid/icons/monitor";
import Moon from "@lucide/solid/icons/moon";
import Settings from "@lucide/solid/icons/settings";
import Sun from "@lucide/solid/icons/sun";
import { createUniqueId } from "solid-js";
import { useConsole } from "~/board/console-context";
import type { ThemeChoice } from "~/lib/preferences";
import { Segmented, type SegmentedOption } from "~/ui/segmented";

const themes: readonly SegmentedOption<ThemeChoice>[] = [
	{ value: "system", label: "System", icon: Monitor },
	{ value: "light", label: "Light", icon: Sun },
	{ value: "dark", label: "Dark", icon: Moon },
];

/**
 * The gear in the top bar: a native popover (light dismiss and Escape come with it) holding the
 * operator's two choices, the colour scheme and exact times. Both are kept in the browser.
 */
export function SettingsMenu() {
	const { preferences } = useConsole();
	const id = createUniqueId();
	const hint = createUniqueId();
	return (
		<>
			<button
				type="button"
				aria-label="Settings"
				popovertarget={id}
				class="inline-flex size-8 items-center justify-center rounded-md text-ink-muted hover:bg-tint hover:text-ink"
			>
				<Settings class="size-4" aria-hidden="true" />
			</button>
			<div
				id={id}
				popover="auto"
				role="dialog"
				aria-label="Settings"
				class="fixed inset-auto top-12 right-3 m-0 w-72 rounded-lg border border-line-strong bg-surface p-4 text-ink shadow-xl"
			>
				<div class="flex flex-col gap-4">
					<div class="flex flex-col gap-1.5">
						<span class="text-xs font-semibold tracking-wide text-ink-muted uppercase">Colour</span>
						<Segmented
							label="Colour"
							value={preferences.theme()}
							onChange={preferences.setTheme}
							options={themes}
						/>
					</div>
					<div class="flex flex-col gap-1.5">
						<span class="text-xs font-semibold tracking-wide text-ink-muted uppercase">Times</span>
						<label class="flex cursor-pointer items-center justify-between gap-3 select-none">
							<span>Exact times</span>
							<input
								type="checkbox"
								aria-describedby={hint}
								class="peer sr-only"
								checked={preferences.times() === "exact"}
								onChange={(event) =>
									preferences.setTimes(event.currentTarget.checked ? "exact" : "relative")
								}
							/>
							<span
								aria-hidden="true"
								class="relative inline-block h-5 w-9 shrink-0 rounded-full bg-line-strong transition-colors after:absolute after:top-0.5 after:left-0.5 after:size-4 after:rounded-full after:bg-surface after:transition-transform peer-checked:bg-accent peer-checked:after:translate-x-4 peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-accent motion-reduce:transition-none motion-reduce:after:transition-none"
							/>
						</label>
						<p id={hint} class="text-xs text-ink-muted">
							Show the full date and time instead of "3 min ago". The other is on hover.
						</p>
					</div>
				</div>
			</div>
		</>
	);
}
