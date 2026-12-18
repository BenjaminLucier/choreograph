import type { JSX } from "@solidjs/web";
import { render } from "@solidjs/web";
import axe from "axe-core";
import { flush } from "solid-js";
import { expect } from "vitest";

/**
 * Helpers for the browser-mode component tests (`*.browser.test.tsx`): mount a component, wait
 * for a condition, and check a subtree with axe-core.
 */

const mounted: (() => void)[] = [];

/** Renders `ui` into a fresh element on the body; removed after the test. */
export function mount(ui: () => JSX.Element): HTMLElement {
	const host = document.createElement("div");
	document.body.append(host);
	const dispose = render(ui, host);
	flush();
	mounted.push(() => {
		dispose();
		host.remove();
	});
	return host;
}

/** Disposes everything `mount` rendered and clears focus. */
export function cleanup(): void {
	for (const dispose of mounted.splice(0)) dispose();
	(document.activeElement as HTMLElement | null)?.blur?.();
}

/** Polls `check` until it stops throwing (or fails after `timeout`), flushing Solid each time. */
export async function until(check: () => void, timeout = 2000): Promise<void> {
	const start = performance.now();
	for (;;) {
		flush();
		try {
			check();
			return;
		} catch (error) {
			if (performance.now() - start > timeout) throw error;
			await new Promise((resolve) => requestAnimationFrame(resolve));
		}
	}
}

/** Fails with the WCAG A/AA violations axe finds under `root` (the whole body by default). */
export async function expectNoAxeViolations(root: Element = document.body): Promise<void> {
	// an enter animation still running reads as low contrast
	await Promise.allSettled(document.getAnimations().map((a) => a.finished));
	const result = await axe.run(root, {
		runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] },
	});
	expect(
		result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join(" | ")}`),
	).toEqual([]);
}
