import Lock from "@lucide/solid/icons/lock";
import { useLocation } from "@solidjs/router";
import { createMemo, For, Show } from "solid-js";
import type { ThreadSummary } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import { useFilterSearch } from "~/board/filters";
import { parseSelection, threadPath } from "~/board/selection";
import { facesOf, previewOf, titleOf } from "~/board/threads";
import { AvatarStack } from "~/ui/avatar";
import { Tag } from "~/ui/chip";
import { Time } from "./time";

/** Tags shown on a conversation's row before "+n". */
const TAGS_SHOWN = 2;

/**
 * One conversation as a row of a list, the way a chat app lists them: its face, what it is
 * called, when it last moved, who spoke last and what they said, and how many messages are still
 * awaiting acknowledgement. The title is the link, stretched over the row.
 */
export function ThreadItem(props: { thread: ThreadSummary; keepFilters?: boolean }) {
	const { nameOf } = useConsole();
	const location = useLocation();
	const search = useFilterSearch();
	const thread = () => props.thread;
	const open = createMemo(() => {
		const selection = parseSelection(location.pathname);
		return selection.kind === "thread" && selection.id === props.thread.id;
	});
	const hidden = () => Math.max(0, thread().tags.length - TAGS_SHOWN);
	return (
		<li
			data-thread={thread().id}
			data-open={open() ? "" : undefined}
			data-private={thread().first.to !== null ? "" : undefined}
			class="relative flex gap-3 px-3 py-2.5 hover:bg-tint has-focus-visible:outline-2 has-focus-visible:-outline-offset-2 has-focus-visible:outline-accent data-open:bg-soft data-open:shadow-[inset_3px_0_0_var(--color-accent)]"
		>
			<span class="mt-0.5">
				<AvatarStack ids={facesOf(thread())} nameOf={(id) => nameOf(id)} />
			</span>
			<div class="min-w-0 flex-1">
				<div class="flex items-baseline gap-2">
					<Show when={thread().first.to !== null}>
						<Lock class="size-3 shrink-0 self-center text-ink-muted" aria-hidden="true" />
						<span class="sr-only">Private conversation:</span>
					</Show>
					<a
						href={threadPath(thread().id) + (props.keepFilters === false ? "" : search())}
						aria-current={open() ? "true" : undefined}
						class="min-w-0 truncate font-semibold outline-none after:absolute after:inset-0"
					>
						{titleOf(thread(), nameOf)}
					</a>
					<span class="ml-auto shrink-0 text-xs text-ink-muted">
						<Time at={thread().latest.sentAt} />
					</span>
				</div>
				<div class="flex items-center gap-2">
					<p class="min-w-0 flex-1 truncate text-ink-muted">{previewOf(thread(), nameOf)}</p>
					<Show when={thread().pending > 0}>
						<span
							title={`${thread().pending} awaiting acknowledgement`}
							class="inline-flex min-w-5 shrink-0 items-center justify-center rounded-full bg-accent px-1.5 text-xs font-semibold text-on-accent tabular-nums"
						>
							{thread().pending}
							<span class="sr-only"> awaiting acknowledgement</span>
						</span>
					</Show>
				</div>
				<Show when={thread().tags.length > 0 || thread().messages > 1}>
					<div class="mt-1 flex items-center gap-1 overflow-hidden">
						<For each={thread().tags.slice(0, TAGS_SHOWN)}>{(tag) => <Tag>{tag}</Tag>}</For>
						<Show when={hidden() > 0}>
							<span class="text-xs text-ink-faint">+{hidden()}</span>
						</Show>
						<Show when={thread().messages > 1}>
							<span class="ml-auto shrink-0 text-xs text-ink-faint tabular-nums">
								{thread().messages} messages
							</span>
						</Show>
					</div>
				</Show>
			</div>
		</li>
	);
}
