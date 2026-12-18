import MousePointerClick from "@lucide/solid/icons/mouse-pointer-click";
import { useLocation } from "@solidjs/router";
import { createMemo, For, Match, Switch } from "solid-js";
import { parseSelection } from "~/board/selection";
import { EmptyState } from "~/ui/states";
import { MemberInspector } from "./member-inspector";
import { MessageInspector } from "./message-inspector";
import { Pane } from "./pane";
import { ThreadInspector } from "./thread-inspector";

/** What the address selects: a message, a thread, or the hint to select something. */
export function InspectorPane() {
	const location = useLocation();
	const selection = createMemo(() => parseSelection(location.pathname));
	const idOf = (kind: "message" | "thread" | "member") => () => {
		const current = selection();
		return current.kind === kind ? current.id : undefined;
	};
	const messageId = createMemo(idOf("message"));
	const threadId = createMemo(idOf("thread"));
	const memberId = createMemo(idOf("member"));
	return (
		<Switch
			fallback={
				// Where the inspector is a drawer, there is nothing to draw until something is selected.
				<Pane title="Inspector" class="max-wide:hidden">
					<EmptyState
						icon={MousePointerClick}
						message="Nothing selected."
						description="Select a message to read it in full and see how far it got, a member to see what it is doing and what is waiting for it, or a thread to read it from the start."
						action={
							<ul
								aria-label="Keys"
								class="flex flex-wrap items-center justify-center gap-x-3 gap-y-1 text-xs text-ink-muted"
							>
								<Hint keys={["j", "k"]}>move</Hint>
								<Hint keys={["Enter"]}>open</Hint>
								<Hint keys={["/"]}>search</Hint>
								<Hint keys={["Esc"]}>close</Hint>
							</ul>
						}
					/>
				</Pane>
			}
		>
			<Match when={messageId()}>{(id) => <MessageInspector id={id()} />}</Match>
			<Match when={threadId()}>{(id) => <ThreadInspector id={id()} />}</Match>
			<Match when={memberId()}>{(id) => <MemberInspector id={id()} />}</Match>
		</Switch>
	);
}

function Hint(props: { keys: readonly string[]; children: string }) {
	return (
		<li class="inline-flex items-center gap-1 whitespace-nowrap">
			<For each={props.keys}>
				{(key) => (
					<kbd class="rounded border border-line-strong bg-surface px-1 font-mono text-xs text-ink">
						{key}
					</kbd>
				)}
			</For>
			{props.children}
		</li>
	);
}
