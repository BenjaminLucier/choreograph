import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { page, userEvent } from "vitest/browser";
import { Console } from "~/router";
import { ada, detail, grace, message, snapshot } from "~/test-support/board";
import { expectNoAxeViolations, mount, until } from "~/test-support/browser";
import { fakeApi, ok, visit } from "~/test-support/fake-api";
import { fakeStream } from "~/test-support/fake-stream";

beforeEach(() => visit("/"));
// Back to the desktop window the other files run in.
afterEach(() => page.viewport(1280, 900));

async function open() {
	const fake = fakeStream();
	const api = fakeApi({ "/api/messages/msg_1": ok(detail("msg_1", "an inspected message")) });
	const host = mount(() => <Console stream={fake.stream} fetch={api.fetch} />);
	await until(() => expect(fake.listening).toBe(true));
	fake.connection("connected");
	fake.emit(snapshot([ada, grace], [message("msg_1", "an inspected message")]));
	await expect.element(page.getByRole("link", { name: "an inspected message" })).toBeVisible();
	return { host };
}

const members = () => page.getByRole("region", { name: /^Members/ });
const inspector = () => page.getByRole("region", { name: "Message" });
const shown = (id: string) =>
	getComputedStyle(document.getElementById(id) as HTMLElement).display !== "none";
const position = (locator: { element(): Element }) => getComputedStyle(locator.element()).position;

describe("the layout at 1280 px", () => {
	it("has the inspector beside the feed, not over it", async () => {
		visit("/messages/msg_1");
		await open();
		await expect.element(inspector()).toBeVisible();
		expect(position(inspector())).toBe("static");
		await expect.element(members()).toBeVisible();
	});
});

describe("the layout at 800 px", () => {
	beforeEach(() => page.viewport(800, 900));

	it("keeps the members and the feed, and shows nothing for an empty inspector", async () => {
		await open();
		await expect.element(members()).toBeVisible();
		expect(page.getByText("Nothing selected.").element().checkVisibility()).toBe(false);
	});

	it("opens the inspector as a drawer that takes focus, closes with Escape and gives focus back", async () => {
		await open();
		const link = page.getByRole("link", { name: "an inspected message" });
		// Safari doesn't focus a link when it is clicked: there is no focus to give back there.
		let focusedByClick = false;
		link.element().addEventListener("focus", () => {
			focusedByClick = true;
		});
		await link.click();
		await until(() => expect(location.pathname).toBe("/messages/msg_1"));
		await expect.element(inspector()).toBeVisible();
		expect(position(inspector())).toBe("fixed");
		await until(() => expect(document.activeElement?.getAttribute("aria-label")).toBe("Close"));

		await userEvent.keyboard("{Escape}");
		await until(() => expect(location.pathname).toBe("/"));
		if (focusedByClick) await until(() => expect(document.activeElement).toBe(link.element()));
	});

	it("closes with its button, and has nothing axe finds wrong while open", async () => {
		visit("/messages/msg_1");
		const { host } = await open();
		await expect.element(inspector()).toBeVisible();
		await expectNoAxeViolations(host);
		await page.getByRole("link", { name: "Close" }).click();
		await until(() => expect(location.pathname).toBe("/"));
	});
});

describe("the layout at 600 px", () => {
	beforeEach(() => page.viewport(600, 900));

	it("keeps the members behind a button, and closes them again with Escape", async () => {
		await open();
		expect(shown("members-pane")).toBe(false);
		const toggle = page.getByRole("button", { name: "Members" });
		await expect.element(toggle).toHaveAttribute("aria-expanded", "false");

		await toggle.click();
		await expect.element(toggle).toHaveAttribute("aria-expanded", "true");
		await expect.element(members()).toBeVisible();
		await userEvent.keyboard("{Escape}");
		await until(() => expect(shown("members-pane")).toBe(false));
	});

	it("shows a member's inspector and closes the members when one is chosen", async () => {
		const fake = fakeStream();
		const api = fakeApi({
			[`/api/members/${grace.id}`]: ok({
				...grace,
				follows: [],
				inbox: { new: 0, pending: 0, following: {} },
				pending: [],
				sent: [],
			}),
		});
		mount(() => <Console stream={fake.stream} fetch={api.fetch} />);
		await until(() => expect(fake.listening).toBe(true));
		fake.connection("connected");
		fake.emit(snapshot([ada, grace], []));
		await page.getByRole("button", { name: "Members" }).click();
		await page.getByRole("link", { name: "Grace, schema" }).click();
		await until(() => expect(location.pathname).toBe(`/members/${grace.id}`));
		await expect.element(page.getByRole("region", { name: "Member" })).toBeVisible();
		await until(() => expect(shown("members-pane")).toBe(false));
	});
});
