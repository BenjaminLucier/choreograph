// Setup for the browser tests (`vitest.browser.config.ts`): the app's styles, so the page is laid
// out as in the app, Temporal where the engine lacks it (as the app's entry loads it), and a clean
// body after each test.
import "~/styles.css";
import { afterEach } from "vitest";
import { commands } from "vitest/browser";
import { cleanup } from "./browser";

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

afterEach(cleanup);
