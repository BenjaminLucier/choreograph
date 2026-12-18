import { type Accessor, createEffect, createMemo, createSignal, untrack } from "solid-js";
import { type Api, ApiError } from "~/api/client";
import type { Message } from "~/api/types.gen";
import {
	type Filters,
	isFiltered,
	matchesLive,
	needsBoard,
	noFilters,
	PAGE_SIZE,
	parseFilters,
	toPageQuery,
	toSearch,
} from "./filters";
import type { BoardState } from "./state";
import { SNAPSHOT_MESSAGES } from "./state";

/** What the feed shows and how it gets more. */
export interface Feed {
	/** Newest first: what the board and the filters say belongs in the feed. */
	messages: Accessor<readonly Message[]>;
	/** A filtered feed is waiting for its first page. */
	loading: Accessor<boolean>;
	/** Older messages are on their way. */
	loadingMore: Accessor<boolean>;
	/** The last request failed; `retry` asks again. */
	failure: Accessor<ApiError | null>;
	/** Whether there may be older messages than the feed holds. */
	hasMore: Accessor<boolean>;
	/** Counts up each time a page arrives, so a watcher knows to look again. */
	loads: Accessor<number>;
	/** Messages that arrived since the filters were applied and may belong in the feed. */
	waiting: Accessor<number>;
	loadMore: () => void;
	retry: () => void;
	/** Asks the board again from the top, taking the waiting messages in. */
	refresh: () => void;
}

/** How many messages the first request for older ones asks for, to get past the snapshot. */
const PAST_SNAPSHOT = SNAPSHOT_MESSAGES;

/**
 * The feed. With no filters it is the live board (the snapshot and what arrives) with older
 * messages fetched under it as the operator scrolls. With any filter it is what
 * `/api/messages` says, page by page, with the messages that arrive afterwards added at the top
 * when they match: judged here on tag, author and privacy, and only counted (`waiting`) when
 * they depend on words or pending, which the board has to answer.
 */
export function createFeed(
	api: Api,
	board: Accessor<BoardState>,
	filters: Accessor<Filters>,
): Feed {
	const [fetched, setFetched] = createSignal<readonly Message[]>([]);
	// What the board held when the filters were applied: anything else arrived since.
	const [known, setKnown] = createSignal<ReadonlySet<string>>(new Set());
	const [busy, setBusy] = createSignal(false);
	const [failure, setFailure] = createSignal<ApiError | null>(null);
	const [exhausted, setExhausted] = createSignal(false);
	const [loads, setLoads] = createSignal(0);

	// What a request in flight needs, kept outside the signals: they don't show a write until the
	// next flush, and a request must read what it was started with.
	let generation = 0;
	let inFlight = false;
	let next: string | null = null;
	let all: Message[] = [];
	let active: Filters = noFilters;

	const search = createMemo(() => toSearch(filters()));
	const filtered = createMemo(() => isFiltered(filters()));
	const ready = createMemo(() => board().loaded);

	function reset(now: Filters) {
		generation++;
		inFlight = false;
		next = null;
		all = [];
		active = now;
		setFetched([]);
		// A snapshot, on purpose: what the board held at this moment is what isn't new.
		setKnown(new Set(untrack(board).messages.map((message) => message.id)));
		setBusy(false);
		setFailure(null);
		setExhausted(false);
	}

	async function load() {
		if (inFlight) return;
		inFlight = true;
		setBusy(true);
		setFailure(null);
		const mine = generation;
		const size = isFiltered(active) || next !== null ? PAGE_SIZE : PAST_SNAPSHOT;
		try {
			const page = await api.messages(toPageQuery(active, next, size));
			if (mine !== generation) return;
			// A message is listed once, whatever a page says.
			const have = new Set(all.map((message) => message.id));
			all = [...all, ...page.items.filter((message) => !have.has(message.id))];
			next = page.nextCursor;
			setFetched(all);
			setExhausted(next === null);
			setLoads((count) => count + 1);
		} catch (error) {
			if (mine !== generation) return;
			setFailure(
				error instanceof ApiError ? error : new ApiError(0, "network", "The board didn't answer."),
			);
		} finally {
			if (mine === generation) {
				inFlight = false;
				setBusy(false);
			}
		}
	}

	// A new address or a first snapshot starts the feed over; a filtered feed asks right away.
	createEffect(
		() => [search(), ready()] as const,
		([key, loaded]) => {
			reset(parseFilters(key));
			if (loaded && isFiltered(active)) void load();
		},
	);

	const incoming = createMemo(() => {
		const current = filters();
		if (!isFiltered(current)) return [];
		const seen = known();
		const have = new Set(fetched().map((message) => message.id));
		return board().messages.filter(
			(message) => !seen.has(message.id) && !have.has(message.id) && matchesLive(current, message),
		);
	});

	const messages = createMemo((): readonly Message[] => {
		const current = filters();
		if (isFiltered(current)) {
			return needsBoard(current) ? fetched() : [...incoming(), ...fetched()];
		}
		const live = board().messages;
		const shown = new Set(live.map((message) => message.id));
		return [...live, ...fetched().filter((message) => !shown.has(message.id))];
	});

	const hasMore = createMemo(() => !exhausted() && (filtered() || !board().complete));

	return {
		messages,
		loading: () => filtered() && ready() && fetched().length === 0 && !exhausted() && !failure(),
		loadingMore: () => busy() && !(filtered() && fetched().length === 0),
		failure,
		hasMore,
		loads,
		waiting: () => (needsBoard(filters()) ? incoming().length : 0),
		loadMore: () => {
			if (!ready() || !hasMore() || busy() || failure() !== null) return;
			void load();
		},
		retry: () => void load(),
		refresh: () => {
			reset(active);
			if (isFiltered(active)) void load();
		},
	};
}
