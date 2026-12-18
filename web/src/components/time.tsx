import { createMemo, Show } from "solid-js";
import { useConsole } from "~/board/console-context";
import { exactTime, parseInstant, relativeTime } from "~/lib/time";

export interface TimeProps {
	/** An instant, RFC 3339. */
	at: string | null;
	/** What to say for no instant at all. */
	never?: string;
}

/**
 * A moment: "3 min ago" with the exact time on hover, or the exact time with the relative one on
 * hover when the operator asked for exact times. `<time>` carries the instant for anything that
 * reads it.
 */
export function Time(props: TimeProps) {
	const { now, preferences } = useConsole();
	const instant = createMemo(() => (props.at === null ? null : parseInstant(props.at)));
	const exact = () => preferences.times() === "exact";
	return (
		<Show when={instant()} fallback={<span>{props.never ?? "never"}</span>}>
			{(at) => (
				<time
					datetime={props.at ?? undefined}
					title={exact() ? relativeTime(at(), now()) : exactTime(at())}
				>
					{exact() ? exactTime(at()) : relativeTime(at(), now())}
				</time>
			)}
		</Show>
	);
}
