import { describe, expect, it } from "vitest";
import type { Message, Thread, ThreadSummary } from "~/api/types.gen";
import { facesOf, factsOf, groupOf, previewOf, titleOf } from "./threads";

const names: Record<string, string> = { m_aaaaaa: "Ada", m_bbbbbb: "Grace", m_cccccc: "Lin" };
const nameOf = (id: string, fallback?: string | null) => names[id] ?? fallback ?? id;

const message = (id: string, from: string, extra: Partial<Message> = {}): Message => ({
	id,
	from: { id: from, name: names[from] ?? null },
	short: `text ${id}`,
	tags: [],
	to: null,
	replyTo: null,
	thread: "msg_1",
	sentAt: "2026-12-17T17:00:00Z",
	...extra,
});

function summary(
	first: Message,
	latest: Message,
	extra: Partial<ThreadSummary> = {},
): ThreadSummary {
	return {
		id: first.thread,
		first,
		latest,
		messages: 2,
		pending: 0,
		participants: [first.from, latest.from],
		tags: [],
		...extra,
	};
}

describe("a conversation in the list", () => {
	const root = message("msg_1", "m_aaaaaa", { short: "invoices\n  are   broken" });
	const reply = message("msg_2", "m_bbbbbb", { replyTo: "msg_1", short: "on it" });

	it("is called by its first words when public, on one line", () => {
		const thread = summary(root, reply);
		expect(titleOf(thread, nameOf)).toBe("invoices are broken");
		expect(previewOf(thread, nameOf)).toBe("Grace: on it");
		expect(groupOf(thread.first)).toBeNull();
		expect(facesOf(thread)).toEqual(["m_aaaaaa", "m_bbbbbb"]);
	});

	it("says only who posted a public conversation of one message", () => {
		const thread = summary(root, root, { messages: 1, participants: [root.from] });
		expect(previewOf(thread, nameOf)).toBe("Ada");
	});

	it("is called by who is in it when private, and shows the whole group even before they speak", () => {
		const secret = message("msg_1", "m_aaaaaa", { to: ["m_bbbbbb", "m_cccccc"] });
		const thread = summary(secret, secret, { messages: 1, participants: [secret.from] });
		expect(groupOf(secret)).toEqual(["m_aaaaaa", "m_bbbbbb", "m_cccccc"]);
		expect(titleOf(thread, nameOf)).toBe("Ada · Grace · Lin");
		expect(previewOf(thread, nameOf)).toBe("Ada: text msg_1");
		expect(facesOf(thread)).toEqual(["m_aaaaaa", "m_bbbbbb", "m_cccccc"]);
	});
});

describe("a thread's facts", () => {
	const acks: Thread["messages"][number]["acknowledgements"] = [];
	const threadMessage = (m: Message) => ({ ...m, acknowledgements: acks });

	it("count a private group's members whether or not they have written, and every tag once", () => {
		const first = message("msg_1", "m_aaaaaa", {
			to: ["m_bbbbbb", "m_cccccc"],
			tags: ["ops", "billing"],
		});
		const second = message("msg_2", "m_bbbbbb", {
			to: ["m_aaaaaa", "m_cccccc"],
			replyTo: "msg_1",
			tags: ["billing", "done"],
			sentAt: "2026-12-17T18:00:00Z",
		});
		const facts = factsOf({ id: "msg_1", messages: [threadMessage(first), threadMessage(second)] });
		expect(facts.group).toEqual(["m_aaaaaa", "m_bbbbbb", "m_cccccc"]);
		expect(facts.members.map((member) => member.id)).toEqual(["m_aaaaaa", "m_bbbbbb", "m_cccccc"]);
		expect(facts.members[0]?.name).toBe("Ada");
		expect(facts.tags).toEqual(["billing", "done", "ops"]);
		expect(facts.started).toBe("2026-12-17T17:00:00Z");
		expect(facts.latest).toBe("2026-12-17T18:00:00Z");
	});

	it("are the authors, in order, for a public thread", () => {
		const thread: Thread = {
			id: "msg_1",
			messages: [
				threadMessage(message("msg_1", "m_bbbbbb")),
				threadMessage(message("msg_2", "m_aaaaaa")),
				threadMessage(message("msg_3", "m_bbbbbb")),
			],
		};
		const facts = factsOf(thread);
		expect(facts.group).toBeNull();
		expect(facts.members.map((member) => member.id)).toEqual(["m_bbbbbb", "m_aaaaaa"]);
	});
});
