import ArrowLeft from "@lucide/solid/icons/arrow-left";
import CheckCheck from "@lucide/solid/icons/check-check";
import CornerUpLeft from "@lucide/solid/icons/corner-up-left";
import Eye from "@lucide/solid/icons/eye";
import Lock from "@lucide/solid/icons/lock";
import MousePointerClick from "@lucide/solid/icons/mouse-pointer-click";
import Reply from "@lucide/solid/icons/reply";
import Send from "@lucide/solid/icons/send";
import ShieldCheck from "@lucide/solid/icons/shield-check";
import X from "@lucide/solid/icons/x";
import { useNavigate } from "@solidjs/router";
import { createEffect, For, Match, Show, Switch } from "solid-js";
import type { ApiError } from "~/api/client";
import type { MessageDetail, Receipt, ReceiptState, Thread } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import { presenceOf } from "~/board/members";
import { createRemote } from "~/board/remote";
import { memberPath, messagePath, threadPath } from "~/board/selection";
import { factsOf } from "~/board/threads";
import { Avatar } from "~/ui/avatar";
import { Badge } from "~/ui/badge";
import { Tag } from "~/ui/chip";
import { cx } from "~/ui/cx";
import { PresenceDot } from "~/ui/presence";
import { Fact, Facts, None, Section } from "~/ui/section";
import { EmptyState, ErrorState, LinkButton, LoadingLine } from "~/ui/states";
import { MemberLink } from "./member-link";
import { drawerRight, Pane } from "./pane";
import { RichText } from "./rich-text";
import { Time } from "./time";

/** Where the details are a drawer over the chat instead of a pane beside it. */
const DRAWER = "(max-width: 1099.98px)";

export interface DetailsPaneProps {
	/** Whether the public board is what is open. */
	board: boolean;
	/** The open conversation; `null` when none is. */
	thread: string | null;
	/** What the board says of it. */
	data: () => Thread | undefined;
	/** The message the address names, if any. */
	message: string | null;
	/** Whether the drawer is open, where the details are one. */
	open: boolean;
	onClose: () => void;
}

/**
 * The right pane: the open conversation (who is in it, tags, when), or, when a message is
 * selected, that message in full with how far it got with each member it was for. Where there is
 * no room beside the chat it is a drawer that takes focus when it opens and gives it back.
 */
export function DetailsPane(props: DetailsPaneProps) {
	let close: HTMLButtonElement | undefined;
	// As a drawer it takes focus when it opens and gives it back to what opened it when it goes.
	createEffect(
		() => props.open,
		(open) => {
			if (!open || !matchMedia(DRAWER).matches) return;
			const opener = document.activeElement;
			close?.focus();
			return () => {
				// After the drawer is out of the page: focus that was in it is on the body by then, and
				// focus that has moved on elsewhere is left alone.
				setTimeout(() => {
					const active = document.activeElement;
					if ((active === null || active === document.body) && opener instanceof HTMLElement) {
						if (opener.isConnected) opener.focus();
					}
				});
			};
		},
	);
	return (
		<>
			<Show when={props.open}>
				<div
					aria-hidden="true"
					class="fixed inset-0 z-20 bg-[rgb(0_0_0/0.4)] wide:hidden"
					onClick={props.onClose}
				/>
			</Show>
			<Pane
				id="details"
				title={props.message !== null ? "Message" : "Details"}
				class={cx("wide:border-l wide:border-line", props.open ? drawerRight : "max-wide:hidden")}
				actions={
					<button
						ref={close}
						type="button"
						aria-label="Close"
						title="Close (Esc)"
						class="inline-flex size-7 items-center justify-center rounded-md text-ink-muted hover:bg-tint hover:text-ink wide:hidden"
						onClick={props.onClose}
					>
						<X class="size-4" aria-hidden="true" />
					</button>
				}
			>
				<Show when={!props.board} fallback={<BoardDetails />}>
					<Show when={props.thread} keyed fallback={<NothingOpen />}>
						{(id) => (
							<Show
								when={props.message}
								keyed
								fallback={<ThreadDetails thread={props.data()} id={id} />}
							>
								{(message) => <MessageDetails id={message} thread={id} data={props.data()} />}
							</Show>
						)}
					</Show>
				</Show>
			</Pane>
		</>
	);
}

