// Times in the console: the board sends instants (RFC 3339, `…Z`), shown either as "3 min ago" or
// exactly, in the browser's zone. Nothing here touches Temporal when the module loads: the polyfill
// may still be on its way.

/** An instant the board sent. */
export function parseInstant(value: string): Temporal.Instant {
	return Temporal.Instant.from(value);
}

/** "just now", "42 s ago", "3 min ago", "5 h ago", "3 days ago": how long before `now` it was. */
export function relativeTime(instant: Temporal.Instant, now: Temporal.Instant): string {
	const seconds = Math.max(
		0,
		Math.round((now.epochMilliseconds - instant.epochMilliseconds) / 1000),
	);
	if (seconds < 10) return "just now";
	if (seconds < 60) return `${seconds} s ago`;
	const minutes = Math.round(seconds / 60);
	if (minutes < 60) return `${minutes} min ago`;
	const hours = Math.round(minutes / 60);
	if (hours < 48) return `${hours} h ago`;
	return `${Math.round(hours / 24)} days ago`;
}

/** "Dec 17, 2026, 10:04:05 AM": the exact time in `zone` (the browser's by default). */
export function exactTime(
	instant: Temporal.Instant,
	zone: string = Temporal.Now.timeZoneId(),
	locale?: string,
): string {
	return instant.toZonedDateTimeISO(zone).toLocaleString(locale, {
		year: "numeric",
		month: "short",
		day: "numeric",
		hour: "numeric",
		minute: "2-digit",
		second: "2-digit",
	});
}

/** Whole seconds from `since` to `now`; negative when `since` is later. */
export function secondsBetween(since: Temporal.Instant, now: Temporal.Instant): number {
	return Math.round((now.epochMilliseconds - since.epochMilliseconds) / 1000);
}
