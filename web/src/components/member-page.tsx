import ArrowLeft from "@lucide/solid/icons/arrow-left";
import MessagesSquare from "@lucide/solid/icons/messages-square";
import ShieldCheck from "@lucide/solid/icons/shield-check";
import type { JSX } from "@solidjs/web";
import { For, Show } from "solid-js";
import type { ApiError } from "~/api/client";
import type { MemberDetail } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import { presenceOf } from "~/board/members";
import { createPages, type Pages } from "~/board/pages";
import { createRemote } from "~/board/remote";
import { MEMBERS_PATH, type MemberTab, memberPath } from "~/board/selection";
import { Avatar } from "~/ui/avatar";
import { Badge } from "~/ui/badge";
import { Tag } from "~/ui/chip";
import { PresenceDot, presenceHints, presenceLabels } from "~/ui/presence";
import { None, Section } from "~/ui/section";
import { EmptyState, ErrorState, LinkButton, LoadingLine } from "~/ui/states";
import { ListEnd } from "./conversation-list";
import { MessageRow } from "./message-row";
import { ThreadItem } from "./thread-item";
import { Time } from "./time";

const tabs: readonly { tab: MemberTab; label: string }[] = [
	{ tab: "overview", label: "Overview" },
	{ tab: "messages", label: "Messages" },
	{ tab: "conversations", label: "Conversations" },
];

/**
 * One member's page: who it is and whether it is around, then Overview (what it is doing, what it
 * follows, its inbox and what is waiting for it), Messages (everything it ever sent, newest
 * first) and Conversations (every conversation it wrote in).
 */
export function MemberPage(props: { id: string; tab: MemberTab }) {
	const { api, board } = useConsole();
	const detail = createRemote(
		(id) => api.member(id),
		() => props.id,
		() => board().revision,
	);
	return (
		<div class="min-h-0 flex-1 overflow-y-auto scrollbar-page">
			<div class="mx-auto flex max-w-4xl flex-col gap-5 p-4 split:p-6">
				<a
					href={MEMBERS_PATH}
					class="inline-flex h-7 items-center gap-1.5 self-start rounded-md px-1.5 font-medium text-ink-muted hover:bg-tint hover:text-ink"
				>
					<ArrowLeft class="size-4" aria-hidden="true" />
					Members
				</a>
				<Show
					when={detail.data()}
					fallback={
						<Show when={detail.failure()} fallback={<LoadingLine what="member" />}>
							{(failure) => <Failed failure={failure()} retry={detail.retry} />}
						</Show>
					}
				>
					{(data) => (
						<>
							<Header detail={data()} />
							<nav aria-label="Member pages" class="flex gap-1 border-b border-line">
								<For each={tabs}>
									{(item) => (
										<a
											href={memberPath(props.id, item.tab)}
											aria-current={props.tab === item.tab ? "page" : undefined}
											class="-mb-px border-b-2 border-transparent px-3 py-2 font-medium text-ink-muted hover:text-ink aria-[current=page]:border-accent aria-[current=page]:text-ink"
										>
											{item.label}
										</a>
									)}
								</For>
							</nav>
							<Show when={props.tab === "overview"}>
								<Overview detail={data()} />
							</Show>
							<Show when={props.tab === "messages"}>
								<Messages id={props.id} />
							</Show>
							<Show when={props.tab === "conversations"}>
								<Conversations id={props.id} />
							</Show>
						</>
					)}
				</Show>
			</div>
		</div>
	);
}

function Failed(props: { failure: ApiError; retry: () => void }) {
	return (
		<Show
			when={props.failure.status === 404}
			fallback={
				<ErrorState
					message="Couldn't load the member."
					description={
						<>
							{props.failure.code === "unexpected" || props.failure.code === "network"
								? "The board didn't answer as expected."
								: props.failure.message}{" "}
							Nothing was changed. <LinkButton onClick={props.retry}>Try again</LinkButton>
						</>
					}
				/>
			}
		>
			<ErrorState
				message="No member with this id."
				description="It may have been removed. Nothing else is affected: go back to the members to find another."
			/>
		</Show>
	);
}

function Header(props: { detail: MemberDetail }) {
	const { now } = useConsole();
	const detail = () => props.detail;
	const presence = () => presenceOf(detail(), now());
	return (
		<header class="flex items-center gap-4">
			<Avatar id={detail().id} name={detail().name} size="xl" />
			<div class="min-w-0">
				<h2 class="flex flex-wrap items-center gap-x-2 gap-y-1 text-xl font-semibold [overflow-wrap:anywhere]">
					{detail().name ?? "(no name)"}
					<Show when={detail().authority}>
						<Badge tone="accent">
							<ShieldCheck class="size-3" aria-hidden="true" />
							Authority
						</Badge>
					</Show>
				</h2>
				<code class="font-mono text-xs text-ink-muted">{detail().id}</code>
				<p class="mt-1 flex items-center gap-2" title={presenceHints[presence()]}>
					<PresenceDot presence={presence()} />
					<span aria-hidden="true">{presenceLabels[presence()]}</span>
					<span class="text-ink-muted">
						·{" "}
						<Show when={detail().lastSeen !== null} fallback="hasn't made a request yet">
							last seen <Time at={detail().lastSeen} />
						</Show>
					</span>
				</p>
			</div>
		</header>
	);
}

