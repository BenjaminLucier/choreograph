import { createRouter } from "@solidjs/router";
import { ConsoleProvider, type ConsoleProviderProps } from "~/board/console-context";
import { InspectorPane } from "~/components/inspector-pane";
import { Shell } from "./app";

/**
 * Every page path (`/`, `/messages/{id}`, `/threads/{id}`, and later `/members/{id}`) is this one console: the
 * server answers all of them with `index.html`. The routed component is the inspector.
 */
const Router = createRouter({ routes: [{ path: "*", component: InspectorPane }] });

export function Console(props: Omit<ConsoleProviderProps, "children">) {
	return (
		<ConsoleProvider {...props}>
			<Router>{(route) => <Shell>{route.children}</Shell>}</Router>
		</ConsoleProvider>
	);
}
