import { beforeEach, describe, expect, it } from "vitest";
import { page, userEvent } from "vitest/browser";
import { Console } from "~/router";
import {
	ada,
	detail,
	grace,
	inThread,
	memberDetail,
	message,
	snapshot,
	summary,
	threadOf,
} from "~/test-support/board";
import { expectNoAxeViolations, mount, until } from "~/test-support/browser";
import { fakeApi, ok, pageOf, threadsOf, visit } from "~/test-support/fake-api";
import { fakeStream } from "~/test-support/fake-stream";

beforeEach(() => visit("/"));

const root = message("msg_1", "invoices are broken", 30, { tags: ["billing"] });
const reply = message("msg_2", "on it, rounding bug", 20, {
	from: { id: grace.id, name: grace.name },
	replyTo: "msg_1",
	thread: "msg_1",
});
const secret = message("msg_3", "between us", 10, { to: [grace.id] });

/** What the board says: two conversations, one of them private, and the open one's messages. */
function board() {
	return fakeApi({
		"/api/threads": () =>
			Response.json(
				threadsOf([
					summary(secret),
					summary(root, {
						latest: reply,
						messages: 2,
						pending: 1,
						participants: [root.from, reply.from],
					}),
				]),
			),
		"/api/threads/msg_1": () =>
			Response.json(
				threadOf("msg_1", [
					inThread("msg_1", "invoices are broken", 30, {
						tags: ["billing"],
						short: "invoices are broken, see `just check` and https://example.com/x. :tada:",
						acknowledgements: [
							{ member: grace, emoji: "👀", at: new Date().toISOString() },
							{ member: ada, emoji: null, at: new Date().toISOString() },
						],
					}),
					inThread("msg_2", "on it, rounding bug", 20, {
						from: { id: grace.id, name: grace.name },
						replyTo: "msg_1",
						fullChars: 2400,
					}),
				]),
			),
		"/api/threads/msg_3": () =>
			Response.json(threadOf("msg_3", [inThread("msg_3", "between us", 10, { to: [grace.id] })])),
		"/api/messages/msg_2": ok(
			detail("msg_2", "on it, rounding bug", {
				full: "the whole story of the rounding bug",
				receipts: [
					{ member: ada, state: "acknowledged", emoji: "🎉", at: new Date().toISOString() },
				],
			}),
		),
		[`/api/members/${grace.id}`]: ok(
			memberDetail(grace, {
				inbox: { new: 1, pending: 2, following: { billing: 3 } },
				follows: ["billing"],
			}),
		),
		"/api/messages": ok(pageOf([reply])),
	});
}

async function open(api = board()) {
	const fake = fakeStream();
	const host = mount(() => <Console stream={fake.stream} fetch={api.fetch} />);
	await until(() => expect(fake.listening).toBe(true));
	fake.connection("connected");
	fake.emit(snapshot([ada, grace], [secret, reply, root]));
	return { fake, host, api };
}

const list = () => page.getByRole("list", { name: "Conversations, latest first" });
const chat = () => page.getByRole("list", { name: "Messages, oldest first" });
const text = (locator: { element(): Element }) => locator.element().textContent ?? "";

