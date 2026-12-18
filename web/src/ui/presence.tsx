import { cva } from "cva";
import type { Presence } from "~/board/members";

export const presenceLabels: Record<Presence, string> = {
	active: "Active",
	recent: "Seen recently",
	idle: "Idle",
	never: "Never seen",
};

/** What each presence means, for the legend and the tooltip. */
export const presenceHints: Record<Presence, string> = {
	active: "Seen in the last 5 minutes",
	recent: "Seen in the last hour",
	idle: "Not seen for over an hour",
	never: "Has not made a request yet",
};

const dotStyles = cva({
	base: "inline-block size-2.5 shrink-0 rounded-full",
	variants: {
		presence: {
			active: "bg-ok",
			recent: "bg-ok/45",
			idle: "border-[1.5px] border-line-strong",
			never: "border-[1.5px] border-dashed border-line-strong",
		},
	},
});

/** A dot for how lately a member was around, with the same words for screen readers. */
export function PresenceDot(props: { presence: Presence; label?: boolean }) {
	return (
		<>
			<span
				aria-hidden="true"
				title={`${presenceLabels[props.presence]}: ${presenceHints[props.presence]}`}
				class={dotStyles({ presence: props.presence })}
			/>
			<span class="sr-only">{presenceLabels[props.presence]}.</span>
		</>
	);
}
