import type { ThreadMessage } from "~/api/types.gen";
import { dayKey, dayLabel } from "~/lib/day";

/** A message follows the one before it, from the same member, within this long, without a header. */
export const RUN_SECONDS = 5 * 60;

/** One line of the chat: a heading for a day, or a message. */
export type ChatRow =
	| { readonly kind: "day"; readonly key: string; readonly label: string }
	| {
			readonly kind: "message";
			readonly message: ThreadMessage;
			/** Carried on from the message above: no avatar and name of its own. */
			readonly run: boolean;
			/** The message it answers, when that is not the one just above it. */
			readonly quote: ThreadMessage | "earlier" | null;
	  };

/**
 * The thread as the chat draws it: a heading at each new day, and each message marked as part of a
 * run (same member, within five minutes, same day, answering the one above or nothing) or not, and
 * with the message it answers when that one isn't right above.
 */
export function chatRows(
	messages: readonly ThreadMessage[],
	now: Temporal.Instant,
	zone: string = Temporal.Now.timeZoneId(),
): ChatRow[] {
	const byId = new Map(messages.map((message) => [message.id, message]));
	const rows: ChatRow[] = [];
	let previous: ThreadMessage | undefined;
	for (const message of messages) {
		const sent = Temporal.Instant.from(message.sentAt);
		const day = dayKey(sent, zone);
		const newDay =
			previous === undefined || dayKey(Temporal.Instant.from(previous.sentAt), zone) !== day;
		if (newDay) rows.push({ kind: "day", key: day, label: dayLabel(sent, now, zone) });
		let quote: ThreadMessage | "earlier" | null = null;
		if (message.replyTo !== null && message.replyTo !== previous?.id) {
			quote = byId.get(message.replyTo) ?? "earlier";
		}
		const close =
			previous !== undefined &&
			(sent.epochMilliseconds - Temporal.Instant.from(previous.sentAt).epochMilliseconds) / 1000 <=
				RUN_SECONDS;
		rows.push({
			kind: "message",
			message,
			run: !newDay && close && previous?.from.id === message.from.id && quote === null,
			quote,
		});
		previous = message;
	}
	return rows;
}

/** One emoji, or none (`null`: acknowledged without one), and the members who gave it. */
export interface Reaction {
	emoji: string | null;
	members: { id: string; name: string | null }[];
}

/** A message's acknowledgements grouped by emoji, in the order each was first given. */
export function reactionsOf(message: ThreadMessage): Reaction[] {
	const groups = new Map<string | null, Reaction>();
	for (const ack of message.acknowledgements) {
		const group = groups.get(ack.emoji) ?? { emoji: ack.emoji, members: [] };
		group.members.push(ack.member);
		groups.set(ack.emoji, group);
	}
	return [...groups.values()];
}
