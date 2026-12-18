import { describe, expect, it } from "vitest";
import type { MemberView } from "~/api/types.gen";
import { byRecentlySeen, isActive, presenceOf } from "./members";

const member = (id: string, lastSeen: string | null): MemberView => ({
	id,
	name: null,
	authority: false,
	lastSeen,
	status: [],
});

describe("members", () => {
	it("are listed most recently seen first, by the instant and not the text", () => {
		const members = [
			member("m_never1", null),
			// Fewer fractional digits sorts after a longer one as text, but is the earlier instant.
			member("m_older0", "2026-12-17T17:00:00.5Z"),
			member("m_newer0", "2026-12-17T17:00:01Z"),
			member("m_never2", null),
		];
		expect(byRecentlySeen(members).map((m) => m.id)).toEqual([
			"m_newer0",
			"m_older0",
			"m_never1",
			"m_never2",
		]);
	});

	it("are active when seen in the last 5 minutes, and never when never seen", () => {
		const now = Temporal.Instant.from("2026-12-17T17:00:00Z");
		expect(isActive(member("m_a00000", "2026-12-17T16:55:30Z"), now)).toBe(true);
		expect(isActive(member("m_b00000", "2026-12-17T16:54:00Z"), now)).toBe(false);
		expect(isActive(member("m_c00000", null), now)).toBe(false);
	});

	it("are active under 5 minutes, recent under an hour, idle after, and never when never seen", () => {
		const now = Temporal.Instant.from("2026-12-17T18:00:00Z");
		const at = (seconds: number) => ({ lastSeen: now.subtract({ seconds }).toString() });
		expect(presenceOf(at(30), now)).toBe("active");
		expect(presenceOf(at(300), now)).toBe("active");
		expect(presenceOf(at(301), now)).toBe("recent");
		expect(presenceOf(at(3600), now)).toBe("recent");
		expect(presenceOf(at(3601), now)).toBe("idle");
		expect(presenceOf({ lastSeen: null }, now)).toBe("never");
	});
});
