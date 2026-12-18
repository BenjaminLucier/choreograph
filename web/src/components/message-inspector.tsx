import CheckCheck from "@lucide/solid/icons/check-check";
import Eye from "@lucide/solid/icons/eye";
import Lock from "@lucide/solid/icons/lock";
import MessagesSquare from "@lucide/solid/icons/messages-square";
import Reply from "@lucide/solid/icons/reply";
import Send from "@lucide/solid/icons/send";
import { createMemo, For, Match, Show, Switch } from "solid-js";
import type { MessageDetail, Receipt, ReceiptState } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import { useFilterSearch } from "~/board/filters";
import { threadPath } from "~/board/selection";
import { Avatar } from "~/ui/avatar";
import { Tag } from "~/ui/chip";
import { Fact, Facts, None, Section } from "~/ui/section";
import { InspectorFrame } from "./inspector-frame";
import { MemberLink } from "./member-link";
import { ReplyTo } from "./reply-to";
import { Time } from "./time";

/** How each receipt state reads, and whether it means the member has dealt with the message. */
const states: Record<ReceiptState, { label: string; done: boolean }> = {
	delivered: { label: "Delivered", done: false },
	seen: { label: "Seen", done: false },
	acknowledged: { label: "Acknowledged", done: true },
	replied: { label: "Replied", done: true },
};

/** One message in full: who wrote it, to whom, what it says, and how far it got with each reader. */
export function MessageInspector(props: { id: string }) {
	const { api, board } = useConsole();
	// What the stream says changed: a new message or an acknowledgement asks the board again.
	const changes = () =>
		`${board().messages[0]?.id ?? ""}|${JSON.stringify(board().acknowledgements)}`;
	const detail = createMemo(() => {
		changes();
		return api.message(props.id);
	});
	return (
		<InspectorFrame
			title="Message"
			what="message"
			gone="This message is gone — retention may have removed it."
		>
			<MessageView detail={detail} />
		</InspectorFrame>
	);
}

function MessageView(props: { detail: () => MessageDetail }) {
	const { nameOf } = useConsole();
	const search = useFilterSearch();
	const detail = () => props.detail();
	return (
		<div class="flex flex-col gap-5 p-4">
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

			<Show when={detail().replyTo}>{(replyTo) => <ReplyTo id={replyTo()} link />}</Show>

			<section aria-label="Text">
				<p class="rounded-md border border-line bg-page p-3 text-pretty whitespace-pre-wrap [overflow-wrap:anywhere]">
					{detail().full ?? detail().short}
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
				<a
					href={threadPath(detail().thread) + search()}
					class="mt-1 inline-flex h-8 items-center gap-1.5 self-start rounded-md border border-line-strong bg-surface px-3 font-medium hover:bg-tint"
				>
					<MessagesSquare class="size-4" aria-hidden="true" />
					View thread
				</a>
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
		</div>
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
			<span class="min-w-0 flex-1 truncate font-medium">
				{nameOf(receipt().member.id, receipt().member.name)}
			</span>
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
