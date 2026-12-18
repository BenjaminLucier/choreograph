import { playwright } from "@vitest/browser-playwright";
import { defineConfig } from "vitest/config";
import { testerFrameReady } from "./tester-frame.ts";
import { appPlugins } from "./vite-plugins.ts";

/**
 * Every test that needs a page (`*.browser.test.{ts,tsx}`, `pnpm test:browser`): layers, focus,
 * storage and formatting differ between engines, so every test runs in Chromium, WebKit and
 * Firefox. Kept apart from `vitest.config.ts` so `pnpm test` stays node-only and fast. The app's
 * stylesheet is loaded by the setup file. `testerFrameReady` keeps a file's first click from
 * reaching the previous file's iframe.
 */
export default defineConfig({
	// its own Vite cache: a second run at once would otherwise rebuild the shared one under it and
	// detach the test frames
	cacheDir: "node_modules/.vite-browser",
	plugins: appPlugins(),
	resolve: { tsconfigPaths: true, conditions: ["development", "browser"] },
	// found late by Vite's scan, they reload a test run mid-way; listed so they are bundled up front
	optimizeDeps: { include: ["cva", "axe-core", "temporal-polyfill/global"] },
	test: {
		include: ["src/**/*.browser.test.{ts,tsx}"],
		setupFiles: ["./src/test-support/browser-setup.ts"],
		// Files and tests in a new order every run, so one that leans on another's leftovers (focus,
		// storage, a module's state) fails. `--sequence.seed <n>` repeats a failed run's seed.
		sequence: { shuffle: true },
		browser: {
			enabled: true,
			headless: true,
			// The node config's zone and locale, so a date reads the same in a page as in node.
			provider: playwright({
				contextOptions: { locale: "en-US", timezoneId: "America/Denver" },
			}),
			// A desktop window: three panes side by side. The responsive tests set their own.
			viewport: { width: 1280, height: 900 },
			screenshotFailures: false,
			commands: { testerFrameReady },
			instances: [{ browser: "chromium" }, { browser: "webkit" }, { browser: "firefox" }],
		},
	},
});
