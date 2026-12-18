import { type Accessor, createEffect, createSignal, onCleanup } from "solid-js";
import { ApiError } from "~/api/client";

/** One answer of a list route: a page, and where the next one starts. */
export interface Page<T> {
	items: T[];
	nextCursor: string | null;
}

/** A list that is read page by page, newest first, and follows the board as it changes. */
export interface Pages<T> {
	items: Accessor<readonly T[]>;
	/** Waiting for the first page. */
	loading: Accessor<boolean>;
	/** Older items are on their way. */
	loadingMore: Accessor<boolean>;
	/** The last request failed; `retry` asks again. */
	failure: Accessor<ApiError | null>;
	/** Whether there may be older items than the list holds. */
	hasMore: Accessor<boolean>;
	loadMore: () => void;
	retry: () => void;
}

export interface PagesOptions<T> {
	/** One request; `cursor` is `null` for the first page. */
	fetch: (cursor: string | null, limit: number) => Promise<Page<T>>;
	/** The id an item is listed once by. */
	idOf: (item: T) => string;
	/** A new value starts the list over: the filters changed. */
	key: Accessor<string>;
	/** A new value reloads what is shown, quietly: the board changed. */
	revision?: Accessor<number>;
	/** Nothing is asked before this is true: the board hasn't answered yet. */
	ready?: Accessor<boolean>;
	pageSize?: number;
}

/** The most one request may ask for: what the board allows. */
const MOST = 200;

/** How long a burst of changes waits before the one request that covers them. */
const SETTLE_MS = 250;

/**
 * A list read a page at a time. When the board changes (`revision`) it asks again for as much as
 * it holds, in one request, and swaps the answer in, so the list follows the board without going
 * blank or losing its place. Past what one request can ask for, what is older is asked for again
 * as the list is scrolled.
 */
export function createPages<T>(options: PagesOptions<T>): Pages<T> {
	const size = options.pageSize ?? 50;
	const [items, setItems] = createSignal<readonly T[]>([]);
	const [busy, setBusy] = createSignal(false);
	const [loading, setLoading] = createSignal(false);
	const [failure, setFailure] = createSignal<ApiError | null>(null);
	const [exhausted, setExhausted] = createSignal(false);

	// What a request in flight needs, kept outside the signals: they don't show a write until the
	// next flush, and a request must read what it was started with.
	let generation = 0;
	let inFlight = false;
	let next: string | null = null;
	let all: T[] = [];
	let timer: ReturnType<typeof setTimeout> | undefined;
	onCleanup(() => clearTimeout(timer));

	const failed = (error: unknown) =>
		error instanceof ApiError ? error : new ApiError(0, "network", "The board didn't answer.");

	function reset() {
		clearTimeout(timer);
		generation++;
		inFlight = false;
		next = null;
		all = [];
		setItems([]);
		setBusy(false);
		setLoading(false);
		setFailure(null);
		setExhausted(false);
	}

	async function load() {
		if (inFlight) return;
		inFlight = true;
		const mine = generation;
		const first = next === null && all.length === 0;
		setBusy(true);
		setLoading(first);
		setFailure(null);
		try {
			const page = await options.fetch(next, size);
			if (mine !== generation) return;
			// An item is listed once, whatever a page says.
			const have = new Set(all.map(options.idOf));
			all = [...all, ...page.items.filter((item) => !have.has(options.idOf(item)))];
			next = page.nextCursor;
			setItems(all);
			setExhausted(next === null);
		} catch (error) {
			if (mine !== generation) return;
			setFailure(failed(error));
		} finally {
			if (mine === generation) {
				inFlight = false;
				setBusy(false);
				setLoading(false);
			}
		}
	}

	/** Everything held, asked for again from the top in one request. */
	async function reload() {
		if (inFlight) {
			// Look again once the request in flight is done: it may have missed what changed.
			clearTimeout(timer);
			timer = setTimeout(() => void reload(), SETTLE_MS);
			return;
		}
		const mine = generation;
		const limit = Math.min(MOST, Math.max(size, all.length));
		inFlight = true;
		try {
			const page = await options.fetch(null, limit);
			if (mine !== generation) return;
			all = page.items;
			next = page.nextCursor;
			setItems(all);
			setExhausted(next === null);
			setFailure(null);
		} catch {
			// What is shown stays; the next change asks again.
		} finally {
			if (mine === generation) inFlight = false;
		}
	}

	createEffect(
		() => [options.key(), options.ready ? options.ready() : true] as const,
		([, ready]) => {
			reset();
			if (ready) void load();
		},
	);

	let started = false;
	createEffect(
		() => (options.revision ? options.revision() : 0),
		() => {
			if (!started) {
				started = true;
				return;
			}
			if (all.length === 0 && next === null && !exhausted()) return;
			clearTimeout(timer);
			timer = setTimeout(() => void reload(), SETTLE_MS);
		},
	);

	return {
		items,
		loading,
		loadingMore: () => busy() && !loading(),
		failure,
		hasMore: () => !exhausted(),
		loadMore: () => {
			if (busy() || exhausted() || failure() !== null) return;
			if (options.ready && !options.ready()) return;
			void load();
		},
		retry: () => void load(),
	};
}
