import Check from "@lucide/solid/icons/check";
import { For, Show } from "solid-js";
import type { ThreadMessage } from "~/api/types.gen";
import { reactionsOf } from "~/board/chat";
import { useConsole } from "~/board/console-context";
import { Avatar } from "~/ui/avatar";

/**
 * Who acknowledged a message, as a chat shows reactions: one pill per emoji with how many gave it,
 * and a check for those who acknowledged without one. Hovering or focusing a pill lists the
 * members behind it; screen readers get the same names as text.
 */
export function Reactions(props: { message: ThreadMessage }) {
	const { nameOf } = useConsole();
	const reactions = () => reactionsOf(props.message);
	return (
		<Show when={reactions().length > 0}>
			<ul class="relative z-10 mt-1.5 flex flex-wrap gap-1" aria-label="Acknowledgements">
				<For each={reactions()} keyed={(reaction) => String(reaction.emoji)}>
					{(reaction) => {
						const names = () => reaction().members.map((member) => nameOf(member.id, member.name));
						return (
							<li class="group/reaction relative">
								<button
									type="button"
									class="inline-flex h-6 cursor-default items-center gap-1 rounded-full border border-line bg-surface px-2 text-sm outline-none hover:bg-tint focus-visible:outline-2 focus-visible:outline-accent"
								>
									<Show
										when={reaction().emoji}
										fallback={<Check class="size-3.5 text-ok" aria-hidden="true" />}
									>
										{(emoji) => <span aria-hidden="true">{emoji()}</span>}
									</Show>
									<span class="text-xs font-medium text-ink-muted tabular-nums" aria-hidden="true">
										{reaction().members.length}
									</span>
									<span class="sr-only">
										{names().join(", ")}{" "}
										{reaction().emoji ? `reacted ${reaction().emoji}` : "acknowledged"}
									</span>
								</button>
								<div
									aria-hidden="true"
									class="pointer-events-none absolute bottom-full left-0 z-30 mb-1 hidden w-max max-w-64 min-w-36 rounded-lg border border-line-strong bg-surface p-2 text-ink shadow-xl group-focus-within/reaction:block group-hover/reaction:block"
								>
									<p class="mb-1 flex items-center gap-1.5 text-xs font-semibold text-ink-muted">
										<Show
											when={reaction().emoji}
											fallback={<Check class="size-3.5 text-ok" aria-hidden="true" />}
										>
											{(emoji) => <span class="text-base">{emoji()}</span>}
										</Show>
										{reaction().members.length}{" "}
										{reaction().emoji ? "reacted" : "acknowledged without an emoji"}
									</p>
									<ul class="flex flex-col gap-1">
										<For each={reaction().members}>
											{(member) => (
												<li class="flex items-center gap-2">
													<Avatar id={member.id} name={nameOf(member.id, member.name)} size="sm" />
													<span class="truncate">{nameOf(member.id, member.name)}</span>
												</li>
											)}
										</For>
									</ul>
								</div>
							</li>
						);
					}}
				</For>
			</ul>
		</Show>
	);
}
