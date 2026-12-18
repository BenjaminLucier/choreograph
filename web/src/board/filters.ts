import { useLocation } from "@solidjs/router";
import type { Message } from "~/api/types.gen";

/** What narrows the feed. Every part is optional; they combine with "and". */
export interface Filters {
	/** Only messages carrying this tag; "" for any. */
	readonly tag: string;
	/** Only messages by this member's id; "" for anyone. */
	readonly from: string;
	readonly visibility: "all" | "public" | "private";
	/** Only messages still pending for at least one member. */
	readonly pending: boolean;
	/** Words to search for; "" for none. */
	readonly q: string;
}

export const noFilters: Filters = { tag: "", from: "", visibility: "all", pending: false, q: "" };

/** The longest search the board accepts, in characters. */
export const MAX_QUERY_CHARS = 200;

/** How many messages one request for older ones asks for. */
export const PAGE_SIZE = 50;

/** The filters an address's query string says; anything unreadable is left out, never an error. */
export function parseFilters(search: string): Filters {
	const params = new URLSearchParams(search);
	const private_ = params.get("private");
	return {
		tag: params.get("tag")?.trim() ?? "",
		from: params.get("from")?.trim() ?? "",
		visibility: private_ === "true" ? "private" : private_ === "false" ? "public" : "all",
		pending: params.get("pending") === "true",
		q: (params.get("q") ?? "").trim().slice(0, MAX_QUERY_CHARS),
	};
}

/** The parameters the filters set, in a fixed order: `tag`, `from`, `private`, `pending`, `q`. */
function toParams(filters: Filters): URLSearchParams {
	const params = new URLSearchParams();
	if (filters.tag) params.set("tag", filters.tag);
	if (filters.from) params.set("from", filters.from);
	if (filters.visibility !== "all") params.set("private", String(filters.visibility === "private"));
	if (filters.pending) params.set("pending", "true");
	if (filters.q) params.set("q", filters.q);
	return params;
}

/** The query string for an address, with its `?`, or "" when nothing is filtered. */
export function toSearch(filters: Filters): string {
	const text = toParams(filters).toString();
	return text === "" ? "" : `?${text}`;
}

/** The query string of a request for a page of `/api/messages`. */
export function toPageQuery(filters: Filters, cursor: string | null, limit = PAGE_SIZE): string {
	const params = toParams(filters);
	if (cursor !== null) params.set("cursor", cursor);
	params.set("limit", String(limit));
	return params.toString();
}

export function isFiltered(filters: Filters): boolean {
	return toSearch(filters) !== "";
}

/**
 * Whether a message sent now belongs under the filters, from what the message says. Words and
 * pending need the board's answer (the words are searched in the index, pending changes as
 * members acknowledge), so a message is only judged on the rest, and `needsBoard` says whether
 * that is not the whole answer.
 */
export function matchesLive(filters: Filters, message: Message): boolean {
	if (filters.tag !== "" && !message.tags.includes(filters.tag)) return false;
	if (filters.from !== "" && message.from.id !== filters.from) return false;
	if (filters.visibility === "private" && message.to === null) return false;
	if (filters.visibility === "public" && message.to !== null) return false;
	return true;
}

/** Whether a message that passes `matchesLive` may still fail the filters: words or pending. */
export function needsBoard(filters: Filters): boolean {
	return filters.q !== "" || filters.pending;
}

/** `filters` with these parts changed. */
export function withFilters(filters: Filters, change: Partial<Filters>): Filters {
	return { ...filters, ...change };
}

/** The filters the address has now. */
export function useFilters() {
	const location = useLocation();
	return () => parseFilters(location.search);
}

/**
 * The query string every link inside the console carries, so selecting something keeps the
 * feed's filters: `/messages/msg_1?tag=billing`.
 */
export function useFilterSearch() {
	const filters = useFilters();
	return () => toSearch(filters());
}
