// Days and clock times for the chat: a message is shown at its time of day, under a heading for
// its day, in the browser's zone.

/** The calendar day an instant falls on, as `2026-12-17`. */
export function dayKey(
	instant: Temporal.Instant,
	zone: string = Temporal.Now.timeZoneId(),
): string {
	return instant.toZonedDateTimeISO(zone).toPlainDate().toString();
}

/**
 * "Today", "Yesterday", "Wednesday" within the last week, then "Dec 3", and "Dec 3, 2025" for
 * another year: the heading above a day's messages.
 */
export function dayLabel(
	instant: Temporal.Instant,
	now: Temporal.Instant,
	zone: string = Temporal.Now.timeZoneId(),
	locale?: string,
): string {
	const day = instant.toZonedDateTimeISO(zone).toPlainDate();
	const today = now.toZonedDateTimeISO(zone).toPlainDate();
	const ago = today.since(day, { largestUnit: "days" }).days;
	if (ago === 0) return "Today";
	if (ago === 1) return "Yesterday";
	if (ago > 1 && ago < 7) return day.toLocaleString(locale, { weekday: "long" });
	return day.toLocaleString(
		locale,
		day.year === today.year
			? { month: "short", day: "numeric" }
			: { year: "numeric", month: "short", day: "numeric" },
	);
}

/** "10:04 AM": the time of day an instant falls on. */
export function clockTime(
	instant: Temporal.Instant,
	zone: string = Temporal.Now.timeZoneId(),
	locale?: string,
): string {
	return instant
		.toZonedDateTimeISO(zone)
		.toLocaleString(locale, { hour: "numeric", minute: "2-digit" });
}