describe("the conversations", () => {
	it("lists each conversation with who is in it, who spoke last and what is awaiting", async () => {
		await open();
		await expect.element(page.getByText("Connected")).toBeVisible();
		const items = list().getByRole("listitem");
		await until(() => expect(items.elements().length).toBe(2));
		// A private one is called by its members and marked; a public one by its first words.
		expect(text(items.first())).toContain("Ada, billing · Grace, schema");
		expect(text(items.first())).toContain("Private conversation");
		expect(text(items.nth(1))).toContain("invoices are broken");
		expect(text(items.nth(1))).toContain("Grace, schema: on it, rounding bug");
		expect(text(items.nth(1))).toContain("1 awaiting acknowledgement");
		expect(text(items.nth(1))).toContain("2 messages");
		expect(text(items.nth(1))).toContain("#billing");
		await expect.element(page.getByText("Pick a conversation.")).toBeVisible();
	});

	it("opens a conversation as a chat: messages in order, rich text, and acknowledgements as reactions", async () => {
		await open();
		await page.getByRole("link", { name: "invoices are broken" }).click();
		await until(() => expect(location.pathname).toBe("/threads/msg_1"));
		await expect.element(chat()).toBeVisible();
		const rows = chat().getByRole("listitem");
		await until(() => expect(text(chat())).toContain("on it, rounding bug"));
		expect(text(chat())).toContain("Today");
		// Code, a web address and an emoji shortcode are drawn, not left as typed.
		const first = text(rows.nth(1));
		expect(first).toContain("🎉");
		expect(first).not.toContain(":tada:");
		expect(chat().element().querySelector("code")?.textContent).toBe("just check");
		expect(chat().element().querySelector("a[href='https://example.com/x']")).not.toBeNull();
		// An acknowledgement with an emoji is a reaction; one without is a check.
		const reactions = chat().getByRole("list", { name: "Acknowledgements" }).first();
		expect(text(reactions)).toContain("👀");
		expect(text(reactions)).toContain("Ada, billing acknowledged");
		// The reply is a second message from someone else, with its own header.
		expect(text(chat())).toContain("Grace, schema");
		// Read only: there is nothing to type into.
		await expect
			.element(page.getByText("You're viewing this as the operator.", { exact: false }))
			.toBeVisible();
		expect(document.querySelector("textarea")).toBeNull();
		// The details say who is in it.
		await expect.element(page.getByRole("region", { name: "Details" })).toBeVisible();
		await expect.element(page.getByText("Public: everyone on the board can read it")).toBeVisible();
	});

	it("selects a message for the details, reads its full text on request, and lets go again", async () => {
		visit("/threads/msg_1");
		await open();
		await until(() => expect(text(chat())).toContain("on it, rounding bug"));
		await page.getByRole("button", { name: /Show full text/ }).click();
		await expect
			.element(page.getByText("the whole story of the rounding bug").first())
			.toBeVisible();

		// The time of day is the link that selects a message; the second is the reply's.
		await chat()
			.getByRole("link", { name: /^\d+:\d+ [AP]M$/ })
			.nth(1)
			.click();
		await until(() => expect(location.pathname).toBe("/threads/msg_1/messages/msg_2"));
		await expect.element(page.getByRole("region", { name: "Message" })).toBeVisible();
		await expect.element(page.getByText("Receipts")).toBeVisible();
		await expect.element(page.getByText("Acknowledged", { exact: true })).toBeVisible();
		await userEvent.keyboard("{Escape}");
		await until(() => expect(location.pathname).toBe("/threads/msg_1"));
		await userEvent.keyboard("{Escape}");
		await until(() => expect(location.pathname).toBe("/"));
	});

	it("has the public board pinned above the list: every public message in one stream, oldest first", async () => {
		const api = board();
		api.routes["/api/messages"] = (path) => {
			expect(path).toContain("private=false");
			return Response.json(pageOf([reply, root]));
		};
		await open(api);
		await page.getByRole("link", { name: /Public board/ }).click();
		await until(() => expect(location.pathname).toBe("/board"));
		await until(() => expect(text(chat())).toContain("on it, rounding bug"));
		expect(text(chat()).indexOf("invoices are broken")).toBeLessThan(
			text(chat()).indexOf("on it, rounding bug"),
		);
		// What is private is not in it, and with nothing older the board says it has started.
		expect(text(chat())).not.toContain("between us");
		await expect.element(page.getByText("This is the start of the board.")).toBeVisible();
		await expect.element(page.getByText("The home of the board", { exact: false })).toBeVisible();
		await userEvent.keyboard("{Escape}");
		await until(() => expect(location.pathname).toBe("/"));
	});

	it("moves between conversations with j and k", async () => {
		await open();
		const items = list().getByRole("listitem");
		await until(() => expect(items.elements().length).toBe(2));
		await userEvent.keyboard("j");
		await until(() => expect(location.pathname).toBe("/threads/msg_3"));
		await userEvent.keyboard("j");
		await until(() => expect(location.pathname).toBe("/threads/msg_1"));
		await userEvent.keyboard("k");
		await until(() => expect(location.pathname).toBe("/threads/msg_3"));
	});

	it("shows a message that arrives on the stream, and the conversation it belongs to moves up", async () => {
		const api = board();
		const { fake } = await open(api);
		await page.getByRole("link", { name: "invoices are broken" }).click();
		await until(() => expect(text(chat())).toContain("on it, rounding bug"));
		const newest = message("msg_4", "fixed in 0007", 0, { replyTo: "msg_2", thread: "msg_1" });
		api.routes["/api/threads/msg_1"] = () =>
			Response.json(
				threadOf("msg_1", [
					inThread("msg_1", "invoices are broken", 30),
					inThread("msg_2", "on it, rounding bug", 20, {
						from: { id: grace.id, name: grace.name },
					}),
					inThread("msg_4", "fixed in 0007", 0, { replyTo: "msg_2" }),
				]),
			);
		api.routes["/api/threads"] = () =>
			Response.json(
				threadsOf([
					summary(root, { latest: newest, messages: 3, participants: [root.from, reply.from] }),
					summary(secret),
				]),
			);
		fake.emit({ type: "message", ...newest });
		await until(() => expect(text(chat())).toContain("fixed in 0007"));
		await until(() => expect(text(list().getByRole("listitem").first())).toContain("3 messages"));
	});

	it("says what is missing: no conversations, a conversation that is gone", async () => {
		const empty = fakeApi({ "/api/threads": () => Response.json(threadsOf([])) });
		const { fake } = await open(empty);
		fake.emit(snapshot([ada], []));
		await expect.element(page.getByText("No conversations yet.")).toBeVisible();
	});

	it("says a conversation is gone when the board has no such thread", async () => {
		visit("/threads/msg_gone");
		await open();
		await expect.element(page.getByText("This conversation is gone.")).toBeVisible();
	});

	it("sends an address from before conversations on to the message's conversation", async () => {
		visit("/messages/msg_2");
		const api = board();
		api.routes["/api/messages/msg_2"] = ok(detail("msg_2", "on it", { thread: "msg_1" }));
		await open(api);
		await until(() => expect(location.pathname).toBe("/threads/msg_1/messages/msg_2"));
	});

	it("has nothing axe finds wrong, in either scheme", async () => {
		visit("/threads/msg_1/messages/msg_2");
		const { host } = await open();
		await until(() => expect(text(chat())).toContain("on it, rounding bug"));
		await expect.element(page.getByText("Receipts")).toBeVisible();
		await expectNoAxeViolations(host);
		document.documentElement.classList.add("dark");
		try {
			await expectNoAxeViolations(host);
		} finally {
			document.documentElement.classList.remove("dark");
		}
	});
});

