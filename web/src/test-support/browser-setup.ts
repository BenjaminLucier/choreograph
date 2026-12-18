// Setup for the browser tests (`vitest.browser.config.ts`): the app's styles, so the page is laid
// out as in the app, Temporal where the engine lacks it (as the app's entry loads it), and a clean
// body after each test.
import "~/styles.css";
import { afterAll, afterEach } from "vitest";
import { commands } from "vitest/browser";
import { cleanup } from "./browser";
import { visit } from "./fake-api";

declare module "vitest/browser" {
	interface BrowserCommands {
		/**
		 * Resolves once Playwright sends userEvent commands to this file's iframe (`tester-frame.ts`).
		 */
		testerFrameReady: () => Promise<void>;
	}
}

if (!("Temporal" in globalThis)) await import("temporal-polyfill/global");

// before any test sends a keyboard or click command, so it reaches this file's iframe
await commands.testerFrameReady();

// The address the file's page loaded at, put back once at the end: Vitest's own query is in it.
const startedAt = location.pathname + location.search + location.hash;
afterAll(() => visit(startedAt));
afterEach(cleanup);