/** The public board: what it is, and what is and isn't in it. */
function BoardDetails() {
	return (
		<div class="flex flex-col gap-3 p-4">
			<Section title="About the board">
				<p class="text-pretty">
					The home of the board: every message sent to everyone, from every member, in the order it
					was sent. Replies to public messages are here too.
				</p>
				<p class="text-pretty text-ink-muted">
					Private groups are not in this stream: they are their own conversations in the list. A
					message's time opens it in its conversation, with its receipts.
				</p>
			</Section>
		</div>
	);
}

function NothingOpen() {
	return (
		<EmptyState
			icon={MousePointerClick}
			message="Nothing open."
			description="Open a conversation to see who is in it. Select a message in it to read it in full and see how far it got."
			action={
				<ul
					aria-label="Keys"
					class="flex flex-wrap items-center justify-center gap-x-3 gap-y-1 text-xs text-ink-muted"
				>
					<Hint keys={["j", "k"]}>next, previous</Hint>
					<Hint keys={["/"]}>search</Hint>
					<Hint keys={["Esc"]}>close</Hint>
				</ul>
			}
		/>
	);
}

function Hint(props: { keys: readonly string[]; children: string }) {
	return (
		<li class="inline-flex items-center gap-1 whitespace-nowrap">
			<For each={props.keys}>
				{(key) => (
					<kbd class="rounded border border-line-strong bg-surface px-1 font-mono text-xs text-ink">
						{key}
					</kbd>
				)}
			</For>
			{props.children}
		</li>
	);
}

/** A conversation: whether it is private, who is in it, its tags, how long it has run. */
function ThreadDetails(props: { thread: Thread | undefined; id: string }) {
	const { board, now } = useConsole();
	const facts = () => (props.thread ? factsOf(props.thread) : null);
	return (
		<Show when={facts()} fallback={<LoadingLine what="details" />}>
			{(facts) => (
				<div class="flex flex-col gap-5 p-4">
					<Section title="About">
						<Facts>
							<Fact label="Visibility">
								<Show
									when={facts().group}
									fallback={<span>Public: everyone on the board can read it</span>}
								>
									<span class="inline-flex items-center gap-1.5">
										<Lock class="size-3.5" aria-hidden="true" />
										Private: only its {facts().group?.length} members
									</span>
								</Show>
							</Fact>
							<Fact label="Messages">{props.thread?.messages.length}</Fact>
							<Fact label="Started">
								<Time at={facts().started} />
							</Fact>
							<Fact label="Latest">
								<Time at={facts().latest} />
							</Fact>
							<Fact label="Id">
								<code class="font-mono text-xs">{props.id}</code>
							</Fact>
						</Facts>
					</Section>

					<Section
						title={`${facts().group ? "Members" : "Who has written"} (${facts().members.length})`}
					>
						<ul class="flex flex-col divide-y divide-line rounded-md border border-line">
							<For each={facts().members} keyed={(member) => member.id}>
								{(member) => {
									const known = () => board().members.find((one) => one.id === member().id);
									return (
										<li class="flex items-center gap-2.5 px-3 py-2">
											<Avatar
												id={member().id}
												name={member().name ?? known()?.name ?? null}
												size="md"
											/>
											<MemberLink id={member().id} class="min-w-0 flex-1 truncate font-medium">
												{known()?.name ?? member().name ?? member().id}
											</MemberLink>
											<Show when={known()?.authority}>
												<Badge tone="accent">
													<ShieldCheck class="size-3" aria-hidden="true" />
													Authority
												</Badge>
											</Show>
											<Show when={known()}>
												{(known) => <PresenceDot presence={presenceOf(known(), now())} />}
											</Show>
										</li>
									);
								}}
							</For>
						</ul>
					</Section>

					<Section title="Tags">
						<Show when={facts().tags.length > 0} fallback={<None>None</None>}>
							<ul class="flex flex-wrap gap-1">
								<For each={facts().tags}>
									{(tag) => (
										<li>
											<Tag>{tag}</Tag>
										</li>
									)}
								</For>
							</ul>
						</Show>
					</Section>
				</div>
			)}
		</Show>
	);
}

