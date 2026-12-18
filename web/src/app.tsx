import { useLocation, useNavigate } from "@solidjs/router";
import { createEffect, createMemo, Match, onSettled, Switch } from "solid-js";
import { useConsole } from "~/board/console-context";
import { MEMBERS_PATH, messagePath, parseSelection } from "~/board/selection";
import { Conversations } from "~/components/conversations";
import { MemberPage } from "~/components/member-page";
import { MEMBER_SEARCH_ID, MembersDirectory } from "~/components/members-directory";
import { TopBar } from "~/components/top-bar";
import { isPageKeyTaken } from "~/lib/page-keys";

/**
 * The console: the top bar above one of two places. Conversations are a list, a chat and its
 * details; Members are a directory and a page for each member. Each pane scrolls on its own; the
 * page itself never does.
 */
export function Shell() {
	const location = useLocation();
	const selection = createMemo(() => parseSelection(location.pathname));
	useMemberKeys();
	return (
		<div class="flex h-dvh flex-col">
			<TopBar />
			<Switch fallback={<Conversations />}>
				<Match when={selection().kind === "members"}>
					<MembersDirectory />
				</Match>
				<Match when={selection()}>
					{(current) => (
						<Switch fallback={<Conversations />}>
							<Match when={memberOf(current())}>
								{(member) => <MemberPage id={member().id} tab={member().tab} />}
							</Match>
							<Match when={legacyMessage(current())}>{(id) => <SendOn id={id()} />}</Match>
						</Switch>
					)}
				</Match>
			</Switch>
		</div>
	);
}

type Current = ReturnType<typeof parseSelection>;

function memberOf(selection: Current) {
	return selection.kind === "member" ? selection : false;
}

function legacyMessage(selection: Current) {
	return selection.kind === "message" ? selection.id : false;
}

/**
 * An address from before conversations, `/messages/{id}`: the conversation the message belongs to,
 * with the message selected. Asks the board which that is, and says so while it waits.
 */
function SendOn(props: { id: string }) {
	const { api } = useConsole();
	const navigate = useNavigate();
	createEffect(
		() => props.id,
		(id) => {
			void api.message(id).then(
				(detail) => navigate(messagePath(detail.thread, id), { replace: true }),
				() => navigate("/", { replace: true }),
			);
		},
	);
	return <Conversations />;
}

/** The keys of the members section: `/` goes to the directory's search, `Escape` back up a level. */
function useMemberKeys() {
	const location = useLocation();
	const navigate = useNavigate();
	onSettled(() => {
		const onKey = (event: KeyboardEvent) => {
			if (isPageKeyTaken(event)) return;
			const current = parseSelection(location.pathname);
			if (event.key === "/" && current.kind === "members") {
				const box = document.getElementById(MEMBER_SEARCH_ID);
				if (!(box instanceof HTMLInputElement)) return;
				event.preventDefault();
				box.focus();
				box.select();
			} else if (event.key === "Escape" && current.kind === "member") {
				event.preventDefault();
				navigate(MEMBERS_PATH);
			}
		};
		window.addEventListener("keydown", onKey);
		return () => window.removeEventListener("keydown", onKey);
	});
}
