import X from "@lucide/solid/icons/x";
import { useNavigate } from "@solidjs/router";
import type { JSX } from "@solidjs/web";
import { Errored, Loading, onSettled, Show } from "solid-js";
import { ApiError } from "~/api/client";
import { useFilterSearch } from "~/board/filters";
import { ErrorState, LinkButton, LoadingLine } from "~/ui/states";
import { drawerRight, Pane } from "./pane";

export interface InspectorFrameProps {
	title: string;
	/** What is loading, for "Loading {what}…". */
	what: string;
	/** What the board says when what was asked for isn't there. */
	gone: string;
	children?: JSX.Element;
}

/** Where the inspector is a drawer over the feed instead of a pane beside it. */
const DRAWER = "(max-width: 1099.98px)";

/**
 * The inspector for something fetched: a pane with a way to close it, a wait, and the three ways it
 * can fail said plainly. A retry asks again from scratch.
 */
export function InspectorFrame(props: InspectorFrameProps) {
	const search = useFilterSearch();
	let close: HTMLAnchorElement | undefined;
	// As a drawer it takes focus when it opens and gives it back to what opened it when it goes.
	onSettled(() => {
		if (!matchMedia(DRAWER).matches) return;
		const opener = document.activeElement;
		close?.focus();
		return () => {
			// After the drawer is out of the page: focus that was in it is on the body by then, and
			// focus that has moved on elsewhere (another drawer) is left alone.
			setTimeout(() => {
				const active = document.activeElement;
				if ((active === null || active === document.body) && opener instanceof HTMLElement) {
					if (opener.isConnected) opener.focus();
				}
			});
		};
	});
	return (
		<>
			<Scrim href={`/${search()}`} />
			<Pane
				title={props.title}
				class={drawerRight}
				actions={
					<a
						ref={close}
						href={`/${search()}`}
						aria-label="Close"
						title="Close (Esc)"
						class="inline-flex size-7 items-center justify-center rounded-md text-ink-muted hover:bg-tint hover:text-ink"
					>
						<X class="size-4" aria-hidden="true" />
					</a>
				}
			>
				<Errored
					fallback={(error, retry) => (
						<Failure error={error()} gone={props.gone} what={props.what} retry={retry} />
					)}
				>
					<Loading fallback={<LoadingLine what={props.what} />}>{props.children}</Loading>
				</Errored>
			</Pane>
		</>
	);
}

/** The dimmed page behind a drawer: a click on it closes the drawer. Not for the keyboard. */
function Scrim(props: { href: string }) {
	const navigate = useNavigate();
	return (
		<div
			aria-hidden="true"
			class="fixed inset-0 z-20 bg-[rgb(0_0_0/0.4)] wide:hidden"
			onClick={() => navigate(props.href)}
		/>
	);
}

function Failure(props: { error: unknown; gone: string; what: string; retry: () => void }) {
	const gone = () => props.error instanceof ApiError && props.error.status === 404;
	return (
		<Show
			when={!gone()}
			fallback={
				<ErrorState
					message={props.gone}
					description="Nothing else is affected. Close this to go back to the feed."
				/>
			}
		>
			<ErrorState
				message={`Couldn't load the ${props.what}.`}
				description={
					<>
						{props.error instanceof ApiError && props.error.code !== "unexpected"
							? props.error.message
							: "The board didn't answer as expected."}{" "}
						Nothing was changed. <LinkButton onClick={props.retry}>Try again</LinkButton>
					</>
				}
			/>
		</Show>
	);
}
