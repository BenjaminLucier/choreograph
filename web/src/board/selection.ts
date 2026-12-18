/** What the address says is open in the inspector. */
export type Selection =
	| { readonly kind: "none" }
	| { readonly kind: "message"; readonly id: string }
	| { readonly kind: "thread"; readonly id: string }
	| { readonly kind: "member"; readonly id: string };

export const none: Selection = { kind: "none" };

const kinds = { messages: "message", threads: "thread", members: "member" } as const;

/** The selection `/messages/{id}`, `/threads/{id}` or `/members/{id}` names; anything else none. */
export function parseSelection(pathname: string): Selection {
	const match = /^\/(messages|threads|members)\/([^/]+)\/?$/.exec(pathname);
	if (!match?.[1] || !match[2]) return none;
	let id: string;
	try {
		id = decodeURIComponent(match[2]);
	} catch {
		return none;
	}
	return { kind: kinds[match[1] as keyof typeof kinds], id };
}

export const messagePath = (id: string) => `/messages/${encodeURIComponent(id)}`;
export const memberPath = (id: string) => `/members/${encodeURIComponent(id)}`;
export const threadPath = (id: string) => `/threads/${encodeURIComponent(id)}`;

/** The id the cursor lands on after `key` (`j` down, `k` up) among `ids`, newest first. */
export function moveCursor(
	ids: readonly string[],
	current: string | null,
	key: "j" | "k",
): string | null {
	if (ids.length === 0) return null;
	const at = current === null ? -1 : ids.indexOf(current);
	if (at === -1) return ids[key === "j" ? 0 : ids.length - 1] ?? null;
	const next = Math.min(ids.length - 1, Math.max(0, at + (key === "j" ? 1 : -1)));
	return ids[next] ?? null;
}
