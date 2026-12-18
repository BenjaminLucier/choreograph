import { describe, expect, it } from "vitest";
import { exactTime, parseInstant, relativeTime, secondsBetween } from "./time";

const now = parseInstant("2026-12-17T17:00:00Z");
const ago = (seconds: number) => now.subtract({ seconds });

describe("relative times", () => {
	it("say just now for the first few seconds and also for a clock that is slightly ahead", () => {
		expect(relativeTime(ago(3), now)).toBe("just now");
		expect(relativeTime(now.add({ seconds: 4 }), now)).toBe("just now");
	});

	it("count seconds, then minutes, then hours, then days", () => {
		expect(relativeTime(ago(42), now)).toBe("42 s ago");
		expect(relativeTime(ago(3 * 60), now)).toBe("3 min ago");
		expect(relativeTime(ago(5 * 3600), now)).toBe("5 h ago");
		expect(relativeTime(ago(47 * 3600), now)).toBe("47 h ago");
		expect(relativeTime(ago(3 * 86_400), now)).toBe("3 days ago");
	});
});

describe("exact times", () => {
	it("are written in the zone they are asked for", () => {
		const instant = parseInstant("2026-12-17T17:04:05Z");
		expect(exactTime(instant, "America/Denver", "en-US")).toBe("Dec 17, 2026, 10:04:05 AM");
		expect(exactTime(instant, "UTC", "en-US")).toBe("Dec 17, 2026, 5:04:05 PM");
	});
});

describe("seconds between", () => {
	it("is negative when the first instant is later", () => {
		expect(secondsBetween(ago(90), now)).toBe(90);
		expect(secondsBetween(now.add({ seconds: 5 }), now)).toBe(-5);
	});
});
