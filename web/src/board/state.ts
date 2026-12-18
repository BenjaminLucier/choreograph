import type { MemberView, Message, Overview, StreamEvent } from "~/api/types.gen";

/** The oldest messages fall off the feed past this many, so a console left open stays small. */
export const MAX_MESSAGES = 1000;

/** How many messages the board's snapshot holds at most (`SNAPSHOT_MESSAGES` in `stream.rs`). */
export const SNAPSHOT_MESSAGES = 200;

/** What the console knows about the board, built from the stream by `apply`. */
export interface BoardState {
	/** False until the first snapshot arrives. */
	readonly loaded: boolean;
	readonly members: readonly MemberView[];
	/** Newest first, private ones included. */
	readonly messages: readonly Message[];
	/**
	 * Whether `messages` is everything the board has: the snapshot held fewer than it can, so
	 * there is nothing older to scroll back to.
	 */
	readonly complete: boolean;
	/** Who acknowledged which message, and with which emoji (`null` for none). */
	readonly acknowledgements: Readonly<Record<string, Readonly<Record<string, string | null>>>>;
	readonly overview: Overview | null;
	/**
	 * Counts up with every snapshot, message and acknowledgement: what a view of something the
	 * board holds (a thread, a member) watches to know it should ask again.
	 */
	readonly revision: number;
}

export const emptyBoard: BoardState = {
	loaded: false,
	members: [],
	messages: [],
	complete: false,
	acknowledgements: {},
	overview: null,
	revision: 0,
};

/** The state after one stream event. Pure: the previous state is never changed. */
export function apply(state: BoardState, event: StreamEvent): BoardState {
	switch (event.type) {
		case "snapshot":
			// What was said before the snapshot isn't part of it, so acknowledgements start again.
			return {
				loaded: true,
				members: event.members,
				messages: event.messages,
				complete: event.messages.length < SNAPSHOT_MESSAGES,
				acknowledgements: {},
				overview: event.overview,
				revision: state.revision + 1,
			};
		case "overview":
			return { ...state, overview: event.overview };
		case "member":
			return {
				...state,
				members: upsert(state.members, event.id, (known) => ({
					...known,
					name: event.name,
					authority: event.authority,
					lastSeen: event.lastSeen,
				})),
			};
		case "status":
			return {
				...state,
				members: upsert(state.members, event.id, (known) => ({ ...known, status: event.status })),
			};
		case "message":
			return {
				...state,
				messages: withMessage(state.messages, toMessage(event)),
				revision: state.revision + 1,
			};
		case "acknowledged": {
			const acknowledgements = { ...state.acknowledgements };
			for (const id of event.ids) {
				acknowledgements[id] = { ...acknowledgements[id], [event.id]: event.emoji };
			}
			return { ...state, acknowledgements, revision: state.revision + 1 };
		}
	}
}

/** The message an event carries: the event is the message plus its `type`. */
function toMessage(event: Message & { type: "message" }): Message {
	const { type: _type, ...message } = event;
	return message;
}

/** `members` with the one called `id` changed by `change`, or made if there is none yet. */
function upsert(
	members: readonly MemberView[],
	id: string,
	change: (known: MemberView) => MemberView,
): readonly MemberView[] {
	const at = members.findIndex((member) => member.id === id);
	if (at === -1) {
		return [...members, change({ id, name: null, authority: false, lastSeen: null, status: [] })];
	}
	return members.map((member, index) => (index === at ? change(member) : member));
}

/** A new message goes first; one already shown (it can come twice) is replaced where it is. */
function withMessage(messages: readonly Message[], message: Message): readonly Message[] {
	const at = messages.findIndex((known) => known.id === message.id);
	if (at !== -1) return messages.map((known, index) => (index === at ? message : known));
	return [message, ...messages].slice(0, MAX_MESSAGES);
}
