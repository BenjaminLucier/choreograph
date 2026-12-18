import { beforeEach, describe, expect, it, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import type { Message } from "~/api/types.gen";
import { Console } from "~/router";
import { ada, grace, message, snapshot } from "~/test-support/board";
import { expectNoAxeViolations, mount, until } from "~/test-support/browser";
import { fakeApi, ok, pageOf, visit } from "~/test-support/fake-api";
import { fakeStream } from "~/test-support/fake-stream";

beforeEach(() => visit("/"));

async function open(routes: Parameters<typeof fakeApi>[0] = {}, messages: Message[] = []) {
	const fake = fakeStream();
	const api = fakeApi(routes);
	const host = mount(() => <Console stream={fake.stream} fetch={api.fetch} />);
	await until(() => expect(fake.listening).toBe(true));
	fake.connection("connected");
	fake.emit(snapshot([ada, grace], messages));
	return { fake, api, host };
}

const feed = () => page.getByRole("list", { name: "Messages, newest first" });
const search = () => page.getByRole("searchbox", { name: "Search messages" });
const tag = () => page.getByRole("combobox", { name: "Tag" });
const text = (locator: { element(): Element }) => locator.element().textContent ?? "";
const asked = (api: { asked: string[] }) =>
	api.asked.filter((path) => path.startsWith("/api/messages?"));
/** `count` messages, newest first, numbered down from `from`. */
const many = (from: number, count: number): Message[] =>
	Array.from({ length: count }, (_, n) =>
		message(`msg_${from - n}`, `message number ${from - n}`, from - n, { tags: ["billing"] }),
	);

describe("filters in the address", () => {
	it("narrows the feed to what the board answers, and fills the bar from the address", async () => {
		visit("/?tag=billing&from=m_bbbbbb&private=false&pending=true&q=invoice");
		const { api } = await open(
			{ "/api/messages": ok(pageOf([message("msg_9", "the invoice was fixed", 2)])) },
			[message("msg_1", "unrelated and unfiltered", 1)],
		);
		await expect.element(page.getByText("the invoice was fixed")).toBeVisible();
		await expect.element(page.getByText("unrelated and unfiltered")).not.toBeInTheDocument();
		expect(asked(api)).toEqual([
			"/api/messages?tag=billing&from=m_bbbbbb&private=false&pending=true&q=invoice&limit=50",
		]);
		await expect.element(search()).toHaveValue("invoice");
		await expect.element(tag()).toHaveValue("billing");
		await expect.element(page.getByRole("combobox", { name: "Author" })).toHaveValue("m_bbbbbb");
		await expect.element(page.getByRole("combobox", { name: "Visibility" })).toHaveValue("public");
		await expect
			.element(page.getByRole("checkbox", { name: "Awaiting acknowledgement" }))
			.toBeChecked();
		await expect.element(page.getByRole("button", { name: "Clear filters" })).toBeVisible();
	});

	it("keeps the filters in the link to a message, and in closing it", async () => {
		visit("/?tag=billing");
		await open({
			"/api/messages": ok(pageOf([message("msg_9", "a billing note", 2, { tags: ["billing"] })])),
			"/api/messages/msg_9": ok({
				...message("msg_9", "a billing note"),
				full: null,
				receipts: [],
			}),
		});
		await page.getByRole("link", { name: "a billing note" }).click();
		await until(() =>
			expect(location.pathname + location.search).toBe("/messages/msg_9?tag=billing"),
		);
		await page.getByRole("link", { name: "Close" }).click();
		await until(() => expect(location.pathname + location.search).toBe("/?tag=billing"));
	});

	it("writes the address once for a search, however it was typed, and not at all when unchanged", async () => {
		await open({ "/api/messages": ok(pageOf([])) }, [message("msg_1", "hello")]);
		const replace = vi.spyOn(history, "replaceState");
		const push = vi.spyOn(history, "pushState");
		try {
			await userEvent.type(search(), "late");
			await until(() => expect(location.search).toBe("?q=late"));
			await expect.element(search()).toHaveValue("late");
			await new Promise((resolve) => setTimeout(resolve, 400));
			expect(replace).toHaveBeenCalledTimes(1);
			expect(push).not.toHaveBeenCalled();
			replace.mockClear();
			// The same words again are no change: nothing is written.
			await userEvent.fill(search(), "late");
			await userEvent.keyboard("{Enter}");
			await new Promise((resolve) => setTimeout(resolve, 400));
			expect(replace).not.toHaveBeenCalled();
			expect(push).not.toHaveBeenCalled();
		} finally {
			replace.mockRestore();
			push.mockRestore();
		}
	});

	it("puts the words typed in the address, and clears them with Escape", async () => {
		const { api } = await open({ "/api/messages": ok(pageOf([])) }, [message("msg_1", "hello")]);
		await userEvent.fill(search(), "late invoice");
		await until(() => expect(location.search).toBe("?q=late+invoice"));
		await until(() => expect(asked(api)).toContain("/api/messages?q=late+invoice&limit=50"));
		// What was typed isn't written over by the address coming back.
		await expect.element(search()).toHaveValue("late invoice");
		await userEvent.keyboard("{Escape}");
		await until(() => expect(location.search).toBe(""));
		await expect.element(search()).toHaveValue("");
		await expect.element(search()).toHaveFocus();
		await userEvent.keyboard("{Escape}");
		await expect.element(search()).not.toHaveFocus();
	});

	it("follows the address when it changes from elsewhere, the back button included", async () => {
		// An entry of this test's own to go back to: in WebKit the entry before it can be the test
		// runner's, whose address carries its own query.
		history.pushState(null, "", "/");
		await open({ "/api/messages": ok(pageOf([])) }, [message("msg_1", "hello")]);
		await userEvent.selectOptions(page.getByRole("combobox", { name: "Visibility" }), "private");
		await until(() => expect(location.search).toBe("?private=true"));
		await userEvent.fill(tag(), "ops");
		await userEvent.keyboard("{Enter}");
		await until(() => expect(location.search).toBe("?tag=ops&private=true"));
		history.back();
		await until(() => expect(location.search).toBe("?private=true"));
		await expect.element(tag()).toHaveValue("");
		history.back();
		// What the app owns: no filter in the address, and the controls say so.
		await expect.element(page.getByRole("combobox", { name: "Visibility" })).toHaveValue("all");
		const params = new URLSearchParams(location.search);
		expect(["tag", "from", "private", "pending", "q"].some((name) => params.has(name))).toBe(false);
		expect(location.pathname).toBe("/");
	});

	it("says nothing matches, and clears the filters from there", async () => {
		visit("/?tag=nothing");
		await open({ "/api/messages": ok(pageOf([])) }, [message("msg_1", "still on the board")]);
		await expect.element(page.getByText("No messages match these filters")).toBeVisible();
		await page.getByRole("button", { name: "Clear filters" }).first().click();
		await until(() => expect(location.search).toBe(""));
		await expect.element(page.getByText("still on the board")).toBeVisible();
		await expect.element(page.getByText("No messages match these filters")).not.toBeInTheDocument();
	});

	it("says it couldn't load, and asks again", async () => {
		visit("/?q=x");
		let fail = true;
		await open(
			{
				"/api/messages": () =>
					fail
						? new Response("oops", { status: 500 })
						: Response.json(pageOf([message("msg_9", "found it")])),
			},
			[],
		);
		await expect.element(page.getByText("Couldn't load messages.")).toBeVisible();
		fail = false;
		await page.getByRole("button", { name: "Try again" }).click();
		await expect.element(page.getByText("found it")).toBeVisible();
	});

	it("shows an invalid-parameter problem as what the board said", async () => {
		visit("/?q=x");
		await open(
			{
				"/api/messages": () =>
					new Response(
						JSON.stringify({
							type: "/problems/invalid_parameter",
							title: "Invalid query parameter",
							status: 422,
							detail: "q: too long",
							code: "invalid_parameter",
							parameter: "q",
						}),
						{ status: 422, headers: { "content-type": "application/problem+json" } },
					),
			},
			[],
		);
		await expect.element(page.getByText(/q: too long/)).toBeVisible();
	});
});

describe("messages that arrive under a filter", () => {
	it("adds those that match the tag at the top, and leaves out the rest", async () => {
		visit("/?tag=billing");
		const { fake } = await open(
			{
				"/api/messages": ok(pageOf([message("msg_5", "from the board", 5, { tags: ["billing"] })])),
			},
			[],
		);
		await expect.element(page.getByText("from the board")).toBeVisible();
		fake.emit({ type: "message", ...message("msg_6", "billing, live", 0, { tags: ["billing"] }) });
		fake.emit({ type: "message", ...message("msg_7", "ops, live", 0, { tags: ["ops"] }) });
		await expect.element(page.getByText("billing, live")).toBeVisible();
		await expect.element(page.getByText("ops, live")).not.toBeInTheDocument();
		const items = feed().getByRole("listitem");
		expect(text(items.first())).toContain("billing, live");
		expect(text(items.nth(1))).toContain("from the board");
	});

	it("counts those it can't judge, and takes them in when asked", async () => {
		visit("/?q=invoice");
		let answer = pageOf([message("msg_5", "an invoice", 5)]);
		const { fake, api } = await open({ "/api/messages": () => Response.json(answer) }, []);
		await expect.element(page.getByText("an invoice")).toBeVisible();
		fake.emit({ type: "message", ...message("msg_6", "maybe an invoice, maybe not", 0) });
		const refresh = page.getByRole("button", { name: "1 new message — refresh" });
		await expect.element(refresh).toBeVisible();
		await expect.element(page.getByText("maybe an invoice, maybe not")).not.toBeInTheDocument();
		answer = pageOf([message("msg_6", "maybe an invoice, maybe not", 0), ...answer.items]);
		await refresh.click();
		await expect.element(page.getByText("maybe an invoice, maybe not")).toBeVisible();
		await expect.element(refresh).not.toBeInTheDocument();
		expect(asked(api)).toHaveLength(2);
	});

	it("moves the cursor over what the feed shows", async () => {
		visit("/?tag=billing");
		await open({ "/api/messages": ok(pageOf(many(9, 3))) }, [message("msg_1", "not shown", 1)]);
		await expect.element(page.getByText("message number 9")).toBeVisible();
		await userEvent.keyboard("j");
		await until(() =>
			expect(document.querySelector("[data-cursor]")?.textContent).toContain("number 9"),
		);
		await userEvent.keyboard("jj");
		await until(() =>
			expect(document.querySelector("[data-cursor]")?.textContent).toContain("number 7"),
		);
	});
});

describe("scrolling back", () => {
	it("loads the next page when the end of the feed comes into view, back to the oldest", async () => {
		visit("/?tag=billing");
		const { api } = await open(
			{
				"/api/messages": (path) =>
					Response.json(
						path.includes("cursor=c2")
							? pageOf(many(10, 5))
							: path.includes("cursor=c1")
								? pageOf(many(30, 20), "c2")
								: pageOf(many(80, 50), "c1"),
					),
			},
			[],
		);
		await expect.element(page.getByText("message number 80")).toBeVisible();
		// One page until the end is reached.
		expect(asked(api)).toHaveLength(1);
		const end = () => document.querySelector("[data-feed-end]");
		await until(() => expect(end()).not.toBeNull());
		end()?.scrollIntoView();
		await until(() => expect(asked(api)).toHaveLength(2));
		expect(asked(api)[1]).toBe("/api/messages?tag=billing&cursor=c1&limit=50");
		await expect.element(page.getByText("message number 30")).toBeVisible();
		await until(() => end()?.scrollIntoView());
		await expect.element(page.getByText("No older messages")).toBeVisible();
		expect(feed().getByRole("listitem").elements()).toHaveLength(50 + 20 + 5);
		// Listed once each.
		const ids = Array.from(document.querySelectorAll("[data-message]")).map((el) =>
			el.getAttribute("data-message"),
		);
		expect(new Set(ids).size).toBe(ids.length);
	});

	it("goes past the live snapshot when there is more than it holds", async () => {
		const { api } = await open(
			{
				"/api/messages": (path) =>
					Response.json(
						path.includes("cursor=c1") ? pageOf(many(40, 40)) : pageOf(many(240, 200), "c1"),
					),
			},
			many(240, 200),
		);
		await expect.element(page.getByText("message number 240")).toBeVisible();
		const end = () => document.querySelector("[data-feed-end]");
		await until(() => end()?.scrollIntoView());
		await until(() => expect(asked(api).length).toBeGreaterThanOrEqual(1));
		expect(asked(api)[0]).toBe("/api/messages?limit=200");
		await until(() => end()?.scrollIntoView());
		await until(() => expect(asked(api)).toContain("/api/messages?cursor=c1&limit=50"));
		await until(() => end()?.scrollIntoView());
		await expect.element(page.getByText("No older messages")).toBeVisible();
		expect(feed().getByRole("listitem").elements()).toHaveLength(240);
	});

	it("says there are no older messages when the snapshot is everything", async () => {
		const { api } = await open({}, [message("msg_1", "all there is")]);
		await expect.element(page.getByText("No older messages")).toBeVisible();
		expect(asked(api)).toEqual([]);
	});
});

describe("the search key", () => {
	it("focuses the search box, and is an ordinary key while typing elsewhere", async () => {
		await open({}, [message("msg_1", "hello")]);
		await expect.element(page.getByText("hello")).toBeVisible();
		await userEvent.keyboard("/");
		await expect.element(search()).toHaveFocus();
		await expect.element(search()).toHaveValue("");
		await userEvent.keyboard("a/b");
		await expect.element(search()).toHaveValue("a/b");

		await userEvent.click(tag());
		await userEvent.keyboard("/x");
		await expect.element(tag()).toHaveFocus();
		await expect.element(tag()).toHaveValue("/x");
	});
});

describe("the filter bar", () => {
	it("has nothing axe finds wrong, in either scheme", async () => {
		visit("/?tag=billing&q=invoice");
		const { host } = await open({ "/api/messages": ok(pageOf(many(5, 3), "c1")) }, []);
		await expect.element(page.getByRole("link", { name: "message number 5" })).toBeVisible();
		await expectNoAxeViolations(host);
		document.documentElement.classList.add("dark");
		try {
			await expectNoAxeViolations(host);
		} finally {
			document.documentElement.classList.remove("dark");
		}
	});
});
