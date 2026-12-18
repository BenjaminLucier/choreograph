import { describe, expect, it } from "vitest";
import { clockTime, dayKey, dayLabel } from "./day";

const zone = "America/Denver";
const at = (text: string) => Temporal.Instant.from(text);
// Thursday, Dec 17 2026, 3 pm in Denver.
const now = at("2026-12-17T22:00:00Z");

describe("days", () => {
	it("are told apart by the calendar in the viewer's zone, not in UTC", () => {
		// 03:00 UTC on the 18th is still the evening of the 17th in Denver.
		expect(dayKey(at("2026-12-18T03:00:00Z"), zone)).toBe("2026-12-17");
		expect(dayKey(at("2026-12-18T08:00:00Z"), zone)).toBe("2026-12-18");
	});

	it("are called today, yesterday, a weekday, a date, and a date with its year", () => {
		const label = (text: string) => dayLabel(at(text), now, zone, "en-US");
		expect(label("2026-12-17T16:00:00Z")).toBe("Today");
		expect(label("2026-12-18T03:00:00Z")).toBe("Today");
		expect(label("2026-12-16T20:00:00Z")).toBe("Yesterday");
		expect(label("2026-12-14T20:00:00Z")).toBe("Monday");
		expect(label("2026-12-10T20:00:00Z")).toBe("Dec 10");
		expect(label("2025-12-10T20:00:00Z")).toBe("Dec 10, 2025");
	});

	it("say the time of day in the viewer's zone", () => {
		expect(clockTime(at("2026-12-17T17:04:00Z"), zone, "en-US")).toBe("10:04 AM");
	});
});
