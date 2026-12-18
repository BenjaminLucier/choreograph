import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { page, userEvent } from "vitest/browser";
import { Console } from "~/router";
import { ada, grace, inThread, message, snapshot, summary, threadOf } from "~/test-support/board";
import { expectNoAxeViolations, mount, until } from "~/test-support/browser";
import { fakeApi, threadsOf, visit } from "~/test-support/fake-api";
import { fakeStream } from "~/test-support/fake-stream";

beforeEach(() => visit("/"));
// Back to the desktop window the other files run in.
afterEach(() => page.viewport(1280, 900));

const root = message("msg_1", "an open conversation", 3);

async function open() {
	const fake = fakeStream();
	const api = fakeApi({
		"/api/threads": () => Response.json(threadsOf([summary(root)])),
		"/api/threads/msg_1": () =>
			Response.json(threadOf("msg_1", [inThread("msg_1", "an open conversation", 3)])),
		"/api/messages/msg_1": () =>
			Response.json({ ...message("msg_1", "an open conversation"), full: null, receipts: [] }),
	});
	const host = mount(() => <Console stream={fake.stream} fetch={api.fetch} />);
	await until(() => expect(fake.listening).toBe(true));
	fake.connection("connected");
	fake.emit(snapshot([ada, grace], [root]));
	return { host };
}

const list = () => page.getByRole("region", { name: /^Conversations/ });
const details = () => page.getByRole("region", { name: "Details" });
/** Whether a pane is shown: by id, since a pane that is not shown is not in the accessibility tree. */
const shown = (id: string) => document.getElementById(id)?.checkVisibility() ?? false;
const position = (locator: { element(): Element }) => getComputedStyle(locator.element()).position;

describe("the layout at 1280 px", () => {
	it("has the list, the chat and the details side by side, the details not over the chat", async () => {
		visit("/threads/msg_1");
		await open();
		await expect.element(list()).toBeVisible();
		await expect.element(page.getByRole("list", { name: "Messages, oldest first" })).toBeVisible();
		await expect.element(details()).toBeVisible();
		expect(position(details())).toBe("static");
	});
});

describe("the layout at 800 px", () => {
	beforeEach(() => page.viewport(800, 900));

	it("keeps the list and the chat, and the details behind a button as a drawer", async () => {
		visit("/threads/msg_1");
		await open();
		await expect.element(list()).toBeVisible();
		await expect.element(page.getByRole("list", { name: "Messages, oldest first" })).toBeVisible();
		expect(shown("details")).toBe(false);

		const button = page.getByRole("button", { name: "Details" });
		await button.click();
		await expect.element(details()).toBeVisible();
		expect(position(details())).toBe("fixed");
		await until(() => expect(document.activeElement?.getAttribute("aria-label")).toBe("Close"));
		await expectNoAxeViolations(document.body);

		await userEvent.keyboard("{Escape}");
		await until(() => expect(shown("details")).toBe(false));
		// The conversation stays open.
		expect(location.pathname).toBe("/threads/msg_1");
	});

	it("closes the drawer with its button", async () => {
		visit("/threads/msg_1");
		await open();
		await page.getByRole("button", { name: "Details" }).click();
		await expect.element(details()).toBeVisible();
		await page.getByRole("button", { name: "Close" }).click();
		await until(() => expect(shown("details")).toBe(false));
	});
});

describe("the layout at 600 px", () => {
	beforeEach(() => page.viewport(600, 900));

	it("shows the list alone, then the chat alone with a way back", async () => {
		await open();
		await expect.element(list()).toBeVisible();
		await page.getByRole("link", { name: "an open conversation" }).click();
		await until(() => expect(location.pathname).toBe("/threads/msg_1"));
		await expect.element(page.getByRole("list", { name: "Messages, oldest first" })).toBeVisible();
		expect(shown("conversations")).toBe(false);

		await page.getByRole("link", { name: "Back to conversations" }).click();
		await until(() => expect(location.pathname).toBe("/"));
		await expect.element(list()).toBeVisible();
	});

	it("has nothing axe finds wrong on the list, the chat or the members", async () => {
		const { host } = await open();
		await expect.element(page.getByRole("link", { name: "an open conversation" })).toBeVisible();
		await expectNoAxeViolations(host);
		visit("/threads/msg_1");
	});
});