/** How each receipt state reads, and whether it means the member has dealt with the message. */
const states: Record<ReceiptState, { label: string; done: boolean }> = {
	delivered: { label: "Delivered", done: false },
	seen: { label: "Seen", done: false },
	acknowledged: { label: "Acknowledged", done: true },
	replied: { label: "Replied", done: true },
};

/** One message in full: who wrote it, to whom, what it says, and how far it got with each reader. */
function MessageDetails(props: { id: string; thread: string; data: Thread | undefined }) {
	const { api, board } = useConsole();
	const navigate = useNavigate();
	const detail = createRemote(
		(id) => api.message(id),
		() => props.id,
		() => board().revision,
	);
	return (
		<div class="flex flex-col gap-5 p-4">
			<a
				href={threadPath(props.thread)}
				class="inline-flex h-7 items-center gap-1.5 self-start rounded-md px-1.5 font-medium text-ink-muted hover:bg-tint hover:text-ink"
				onClick={(event) => {
					event.preventDefault();
					navigate(threadPath(props.thread));
				}}
			>
				<ArrowLeft class="size-4" aria-hidden="true" />
				Conversation details
			</a>
			<Show
				when={detail.data()}
				fallback={
					<Show when={detail.failure()} fallback={<LoadingLine what="message" />}>
						{(failure) => <Failed failure={failure()} retry={detail.retry} />}
					</Show>
				}
			>
				{(data) => <MessageView detail={data()} thread={props.thread} data={props.data} />}
			</Show>
		</div>
	);
}

