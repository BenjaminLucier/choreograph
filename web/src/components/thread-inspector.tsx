import Check from "@lucide/solid/icons/check";
import CornerUpLeft from "@lucide/solid/icons/corner-up-left";
import Lock from "@lucide/solid/icons/lock";
import { createMemo, For, Show } from "solid-js";
import type { Thread, ThreadMessage } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import { useFilterSearch } from "~/board/filters";
import { messagePath } from "~/board/selection";
import { InspectorFrame } from "./inspector-frame";
import { Time } from "./time";

/** A whole thread from its first message, in order, with who acknowledged what. */
export function ThreadInspector(props: { id: string }) {
	const { api, board } = useConsole();
	const changes = () =>
		`${board().messages[0]?.id ?? ""}|${JSON.stringify(board().acknowledgements)}`;
	const thread = createMemo(() => {
		changes();
		return api.thread(props.id);
	});
	return (
		<InspectorFrame
			title="Thread"
			what="thread"
			gone="This thread is gone — retention may have removed it."
		>
			<ThreadView thread={thread} />
		</InspectorFrame>
	);
}

function ThreadView(props: { thread: () => Thread }) {
	return (
		<div class="flex flex-col gap-2">
			<p class="text-xs text-ink-muted">
				{props.thread().messages.length} messages, oldest first, from{" "}
				<code class="font-mono">{props.thread().id}</code>
			</p>
			<ol class="flex flex-col gap-2" aria-label="Messages in the thread, oldest first">
				<For each={props.thread().messages}>{(message) => <ThreadItem message={message} />}</For>
			</ol>
		</div>
	);
}

function ThreadItem(props: { message: ThreadMessage }) {
	const { nameOf } = useConsole();
	const search = useFilterSearch();
	const message = () => props.message;
	return (
		<li class="relative rounded-md border border-line bg-surface p-3 hover:border-line-strong">
			<div class="flex flex-wrap items-baseline gap-x-2">
				<span class="font-semibold [overflow-wrap:anywhere]">
					{nameOf(message().from.id, message().from.name)}
				</span>
				<span class="ml-auto shrink-0 text-xs text-ink-muted">
					<Time at={message().sentAt} />
				</span>
			</div>
			<div class="mt-1 flex flex-wrap items-center gap-x-3 text-xs text-ink-muted">
				<Show when={message().to}>
					<span class="inline-flex items-center gap-1">
						<Lock class="size-3" aria-hidden="true" />
						Private
					</span>
				</Show>
				<Show when={message().replyTo}>
					{(replyTo) => (
						<span class="inline-flex items-center gap-1">
							<CornerUpLeft class="size-3" aria-hidden="true" />
							Reply to <code class="font-mono">{replyTo()}</code>
						</span>
					)}
				</Show>
				<For each={message().tags}>{(tag) => <span class="text-accent">#{tag}</span>}</For>
			</div>
			<p class="mt-1.5 text-pretty whitespace-pre-wrap [overflow-wrap:anywhere]">
				<a
					href={messagePath(message().id) + search()}
					class="after:absolute after:inset-0 hover:underline focus-visible:underline"
				>
					{message().short}
				</a>
			</p>
			<Show when={message().acknowledgements.length > 0}>
				<ul
					class="mt-1.5 flex flex-col gap-0.5 text-xs text-ink-muted"
					aria-label="Acknowledgements"
				>
					<For each={message().acknowledgements}>
						{(ack) => (
							<li class="inline-flex flex-wrap items-center gap-x-1.5">
								<Check class="size-3" aria-hidden="true" />
								{nameOf(ack.member.id, ack.member.name)}
								<Show when={ack.emoji}>{(emoji) => <span>{emoji()}</span>}</Show>
								<Time at={ack.at} />
							</li>
						)}
					</For>
				</ul>
			</Show>
		</li>
	);
}
