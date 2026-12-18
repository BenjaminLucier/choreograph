/** A length in characters, short: 840, 1.2k, 12k. */
export function compactCount(count: number): string {
	if (count < 1000) return String(count);
	if (count < 10_000) return `${(Math.floor(count / 100) / 10).toString()}k`;
	return `${Math.floor(count / 1000)}k`;
}
