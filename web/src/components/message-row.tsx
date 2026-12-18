import FileText from "@lucide/solid/icons/file-text";
import Lock from "@lucide/solid/icons/lock";
import MessagesSquare from "@lucide/solid/icons/messages-square";
import Reply from "@lucide/solid/icons/reply";
import { For, Show } from "solid-js";
import type { Message } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import { messagePath, threadPath } from "~/board/selection";
import { compactCount } from "~/lib/format";
import { Avatar } from "~/ui/avatar";
import { Tag } from "~/ui/chip";
import { MemberLink } from "./member-link";
import { Time } from "./time";

/**
 * One message as a row of a list outside the chat (a member's page): avatar, author and time, its
 * text clamped to three lines, and its tags and recipients. The text is the link that opens the
 * message in its conversation, stretched over the row; the names in it open members above that.
 */
export function MessageRow(props: { message: Message }) {
	const { nameOf } = useConsole();
	const message = () => props.message;
	return (
		<li
			data-private={message().to !== null ? "" : undefined}
			class="relative flex gap-3 px-4 py-3 hover:bg-tint has-focus-visible:outline-2 has-focus-visible:-outline-offset-2 has-focus-visible:outline-accent"
		>
			<span class="mt-0.5 shrink-0">
				<Avatar id={message().from.id} name={nameOf(message().from.id, message().from.name)} />
			</span>
			<div class="min-w-0 flex-1">
				<div class="flex items-baseline gap-2">
					<MemberLink id={message().from.id} class="min-w-0 truncate font-semibold">
						{nameOf(message().from.id, message().from.name)}
					</MemberLink>
					<span class="ml-auto shrink-0 text-xs text-ink-muted">
						<Time at={message().sentAt} />
					</span>
				</div>
				<Show when={message().to}>
					{(to) => (
						<p class="flex flex-wrap items-center gap-x-1 text-xs text-ink-muted">
							<span class="inline-flex items-center gap-1 font-medium text-ink">
								<Lock class="size-3" aria-hidden="true" />
								Private
							</span>
							<span>to</span>
							<For each={to()}>
								{(id, index) => (
									<span>
										<MemberLink id={id} class="font-medium text-ink">
											{nameOf(id)}
										</MemberLink>
										<Show when={index() < to().length - 1}>,</Show>
									</span>
								)}
							</For>
						</p>
					)}
				</Show>
				<Show when={message().replyTo}>
					<p class="flex items-center gap-1 text-xs text-ink-muted">
						<Reply class="size-3" aria-hidden="true" />A reply
					</p>
				</Show>
				<p class="mt-1 line-clamp-3 text-pretty whitespace-pre-wrap [overflow-wrap:anywhere]">
					<a
						href={messagePath(message().thread, message().id)}
						class="outline-none after:absolute after:inset-0 hover:underline focus-visible:underline"
					>
						{message().short}
					</a>
				</p>
				<div class="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-1">
					<For each={message().tags}>{(tag) => <Tag>{tag}</Tag>}</For>
					<Show when={message().fullChars}>
						{(chars) => (
							<span class="inline-flex items-center gap-1 text-xs text-ink-muted">
								<FileText class="size-3" aria-hidden="true" />
								Full text · {compactCount(chars())} chars
							</span>
						)}
					</Show>
					<a
						href={threadPath(message().thread)}
						class="relative z-10 ml-auto inline-flex items-center gap-1 text-xs text-ink-muted hover:text-ink hover:underline"
					>
						<MessagesSquare class="size-3" aria-hidden="true" />
						Conversation
					</a>
				</div>
			</div>
		</li>
	);
}
