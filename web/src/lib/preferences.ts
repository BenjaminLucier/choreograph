import { type Accessor, createSignal, onSettled } from "solid-js";

/** Light, dark, or whatever the system says. */
export type ThemeChoice = "system" | "light" | "dark";

/** Times as "3 min ago" with the exact time on hover, or exact everywhere. */
export type TimeMode = "relative" | "exact";

/** Where `public/theme.js` reads the theme from, before the first paint. */
export const THEME_KEY = "theme";
export const TIMES_KEY = "times";

/** The parts of the page the preferences touch, so tests can give their own. */
export interface PreferenceEnvironment {
	storage: Pick<Storage, "getItem" | "setItem" | "removeItem"> | undefined;
	root: HTMLElement;
	/** Whether the system asks for dark. */
	prefersDark: MediaQueryList;
}

export function browserEnvironment(): PreferenceEnvironment {
	return {
		storage: storage(),
		root: document.documentElement,
		prefersDark: matchMedia("(prefers-color-scheme: dark)"),
	};
}

/** `localStorage`, or nothing when the browser blocks it. */
function storage(): Storage | undefined {
	try {
		return localStorage;
	} catch {
		return undefined;
	}
}

function read(env: PreferenceEnvironment, key: string): string | null {
	try {
		return env.storage?.getItem(key) ?? null;
	} catch {
		return null;
	}
}

function write(env: PreferenceEnvironment, key: string, value: string | null): void {
	try {
		if (value === null) env.storage?.removeItem(key);
		else env.storage?.setItem(key, value);
	} catch {
		// Storage full or blocked: the choice holds until the page closes.
	}
}

/** The stored theme choice; system when there is none. */
export function readTheme(env: PreferenceEnvironment): ThemeChoice {
	const stored = read(env, THEME_KEY);
	return stored === "light" || stored === "dark" ? stored : "system";
}

/** The stored time mode; relative when there is none. */
export function readTimes(env: PreferenceEnvironment): TimeMode {
	return read(env, TIMES_KEY) === "exact" ? "exact" : "relative";
}

/** Marks the page with the scheme in effect, as `public/theme.js` does before the first paint. */
export function applyTheme(env: PreferenceEnvironment, choice: ThemeChoice): void {
	const dark = choice === "dark" || (choice === "system" && env.prefersDark.matches);
	const { root } = env;
	root.classList.toggle("dark", dark);
	root.classList.toggle("light", !dark);
	root.style.colorScheme = dark ? "dark" : "light";
	root.dataset["theme"] = choice;
	for (const meta of document.querySelectorAll<HTMLMetaElement>('meta[name="theme-color"]')) {
		const page = getComputedStyle(root).getPropertyValue("--color-page").trim();
		if (page !== "") meta.content = page;
	}
}

export interface Preferences {
	theme: Accessor<ThemeChoice>;
	setTheme: (choice: ThemeChoice) => void;
	times: Accessor<TimeMode>;
	setTimes: (mode: TimeMode) => void;
}

/**
 * The operator's two choices, kept in the browser. Call it inside a component: it follows the
 * system's scheme while the choice is "system", and stops when the component goes.
 */
export function createPreferences(env: PreferenceEnvironment = browserEnvironment()): Preferences {
	const initial = readTheme(env);
	const [theme, setThemeSignal] = createSignal(initial);
	const [times, setTimesSignal] = createSignal(readTimes(env));
	applyTheme(env, initial);

	onSettled(() => {
		const follow = () => {
			if (theme() === "system") applyTheme(env, "system");
		};
		env.prefersDark.addEventListener("change", follow);
		return () => env.prefersDark.removeEventListener("change", follow);
	});

	return {
		theme,
		setTheme(choice) {
			setThemeSignal(choice);
			write(env, THEME_KEY, choice === "system" ? null : choice);
			applyTheme(env, choice);
		},
		times,
		setTimes(mode) {
			setTimesSignal(mode);
			write(env, TIMES_KEY, mode === "exact" ? mode : null);
		},
	};
}
