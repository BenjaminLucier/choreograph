import Check from "@lucide/solid/icons/check";
import FileText from "@lucide/solid/icons/file-text";
import Lock from "@lucide/solid/icons/lock";
import { useLocation } from "@solidjs/router";
import { createMemo, For, Show } from "solid-js";
import type { Message } from "~/api/types.gen";
import { useConsole } from "~/board/console-context";
import { useFilterSearch } from "~/board/filters";
import { messagePath, parseSelection } from "~/board/selection";
import { compactCount } from "~/lib/format";
import { Avatar } from "~/ui/avatar";
import { Tag } from "~/ui/chip";
import { MemberLink } from "./member-link";
import { ReplyTo } from "./reply-to";
import { Time } from "./time";

/**
 * One message as a row of a list: avatar, author and time, what it answers, its text clamped to
 * three lines, and its tags, recipients and acknowledgements. The whole row opens the message
 * (the text is the link, stretched over it); the names in it open members above that.
 *
 * In the feed (`feed`) the row is what `j` and `k` move over; elsewhere it is only a row.
 */
export function MessageRow(props: { message: Message; feed?: boolean }) {
	const { board, nameOf, cursor, setCursor } = useConsole();
	const location = useLocation();
	const search = useFilterSearch();
	const message = () => props.message;
	const inspected = createMemo(() => {
		const selection = parseSelection(location.pathname);
		return selection.kind === "message" && selection.id === props.message.id;
	});
	const acknowledgements = () => Object.entries(board().acknowledgements[message().id] ?? {});
	return (
		<li
			data-message={props.feed ? message().id : undefined}
			data-cursor={props.feed && cursor() === message().id ? "" : undefined}
			data-inspected={inspected() ? "" : undefined}
			data-private={message().to !== null ? "" : undefined}
			data-reply={message().replyTo !== null ? "" : undefined}
			class="relative flex gap-3 px-4 py-3 hover:bg-tint data-cursor:outline-2 data-cursor:-outline-offset-2 data-cursor:outline-accent data-inspected:bg-soft data-inspected:outline-0 data-inspected:shadow-[inset_2px_0_0_var(--color-accent)]"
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
					{(replyTo) => <ReplyTo id={replyTo()} class="mt-0.5" />}
				</Show>
				<p class="mt-1 line-clamp-3 text-pretty whitespace-pre-wrap [overflow-wrap:anywhere]">
					<a
						href={messagePath(message().id) + search()}
						aria-current={inspected() ? "true" : undefined}
						class="outline-none after:absolute after:inset-0 hover:underline focus-visible:underline"
						onClick={() => setCursor(message().id)}
					>
						{message().short}
					</a>
				</p>
				<Show
					when={message().tags.length > 0 || message().fullChars || acknowledgements().length > 0}
				>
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
						<Show when={acknowledgements().length > 0}>
							<span class="inline-flex flex-wrap items-center gap-x-1 text-xs text-ink-muted">
								<Check class="size-3" aria-hidden="true" />
								{`Acknowledged by ${acknowledgements()
									.map(([id, emoji]) => `${nameOf(id)}${emoji ? ` ${emoji}` : ""}`)
									.join(", ")}`}
							</span>
						</Show>
					</div>
				</Show>
			</div>
		</li>
	);
}