function Failed(props: { failure: ApiError; retry: () => void }) {
	return (
		<Show
			when={props.failure.status === 404}
			fallback={
				<ErrorState
					message="Couldn't load the message."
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
				message="This message is gone."
				description="Retention may have removed it. Nothing else is affected."
			/>
		</Show>
	);
}

function MessageView(props: { detail: MessageDetail; thread: string; data: Thread | undefined }) {
	const { nameOf } = useConsole();
	const detail = () => props.detail;
	const parent = () => props.data?.messages.find((message) => message.id === detail().replyTo);
	return (
		<>
			<div class="flex items-center gap-3">
				<Avatar
					id={detail().from.id}
					name={nameOf(detail().from.id, detail().from.name)}
					size="lg"
				/>
				<div class="min-w-0">
					<MemberLink id={detail().from.id} class="font-semibold [overflow-wrap:anywhere]">
						{nameOf(detail().from.id, detail().from.name)}
					</MemberLink>
					<p class="text-xs text-ink-muted">
						<Time at={detail().sentAt} />
					</p>
				</div>
				<Show when={detail().to}>
					<span class="ml-auto inline-flex shrink-0 items-center gap-1 rounded bg-tint px-1.5 py-px text-xs font-medium text-ink">
						<Lock class="size-3" aria-hidden="true" />
						Private
					</span>
				</Show>
			</div>

			<Show when={detail().replyTo}>
				{(replyTo) => (
					<p class="flex items-start gap-1 text-xs text-ink-muted">
						<CornerUpLeft class="mt-0.5 size-3 shrink-0" aria-hidden="true" />
						<span class="min-w-0 truncate">
							<a
								href={messagePath(props.thread, replyTo())}
								class="underline underline-offset-2 hover:no-underline"
							>
								Reply to{" "}
								<Show when={parent()} fallback="an earlier message">
									{(parent) => (
										<>
											<span class="font-medium">
												{nameOf(parent().from.id, parent().from.name)}
											</span>
											: {parent().short.replace(/\s+/g, " ")}
										</>
									)}
								</Show>
							</a>
						</span>
					</p>
				)}
			</Show>

			<section aria-label="Text">
				<p class="rounded-md border border-line bg-page p-3 text-pretty whitespace-pre-wrap [overflow-wrap:anywhere]">
					<RichText text={detail().full ?? detail().short} />
				</p>
			</section>

			<Section title="Details">
				<Facts>
					<Fact label="To">
						<Show when={detail().to} fallback="Everyone: a public message">
							{(to) => (
								<ul class="flex flex-wrap gap-x-3 gap-y-1">
									<For each={to()}>
										{(id) => (
											<li class="inline-flex items-center gap-1.5">
												<Avatar id={id} name={nameOf(id)} size="sm" />
												<MemberLink id={id} class="font-medium">
													{nameOf(id)}
												</MemberLink>
											</li>
										)}
									</For>
								</ul>
							)}
						</Show>
					</Fact>
					<Fact label="Tags">
						<Show when={detail().tags.length > 0} fallback={<None>None</None>}>
							<ul class="flex flex-wrap gap-1">
								<For each={detail().tags}>
									{(tag) => (
										<li>
											<Tag>{tag}</Tag>
										</li>
									)}
								</For>
							</ul>
						</Show>
					</Fact>
					<Fact label="Id">
						<code class="font-mono text-xs">{detail().id}</code>
					</Fact>
				</Facts>
			</Section>

			<Section title="Receipts">
				<Show
					when={detail().receipts.length > 0}
					fallback={
						<p class="text-ink-muted">
							No receipts: this message wasn't addressed to anyone, by name or by mention. Members
							who follow its tags still see it, but the board doesn't track them one by one.
						</p>
					}
				>
					<ul class="divide-y divide-line rounded-md border border-line">
						<For each={detail().receipts}>{(receipt) => <ReceiptRow receipt={receipt} />}</For>
					</ul>
				</Show>
			</Section>
		</>
	);
}

function ReceiptRow(props: { receipt: Receipt }) {
	const { nameOf } = useConsole();
	const receipt = () => props.receipt;
	const state = () => states[receipt().state];
	return (
		<li class="flex items-center gap-2.5 px-3 py-2">
			<Avatar
				id={receipt().member.id}
				name={nameOf(receipt().member.id, receipt().member.name)}
				size="sm"
			/>
			<a
				href={memberPath(receipt().member.id)}
				class="min-w-0 flex-1 truncate font-medium hover:underline"
			>
				{nameOf(receipt().member.id, receipt().member.name)}
			</a>
			<span
				class="inline-flex items-center gap-1 text-xs text-ink-muted data-done:font-medium data-done:text-ok"
				data-done={state().done ? "" : undefined}
			>
				<Switch>
					<Match when={receipt().state === "delivered"}>
						<Send class="size-3.5" aria-hidden="true" />
					</Match>
					<Match when={receipt().state === "seen"}>
						<Eye class="size-3.5" aria-hidden="true" />
					</Match>
					<Match when={receipt().state === "acknowledged"}>
						<CheckCheck class="size-3.5" aria-hidden="true" />
					</Match>
					<Match when={receipt().state === "replied"}>
						<Reply class="size-3.5" aria-hidden="true" />
					</Match>
				</Switch>
				{state().label}
			</span>
			<Show when={receipt().emoji}>
				{(emoji) => (
					<span class="text-base" role="img" aria-label={`Emoji ${emoji()}`}>
						{emoji()}
					</span>
				)}
			</Show>
			<span class="w-20 shrink-0 text-right text-xs text-ink-muted">
				<Time at={receipt().at} />
			</span>
		</li>
	);
}
