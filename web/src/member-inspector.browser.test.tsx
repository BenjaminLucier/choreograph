import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { page } from "vitest/browser";
import type { MemberDetail } from "~/api/types.gen";
import { Console } from "~/router";
import { ada, detail, grace, memberDetail, message, snapshot } from "~/test-support/board";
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

const inspector = () => page.getByRole("region", { name: "Member" });

const graceDetail = (): MemberDetail =>
	memberDetail(grace, {
		follows: ["billing", "ops"],
		status: ["reading the schema"],
		inbox: { new: 1, pending: 2, following: { billing: 3 } },
		pending: [
			message("msg_9", "please review <b>this</b>", 1, { to: [grace.id] }),
			message("msg_8", "and this", 2),
		],
		sent: [message("msg_7", "my own note", 5, { from: { id: grace.id, name: grace.name } })],
	});

describe("the member inspector", () => {
	it("opens the member a deep link names, with its status, follows, inbox and messages", async () => {
		visit(`/members/${grace.id}`);
		const { fake } = await open({
			[`/api/members/${grace.id}`]: ok(graceDetail()),
			"/api/messages/msg_9": ok(detail("msg_9", "please review <b>this</b>")),
		});
		fake.emit(snapshot([ada, grace], []));
		await expect.element(inspector().getByText("reading the schema")).toBeVisible();
		const text = inspector().element().textContent ?? "";
		expect(text).toContain("Grace, schema");
		expect(text).toContain(grace.id);
		expect(text).toContain("#billing");
		expect(text).toContain("#ops");
		expect(text).toContain("Pending for it (2)");
		expect(text).toContain("not carried in any response yet");
		expect(text).toContain("#billing 3");
		// Text is text, never markup.
		expect(text).toContain("please review <b>this</b>");
		expect(inspector().element().querySelector("b")).toBeNull();
		const pending = inspector().getByRole("list", {
			name: "Messages pending for it, newest first",
		});
		expect(pending.getByRole("listitem").elements().length).toBe(2);
		await expect
			.element(inspector().getByRole("list", { name: "Messages it sent, newest first" }))
			.toBeVisible();
		await expect.element(inspector().getByText("Authority")).not.toBeInTheDocument();
	});

	it("opens a pending message in the message inspector", async () => {
		visit(`/members/${grace.id}`);
		const { fake } = await open({
			[`/api/members/${grace.id}`]: ok(graceDetail()),
			"/api/messages/msg_9": ok(detail("msg_9", "please review <b>this</b>", { full: "in full" })),
		});
		fake.emit(snapshot([ada, grace], []));
		await inspector().getByRole("link", { name: "please review <b>this</b>" }).click();
		await until(() => expect(location.pathname).toBe("/messages/msg_9"));
		await expect
			.element(page.getByRole("region", { name: "Message" }).getByText("in full"))
			.toBeVisible();
	});

	it("opens from the members pane, and from an author or a recipient in the feed", async () => {
		const { fake } = await open({
			[`/api/members/${ada.id}`]: ok(memberDetail(ada)),
			[`/api/members/${grace.id}`]: ok(graceDetail()),
		});
		fake.emit(snapshot([ada, grace], [message("msg_1", "hello", 1, { to: [grace.id] })]));
		await page.getByRole("link", { name: "Ada, billing" }).first().click();
		await until(() => expect(location.pathname).toBe(`/members/${ada.id}`));
		await expect
			.element(inspector().getByText("Nothing is waiting for this member."))
			.toBeVisible();

		const feed = page.getByRole("list", { name: "Messages, newest first" });
		await feed.getByRole("link", { name: "Grace, schema" }).click();
		await until(() => expect(location.pathname).toBe(`/members/${grace.id}`));
		await expect.element(inspector().getByText("reading the schema")).toBeVisible();

		await feed.getByRole("link", { name: "Ada, billing" }).click();
		await until(() => expect(location.pathname).toBe(`/members/${ada.id}`));
		// Opening a member from its card in the members pane marks it as the one inspected.
		await until(() =>
			expect(document.querySelector("[data-inspected] a[href^='/members/']")).not.toBeNull(),
		);
	});

	it("says when there is no such member, and when the board can't be asked", async () => {
		visit("/members/m_gone00");
		await open({ "/api/members/m_gone00": notFound("member_not_found") });
		await expect
			.element(page.getByText("No member with this id — it may have been removed."))
			.toBeVisible();

		visit("/members/m_broke0");
		await open({ "/api/members/m_broke0": () => new Response("oops", { status: 500 }) });
		await expect.element(page.getByText("Couldn't load the member.")).toBeVisible();
		await expect.element(page.getByRole("button", { name: "Try again" })).toBeVisible();
	});

	it("shows a new status as the stream reports it", async () => {
		visit(`/members/${grace.id}`);
		let current = memberDetail(grace, { status: [] });
		const { fake, api } = await open({
			[`/api/members/${grace.id}`]: () => Response.json(current),
		});
		fake.emit(snapshot([ada, grace], []));
		await expect.element(inspector().getByText("None")).toBeVisible();

		current = { ...current, status: ["migrating"] };
		fake.emit({ type: "status", id: grace.id, status: ["migrating"] });
		await expect.element(inspector().getByText("migrating")).toBeVisible();
		expect(api.asked.filter((path) => path === `/api/members/${grace.id}`).length).toBeGreaterThan(
			1,
		);
	});

	it("has nothing axe finds wrong, in either scheme", async () => {
		visit(`/members/${ada.id}`);
		const { fake, host } = await open({
			[`/api/members/${ada.id}`]: ok(
				memberDetail(ada, { ...graceDetail(), id: ada.id, name: ada.name, authority: true }),
			),
		});
		fake.emit(snapshot([ada, grace], [message("msg_1", "hello")]));
		await expect.element(inspector().getByText("reading the schema")).toBeVisible();
		await expectNoAxeViolations(host);
		document.documentElement.classList.add("dark");
		try {
			await expectNoAxeViolations(host);
		} finally {
			document.documentElement.classList.remove("dark");
		}
	});
});
