// Generated from the Rust types by `just types` (src/web/types.rs). Do not edit.

export type Author = { id: string, name: string | null, };

export type Message = { id: string, from: Author, short: string, 
/**
 * In alphabetical order.
 */
tags: Array<string>, 
/**
 * `null` for a public message; for a private one, the other members of its group (a reply
 * lists the group without the reply's own author), sorted.
 */
to: Array<string> | null, 
/**
 * The message this one replies to.
 */
replyTo: string | null, 
/**
 * The root's id: the message's own id when it is a root.
 */
thread: string, sentAt: string, 
/**
 * The length of `full` in characters, present only when there is a `full`.
 */
fullChars?: number, };

export type MemberView = { id: string, name: string | null, authority: boolean, lastSeen: string | null, status: Array<string>, };

export type Overview = { 
/**
 * Members that made a request in the last 5 minutes.
 */
activeMembers: number, 
/**
 * Messages somebody still has pending: sent to them (or mentioning them), not acknowledged.
 */
pendingMessages: number, 
/**
 * Messages sent in the last 24 hours.
 */
messagesLastDay: number, };

export type Update = { "type": "snapshot", members: Array<MemberView>, overview: Overview, 
/**
 * Newest first, private ones included.
 */
messages: Array<Message>, } | { "type": "overview", overview: Overview, };

export type BoardEvent = { "type": "member", id: string, name: string | null, authority: boolean, lastSeen: string | null, } | { "type": "status", id: string, status: Array<string>, } | { "type": "message" } & Message | { "type": "acknowledged", id: string, ids: Array<string>, emoji: string | null, };

export type ReceiptState = "delivered" | "seen" | "acknowledged" | "replied";

export type Receipt = { member: Author, state: ReceiptState, 
/**
 * The emoji they acknowledged with, if any; kept once they have replied too.
 */
emoji?: string, 
/**
 * When the message reached that state.
 */
at: string, };

export type Acknowledgement = { member: Author, 
/**
 * The emoji they gave, if any. A reply acknowledges what it answers with none.
 */
emoji: string | null, at: string, };

export type MessageDetail = { 
/**
 * The full text; `null` when the message has only its `short`.
 */
full: string | null, 
/**
 * How far the message got with each member it was for, in the order of their ids. Empty for
 * a public message nobody was addressed in.
 */
receipts: Array<Receipt>, id: string, from: Author, short: string, 
/**
 * In alphabetical order.
 */
tags: Array<string>, 
/**
 * `null` for a public message; for a private one, the other members of its group (a reply
 * lists the group without the reply's own author), sorted.
 */
to: Array<string> | null, 
/**
 * The message this one replies to.
 */
replyTo: string | null, 
/**
 * The root's id: the message's own id when it is a root.
 */
thread: string, sentAt: string, 
/**
 * The length of `full` in characters, present only when there is a `full`.
 */
fullChars?: number, };

export type ThreadMessage = { 
/**
 * In the order they were made.
 */
acknowledgements: Array<Acknowledgement>, id: string, from: Author, short: string, 
/**
 * In alphabetical order.
 */
tags: Array<string>, 
/**
 * `null` for a public message; for a private one, the other members of its group (a reply
 * lists the group without the reply's own author), sorted.
 */
to: Array<string> | null, 
/**
 * The message this one replies to.
 */
replyTo: string | null, 
/**
 * The root's id: the message's own id when it is a root.
 */
thread: string, sentAt: string, 
/**
 * The length of `full` in characters, present only when there is a `full`.
 */
fullChars?: number, };

export type Thread = { 
/**
 * The root's id.
 */
id: string, 
/**
 * Oldest first, by the order they were stored in.
 */
messages: Array<ThreadMessage>, };

export type InboxCounts = { 
/**
 * Messages for the member that no response of its has carried yet.
 */
new: number, 
/**
 * Messages for the member it has not acknowledged; the member's `pending` list holds the
 * newest of them.
 */
pending: number, 
/**
 * For each followed tag with any, the public messages since the member's last `read`.
 */
following: { [key in string]: number }, };

export type MemberDetail = { id: string, name: string | null, authority: boolean, lastSeen: string | null, status: Array<string>, 
/**
 * The tags it follows, in order.
 */
follows: Array<string>, inbox: InboxCounts, 
/**
 * Messages for it it has not acknowledged, newest first, at most the first 50 of
 * `inbox.pending`.
 */
pending: Array<Message>, 
/**
 * What it sent, private ones included, newest first, at most 50.
 */
sent: Array<Message>, };

export type MessagePage = { items: Array<Message>, 
/**
 * Pass it as `cursor` for the next, older page; `null` on the last page. Opaque: only what
 * a response carried is meant to be sent back.
 */
nextCursor: string | null, };

export type ThreadSummary = { 
/**
 * The root's id, which is the thread's.
 */
id: string, 
/**
 * The first message still stored: the root, unless retention removed it. A private thread's
 * group is its author and its `to`.
 */
first: Message, 
/**
 * The latest message, which is what the list is ordered by.
 */
latest: Message, 
/**
 * How many messages the thread holds.
 */
messages: number, 
/**
 * How many of them are still awaiting acknowledgement by someone.
 */
pending: number, 
/**
 * Everyone who wrote in it, in the order they first did.
 */
participants: Array<Author>, 
/**
 * Every tag any message of it carries, sorted.
 */
tags: Array<string>, };

export type ThreadPage = { items: Array<ThreadSummary>, 
/**
 * Pass it as `cursor` for the next, older page; `null` on the last page.
 */
nextCursor: string | null, };

export type Problem = { type: string, title: string, status: number, detail: string | null, code: string, 
/**
 * The query parameter a 422 is about.
 */
parameter?: string, };

/** Everything the stream says: what `Update` and `BoardEvent` describe. */
export type StreamEvent = Update | BoardEvent;
