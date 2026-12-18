import { useLocation } from "@solidjs/router";
import { createMemo, Match, Switch } from "solid-js";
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
				<Pane title="Inspector">
					<EmptyState
						message="Nothing selected."
						description="Select a message to read its full text, see who it was for and how far it got; a member to see its status, what it follows and what is waiting for it; or a thread to read it from its first message. J and K move through the feed, Enter opens the message."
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
