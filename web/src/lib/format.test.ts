import { describe, expect, it } from "vitest";
import { compactCount } from "./format";

describe("compactCount", () => {
	it("keeps small numbers and shortens thousands", () => {
		expect(compactCount(0)).toBe("0");
		expect(compactCount(840)).toBe("840");
		expect(compactCount(1000)).toBe("1k");
		expect(compactCount(1234)).toBe("1.2k");
		expect(compactCount(9999)).toBe("9.9k");
		expect(compactCount(12_345)).toBe("12k");
	});
});
