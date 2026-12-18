import Check from "@lucide/solid/icons/check";
import Lock from "@lucide/solid/icons/lock";
import { createMemo, For, Show } from "solid-js";
import type { Thread, ThreadMessage } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import { useFilterSearch } from "~/board/filters";
import { messagePath } from "~/board/selection";
import { Avatar } from "~/ui/avatar";
import { Tag } from "~/ui/chip";
import { InspectorFrame } from "./inspector-frame";
import { MemberLink } from "./member-link";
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
		<div class="flex flex-col gap-3 p-4">
			<p class="text-xs text-ink-muted">
				{props.thread().messages.length} messages, oldest first, from{" "}
				<code class="font-mono">{props.thread().id}</code>
			</p>
			<ol class="flex flex-col" aria-label="Messages in the thread, oldest first">
				<For each={props.thread().messages}>
					{(message, index) => (
						<ThreadItem message={message} last={index() === props.thread().messages.length - 1} />
					)}
				</For>
			</ol>
		</div>
	);
}

/** One message on the thread's line: its avatar sits on the line, which runs on to the next. */
function ThreadItem(props: { message: ThreadMessage; last: boolean }) {
	const { nameOf, setCursor } = useConsole();
	const search = useFilterSearch();
	const message = () => props.message;
	return (
		<li
			class="relative flex gap-3 rounded-md px-2 pb-4 hover:bg-tint data-last:pb-2"
			data-last={props.last ? "" : undefined}
		>
			<Show when={!props.last}>
				<span
					aria-hidden="true"
					class="absolute top-9 bottom-0 left-[1.1875rem] w-px bg-line-strong"
				/>
			</Show>
			<span class="mt-2 shrink-0">
				<Avatar id={message().from.id} name={nameOf(message().from.id, message().from.name)} />
			</span>
			<div class="min-w-0 flex-1 py-2">
				<div class="flex items-baseline gap-2">
					<MemberLink id={message().from.id} class="min-w-0 truncate font-semibold">
						{nameOf(message().from.id, message().from.name)}
					</MemberLink>
					<Show when={message().to}>
						<span class="inline-flex items-center gap-1 text-xs text-ink-muted">
							<Lock class="size-3" aria-hidden="true" />
							Private
						</span>
					</Show>
					<span class="ml-auto shrink-0 text-xs text-ink-muted">
						<Time at={message().sentAt} />
					</span>
				</div>
				<p class="mt-0.5 text-pretty whitespace-pre-wrap [overflow-wrap:anywhere]">
					<a
						href={messagePath(message().id) + search()}
						class="outline-none after:absolute after:inset-0 hover:underline focus-visible:underline"
						onClick={() => setCursor(message().id)}
					>
						{message().short}
					</a>
				</p>
				<Show when={message().tags.length > 0}>
					<div class="mt-1.5 flex flex-wrap gap-1">
						<For each={message().tags}>{(tag) => <Tag>{tag}</Tag>}</For>
					</div>
				</Show>
				<Show when={message().acknowledgements.length > 0}>
					<ul class="mt-1.5 flex flex-wrap gap-1" aria-label="Acknowledgements">
						<For each={message().acknowledgements}>
							{(ack) => (
								<li class="inline-flex items-center gap-1 rounded bg-tint px-1.5 py-px text-xs text-ink-muted">
									<Check class="size-3" aria-hidden="true" />
									{nameOf(ack.member.id, ack.member.name)}
									<Show when={ack.emoji}>{(emoji) => <span>{emoji()}</span>}</Show>
									<Time at={ack.at} />
								</li>
							)}
						</For>
					</ul>
				</Show>
			</div>
		</li>
	);
}
