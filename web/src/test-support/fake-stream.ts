import type { Connection, openStream, StreamHandlers } from "~/api/stream";
import type { StreamEvent } from "~/api/types.gen";

/** Stands in for the stream, so a test says what the board does and when. */
export function fakeStream() {
	let handlers: StreamHandlers | undefined;
	const stream: typeof openStream = (given) => {
		handlers = given;
		given.onConnection("connecting");
		return () => {
			handlers = undefined;
		};
	};
	return {
		stream,
		/** Whether the console has started listening. */
		get listening() {
			return handlers !== undefined;
		},
		emit(event: StreamEvent) {
			handlers?.onEvent(event);
		},
		connection(connection: Connection) {
			handlers?.onConnection(connection);
		},
	};
}