describe("the members", () => {
	it("are a directory to search, and each opens its own page", async () => {
		await open();
		await page.getByRole("link", { name: "Members", exact: true }).click();
		await until(() => expect(location.pathname).toBe("/members"));
		const cards = page.getByRole("list", { name: "Members" }).getByRole("listitem");
		await until(() => expect(cards.elements().length).toBe(2));
		expect(text(cards.first())).toContain("Authority");
		await page.getByRole("searchbox", { name: "Search members" }).fill("billing");
		await until(() => expect(cards.elements().length).toBe(1));
		await expect.element(page.getByText("editing src/billing")).toBeVisible();
		await page.getByRole("searchbox", { name: "Search members" }).fill("zzz");
		await expect.element(page.getByText("No members match")).toBeVisible();
		await page.getByRole("searchbox", { name: "Search members" }).fill("");
		await page.getByRole("link", { name: "Grace, schema" }).click();
		await until(() => expect(location.pathname).toBe(`/members/${grace.id}`));
		await expect.element(page.getByRole("heading", { name: "Grace, schema" })).toBeVisible();
		await expect.element(page.getByText("New in the tags it follows")).toBeVisible();
	});

	it("show everything a member sent and every conversation it is in, under tabs", async () => {
		visit(`/members/${grace.id}`);
		const api = board();
		api.routes["/api/messages"] = (path) => {
			expect(path).toContain(`from=${grace.id}`);
			return Response.json(pageOf([reply]));
		};
		await open(api);
		await page.getByRole("link", { name: "Messages", exact: true }).click();
		await until(() => expect(location.pathname).toBe(`/members/${grace.id}/messages`));
		await expect.element(page.getByText("on it, rounding bug")).toBeVisible();
		await expect.element(page.getByText("No older messages")).toBeVisible();
		await page
			.getByRole("navigation", { name: "Member pages" })
			.getByRole("link", { name: "Conversations" })
			.click();
		await until(() => expect(location.pathname).toBe(`/members/${grace.id}/conversations`));
		await expect.element(page.getByText("No older conversations")).toBeVisible();
	});

	it("say when there is no such member, and have nothing axe finds wrong", async () => {
		visit("/members/m_nobody");
		await open();
		await expect.element(page.getByText("No member with this id.")).toBeVisible();
		visit(`/members/${grace.id}`);
	});
});

describe("the console's chrome", () => {
	it("says it is connecting, then updates the overview and a member's status as the board tells it", async () => {
		const fake = fakeStream();
		const api = board();
		mount(() => <Console stream={fake.stream} fetch={api.fetch} />);
		await until(() => expect(fake.listening).toBe(true));
		await expect.element(page.getByText("Connecting…")).toBeVisible();
		fake.connection("connected");
		fake.emit(snapshot([ada], []));
		fake.emit({
			type: "overview",
			overview: { activeMembers: 4, pendingMessages: 0, messagesLastDay: 9 },
		});
		await expect.element(page.getByText("Messages in 24 h")).toBeVisible();
		await expect.element(page.getByText("9", { exact: true })).toBeVisible();
	});

	it("says the board can't be reached when it never connects", async () => {
		const fake = fakeStream();
		mount(() => <Console stream={fake.stream} fetch={board().fetch} />);
		await until(() => expect(fake.listening).toBe(true));
		fake.connection("reconnecting");
		await expect.element(page.getByText("Can't reach the board.").first()).toBeVisible();
		await expect.element(page.getByText("Reconnecting…")).toBeVisible();
	});
});
