import type { Fetch } from "~/api/client";
import type {
	MemberDetail,
	Message,
	MessageDetail,
	MessagePage,
	Problem,
	Thread,
	ThreadPage,
	ThreadSummary,
} from "~/api/types.gen";

/** What the board says to a request, given the path and query it was asked. */
type Answer = (path: string) => Response;

/** A reply with this JSON. */
export const ok =
	(value: MemberDetail | MessageDetail | MessagePage | Thread | ThreadPage): Answer =>
	() =>
		Response.json(value);

/** The board's problem+json answer for an id it doesn't have. */
export const notFound =
	(code: string): Answer =>
	() => {
		const problem: Problem = {
			type: `/problems/${code}`,
			title: "Not found",
			status: 404,
			detail: "no such thing",
			code,
		};
		return new Response(JSON.stringify(problem), {
			status: 404,
			headers: { "content-type": "application/problem+json" },
		});
	};

/** A page of `/api/messages`. */
export const pageOf = (items: Message[], nextCursor: string | null = null): MessagePage => ({
	items,
	nextCursor,
});

/** A page of `/api/threads`. */
export const threadsOf = (
	items: ThreadSummary[],
	nextCursor: string | null = null,
): ThreadPage => ({
	items,
	nextCursor,
});

/**
 * Stands in for `fetch`: answers each path from `routes` (a function, so a test can change what the
 * board says between asks), 404 for the rest, and remembers what was asked. A route named without
 * its query (`/api/messages`) answers every query when none is named in full.
 */
export function fakeApi(routes: Record<string, Answer>) {
	const asked: string[] = [];
	const fetch: Fetch = async (path) => {
		asked.push(path);
		const answer = routes[path] ?? routes[path.split("?")[0] ?? path] ?? notFound("not_found");
		return answer(path);
	};
	return { fetch, asked, routes };
}

/**
 * The address bar, set before the console mounts so a test can start on a deep link. An address
 * it already has is left alone: WebKit stops a page that rewrites its history more than 100 times
 * in 10 seconds, and a shuffled suite of fast tests gets there. The entry's state stays, so the
 * router does not stamp it again on every mount.
 */
export function visit(path: string): void {
	if (location.pathname + location.search + location.hash === path) return;
	history.replaceState(history.state, "", path);
}
