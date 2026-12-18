/** Which of the console's two places the address is in. */
export type Section = "conversations" | "members";

/** The pages of a member: what it is, what it said, and the conversations it is in. */
export type MemberTab = "overview" | "messages" | "conversations";

/** What the address says is open. */
export type Selection =
	| { readonly kind: "none" }
	/** `/board`: every public message in one stream, the way a home channel reads. */
	| { readonly kind: "board" }
	/** A conversation, and a message in it that the details pane is about, if the address names one. */
	| { readonly kind: "thread"; readonly id: string; readonly message: string | null }
	/** `/messages/{id}`: an address from before conversations; it is sent on to the message's thread. */
	| { readonly kind: "message"; readonly id: string }
	| { readonly kind: "members" }
	| { readonly kind: "member"; readonly id: string; readonly tab: MemberTab };

export const none: Selection = { kind: "none" };

/** One path segment, decoded; `null` when it holds a broken escape. */
function segment(text: string | undefined): string | null {
	if (!text) return null;
	try {
		return decodeURIComponent(text);
	} catch {
		return null;
	}
}

const tabs: Readonly<Record<string, MemberTab>> = {
	messages: "messages",
	conversations: "conversations",
};

/** The selection an address names; anything else is none, the conversations with nothing open. */
export function parseSelection(pathname: string): Selection {
	const parts = pathname.split("/").filter((part) => part !== "");
	const [head, id, third, fourth, ...rest] = parts;
	if (rest.length > 0) return none;
	if (head === "board" && id === undefined) return { kind: "board" };
	if (head === "threads") {
		const thread = segment(id);
		if (thread === null) return none;
		if (third === undefined) return { kind: "thread", id: thread, message: null };
		const message = third === "messages" ? segment(fourth) : null;
		return message === null ? none : { kind: "thread", id: thread, message };
	}
	if (head === "messages" && third === undefined) {
		const message = segment(id);
		return message === null ? none : { kind: "message", id: message };
	}
	if (head === "members") {
		if (id === undefined) return { kind: "members" };
		const member = segment(id);
		if (member === null || fourth !== undefined) return none;
		if (third === undefined) return { kind: "member", id: member, tab: "overview" };
		const tab = tabs[third];
		return tab === undefined ? none : { kind: "member", id: member, tab };
	}
	return none;
}

export function sectionOf(selection: Selection): Section {
	return selection.kind === "members" || selection.kind === "member" ? "members" : "conversations";
}

export const MEMBERS_PATH = "/members";
export const BOARD_PATH = "/board";
export const threadPath = (id: string) => `/threads/${encodeURIComponent(id)}`;
/** A message in its conversation, selected for the details pane. */
export const messagePath = (thread: string, id: string) =>
	`${threadPath(thread)}/messages/${encodeURIComponent(id)}`;
export const memberPath = (id: string, tab: MemberTab = "overview") =>
	`${MEMBERS_PATH}/${encodeURIComponent(id)}${tab === "overview" ? "" : `/${tab}`}`;

/** The id the cursor lands on after `key` (`j` down, `k` up) among `ids`, newest first. */
export function moveCursor(
	ids: readonly string[],
	current: string | null,
	key: "j" | "k",
): string | null {
	if (ids.length === 0) return null;
	const at = current === null ? -1 : ids.indexOf(current);
	if (at === -1) return ids[key === "j" ? 0 : ids.length - 1] ?? null;
	const next = Math.min(ids.length - 1, Math.max(0, at + (key === "j" ? 1 : -1)));
	return ids[next] ?? null;
}
