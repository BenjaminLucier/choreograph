import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { page, userEvent } from "vitest/browser";
import type { Receipt, Thread } from "~/api/types.gen";
import { Console } from "~/router";
import { ada, detail, grace, message, snapshot } from "~/test-support/board";
import { expectNoAxeViolations, mount, until } from "~/test-support/browser";
import { fakeApi, notFound, ok, visit } from "~/test-support/fake-api";
import { fakeStream } from "~/test-support/fake-stream";

const startedAt = location.pathname + location.search;
beforeEach(() => visit("/"));
afterEach(() => visit(startedAt));

async function open(routes: Parameters<typeof fakeApi>[0] = {}) {
	const fake = fakeStream();
	const api = fakeApi(routes);
	const host = mount(() => <Console stream={fake.stream} fetch={api.fetch} />);
	await until(() => expect(fake.listening).toBe(true));
	fake.connection("connected");
	return { fake, api, host };
}

const inspector = () => page.getByRole("region", { name: "Message" });
const feedItem = (id: string) => document.querySelector(`[data-message="${id}"]`);

const receipt = (state: Receipt["state"], emoji?: string): Receipt => ({
	member: { id: grace.id, name: grace.name },
	state,
	at: Temporal.Now.instant().subtract({ minutes: 1 }).toString(),
	...(emoji ? { emoji } : {}),
});

describe("the message inspector", () => {
	it("opens the message a deep link names, with its full text as text and its receipts", async () => {
		visit("/messages/msg_1");
		const { fake } = await open({
			"/api/messages/msg_1": ok(
				detail("msg_1", "look at <i>this</i>", {
					full: "the <b>long</b> text\nsecond line",
					tags: ["billing"],
					to: [grace.id],
					replyTo: "msg_0",
					receipts: [receipt("acknowledged", "👀")],
				}),
			),
		});
		fake.emit(snapshot([ada, grace], [message("msg_1", "look at <i>this</i>")]));
		await expect
			.element(inspector().getByText("the <b>long</b> text", { exact: false }))
			.toBeVisible();
		const text = inspector().element().textContent ?? "";
		expect(text).toContain("second line");
		expect(inspector().element().querySelector("b, i")).toBeNull();
		expect(text).toContain("Ada, billing");
		expect(text).toContain("#billing");
		expect(text).toContain("Acknowledged");
		await expect.element(inspector().getByRole("img", { name: "Emoji 👀" })).toBeVisible();
		await expect
			.element(inspector().getByRole("link", { name: "msg_0" }))
			.toHaveAttribute("href", "/messages/msg_0");
		await expect
			.element(inspector().getByRole("link", { name: "View thread" }))
			.toHaveAttribute("href", "/threads/msg_1");
	});

	it("says when the message is gone, and when the board can't be asked", async () => {
		visit("/messages/msg_gone");
		await open({ "/api/messages/msg_gone": notFound("message_not_found") });
		await expect
			.element(page.getByText("This message is gone — retention may have removed it."))
			.toBeVisible();

		visit("/messages/msg_broken");
		await open({
			"/api/messages/msg_broken": () => new Response("oops", { status: 500 }),
		});
		await expect.element(page.getByText("Couldn't load the message.")).toBeVisible();
		await expect.element(page.getByRole("button", { name: "Try again" })).toBeVisible();
	});

	it("shows a new acknowledgement on an open message as the stream reports it", async () => {
		visit("/messages/msg_1");
		let current = detail("msg_1", "wait for it", { receipts: [receipt("delivered")] });
		const { fake, api } = await open({ "/api/messages/msg_1": () => Response.json(current) });
		fake.emit(snapshot([ada, grace], [message("msg_1", "wait for it")]));
		await expect.element(inspector().getByText("Delivered")).toBeVisible();

		current = { ...current, receipts: [receipt("acknowledged", "✅")] };
		fake.emit({ type: "acknowledged", id: grace.id, ids: ["msg_1"], emoji: "✅" });
		await expect.element(inspector().getByRole("img", { name: "Emoji ✅" })).toBeVisible();
		expect(api.asked.filter((path) => path === "/api/messages/msg_1").length).toBeGreaterThan(1);
	});

	it("opens the thread from a message, every message in order with its acknowledgements", async () => {
		visit("/messages/msg_1");
		const thread: Thread = {
			id: "msg_1",
			messages: [
				{ ...message("msg_1", "the root"), acknowledgements: [] },
				{
					...message("msg_2", "the answer", 1, { replyTo: "msg_1", thread: "msg_1" }),
					acknowledgements: [
						{
							member: { id: grace.id, name: grace.name },
							emoji: "🙌",
							at: new Date().toISOString(),
						},
					],
				},
			],
		};
		const { fake } = await open({
			"/api/messages/msg_1": ok(detail("msg_1", "the root")),
			"/api/threads/msg_1": ok(thread),
		});
		fake.emit(snapshot([ada, grace], [message("msg_1", "the root")]));
		await page.getByRole("link", { name: "View thread" }).click();
		await until(() => expect(location.pathname).toBe("/threads/msg_1"));
		const list = page.getByRole("list", { name: "Messages in the thread, oldest first" });
		await expect.element(list.getByText("the answer")).toBeVisible();
		const items = list.getByRole("listitem");
		expect(items.elements()[0]?.textContent).toContain("the root");
		expect(items.elements()[1]?.textContent).toContain("the answer");
		expect(items.elements()[1]?.textContent).toContain("🙌");
		// Each message opens in the message inspector.
		await list.getByRole("link", { name: "the answer" }).click();
		await until(() => expect(location.pathname).toBe("/messages/msg_2"));
	});

	it("has nothing axe finds wrong, in either scheme", async () => {
		visit("/messages/msg_1");
		const { fake, host } = await open({
			"/api/messages/msg_1": ok(
				detail("msg_1", "an inspected message", {
					full: "with a full text",
					tags: ["billing"],
					to: [grace.id],
					receipts: [receipt("replied", "👀")],
				}),
			),
		});
		fake.emit(snapshot([ada, grace], [message("msg_1", "an inspected message")]));
		await expect.element(inspector().getByText("with a full text")).toBeVisible();
		await expectNoAxeViolations(host);
		document.documentElement.classList.add("dark");
		try {
			await expectNoAxeViolations(host);
		} finally {
			document.documentElement.classList.remove("dark");
		}
	});
});

