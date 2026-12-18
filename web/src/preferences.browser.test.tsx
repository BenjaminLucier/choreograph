import { afterEach, describe, expect, it } from "vitest";
import { page, userEvent } from "vitest/browser";
import { Console } from "~/router";
import { ada, message, snapshot, summary } from "~/test-support/board";
import { cleanup, mount, until } from "~/test-support/browser";
import { fakeApi, threadsOf } from "~/test-support/fake-api";
import { fakeStream } from "~/test-support/fake-stream";
import themeScript from "../public/theme.js?raw";

afterEach(() => {
	localStorage.clear();
	const root = document.documentElement;
	root.classList.remove("dark", "light");
	root.removeAttribute("style");
	delete root.dataset["theme"];
});

/** The console as a fresh page load makes it: mounted anew, reading what the browser kept. */
async function load() {
	const fake = fakeStream();
	const api = fakeApi({
		"/api/threads": () =>
			Response.json(threadsOf([summary(message("msg_1", "a message from three minutes ago", 3))])),
	});
	mount(() => <Console stream={fake.stream} fetch={api.fetch} />);
	await until(() => expect(fake.listening).toBe(true));
	fake.connection("connected");
	fake.emit(snapshot([ada], [message("msg_1", "a message from three minutes ago", 3)]));
	await expect.element(page.getByText("a message from three minutes ago")).toBeVisible();
}

/** Opens the gear's popover, where both switches live. */
async function openSettings() {
	await userEvent.click(page.getByRole("button", { name: "Settings" }));
	await expect.element(page.getByRole("dialog", { name: "Settings" })).toBeVisible();
}

const dark = () => document.documentElement.classList.contains("dark");

describe("the colour switch", () => {
	it("keeps the choice across a reload, and system follows the browser again", async () => {
		await load();
		await openSettings();
		await expect.element(page.getByRole("radio", { name: "System" })).toBeChecked();

		await userEvent.click(page.getByText("Dark", { exact: true }));
		await until(() => expect(dark()).toBe(true));
		expect(localStorage.getItem("theme")).toBe("dark");
		expect(document.documentElement.dataset["theme"]).toBe("dark");

		cleanup();
		await load();
		await openSettings();
		await expect.element(page.getByRole("radio", { name: "Dark" })).toBeChecked();
		expect(dark()).toBe(true);

		await userEvent.click(page.getByText("Light", { exact: true }));
		await until(() => expect(dark()).toBe(false));
		expect(localStorage.getItem("theme")).toBe("light");
		expect(document.documentElement.classList.contains("light")).toBe(true);
		cleanup();
		await load();
		await openSettings();
		await expect.element(page.getByRole("radio", { name: "Light" })).toBeChecked();

		await userEvent.click(page.getByText("System", { exact: true }));
		await until(() => expect(localStorage.getItem("theme")).toBeNull());
		expect(document.documentElement.dataset["theme"]).toBe("system");
	});

	it("is applied before the first paint by the theme script, from the same key", () => {
		localStorage.setItem("theme", "dark");
		new Function(themeScript)();
		expect(dark()).toBe(true);
		expect(document.documentElement.style.colorScheme).toBe("dark");
		localStorage.setItem("theme", "light");
		new Function(themeScript)();
		expect(dark()).toBe(false);
		expect(document.documentElement.style.colorScheme).toBe("light");
		localStorage.removeItem("theme");
		new Function(themeScript)();
		expect(document.documentElement.dataset["theme"]).toBe("system");
	});
});

describe("the exact-time switch", () => {
	it("shows exact times everywhere and keeps the choice across a reload", async () => {
		await load();
		await expect.element(page.getByText("3 min ago")).toBeVisible();

		await openSettings();
		await userEvent.click(page.getByText("Exact times", { exact: true }));
		await expect.element(page.getByLabelText("Exact times")).toBeChecked();
		await expect.element(page.getByText("3 min ago")).not.toBeInTheDocument();
		await expect.element(page.getByText(/20\d\d\D+\d+:\d\d:\d\d/)).toBeVisible();
		expect(localStorage.getItem("times")).toBe("exact");

		cleanup();
		await load();
		await openSettings();
		await expect.element(page.getByLabelText("Exact times")).toBeChecked();
		await expect.element(page.getByText("3 min ago")).not.toBeInTheDocument();

		await userEvent.click(page.getByText("Exact times", { exact: true }));
		await expect.element(page.getByText("3 min ago")).toBeVisible();
		expect(localStorage.getItem("times")).toBeNull();
	});
});
