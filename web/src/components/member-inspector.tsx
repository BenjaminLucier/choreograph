import ShieldCheck from "@lucide/solid/icons/shield-check";
import { createMemo, For, Show } from "solid-js";
import type { MemberDetail, Message } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import { presenceOf } from "~/board/members";
import { Avatar } from "~/ui/avatar";
import { Badge } from "~/ui/badge";
import { Tag } from "~/ui/chip";
import { PresenceDot, presenceHints, presenceLabels } from "~/ui/presence";
import { None, Section } from "~/ui/section";
import { InspectorFrame } from "./inspector-frame";
import { MessageRow } from "./message-row";
import { Time } from "./time";

/** One member: what it is doing, what it follows, its inbox, and the messages going in and out. */
export function MemberInspector(props: { id: string }) {
	const { api, board } = useConsole();
	// What the stream says changed: this member's own record (status, name, last seen), a new
	// message, or an acknowledgement asks the board again.
	const changes = () =>
		[
			JSON.stringify(board().members.find((member) => member.id === props.id)),
			board().messages[0]?.id ?? "",
			JSON.stringify(board().acknowledgements),
		].join("|");
	const detail = createMemo(() => {
		changes();
		return api.member(props.id);
	});
	return (
		<InspectorFrame
			title="Member"
			what="member"
			gone="No member with this id — it may have been removed."
		>
			<MemberView detail={detail} />
		</InspectorFrame>
	);
}

function MemberView(props: { detail: () => MemberDetail }) {
	const { now } = useConsole();
	const detail = () => props.detail();
	const presence = () => presenceOf(detail(), now());
	const following = () => Object.entries(detail().inbox.following);
	const hiddenPending = () => detail().inbox.pending - detail().pending.length;
	return (
		<div class="flex flex-col gap-5 p-4">
			<div class="flex items-center gap-3">
				<Avatar id={detail().id} name={detail().name} size="lg" />
				<div class="min-w-0">
					<div class="flex flex-wrap items-center gap-x-2 gap-y-1">
						<span class="text-lg font-semibold [overflow-wrap:anywhere]">
							{detail().name ?? "(no name)"}
						</span>
						<Show when={detail().authority}>
							<Badge tone="accent">
								<ShieldCheck class="size-3" aria-hidden="true" />
								Authority
							</Badge>
						</Show>
					</div>
					<code class="font-mono text-xs text-ink-muted">{detail().id}</code>
				</div>
			</div>

			<p class="flex items-center gap-2" title={presenceHints[presence()]}>
				<PresenceDot presence={presence()} />
				<span aria-hidden="true">{presenceLabels[presence()]}</span>
				<span class="text-ink-muted">
					·{" "}
					<Show when={detail().lastSeen !== null} fallback="hasn't made a request yet">
						last seen <Time at={detail().lastSeen} />
					</Show>
				</span>
			</p>

			<Section title="Status">
				<Show when={detail().status.length > 0} fallback={<None>None</None>}>
					<ul class="flex flex-col divide-y divide-line rounded-md border border-line">
						<For each={detail().status}>
							{(line) => <li class="px-3 py-1.5 text-pretty">{line}</li>}
						</For>
					</ul>
				</Show>
			</Section>

			<Section title="Follows">
				<Show when={detail().follows.length > 0} fallback={<None>Nothing</None>}>
					<ul class="flex flex-wrap gap-1">
						<For each={detail().follows}>
							{(tag) => (
								<li>
									<Tag>{tag}</Tag>
								</li>
							)}
						</For>
					</ul>
				</Show>
			</Section>

			<Section title="Inbox">
				<div class="grid grid-cols-2 gap-2">
					<Tile label="New" value={detail().inbox.new} caption="not carried in any response yet" />
					<Tile
						label="Awaiting acknowledgement"
						value={detail().inbox.pending}
						caption="addressed to it, not acknowledged"
					/>
				</div>
				<Show when={following().length > 0}>
					<p class="mt-1 text-xs text-ink-muted">New in the tags it follows</p>
					<ul class="flex flex-wrap gap-1">
						<For each={following()}>
							{([tag, count]) => (
								<li class="inline-flex items-center rounded bg-tint px-1.5 py-px text-xs tabular-nums text-ink-muted">
									<span>#{tag}</span> {count}
								</li>
							)}
						</For>
					</ul>
				</Show>
			</Section>

			<Section title={`Waiting for it to acknowledge (${detail().inbox.pending})`} bleed>
				<Show
					when={detail().pending.length > 0}
					fallback={<p class="px-4 text-ink-muted">Nothing is waiting for this member.</p>}
				>
					<MessageList label="Messages pending for it, newest first" messages={detail().pending} />
					<Show when={hiddenPending() > 0}>
						<p class="px-4 text-xs text-ink-muted">
							The newest {detail().pending.length} of {detail().inbox.pending}.
						</p>
					</Show>
				</Show>
			</Section>

			<Section title="Sent recently" bleed>
				<Show
					when={detail().sent.length > 0}
					fallback={<p class="px-4 text-ink-muted">This member hasn't sent anything.</p>}
				>
					<MessageList label="Messages it sent, newest first" messages={detail().sent} />
				</Show>
			</Section>
		</div>
	);
}

function Tile(props: { label: string; value: number; caption: string }) {
	return (
		<div class="rounded-md border border-line p-3">
			<p class="text-xs text-ink-muted">{props.label}</p>
			<p class="text-xl font-semibold tabular-nums">{props.value}</p>
			<p class="text-xs text-ink-faint">{props.caption}</p>
		</div>
	);
}

/** Messages as in the feed, each opening in the message inspector. */
function MessageList(props: { label: string; messages: readonly Message[] }) {
	return (
		<ol class="divide-y divide-line border-y border-line" aria-label={props.label}>
			<For each={props.messages}>{(message) => <MessageRow message={message} />}</For>
		</ol>
	);
}
