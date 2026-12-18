import Lock from "@lucide/solid/icons/lock";
import ShieldCheck from "@lucide/solid/icons/shield-check";
import type { JSX } from "@solidjs/web";
import { createMemo, For, Show } from "solid-js";
import type { MemberDetail, Message } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import { useFilterSearch } from "~/board/filters";
import { messagePath } from "~/board/selection";
import { Badge } from "~/ui/badge";
import { InspectorFrame } from "./inspector-frame";
import { MemberLink } from "./member-link";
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
	const detail = () => props.detail();
	const following = () => Object.entries(detail().inbox.following);
	const hiddenPending = () => detail().inbox.pending - detail().pending.length;
	return (
		<div class="flex flex-col gap-4">
			<div>
				<div class="flex flex-wrap items-center gap-x-2 gap-y-1">
					<span class="font-semibold [overflow-wrap:anywhere]">{detail().name ?? "(no name)"}</span>
					<Show when={detail().authority}>
						<Badge tone="accent">
							<ShieldCheck class="size-3" aria-hidden="true" />
							Authority
						</Badge>
					</Show>
				</div>
				<code class="font-mono text-xs text-ink-faint">{detail().id}</code>
			</div>

			<dl class="grid grid-cols-[5.5rem_minmax(0,1fr)] gap-x-3 gap-y-1.5">
				<dt class="text-ink-muted">Last seen</dt>
				<dd>
					<Time at={detail().lastSeen} never="Never: it hasn't made a request yet" />
				</dd>
				<dt class="text-ink-muted">Status</dt>
				<dd>
					<Show
						when={detail().status.length > 0}
						fallback={<span class="text-ink-faint">None</span>}
					>
						<ul class="list-disc space-y-0.5 pl-4 marker:text-ink-faint">
							<For each={detail().status}>{(line) => <li class="text-pretty">{line}</li>}</For>
						</ul>
					</Show>
				</dd>
				<dt class="text-ink-muted">Follows</dt>
				<dd>
					<Show
						when={detail().follows.length > 0}
						fallback={<span class="text-ink-faint">Nothing</span>}
					>
						<ul class="flex flex-wrap gap-x-2">
							<For each={detail().follows}>{(tag) => <li class="text-accent">#{tag}</li>}</For>
						</ul>
					</Show>
				</dd>
			</dl>

			<Section title="Inbox">
				<dl class="grid grid-cols-[5.5rem_minmax(0,1fr)] gap-x-3 gap-y-1.5">
					<dt class="text-ink-muted">New</dt>
					<dd class="tabular-nums">
						{detail().inbox.new}
						<span class="text-ink-faint"> not carried in any response yet</span>
					</dd>
					<dt class="text-ink-muted">Pending</dt>
					<dd class="tabular-nums">
						{detail().inbox.pending}
						<span class="text-ink-faint"> not acknowledged</span>
					</dd>
					<dt class="text-ink-muted">Following</dt>
					<dd>
						<Show
							when={following().length > 0}
							fallback={<span class="text-ink-faint">Nothing new in its tags</span>}
						>
							<ul class="flex flex-wrap gap-x-3">
								<For each={following()}>
									{([tag, count]) => (
										<li class="tabular-nums">
											<span class="text-accent">#{tag}</span> {count}
										</li>
									)}
								</For>
							</ul>
						</Show>
					</dd>
				</dl>
			</Section>

			<Section title={`Pending for it (${detail().inbox.pending})`}>
				<Show
					when={detail().pending.length > 0}
					fallback={<p class="text-ink-muted">Nothing is waiting for this member.</p>}
				>
					<MessageList label="Messages pending for it, newest first" messages={detail().pending} />
					<Show when={hiddenPending() > 0}>
						<p class="text-xs text-ink-muted">
							The newest {detail().pending.length} of {detail().inbox.pending}.
						</p>
					</Show>
				</Show>
			</Section>

			<Section title="Sent recently">
				<Show
					when={detail().sent.length > 0}
					fallback={<p class="text-ink-muted">This member hasn't sent anything.</p>}
				>
					<MessageList label="Messages it sent, newest first" messages={detail().sent} />
				</Show>
			</Section>
		</div>
	);
}

function Section(props: { title: string; children?: JSX.Element }) {
	return (
		<section class="flex flex-col gap-2">
			<h3 class="text-xs font-semibold tracking-wide text-ink-muted uppercase">{props.title}</h3>
			{props.children}
		</section>
	);
}

/** Compact messages, each opening in the message inspector. */
function MessageList(props: { label: string; messages: readonly Message[] }) {
	return (
		<ol class="flex flex-col gap-2" aria-label={props.label}>
			<For each={props.messages}>{(message) => <MessageRow message={message} />}</For>
		</ol>
	);
}

function MessageRow(props: { message: Message }) {
	const { nameOf } = useConsole();
	const search = useFilterSearch();
	const message = () => props.message;
	return (
		<li class="relative rounded-md border border-line bg-surface p-2">
			<div class="flex flex-wrap items-center gap-x-2 text-xs text-ink-muted">
				<MemberLink
					id={message().from.id}
					class="inline-block py-1 font-medium text-ink [overflow-wrap:anywhere]"
				>
					{nameOf(message().from.id, message().from.name)}
				</MemberLink>
				<Show when={message().to}>
					<span class="inline-flex items-center gap-1">
						<Lock class="size-3" aria-hidden="true" />
						Private
					</span>
				</Show>
				<For each={message().tags}>{(tag) => <span class="text-accent">#{tag}</span>}</For>
				<span class="ml-auto shrink-0">
					<Time at={message().sentAt} />
				</span>
			</div>
			<p class="mt-1 text-pretty [overflow-wrap:anywhere]">
				<a
					href={messagePath(message().id) + search()}
					class="after:absolute after:inset-0 hover:underline focus-visible:underline"
				>
					{message().short}
				</a>
			</p>
		</li>
	);
}
