// Browsers without native Temporal (Safari, WebKit) get the polyfill first, in its own chunk;
// everything else is imported after it, so any module may use Temporal as it loads.
if (!("Temporal" in globalThis)) await import("temporal-polyfill/global");
await import("./main");
