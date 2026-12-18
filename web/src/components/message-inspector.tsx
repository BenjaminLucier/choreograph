import MessagesSquare from "@lucide/solid/icons/messages-square";
import { createMemo, For, Show } from "solid-js";
import type { MessageDetail, Receipt, ReceiptState } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import { useFilterSearch } from "~/board/filters";
import { messagePath, threadPath } from "~/board/selection";
import { Badge } from "~/ui/badge";
import { InspectorFrame } from "./inspector-frame";
import { MemberLink } from "./member-link";
import { Time } from "./time";

const stateLabels: Record<ReceiptState, string> = {
	delivered: "Delivered",
	seen: "Seen",
	acknowledged: "Acknowledged",
	replied: "Replied",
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
		<div class="flex flex-col gap-4">
			<dl class="grid grid-cols-[5.5rem_minmax(0,1fr)] gap-x-3 gap-y-1.5">
				<dt class="text-ink-muted">From</dt>
				<dd class="[overflow-wrap:anywhere]">
					<MemberLink id={detail().from.id} class="font-semibold text-accent">
						{nameOf(detail().from.id, detail().from.name)}
					</MemberLink>{" "}
					<code class="font-mono text-xs text-ink-faint">{detail().from.id}</code>
				</dd>
				<dt class="text-ink-muted">Sent</dt>
				<dd>
					<Time at={detail().sentAt} />
				</dd>
				<dt class="text-ink-muted">To</dt>
				<dd>
					<Show when={detail().to} fallback="Everyone: a public message">
						{(to) => (
							<ul class="flex flex-wrap gap-1">
								<For each={to()}>
									{(id) => (
										<li>
											<MemberLink id={id} class="rounded border border-line-strong px-1.5 py-px">
												{nameOf(id)}
											</MemberLink>
										</li>
									)}
								</For>
							</ul>
						)}
					</Show>
				</dd>
				<dt class="text-ink-muted">Tags</dt>
				<dd>
					<Show when={detail().tags.length > 0} fallback={<span class="text-ink-faint">None</span>}>
						<ul class="flex flex-wrap gap-x-2">
							<For each={detail().tags}>{(tag) => <li class="text-accent">#{tag}</li>}</For>
						</ul>
					</Show>
				</dd>
				<Show when={detail().replyTo}>
					{(replyTo) => (
						<>
							<dt class="text-ink-muted">Reply to</dt>
							<dd>
								<a
									href={messagePath(replyTo()) + search()}
									class="font-mono text-xs text-accent underline"
								>
									{replyTo()}
								</a>
							</dd>
						</>
					)}
				</Show>
				<dt class="text-ink-muted">Id</dt>
				<dd>
					<code class="font-mono text-xs [overflow-wrap:anywhere]">{detail().id}</code>
				</dd>
			</dl>

			<a
				href={threadPath(detail().thread) + search()}
				class="inline-flex items-center gap-1.5 self-start rounded-md border border-line-strong px-2.5 py-1 text-sm hover:bg-tint"
			>
				<MessagesSquare class="size-4" aria-hidden="true" />
				View thread
			</a>

			<section aria-label="Text" class="flex flex-col gap-2">
				<p class="font-semibold text-pretty whitespace-pre-wrap [overflow-wrap:anywhere]">
					{detail().short}
				</p>
				<Show when={detail().full}>
					{(full) => (
						<pre class="rounded-md border border-line bg-surface p-3 font-mono text-xs whitespace-pre-wrap [overflow-wrap:anywhere]">
							{full()}
						</pre>
					)}
				</Show>
			</section>

			<section aria-labelledby="receipts-heading" class="flex flex-col gap-2">
				<h3
					id="receipts-heading"
					class="text-xs font-semibold tracking-wide text-ink-muted uppercase"
				>
					Receipts
				</h3>
				<Show
					when={detail().receipts.length > 0}
					fallback={
						<p class="text-ink-muted">
							No receipts: this message wasn't addressed to anyone, by name or by mention. Members
							who follow its tags still see it, but the board doesn't track them one by one.
						</p>
					}
				>
					<ul class="flex flex-col gap-2">
						<For each={detail().receipts}>{(receipt) => <ReceiptRow receipt={receipt} />}</For>
					</ul>
				</Show>
			</section>
		</div>
	);
}

function ReceiptRow(props: { receipt: Receipt }) {
	const { nameOf } = useConsole();
	const receipt = () => props.receipt;
	return (
		<li class="rounded-md border border-line bg-surface p-2">
			<div class="flex flex-wrap items-baseline gap-x-2">
				<span class="font-medium [overflow-wrap:anywhere]">
					{nameOf(receipt().member.id, receipt().member.name)}
				</span>
				<code class="font-mono text-xs text-ink-faint">{receipt().member.id}</code>
			</div>
			<div class="mt-1 flex flex-wrap items-center gap-x-2 text-xs text-ink-muted">
				<Badge tone={receipt().state === "delivered" ? "plain" : "accent"}>
					{stateLabels[receipt().state]}
				</Badge>
				<Show when={receipt().emoji}>
					{(emoji) => (
						<span class="text-base" role="img" aria-label={`Emoji ${emoji()}`}>
							{emoji()}
						</span>
					)}
				</Show>
				<Time at={receipt().at} />
			</div>
		</li>
	);
}