describe("the console's keys", () => {
	const three = () =>
		snapshot(
			[ada],
			[message("msg_3", "third", 1), message("msg_2", "second", 2), message("msg_1", "first", 3)],
		);
	const routes = {
		"/api/messages/msg_3": ok(detail("msg_3", "third")),
		"/api/messages/msg_2": ok(detail("msg_2", "second")),
	};

	it("moves through the feed with j and k, opens with Enter and closes with Escape", async () => {
		const { fake } = await open(routes);
		fake.emit(three());
		await expect.element(page.getByText("third")).toBeVisible();
		await userEvent.keyboard("j");
		await until(() => expect(feedItem("msg_3")?.hasAttribute("data-cursor")).toBe(true));
		await userEvent.keyboard("j");
		await until(() => expect(feedItem("msg_2")?.hasAttribute("data-cursor")).toBe(true));
		expect(feedItem("msg_3")?.hasAttribute("data-cursor")).toBe(false);
		await userEvent.keyboard("j");
		await userEvent.keyboard("k");
		await until(() => expect(feedItem("msg_2")?.hasAttribute("data-cursor")).toBe(true));
		expect(location.pathname).toBe("/");

		await userEvent.keyboard("{Enter}");
		await until(() => expect(location.pathname).toBe("/messages/msg_2"));
		await expect.element(inspector().getByText("second")).toBeVisible();
		await until(() => expect(feedItem("msg_2")?.hasAttribute("data-inspected")).toBe(true));

		await userEvent.keyboard("{Escape}");
		await until(() => expect(location.pathname).toBe("/"));
		await expect.element(page.getByText("Nothing selected.")).toBeVisible();
	});

	it("leaves the keys alone while typing in a field and with a modifier held", async () => {
		const fake = fakeStream();
		const api = fakeApi(routes);
		mount(() => (
			<>
				<input aria-label="Typing here" />
				<Console stream={fake.stream} fetch={api.fetch} />
			</>
		));
		await until(() => expect(fake.listening).toBe(true));
		fake.connection("connected");
		fake.emit(three());
		await expect.element(page.getByText("third")).toBeVisible();

		await page.getByLabelText("Typing here").click();
		await userEvent.keyboard("jk{Enter}");
		expect(document.querySelector("[data-cursor]")).toBeNull();
		expect(location.pathname).toBe("/");

		(document.activeElement as HTMLElement).blur();
		await userEvent.keyboard("{Control>}j{/Control}");
		expect(document.querySelector("[data-cursor]")).toBeNull();
	});

	it("opens a message when its text is clicked", async () => {
		const { fake } = await open(routes);
		fake.emit(three());
		await page.getByRole("link", { name: "second" }).click();
		await until(() => expect(location.pathname).toBe("/messages/msg_2"));
		await expect.element(inspector().getByText("second").first()).toBeVisible();
	});
});