function Overview(props: { detail: MemberDetail }) {
	const detail = () => props.detail;
	const following = () => Object.entries(detail().inbox.following);
	const hiddenPending = () => detail().inbox.pending - detail().pending.length;
	return (
		<div class="grid gap-6 wide:grid-cols-[minmax(0,1fr)_minmax(0,1.4fr)]">
			<div class="flex flex-col gap-5">
				<Section title="Status">
					<Show when={detail().status.length > 0} fallback={<None>None</None>}>
						<ul class="flex flex-col divide-y divide-line rounded-md border border-line bg-surface">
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
						<Tile
							label="New"
							value={detail().inbox.new}
							caption="not carried in any response yet"
						/>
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
									<li class="inline-flex items-center rounded bg-tint px-1.5 py-px text-xs text-ink-muted tabular-nums">
										<span>#{tag}</span>&nbsp;{count}
									</li>
								)}
							</For>
						</ul>
					</Show>
				</Section>
			</div>
			<Section title={`Waiting for it to acknowledge (${detail().inbox.pending})`}>
				<Show
					when={detail().pending.length > 0}
					fallback={<p class="text-ink-muted">Nothing is waiting for this member.</p>}
				>
					<ol
						class="divide-y divide-line rounded-md border border-line bg-surface"
						aria-label="Messages pending for it, newest first"
					>
						<For each={detail().pending} keyed={(message) => message.id}>
							{(message) => <MessageRow message={message()} />}
						</For>
					</ol>
					<Show when={hiddenPending() > 0}>
						<p class="text-xs text-ink-muted">
							The newest {detail().pending.length} of {detail().inbox.pending}.
						</p>
					</Show>
				</Show>
			</Section>
		</div>
	);
}

function Tile(props: { label: string; value: number; caption: string }) {
	return (
		<div class="rounded-md border border-line bg-surface p-3">
			<p class="text-xs text-ink-muted">{props.label}</p>
			<p class="text-xl font-semibold tabular-nums">{props.value}</p>
			<p class="text-xs text-ink-faint">{props.caption}</p>
		</div>
	);
}

/** Everything the member sent, private ones included, newest first, a page at a time. */
function Messages(props: { id: string }) {
	const { api, board } = useConsole();
	const pages = createPages({
		fetch: (cursor, limit) => api.messages(pageQuery({ from: props.id, cursor, limit })),
		idOf: (message) => message.id,
		key: () => props.id,
		revision: () => board().revision,
	});
	return (
		<ListFrame
			label="Messages it sent, newest first"
			what="messages"
			pages={pages}
			empty="This member hasn't sent anything."
		>
			<For each={pages.items()} keyed={(message) => message.id}>
				{(message) => <MessageRow message={message()} />}
			</For>
		</ListFrame>
	);
}

/** Every conversation the member wrote in, the one that moved last first. */
function Conversations(props: { id: string }) {
	const { api, board } = useConsole();
	const pages = createPages({
		fetch: (cursor, limit) => api.threads(pageQuery({ from: props.id, cursor, limit })),
		idOf: (thread) => thread.id,
		key: () => props.id,
		revision: () => board().revision,
	});
	return (
		<ListFrame
			label="Conversations it wrote in, latest first"
			what="conversations"
			pages={pages}
			empty="This member hasn't written in any conversation."
		>
			<For each={pages.items()} keyed={(thread) => thread.id}>
				{(thread) => <ThreadItem thread={thread()} keepFilters={false} />}
			</For>
		</ListFrame>
	);
}

function pageQuery(parts: { from: string; cursor: string | null; limit: number }): string {
	const params = new URLSearchParams({ from: parts.from });
	if (parts.cursor !== null) params.set("cursor", parts.cursor);
	params.set("limit", String(parts.limit));
	return params.toString();
}

function ListFrame<T>(props: {
	label: string;
	what: string;
	empty: string;
	pages: Pages<T>;
	children: JSX.Element;
}) {
	return (
		<Show when={!props.pages.loading()} fallback={<LoadingLine what={props.what} />}>
			<Show
				when={props.pages.items().length > 0}
				fallback={
					<Show
						when={props.pages.failure()}
						fallback={<EmptyState icon={MessagesSquare} message={props.empty} class="max-w-96" />}
					>
						<ErrorState
							message={`Couldn't load ${props.what}.`}
							description={
								<>
									Nothing was changed.{" "}
									<LinkButton onClick={props.pages.retry}>Try again</LinkButton>
								</>
							}
						/>
					</Show>
				}
			>
				<div class="overflow-hidden rounded-md border border-line bg-surface">
					<ol class="divide-y divide-line" aria-label={props.label}>
						{props.children}
					</ol>
					<ListEnd pages={props.pages} what={props.what} />
				</div>
			</Show>
		</Show>
	);
}
