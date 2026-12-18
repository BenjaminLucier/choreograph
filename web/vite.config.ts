import { defineConfig } from "vite";
import { appPlugins } from "./vite-plugins.ts";

// `dist/` is committed and embedded in the binary (`src/web/assets.rs`): a build must give the same
// files on every machine, so nothing in it depends on the date or the path it was built in.
export default defineConfig({
	plugins: appPlugins(),
	resolve: { tsconfigPaths: true },
	build: { outDir: "dist", emptyOutDir: true },
	// `pnpm build:watch` beside a debug build of the binary: the binary serves this folder.
	server: { proxy: { "/api": "http://127.0.0.1:4790" } },
});
