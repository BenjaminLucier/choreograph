import { EmptyState } from "~/ui/states";
import { Pane } from "./pane";

/** What the inspector shows until something is selected. */
export function InspectorPane() {
	return (
		<Pane title="Inspector">
			<EmptyState
				message="Nothing selected."
				description="Select a message to read its full text, see who it was for and how far it got; a member to see its status, what it follows and what is waiting for it; or a thread to read it from its first message."
			/>
		</Pane>
	);
}
