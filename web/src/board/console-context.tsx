import type { JSX } from "@solidjs/web";
import {
	type Accessor,
	createContext,
	createMemo,
	createSignal,
	onSettled,
	useContext,
} from "solid-js";
import { type Api, createApi, type Fetch } from "~/api/client";
import { type Connection, openStream } from "~/api/stream";
import { createPreferences, type PreferenceEnvironment, type Preferences } from "~/lib/preferences";
import { apply, type BoardState, emptyBoard } from "./state";

/** How often relative times are redrawn. */
const TICK_MS = 15_000;

export interface ConsoleValue {
	board: Accessor<BoardState>;
	connection: Accessor<Connection>;
	/** The time relative times are measured from; moves every few seconds. */
	now: Accessor<Temporal.Instant>;
	preferences: Preferences;
	/** The board's JSON routes. */
	api: Api;
	/** The message the keys are on in the feed (`j`, `k`), which is not always the one inspected. */
	cursor: Accessor<string | null>;
	setCursor: (id: string | null) => void;
	/** What the board calls a member: its name, or its id when it has none. */
	nameOf: (id: string, fallback?: string | null) => string;
}

const ConsoleContext = createContext<ConsoleValue>();

export interface ConsoleProviderProps {
	/** Starts listening to the board; tests give their own. */
	stream?: typeof openStream;
	/** Where the JSON routes are fetched from; tests give their own. */
	fetch?: Fetch;
	/** The page the preferences live in; tests give their own. */
	environment?: PreferenceEnvironment;
	children?: JSX.Element;
}

/** Everything the panes share: the board as the stream built it, the clock, the preferences. */
export function ConsoleProvider(props: ConsoleProviderProps) {
	const [board, setBoard] = createSignal<BoardState>(emptyBoard);
	const [connection, setConnection] = createSignal<Connection>("connecting");
	const [now, setNow] = createSignal(Temporal.Now.instant());
	const [cursor, setCursor] = createSignal<string | null>(null);
	const preferences = createPreferences(props.environment);
	const api = createApi(props.fetch);
	const names = createMemo(
		() => new Map(board().members.map((member) => [member.id, member.name])),
	);

	onSettled(() => {
		const listen = props.stream ?? openStream;
		const stop = listen({
			onEvent: (event) => setBoard((state) => apply(state, event)),
			onConnection: setConnection,
		});
		const timer = setInterval(() => setNow(Temporal.Now.instant()), TICK_MS);
		return () => {
			stop();
			clearInterval(timer);
		};
	});

	const value: ConsoleValue = {
		board,
		connection,
		now,
		preferences,
		api,
		cursor,
		setCursor,
		nameOf: (id, fallback) => names().get(id) ?? fallback ?? id,
	};
	return <ConsoleContext value={value}>{props.children}</ConsoleContext>;
}

export function useConsole(): ConsoleValue {
	const value = useContext(ConsoleContext);
	if (!value) throw new Error("useConsole needs a ConsoleProvider above it");
	return value;
}
