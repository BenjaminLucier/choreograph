import X from "@lucide/solid/icons/x";
import type { JSX } from "@solidjs/web";
import { Errored, Loading, Show } from "solid-js";
import { ApiError } from "~/api/client";
import { useFilterSearch } from "~/board/filters";
import { ErrorState, LoadingLine } from "~/ui/states";
import { Pane } from "./pane";

export interface InspectorFrameProps {
	title: string;
	/** What is loading, for "Loading {what}…". */
	what: string;
	/** What the board says when what was asked for isn't there. */
	gone: string;
	children?: JSX.Element;
}

/**
 * The inspector for something fetched: a pane with a way to close it, a wait, and the three ways it
 * can fail said plainly. A retry asks again from scratch.
 */
export function InspectorFrame(props: InspectorFrameProps) {
	const search = useFilterSearch();
	return (
		<Pane title={props.title}>
			<a
				href={`/${search()}`}
				title="Close (Esc)"
				class="mb-3 inline-flex items-center gap-1 rounded text-xs text-ink-muted hover:text-ink"
			>
				<X class="size-3.5" aria-hidden="true" />
				Close
			</a>
			<Errored
				fallback={(error, retry) => (
					<Failure error={error()} gone={props.gone} what={props.what} retry={retry} />
				)}
			>
				<Loading fallback={<LoadingLine what={props.what} />}>{props.children}</Loading>
			</Errored>
		</Pane>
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
						Nothing was changed.{" "}
						<button type="button" class="text-accent underline" onClick={props.retry}>
							Try again
						</button>
					</>
				}
			/>
		</Show>
	);
}
