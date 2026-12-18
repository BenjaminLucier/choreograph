/** A hue, 0 to 359, from a public id: the same id is the same colour everywhere, every time. */
export function hueOf(id: string): number {
	// FNV-1a: small, and spreads ids that differ in one character.
	let hash = 0x811c9dc5;
	for (let i = 0; i < id.length; i++) {
		hash ^= id.charCodeAt(i);
		hash = Math.imul(hash, 0x01000193);
	}
	return (hash >>> 0) % 360;
}

/** Up to two capitals for an avatar: the first letters of the name's first two words. */
export function initialsOf(name: string | null, id: string): string {
	const words = (name ?? "").split(/[^\p{L}\p{N}]+/u).filter((word) => word !== "");
	if (words.length >= 2) return (first(words[0]) + first(words[1])).toUpperCase();
	if (words.length === 1)
		return Array.from(words[0] ?? "")
			.slice(0, 2)
			.join("")
			.toUpperCase();
	return id.replace(/^m_/, "").slice(0, 2).toUpperCase();
}

function first(word: string | undefined): string {
	return Array.from(word ?? "")[0] ?? "";
}
