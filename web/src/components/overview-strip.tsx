import LoaderCircle from "@lucide/solid/icons/loader-circle";
import Monitor from "@lucide/solid/icons/monitor";
import Moon from "@lucide/solid/icons/moon";
import Sun from "@lucide/solid/icons/sun";
import Wifi from "@lucide/solid/icons/wifi";
import WifiOff from "@lucide/solid/icons/wifi-off";
import { Match, Show, Switch } from "solid-js";
import type { Connection } from "~/api/stream";
import { useConsole } from "~/board/console-context";
import type { ThemeChoice } from "~/lib/preferences";
import { Segmented, type SegmentedOption } from "~/ui/segmented";

const themes: readonly SegmentedOption<ThemeChoice>[] = [
	{ value: "system", label: "System", icon: Monitor },
	{ value: "light", label: "Light", icon: Sun },
	{ value: "dark", label: "Dark", icon: Moon },
];

/** The strip above the panes: how busy the board is, whether the stream is live, and the switches. */
export function OverviewStrip() {
	const { board, connection, preferences } = useConsole();
	const overview = () => board().overview;
	return (
		<header class="flex flex-wrap items-center gap-x-6 gap-y-2 border-b border-line bg-surface px-4 py-2">
			<h1 class="text-base font-semibold">
				choreography <span class="font-normal text-ink-faint">operator console</span>
			</h1>
			<dl class="flex flex-wrap items-center gap-x-6 gap-y-1">
				<Figure label="Members seen in 5 min" value={overview()?.activeMembers} />
				<Figure label="Messages pending" value={overview()?.pendingMessages} />
				<Figure label="Messages in 24 h" value={overview()?.messagesLastDay} />
			</dl>
			<ConnectionState connection={connection()} />
			<div class="ml-auto flex flex-wrap items-center gap-3">
				<label class="inline-flex cursor-pointer items-center gap-2 select-none">
					<input
						type="checkbox"
						class="size-4 accent-accent"
						checked={preferences.times() === "exact"}
						onChange={(event) =>
							preferences.setTimes(event.currentTarget.checked ? "exact" : "relative")
						}
					/>
					Exact times
				</label>
				<Segmented
					label="Colour"
					value={preferences.theme()}
					onChange={preferences.setTheme}
					options={themes}
				/>
			</div>
		</header>
	);
}

function Figure(props: { label: string; value: number | undefined }) {
	return (
		<div class="flex items-baseline gap-2">
			<dd class="order-last text-base font-semibold tabular-nums">
				<Show
					when={props.value !== undefined}
					fallback={
						<>
							<span aria-hidden="true">–</span>
							<span class="sr-only">not loaded yet</span>
						</>
					}
				>
					{props.value}
				</Show>
			</dd>
			<dt class="text-ink-muted">{props.label}</dt>
		</div>
	);
}

function ConnectionState(props: { connection: Connection }) {
	return (
		<p
			role="status"
			data-connection={props.connection}
			class="inline-flex items-center gap-1.5 text-ink-muted data-[connection=reconnecting]:font-medium data-[connection=reconnecting]:text-warn"
		>
			<Switch>
				<Match when={props.connection === "connected"}>
					<Wifi class="size-4 text-accent" aria-hidden="true" />
					Connected
				</Match>
				<Match when={props.connection === "reconnecting"}>
					<WifiOff class="size-4" aria-hidden="true" />
					Reconnecting…
				</Match>
				<Match when={props.connection === "connecting"}>
					<LoaderCircle class="size-4 motion-safe:animate-spin" aria-hidden="true" />
					Connecting…
				</Match>
			</Switch>
		</p>
	);
}
