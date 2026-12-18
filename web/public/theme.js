// The theme script. Linked first in <head>, before every stylesheet and script:
//
//   <script src="/theme.js"></script>
//
// A classic, render-blocking script (no defer, async or type="module", no imports), so it runs
// before the first paint and the page never shows the wrong scheme. It is a file and not inline so
// the content security policy needs only 'self'. The colours are the console's page colour in
// each scheme (`--color-page` in src/styles.css). The theme switch (src/lib/preferences.ts) keeps
// the same key, values and markers once the app runs.
(() => {
	const root = document.documentElement;
	let choice = null;
	try {
		choice = localStorage.getItem("theme");
	} catch {
		// Storage blocked: follow the system.
	}
	if (choice !== "light" && choice !== "dark") choice = "system";
	const dark =
		choice === "dark" ||
		(choice === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
	// The scheme in effect, for CSS (Tailwind: @custom-variant dark (&:where(.dark, .dark *));).
	root.classList.toggle("dark", dark);
	root.classList.toggle("light", !dark);
	root.style.colorScheme = dark ? "dark" : "light";
	// The choice, for anything that shows it.
	root.dataset.theme = choice;
	// A pinned scheme wins over the system's in the browser bar too.
	if (choice === "system") return;
	for (const meta of document.querySelectorAll('meta[name="theme-color"]')) {
		meta.content = dark ? "#0f1114" : "#f6f7f8";
	}
})();
