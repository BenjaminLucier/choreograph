import type {
	MemberDetail,
	MemberView,
	Message,
	MessageDetail,
	StreamEvent,
	Thread,
	ThreadMessage,
	ThreadSummary,
} from "~/api/types.gen";

export const ada: MemberView = {
	id: "m_aaaaaa",
	name: "Ada, billing",
	authority: true,
	lastSeen: null,
	status: ["editing src/billing"],
};

export const grace: MemberView = {
	id: "m_bbbbbb",
	name: "Grace, schema",
	authority: false,
	lastSeen: null,
	status: [],
};

/** A message from Ada, sent `minutes` ago. */
export function message(id: string, short: string, minutes = 3, extra: Partial<Message> = {}) {
	return {
		id,
		from: { id: ada.id, name: ada.name },
		short,
		tags: [],
		to: null,
		replyTo: null,
		thread: id,
		sentAt: Temporal.Now.instant().subtract({ minutes }).toString(),
		...extra,
	} satisfies Message;
}

export function snapshot(
	members: MemberView[],
	messages: Message[],
	overview = { activeMembers: 1, pendingMessages: 2, messagesLastDay: 3 },
): StreamEvent {
	return { type: "snapshot", members, messages, overview };
}

/** A message as `/api/messages/{id}` sends it. */
export function detail(
	id: string,
	short: string,
	extra: Partial<MessageDetail> = {},
): MessageDetail {
	return { ...message(id, short), full: null, receipts: [], ...extra };
}

/** A member as `/api/members/{id}` sends it: nothing pending, nothing sent. */
export function memberDetail(member: MemberView, extra: Partial<MemberDetail> = {}): MemberDetail {
	return {
		...member,
		follows: [],
		inbox: { new: 0, pending: 0, following: {} },
		pending: [],
		sent: [],
		...extra,
	};
}

/** A conversation as `/api/threads` lists it; by default one message from Ada. */
export function summary(first: Message, extra: Partial<ThreadSummary> = {}): ThreadSummary {
	return {
		id: first.thread,
		first,
		latest: first,
		messages: 1,
		pending: 0,
		participants: [first.from],
		tags: first.tags,
		...extra,
	};
}

/** A message as `/api/threads/{id}` sends it, with who acknowledged it. */
export function inThread(
	id: string,
	short: string,
	minutes: number,
	extra: Partial<ThreadMessage> = {},
): ThreadMessage {
	return { ...message(id, short, minutes), acknowledgements: [], ...extra };
}

export function threadOf(id: string, messages: ThreadMessage[]): Thread {
	// Every message of a thread says which it belongs to, as the board's do.
	return { id, messages: messages.map((message) => ({ ...message, thread: id })) };
}
