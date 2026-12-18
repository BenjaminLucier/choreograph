import solid from "@solidjs/vite-plugin";
import tailwindcss from "@tailwindcss/vite";

/** The app's Vite plugins, shared by the build and the browser tests. */
export const appPlugins = () => [solid({ extensions: [".jsx", ".tsx"] }), tailwindcss()];
