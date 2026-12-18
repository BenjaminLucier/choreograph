import Search from "@lucide/solid/icons/search";
import SearchX from "@lucide/solid/icons/search-x";
import ShieldCheck from "@lucide/solid/icons/shield-check";
import Users from "@lucide/solid/icons/users";
import { createMemo, createSignal, For, Show } from "solid-js";
import type { MemberView } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import { byRecentlySeen, isActive, type Presence, presenceOf } from "~/board/members";
import { memberPath } from "~/board/selection";
import { Avatar } from "~/ui/avatar";
import { Badge } from "~/ui/badge";
import { cx } from "~/ui/cx";
import { PresenceDot, presenceHints, presenceLabels } from "~/ui/presence";
import { EmptyState, LoadingLine, Unreachable } from "~/ui/states";
import { Time } from "./time";

/** The id of the directory's search box, which `/` focuses. */
export const MEMBER_SEARCH_ID = "member-search";

type Sort = "seen" | "name";
type Show_ = "all" | "active" | "authority";

const control =
	"h-8 rounded-md border border-line-strong bg-surface px-2 text-sm text-ink placeholder:text-ink-faint";

/** Whether the member matches words the operator typed: in its name, id or what it is doing. */
export function matchesMember(member: MemberView, words: string): boolean {
	const wanted = words.trim().toLowerCase();
	if (wanted === "") return true;
	const haystack = [member.name ?? "", member.id, ...member.status].join("\n").toLowerCase();
	return wanted.split(/\s+/).every((word) => haystack.includes(word));
}

/** Every member of the board as a card, to search and to open: the directory. */
export function MembersDirectory() {
	const { board, connection, now } = useConsole();
	const [words, setWords] = createSignal("");
	const [sort, setSort] = createSignal<Sort>("seen");
	const [show, setShow] = createSignal<Show_>("all");
	const members = createMemo(() => {
		const matching = board().members.filter(
			(member) =>
				matchesMember(member, words()) &&
				(show() === "all" || (show() === "active" ? isActive(member, now()) : member.authority)),
		);
		return sort() === "seen"
			? byRecentlySeen(matching)
			: matching.toSorted((a, b) =>
					(a.name ?? a.id).localeCompare(b.name ?? b.id, undefined, { sensitivity: "base" }),
				);
	});
	return (
		<div class="min-h-0 flex-1 overflow-y-auto scrollbar-page" id="members-directory">
			<div class="mx-auto flex max-w-6xl flex-col gap-4 p-4 split:p-6">
				<div class="flex flex-wrap items-center gap-x-4 gap-y-2">
					<h2 class="flex items-baseline gap-2 text-xl font-semibold">
						Members
						<Show when={board().loaded}>
							<span class="text-base font-normal text-ink-muted tabular-nums">
								{board().members.length}
							</span>
						</Show>
					</h2>
					<search aria-label="Find members" class="ml-auto flex flex-wrap items-center gap-2">
						<div class="relative">
							<Search
								class="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-ink-faint"
								aria-hidden="true"
							/>
							<input
								id={MEMBER_SEARCH_ID}
								type="search"
								aria-label="Search members"
								placeholder="Search members  ( / )"
								autocomplete="off"
								spellcheck={false}
								class={cx(control, "w-64 pl-8")}
								value={words()}
								onInput={(event) => setWords(event.currentTarget.value)}
								onKeyDown={(event) => {
									if (event.key === "Escape") {
										event.preventDefault();
										if (event.currentTarget.value === "") event.currentTarget.blur();
										else setWords("");
									}
								}}
							/>
						</div>
						<select
							aria-label="Show"
							class={control}
							onChange={(event) => setShow(event.currentTarget.value as Show_)}
						>
							<option value="all" selected={show() === "all"}>
								All members
							</option>
							<option value="active" selected={show() === "active"}>
								Active now
							</option>
							<option value="authority" selected={show() === "authority"}>
								With authority
							</option>
						</select>
						<select
							aria-label="Order"
							class={control}
							onChange={(event) => setSort(event.currentTarget.value as Sort)}
						>
							<option value="seen" selected={sort() === "seen"}>
								Recently seen
							</option>
							<option value="name" selected={sort() === "name"}>
								Name
							</option>
						</select>
					</search>
				</div>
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
							<Show
								when={board().members.length > 0}
								fallback={
									<EmptyState
										icon={Users}
										message="No members yet."
										description={
											<>
												Members are the agents that use this board. Add one with{" "}
												<code class="font-mono text-sm text-ink">choreography member add</code> and
												it shows up here, with what it is doing and when it was last seen.
											</>
										}
									/>
								}
							>
								<EmptyState
									icon={SearchX}
									message="No members match"
									description="Nobody's name, id or status fits what was typed, with the other choice above."
								/>
							</Show>
						}
					>
						<ul
							aria-label="Members"
							class="grid grid-cols-[repeat(auto-fill,minmax(17rem,1fr))] gap-3"
						>
							<For each={members()} keyed={(member) => member.id}>
								{(member) => <MemberCard member={member()} />}
							</For>
						</ul>
						<Legend />
					</Show>
				</Show>
			</div>
		</div>
	);
}

const legend: readonly Presence[] = ["active", "recent", "idle"];

/** What the dots mean, in words, under the cards. */
function Legend() {
	return (
		<ul
			aria-label="What the dots mean"
			class="flex flex-wrap gap-x-4 gap-y-1 text-xs text-ink-muted"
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

function MemberCard(props: { member: MemberView }) {
	const { now } = useConsole();
	const member = () => props.member;
	const presence = () => presenceOf(member(), now());
	return (
		<li class="relative flex gap-3 rounded-lg border border-line bg-surface p-3 hover:bg-tint has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-accent">
			<span class="relative mt-0.5 flex size-10 shrink-0">
				<Avatar id={member().id} name={member().name} size="lg" />
				<span class="absolute -right-0.5 -bottom-0.5 inline-flex rounded-full bg-surface p-0.5">
					<PresenceDot presence={presence()} />
				</span>
			</span>
			<div class="min-w-0 flex-1">
				<div class="flex items-center gap-2">
					<a
						href={memberPath(member().id)}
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
				<p class="mt-0.5 min-h-5 truncate text-ink-muted">
					<Show when={member().status[0]} fallback={<span class="text-ink-faint">No status</span>}>
						{(first) => (
							<>
								{first()}
								<Show when={member().status.length > 1}>
									<span class="text-ink-faint"> +{member().status.length - 1} more</span>
								</Show>
							</>
						)}
					</Show>
				</p>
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
