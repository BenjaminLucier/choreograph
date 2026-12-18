// Beside the Vitest configs, which Node loads; the browser side is in the setup file
// (`src/test-support/browser-setup.ts`).
import type { BrowserCommand } from "vitest/node";

/** How long a file waits for Playwright to see its iframe before failing with a clear error. */
const timeoutMs = 10_000;

/**
 * A browser command for the setup file: returns once Playwright's `page.frame("vitest-iframe")`
 * is the calling file's own iframe.
 *
 * Vitest's Playwright provider sends every userEvent command (keyboard, click, ...) to the frame
 * it finds by that name, in Playwright's copy of the frame tree. That copy follows the browser's
 * through protocol events, so under load (a cold Vite cache, three engines at once) it lags. A
 * file whose first command comes soon after its iframe is created then gets the previous file's
 * iframe, already removed in the browser, and fails with "frame.evaluate: Frame was detached".
 */
export const testerFrameReady: BrowserCommand<[]> = async (context) => {
	const { page, testPath } = context;
	if (testPath === undefined) return;
	const own = () => {
		const frame = page.frame("vitest-iframe");
		if (!frame || frame.isDetached()) return false;
		return new URL(frame.url()).searchParams.get("iframeId") === testPath;
	};
	const deadline = performance.now() + timeoutMs;
	while (!own()) {
		if (performance.now() > deadline) {
			throw new Error(`Playwright did not see the iframe for ${testPath} within ${timeoutMs} ms`);
		}
		await new Promise((resolve) => setTimeout(resolve, 10));
	}
};
