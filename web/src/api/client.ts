import type {
	MemberDetail,
	MessageDetail,
	MessagePage,
	Problem,
	Thread,
	ThreadPage,
} from "./types.gen";

/** An answer that wasn't a success: the problem the board sent, or what the network said. */
export class ApiError extends Error {
	readonly status: number;
	/** The problem's stable `code`; `network` when nothing answered, `unexpected` for a bad body. */
	readonly code: string;

	constructor(status: number, code: string, message: string) {
		super(message);
		this.name = "ApiError";
		this.status = status;
		this.code = code;
	}
}

export interface Api {
	/** A page of messages, newest first; `query` is `toPageQuery`'s, with no `?`. */
	messages(query: string): Promise<MessagePage>;
	/** A page of threads, the one with the latest message first; `query` as for `messages`. */
	threads(query: string): Promise<ThreadPage>;
	message(id: string): Promise<MessageDetail>;
	thread(id: string): Promise<Thread>;
	member(id: string): Promise<MemberDetail>;
}

export type Fetch = (input: string) => Promise<Response>;

/** The board's JSON routes, over `fetch` (the browser's, or a test's). */
export function createApi(fetchImpl: Fetch = (input) => fetch(input)): Api {
	async function get<T>(path: string): Promise<T> {
		let response: Response;
		try {
			response = await fetchImpl(path);
		} catch {
			throw new ApiError(0, "network", "The board didn't answer.");
		}
		if (!response.ok) throw await problemOf(response);
		try {
			return (await response.json()) as T;
		} catch {
			throw new ApiError(response.status, "unexpected", "The board's answer wasn't JSON.");
		}
	}
	return {
		messages: (query) => get(`/api/messages?${query}`),
		threads: (query) => get(`/api/threads?${query}`),
		message: (id) => get(`/api/messages/${encodeURIComponent(id)}`),
		thread: (id) => get(`/api/threads/${encodeURIComponent(id)}`),
		member: (id) => get(`/api/members/${encodeURIComponent(id)}`),
	};
}

async function problemOf(response: Response): Promise<ApiError> {
	try {
		const problem = (await response.json()) as Partial<Problem>;
		if (typeof problem.code === "string") {
			return new ApiError(response.status, problem.code, problem.detail ?? problem.title ?? "");
		}
	} catch {
		// not a problem body: fall through to the status
	}
	return new ApiError(response.status, "unexpected", `The board answered ${response.status}.`);
}
