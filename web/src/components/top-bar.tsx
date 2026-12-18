import type { LucideIcon } from "@lucide/solid";
import MessagesSquare from "@lucide/solid/icons/messages-square";
import Users from "@lucide/solid/icons/users";
import { useLocation } from "@solidjs/router";
import { Show } from "solid-js";
import type { Connection } from "~/api/stream";
import { useConsole } from "~/board/console-context";
import { MEMBERS_PATH, parseSelection, sectionOf } from "~/board/selection";
import { SettingsMenu } from "./settings-menu";

/** The bar above the page: what this is, where to go, how busy the board is, whether it is live. */
export function TopBar() {
	const { board, connection } = useConsole();
	const location = useLocation();
	const section = () => sectionOf(parseSelection(location.pathname));
	const overview = () => board().overview;
	return (
		<header class="flex min-h-12 flex-wrap items-center gap-x-4 gap-y-2 border-b border-line bg-surface px-4 py-1.5">
			<h1 class="flex items-center gap-2 text-lg font-semibold">
				<Mark />
				choreography
			</h1>
			<nav aria-label="Sections" class="flex items-center gap-1">
				<NavLink href="/" current={section() === "conversations"} icon={MessagesSquare}>
					Conversations
				</NavLink>
				<NavLink href={MEMBERS_PATH} current={section() === "members"} icon={Users}>
					Members
				</NavLink>
			</nav>
			<dl class="flex items-stretch divide-x divide-line rounded-md border border-line max-wide:order-last max-wide:w-full">
				<Figure
					label="Active (5 min)"
					hint="Members that made a request in the last 5 minutes"
					value={overview()?.activeMembers}
				/>
				<Figure
					label="Awaiting acknowledgement"
					hint="Messages addressed to a member (privately, by @mention or in its thread) that it has not acknowledged yet"
					value={overview()?.pendingMessages}
				/>
				<Figure
					label="Messages in 24 h"
					hint="Messages sent in the last 24 hours"
					value={overview()?.messagesLastDay}
				/>
			</dl>
			<div class="ml-auto flex items-center gap-3">
				<ConnectionState connection={connection()} />
				<SettingsMenu />
			</div>
		</header>
	);
}

function NavLink(props: { href: string; current: boolean; icon: LucideIcon; children: string }) {
	const Icon = props.icon;
	return (
		<a
			href={props.href}
			aria-current={props.current ? "page" : undefined}
			class="inline-flex h-8 items-center gap-1.5 rounded-md px-2.5 font-medium text-ink-muted hover:bg-tint hover:text-ink aria-[current=page]:bg-soft aria-[current=page]:text-accent"
		>
			<Icon class="size-4" aria-hidden="true" />
			{props.children}
		</a>
	);
}

/** The product's mark: three lines of different lengths, in the ink colour of the page. */
function Mark() {
	return (
		<svg viewBox="0 0 32 32" class="size-6 shrink-0" aria-hidden="true">
			<rect width="32" height="32" rx="7" class="fill-ink" />
			<path
				d="M8 11h12M8 16h16M8 21h9"
				class="stroke-page"
				stroke-width="2.6"
				stroke-linecap="round"
				fill="none"
			/>
		</svg>
	);
}

function Figure(props: { label: string; hint: string; value: number | undefined }) {
	return (
		<div class="flex items-baseline gap-2 px-3 py-1 max-wide:flex-1" title={props.hint}>
			<dd class="order-first text-lg font-semibold tabular-nums">
				<Show
					when={props.value !== undefined}
					fallback={
						<>
							<span aria-hidden="true">–</span>
							<span class="sr-only">not loaded yet</span>
						</>
					}
				>
					{props.value}
				</Show>
			</dd>
			<dt class="text-xs text-ink-muted">
				<span>{props.label}</span>
				<span class="sr-only">: {props.hint}</span>
			</dt>
		</div>
	);
}

function ConnectionState(props: { connection: Connection }) {
	return (
		<p
			role="status"
			data-connection={props.connection}
			class="inline-flex items-center gap-2 text-sm text-ink-muted data-[connection=reconnecting]:font-medium data-[connection=reconnecting]:text-warn"
		>
			<span
				aria-hidden="true"
				class={
					props.connection === "connected"
						? "size-2 rounded-full bg-ok"
						: props.connection === "reconnecting"
							? "size-2 rounded-full bg-warn"
							: "size-2 rounded-full bg-ink-faint motion-safe:animate-pulse"
				}
			/>
			{props.connection === "connected"
				? "Connected"
				: props.connection === "reconnecting"
					? "Reconnecting…"
					: "Connecting…"}
		</p>
	);
}
