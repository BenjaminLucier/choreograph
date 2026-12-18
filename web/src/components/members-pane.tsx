import ShieldCheck from "@lucide/solid/icons/shield-check";
import Users from "@lucide/solid/icons/users";
import WifiOff from "@lucide/solid/icons/wifi-off";
import { useLocation } from "@solidjs/router";
import { createMemo, For, Show } from "solid-js";
import type { MemberView } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import { useFilterSearch } from "~/board/filters";
import { byRecentlySeen, type Presence, presenceOf } from "~/board/members";
import { memberPath, parseSelection } from "~/board/selection";
import { Avatar } from "~/ui/avatar";
import { Badge } from "~/ui/badge";
import { PresenceDot, presenceHints, presenceLabels } from "~/ui/presence";
import { EmptyState, ErrorState, LoadingLine } from "~/ui/states";
import { Pane } from "./pane";
import { Time } from "./time";

export function MembersPane(props: { class?: string | undefined }) {
	const { board, connection } = useConsole();
	const members = createMemo(() => byRecentlySeen(board().members));
	return (
		<Pane
			id="members-pane"
			title="Members"
			count={board().loaded ? board().members.length : undefined}
			class={props.class}
			footer={<Legend />}
		>
			<Show
				when={board().loaded}
				fallback={
					<Show when={connection() === "reconnecting"} fallback={<LoadingLine what="members" />}>
						<Unreachable />
					</Show>
				}
			>
				<Show
					when={members().length > 0}
					fallback={
						<EmptyState
							icon={Users}
							message="No members yet."
							description={
								<>
									Members are the agents that use this board. Add one with{" "}
									<code class="font-mono text-sm text-ink">choreography member add</code> and it
									shows up here, with what it is doing and when it was last seen.
								</>
							}
						/>
					}
				>
					<ul class="divide-y divide-line">
						<For each={members()}>{(member) => <MemberRow member={member} />}</For>
					</ul>
				</Show>
			</Show>
		</Pane>
	);
}

/** Shown in a pane that has nothing to show yet because the board can't be reached. */
export function Unreachable() {
	return (
		<ErrorState
			icon={WifiOff}
			message="Can't reach the board."
			description="Is choreography serve running? This page keeps trying, and nothing is lost: the board keeps everything while it is away."
		/>
	);
}

const legend: readonly Presence[] = ["active", "recent", "idle"];

/** What the dots mean, in words, under the list. */
function Legend() {
	return (
		<ul
			aria-label="What the dots mean"
			class="flex shrink-0 flex-wrap gap-x-4 gap-y-1 border-t border-line bg-page px-4 py-2 text-xs text-ink-muted"
		>
			<For each={legend}>
				{(presence) => (
					<li class="inline-flex items-center gap-1.5" title={presenceHints[presence]}>
						<span
							aria-hidden="true"
							class={
								presence === "active"
									? "size-2 rounded-full bg-ok"
									: presence === "recent"
										? "size-2 rounded-full bg-ok/45"
										: "size-2 rounded-full border border-line-strong"
							}
						/>
						{presenceLabels[presence]}
					</li>
				)}
			</For>
		</ul>
	);
}

function MemberRow(props: { member: MemberView }) {
	const { now } = useConsole();
	const search = useFilterSearch();
	const location = useLocation();
	const member = () => props.member;
	const presence = () => presenceOf(member(), now());
	const inspected = createMemo(() => {
		const selection = parseSelection(location.pathname);
		return selection.kind === "member" && selection.id === props.member.id;
	});
	return (
		<li
			data-inspected={inspected() ? "" : undefined}
			class="relative flex gap-3 px-4 py-2.5 hover:bg-tint has-focus-visible:outline-2 has-focus-visible:-outline-offset-2 has-focus-visible:outline-accent data-inspected:bg-soft data-inspected:shadow-[inset_2px_0_0_var(--color-accent)]"
		>
			<span class="relative mt-0.5 flex size-7 shrink-0">
				<Avatar id={member().id} name={member().name} size="md" />
				<span class="absolute -right-0.5 -bottom-0.5 inline-flex rounded-full bg-surface p-px">
					<PresenceDot presence={presence()} />
				</span>
			</span>
			<div class="min-w-0 flex-1">
				<div class="flex items-center gap-2">
					<a
						href={memberPath(member().id) + search()}
						aria-current={inspected() ? "true" : undefined}
						class="min-w-0 truncate font-semibold outline-none after:absolute after:inset-0 hover:underline focus-visible:underline"
					>
						{member().name ?? "(no name)"}
					</a>
					<Show when={member().authority}>
						<Badge tone="accent">
							<ShieldCheck class="size-3" aria-hidden="true" />
							Authority
						</Badge>
					</Show>
				</div>
				<Show when={member().status[0]}>
					{(first) => (
						<p
							class="truncate text-ink-muted"
							title={member().status.length > 1 ? member().status.join("\n") : undefined}
						>
							{first()}
							<Show when={member().status.length > 1}>
								<span class="text-ink-faint"> +{member().status.length - 1} more</span>
							</Show>
						</p>
					)}
				</Show>
				<p class="mt-0.5 flex items-center gap-1.5 text-xs text-ink-faint">
					<code class="font-mono">{member().id}</code>
					<span aria-hidden="true">·</span>
					<span>
						<Show when={member().lastSeen !== null} fallback="Never seen">
							Seen <Time at={member().lastSeen} />
						</Show>
					</span>
				</p>
			</div>
		</li>
	);
}
