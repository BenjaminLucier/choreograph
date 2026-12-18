import { defineConfig } from "vitest/config";

/**
 * One time zone and locale for every run, the zone not UTC so a date that ignores it fails:
 * `Intl` and `toLocaleString` otherwise depend on the machine. ICU reads the locale once, at
 * process start, so the variables go in the environment the forked workers start with, and on this
 * process for the config itself.
 */
const env = { TZ: "America/Denver", LC_ALL: "en_US.UTF-8", LANG: "en_US.UTF-8" };
Object.assign(process.env, env);

/**
 * Logic (`*.test.ts`) in Node, against Solid's client build: the server build never revalidates,
 * and `externalConditions` carries the conditions to what Node itself resolves. Browser tests
 * (`*.browser.test.*`) run from `vitest.browser.config.ts`.
 */
export default defineConfig({
	resolve: { tsconfigPaths: true },
	ssr: {
		resolve: {
			conditions: ["browser", "development"],
			externalConditions: ["browser", "development"],
		},
	},
	test: {
		include: ["src/**/*.test.ts"],
		exclude: ["src/**/*.browser.test.*"],
		environment: "node",
		pool: "forks",
		env,
		// Files and tests in a new order every run, so one that needs another to run first fails.
		// `--sequence.seed <n>` repeats the seed a failed run printed.
		sequence: { shuffle: true },
	},
});
