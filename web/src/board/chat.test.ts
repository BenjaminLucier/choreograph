import { describe, expect, it } from "vitest";
import type { ThreadMessage } from "~/api/types.gen";
import { chatRows, reactionsOf } from "./chat";

const zone = "America/Denver";
// Thursday, Dec 17 2026, 3 pm in Denver.
const now = Temporal.Instant.from("2026-12-17T22:00:00Z");

const ada = { id: "m_aaaaaa", name: "Ada" };
const grace = { id: "m_bbbbbb", name: "Grace" };

function message(id: string, from: typeof ada, sentAt: string, extra: Partial<ThreadMessage> = {}) {
	return {
		id,
		from,
		short: `text ${id}`,
		tags: [],
		to: null,
		replyTo: null,
		thread: "msg_1",
		sentAt,
		acknowledgements: [],
		...extra,
	} satisfies ThreadMessage;
}

const rows = (messages: ThreadMessage[]) => chatRows(messages, now, zone);
const kinds = (list: ReturnType<typeof rows>) =>
	list.map((row) =>
		row.kind === "day" ? `day ${row.label}` : `${row.message.id}${row.run ? " run" : ""}`,
	);

describe("the chat", () => {
	it("puts a heading at each new day, in the viewer's zone", () => {
		expect(
			kinds(
				rows([
					message("a", ada, "2026-12-16T17:00:00Z"),
					message("b", grace, "2026-12-17T16:00:00Z"),
					// 03:00 UTC on the 18th is still the 17th in Denver.
					message("c", ada, "2026-12-18T03:00:00Z"),
				]),
			),
		).toEqual(["day Yesterday", "a", "day Today", "b", "c"]);
	});

	it("runs a message on from the one above when it is the same member, close in time", () => {
		expect(
			kinds(
				rows([
					message("a", ada, "2026-12-17T16:00:00Z"),
					message("b", ada, "2026-12-17T16:03:00Z"),
					message("c", ada, "2026-12-17T16:09:00Z"),
					message("d", grace, "2026-12-17T16:10:00Z"),
					message("e", ada, "2026-12-17T16:11:00Z"),
				]),
			),
		).toEqual(["day Today", "a", "b run", "c", "d", "e"]);
	});

	it("starts a day over, even for the same member a minute later", () => {
		const list = rows([
			message("a", ada, "2026-12-17T06:59:30Z"),
			message("b", ada, "2026-12-17T07:00:30Z"),
		]);
		expect(kinds(list)).toEqual(["day Yesterday", "a", "day Today", "b"]);
	});

	it("quotes what a message answers unless it is the message right above", () => {
		const a = message("a", ada, "2026-12-17T16:00:00Z");
		const b = message("b", grace, "2026-12-17T16:01:00Z", { replyTo: "a" });
		const c = message("c", ada, "2026-12-17T16:02:00Z", { replyTo: "a" });
		const d = message("d", ada, "2026-12-17T16:03:00Z", { replyTo: "gone" });
		const quotes = rows([a, b, c, d])
			.flatMap((row) => (row.kind === "message" ? [row] : []))
			.map((row) =>
				row.quote === null ? null : row.quote === "earlier" ? "earlier" : row.quote.id,
			);
		expect(quotes).toEqual([null, null, "a", "earlier"]);
		// A quote breaks a run: the reader needs to see who is answering.
		expect(
			rows([a, b, c, d]).flatMap((row) =>
				row.kind === "message" && row.run ? [row.message.id] : [],
			),
		).toEqual([]);
	});

	it("groups acknowledgements by emoji, keeping those with none together", () => {
		const given = message("a", ada, "2026-12-17T16:00:00Z", {
			acknowledgements: [
				{ member: grace, emoji: "👀", at: "2026-12-17T16:01:00Z" },
				{ member: ada, emoji: null, at: "2026-12-17T16:02:00Z" },
				{ member: { id: "m_cccccc", name: null }, emoji: "👀", at: "2026-12-17T16:03:00Z" },
			],
		});
		expect(reactionsOf(given)).toEqual([
			{ emoji: "👀", members: [grace, { id: "m_cccccc", name: null }] },
			{ emoji: null, members: [ada] },
		]);
	});
});
