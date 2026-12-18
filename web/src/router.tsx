import { createRouter } from "@solidjs/router";
import { ConsoleProvider, type ConsoleProviderProps } from "~/board/console-context";
import { Shell } from "./app";

/**
 * Every page path (`/`, `/threads/{id}`, `/members`, `/members/{id}`) is this one console: the
 * server answers all of them with `index.html`, and the console reads the address itself.
 */
const Router = createRouter({ routes: [{ path: "*", component: () => null }] });

export function Console(props: Omit<ConsoleProviderProps, "children">) {
	return (
		<ConsoleProvider {...props}>
			<Router>{() => <Shell />}</Router>
		</ConsoleProvider>
	);
}
