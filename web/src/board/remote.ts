import { type Accessor, createEffect, createSignal, onCleanup } from "solid-js";
import { ApiError } from "~/api/client";

/** Something the board is asked for by id: a thread, a member. */
export interface Remote<T> {
	/** What the board last said; kept while it is asked again, so the page doesn't blink. */
	data: Accessor<T | undefined>;
	/** Waiting for the first answer for this id. */
	loading: Accessor<boolean>;
	/** The first answer failed; once there is data, a failed refresh is ignored until the next. */
	failure: Accessor<ApiError | null>;
	retry: () => void;
}

/** How long a burst of changes waits before the one request that covers them. */
const SETTLE_MS = 150;

/**
 * Fetches `load(key)` whenever `key` changes (`null`: nothing to fetch), and again, quietly, when
 * `revision` moves, so a thread or a member on screen follows the board without ever going blank.
 * A new key forgets the old answer at once, so one thread is never drawn under another's name.
 */
export function createRemote<T>(
	load: (key: string) => Promise<T>,
	key: Accessor<string | null>,
	revision: Accessor<number> = () => 0,
): Remote<T> {
	const [data, setData] = createSignal<T | undefined>(undefined);
	const [loading, setLoading] = createSignal(false);
	const [failure, setFailure] = createSignal<ApiError | null>(null);
	// Kept outside the signals: a request in flight must read what it was started with.
	let generation = 0;
	let current: string | null = null;
	let have = false;
	let timer: ReturnType<typeof setTimeout> | undefined;
	onCleanup(() => clearTimeout(timer));

	async function fetchNow(quiet: boolean) {
		const asked = current;
		if (asked === null) return;
		const mine = ++generation;
		if (!quiet) {
			setLoading(true);
			setFailure(null);
		}
		try {
			const value = await load(asked);
			if (mine !== generation) return;
			have = true;
			setData(() => value);
			setLoading(false);
			setFailure(null);
		} catch (error) {
			if (mine !== generation) return;
			// A refresh that fails leaves what is shown; the next change asks again.
			if (quiet && have) return;
			setLoading(false);
			setFailure(
				error instanceof ApiError ? error : new ApiError(0, "network", "The board didn't answer."),
			);
		}
	}

	createEffect(
		() => key(),
		(next) => {
			clearTimeout(timer);
			generation++;
			current = next;
			have = false;
			setData(() => undefined);
			setFailure(null);
			setLoading(next !== null);
			if (next !== null) void fetchNow(false);
		},
	);

	let first = true;
	createEffect(
		() => revision(),
		() => {
			if (first) {
				first = false;
				return;
			}
			if (current === null || !have) return;
			clearTimeout(timer);
			timer = setTimeout(() => void fetchNow(true), SETTLE_MS);
		},
	);

	return {
		data,
		loading,
		failure,
		retry: () => void fetchNow(false),
	};
}
