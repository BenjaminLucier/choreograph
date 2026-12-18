import { describe, expect, it } from "vitest";
import { page } from "vitest/browser";
import { Console } from "~/router";
import { ada, grace, message, snapshot } from "~/test-support/board";
import { expectNoAxeViolations, mount, until } from "~/test-support/browser";
import { fakeStream } from "~/test-support/fake-stream";

async function open() {
	const fake = fakeStream();
	const host = mount(() => <Console stream={fake.stream} />);
	await until(() => expect(fake.listening).toBe(true));
	return { fake, host };
}

const members = () => page.getByRole("region", { name: /^Members/ });
/** What a locator's element says, once it is on the page. */
const text = (locator: { element(): Element }) => locator.element().textContent ?? "";
const feed = () => page.getByRole("list", { name: "Messages, newest first" });

describe("the console", () => {
	it("says what it is waiting for, then draws the members, the overview and the feed", async () => {
		const { fake } = await open();
		await expect.element(page.getByText("Connecting…")).toBeVisible();
		fake.connection("connected");
		fake.emit(
			snapshot(
				[ada, grace],
				[message("msg_2", "second, newer", 1), message("msg_1", "first, older", 5)],
			),
		);
		await expect.element(page.getByText("Connected")).toBeVisible();
		await expect.element(members().getByText("Ada, billing")).toBeVisible();
		await expect.element(page.getByText("Authority")).toBeVisible();
		await expect.element(page.getByText("editing src/billing")).toBeVisible();
		await expect.element(members().getByText("Grace, schema")).toBeVisible();
		await expect.element(page.getByText("Never seen").first()).toBeVisible();
		await expect.element(page.getByText("Awaiting acknowledgement").first()).toBeVisible();
		await expect.element(page.getByText("first, older")).toBeVisible();
		await expect.element(page.getByText("5 min ago")).toBeVisible();
	});

	it("shows a message that arrives on the stream at the top of the feed", async () => {
		const { fake } = await open();
		fake.connection("connected");
		fake.emit(snapshot([ada], [message("msg_1", "an older message", 5)]));
		await expect.element(page.getByText("an older message")).toBeVisible();

		fake.emit({
			type: "message",
			...message("msg_2", "a message that just arrived", 0, {
				tags: ["billing"],
				to: [grace.id],
				replyTo: "msg_1",
			}),
		});
		await expect.element(page.getByText("a message that just arrived")).toBeVisible();
		const items = feed().getByRole("listitem");
		await until(() => expect(text(items.first())).toContain("a message that just arrived"));
		// A private reply says so, and to whom, and what it answers.
		const newest = text(items.first());
		expect(newest).toContain("Private");
		expect(newest).toContain(grace.id);
		// The parent is on the board, so the reply says whose words it answers.
		expect(newest).toContain("Reply to Ada, billing: an older message");
		expect(newest).toContain("#billing");
		expect(text(items.nth(1))).toContain("an older message");
	});

	it("updates the overview and a member's status as the board tells it", async () => {
		const { fake } = await open();
		fake.connection("connected");
		fake.emit(snapshot([ada], []));
		fake.emit({ type: "status", id: ada.id, status: ["reviewing the plan"] });
		fake.emit({
			type: "overview",
			overview: { activeMembers: 4, pendingMessages: 0, messagesLastDay: 9 },
		});
		await expect.element(page.getByText("reviewing the plan")).toBeVisible();
		await expect.element(page.getByText("Messages in 24 h")).toBeVisible();
		await expect.element(page.getByText("9", { exact: true })).toBeVisible();
	});

	it("says there is nothing yet, and how to add members, before anyone has joined", async () => {
		const { fake } = await open();
		fake.connection("connected");
		fake.emit(snapshot([], [], { activeMembers: 0, pendingMessages: 0, messagesLastDay: 0 }));
		await expect.element(page.getByText("No members yet.")).toBeVisible();
		await expect.element(page.getByText("choreography member add")).toBeVisible();
		await expect.element(page.getByText("Nothing has been said yet.")).toBeVisible();
		await expect.element(page.getByText("Nothing selected.")).toBeVisible();
	});

	it("says the board can't be reached when it never connects, and keeps what it had when it drops", async () => {
		const { fake } = await open();
		fake.connection("reconnecting");
		await expect.element(page.getByText("Can't reach the board.").first()).toBeVisible();
		await expect.element(page.getByText("Reconnecting…")).toBeVisible();

		fake.connection("connected");
		fake.emit(snapshot([ada], [message("msg_1", "still here", 2)]));
		await expect.element(page.getByText("still here")).toBeVisible();
		fake.connection("reconnecting");
		await expect.element(page.getByText("Reconnecting…")).toBeVisible();
		await expect.element(page.getByText("still here")).toBeVisible();
	});

	it("has nothing axe finds wrong, in either scheme", async () => {
		const { fake, host } = await open();
		fake.connection("connected");
		fake.emit(
			snapshot(
				[ada, grace],
				[
					message("msg_1", "a public message", 4, { tags: ["billing"] }),
					message("msg_2", "a private reply", 2, { to: [grace.id], replyTo: "msg_1" }),
				],
			),
		);
		await expect.element(page.getByText("a public message")).toBeVisible();
		await expectNoAxeViolations(host);
		document.documentElement.classList.add("dark");
		try {
			await expectNoAxeViolations(host);
		} finally {
			document.documentElement.classList.remove("dark");
		}
	});
});
