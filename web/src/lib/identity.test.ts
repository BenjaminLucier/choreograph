import { describe, expect, it } from "vitest";
import { hueOf, initialsOf } from "./identity";

describe("identity", () => {
	it("gives an id the same hue every time, within a colour wheel", () => {
		expect(hueOf("m_7c2k3d")).toBe(hueOf("m_7c2k3d"));
		for (const id of ["m_aaaaaa", "m_bbbbbb", "", "m_ünï"]) {
			expect(hueOf(id)).toBeGreaterThanOrEqual(0);
			expect(hueOf(id)).toBeLessThan(360);
		}
		expect(hueOf("m_aaaaaa")).not.toBe(hueOf("m_aaaaab"));
	});

	it("takes initials from the first two words of the name, or the id without one", () => {
		expect(initialsOf("Ada, billing", "m_aaaaaa")).toBe("AB");
		expect(initialsOf("grace", "m_bbbbbb")).toBe("GR");
		expect(initialsOf("one two three", "m_cccccc")).toBe("OT");
		expect(initialsOf(null, "m_7c2k3d")).toBe("7C");
		expect(initialsOf("  ", "m_zz")).toBe("ZZ");
	});
});
