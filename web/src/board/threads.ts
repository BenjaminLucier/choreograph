import type { Api } from "~/api/client";
import type { Author, Thread, ThreadSummary } from "~/api/types.gen";
import { type Filters, toPageQuery, toSearch } from "./filters";
import { createPages, type Pages } from "./pages";
import type { BoardState } from "./state";

/** What a conversation is called, and what a member is called, are the console's to decide. */
export type NameOf = (id: string, fallback?: string | null) => string;

/** The members of a private conversation: its first author and the ones it was sent to. */
export function groupOf(first: { from: Author; to: string[] | null }): string[] | null {
	if (first.to === null) return null;
	return [...new Set([first.from.id, ...first.to])];
}

/** The line a conversation is listed by: who is in a private one, the first words of a public one. */
export function titleOf(thread: ThreadSummary, nameOf: NameOf): string {
	const group = groupOf(thread.first);
	if (group !== null) return group.map((id) => nameOf(id)).join(" · ");
	return oneLine(thread.first.short);
}

/**
 * The second line: who spoke last and what they said. A public conversation of one message has
 * already said it as its title, so it says only who.
 */
export function previewOf(thread: ThreadSummary, nameOf: NameOf): string {
	const who = nameOf(thread.latest.from.id, thread.latest.from.name);
	if (thread.messages === 1 && thread.first.to === null) return who;
	return `${who}: ${oneLine(thread.latest.short)}`;
}

/** The members to draw as a conversation's face: the group, or the ones who wrote. */
export function facesOf(thread: ThreadSummary): string[] {
	return groupOf(thread.first) ?? thread.participants.map((member) => member.id);
}

function oneLine(text: string): string {
	return text.replace(/\s+/g, " ").trim();
}

/** What the details pane says about the thread that is open. */
export interface ThreadFacts {
	/** The members of a private conversation; `null` for a public one. */
	group: string[] | null;
	/** Everyone in it: the group, and anyone else who wrote. In the order they appear. */
	members: Author[];
	/** Every tag any message carries, sorted. */
	tags: string[];
	started: string;
	latest: string;
}

/** What the thread, as the board sent it, says about itself. */
export function factsOf(thread: Thread): ThreadFacts {
	const [first] = thread.messages;
	const last = thread.messages.at(-1);
	if (!first || !last) return { group: null, members: [], tags: [], started: "", latest: "" };
	const group = groupOf(first);
	const members = new Map<string, Author>();
	for (const id of group ?? []) members.set(id, { id, name: null });
	for (const message of thread.messages) members.set(message.from.id, message.from);
	return {
		group,
		members: [...members.values()],
		tags: [...new Set(thread.messages.flatMap((message) => message.tags))].sort(),
		started: first.sentAt,
		latest: last.sentAt,
	};
}

/** The conversation list: threads by latest message, narrowed by the filters, following the board. */
export function createThreadList(
	api: Api,
	board: () => BoardState,
	filters: () => Filters,
): Pages<ThreadSummary> {
	return createPages<ThreadSummary>({
		fetch: (cursor, limit) => api.threads(toPageQuery(filters(), cursor, limit)),
		idOf: (thread) => thread.id,
		key: () => toSearch(filters()),
		revision: () => board().revision,
		ready: () => board().loaded,
	});
}
