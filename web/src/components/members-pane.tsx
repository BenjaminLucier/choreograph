import ShieldCheck from "@lucide/solid/icons/shield-check";
import { useLocation } from "@solidjs/router";
import { createMemo, For, Show } from "solid-js";
import type { MemberView } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import { useFilterSearch } from "~/board/filters";
import { byRecentlySeen, isActive } from "~/board/members";
import { memberPath, parseSelection } from "~/board/selection";
import { Badge } from "~/ui/badge";
import { EmptyState, ErrorState, LoadingLine } from "~/ui/states";
import { Pane } from "./pane";
import { Time } from "./time";

export function MembersPane() {
	const { board, connection } = useConsole();
	const members = createMemo(() => byRecentlySeen(board().members));
	return (
		<Pane
			title="Members"
			count={board().loaded ? board().members.length : undefined}
			class="lg:border-r"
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
							message="No members yet."
							description={
								<>
									Members are the agents that use this board. Add one with{" "}
									<code class="font-mono text-ink">choreography member add</code> and it shows up
									here, with what it is doing and when it was last seen.
								</>
							}
						/>
					}
				>
					<ul class="flex flex-col gap-2">
						<For each={members()}>{(member) => <MemberCard member={member} />}</For>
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
			message="Can't reach the board."
			description="Is choreography serve running? This page keeps trying, and nothing is lost: the board keeps everything while it is away."
		/>
	);
}

function MemberCard(props: { member: MemberView }) {
	const { now } = useConsole();
	const search = useFilterSearch();
	const location = useLocation();
	const active = () => isActive(props.member, now());
	const inspected = createMemo(() => {
		const selection = parseSelection(location.pathname);
		return selection.kind === "member" && selection.id === props.member.id;
	});
	return (
		<li
			data-inspected={inspected() ? "" : undefined}
			class="relative rounded-md border border-line bg-surface p-3 data-inspected:border-accent"
		>
			<div class="flex flex-wrap items-center gap-x-2 gap-y-1">
				<Show when={active()}>
					<span class="size-2 shrink-0 rounded-full bg-accent" title="Seen in the last 5 minutes" />
					<span class="sr-only">Active.</span>
				</Show>
				<span class="min-w-0 flex-1 truncate font-semibold">
					<a
						href={memberPath(props.member.id) + search()}
						aria-current={inspected() ? "true" : undefined}
						class="after:absolute after:inset-0 hover:underline focus-visible:underline"
					>
						{props.member.name ?? "(no name)"}
					</a>
				</span>
				<Show when={props.member.authority}>
					<Badge tone="accent">
						<ShieldCheck class="size-3" aria-hidden="true" />
						Authority
					</Badge>
				</Show>
			</div>
			<p class="mt-0.5 flex flex-wrap items-center gap-x-1.5 text-xs text-ink-muted">
				<code class="font-mono">{props.member.id}</code>
				<span aria-hidden="true">·</span>
				<span>
					<Show when={props.member.lastSeen !== null} fallback="Never seen">
						Seen <Time at={props.member.lastSeen} />
					</Show>
				</span>
			</p>
			<Show when={props.member.status.length > 0}>
				<ul class="mt-2 list-disc space-y-0.5 pl-4 text-ink marker:text-ink-faint">
					<For each={props.member.status}>{(line) => <li class="text-pretty">{line}</li>}</For>
				</ul>
			</Show>
		</li>
	);
}
