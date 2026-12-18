import type { MemberView } from "~/api/types.gen";

/** Members that made a request within this long of `now` count as active, as on the board. */
export const ACTIVE_SECONDS = 5 * 60;

/** Most recently seen first; members never seen last, in the order they were given. */
export function byRecentlySeen(members: readonly MemberView[]): MemberView[] {
	return members.toSorted((a, b) => {
		if (a.lastSeen === null && b.lastSeen === null) return 0;
		if (a.lastSeen === null) return 1;
		if (b.lastSeen === null) return -1;
		return Temporal.Instant.compare(
			Temporal.Instant.from(b.lastSeen),
			Temporal.Instant.from(a.lastSeen),
		);
	});
}

/** Whether the member was seen within the last 5 minutes. */
export function isActive(member: MemberView, now: Temporal.Instant): boolean {
	if (member.lastSeen === null) return false;
	const seen = Temporal.Instant.from(member.lastSeen);
	return (now.epochMilliseconds - seen.epochMilliseconds) / 1000 <= ACTIVE_SECONDS;
}
