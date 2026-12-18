import ListFilter from "@lucide/solid/icons/list-filter";
import Search from "@lucide/solid/icons/search";
import X from "@lucide/solid/icons/x";
import { useLocation, useNavigate } from "@solidjs/router";
import { createEffect, createMemo, createUniqueId, For, onCleanup, Show } from "solid-js";
import { useConsole } from "~/board/console-context";
import {
	type Filters,
	isFiltered,
	MAX_QUERY_CHARS,
	noFilters,
	toSearch,
	withFilters,
} from "~/board/filters";
import { cx } from "~/ui/cx";

/** The id of the search box, which `/` focuses. */
export const SEARCH_ID = "thread-search";

/** How long typing pauses before the words are searched for. */
const TYPING_MS = 250;

const control =
	"h-8 rounded-md border border-line-strong bg-surface px-2 text-sm text-ink placeholder:text-ink-faint";

/**
 * What narrows the conversation list: words always in reach, and under "Filters" the tag, a member,
 * public or private, and what is still awaiting acknowledgement. The filters
 * live in the address (`?tag=billing&q=invoice`), so they survive a reload and the back button,
 * and every change goes through it: the bar draws what the address says.
 */
export function ThreadFilters(props: { filters: () => Filters }) {
	const { board, nameOf } = useConsole();
	const location = useLocation();
	const navigate = useNavigate();
	const tags = createUniqueId();
	const go = (change: Partial<Filters>, replace = false) => {
		const next = withFilters(props.filters(), change);
		navigate(`${location.pathname}${toSearch(next)}`, { replace });
	};

	const knownTags = createMemo(() =>
		[...new Set(board().messages.flatMap((message) => message.tags))].sort(),
	);
	const authors = createMemo(() => {
		const members = board().members.map((member) => ({
			id: member.id,
			label: nameOf(member.id, member.name),
		}));
		const from = props.filters().from;
		if (from !== "" && !members.some((member) => member.id === from)) {
			members.push({ id: from, label: from });
		}
		return members.sort((a, b) => a.label.localeCompare(b.label));
	});

	const active = () => {
		const f = props.filters();
		return [f.tag !== "", f.from !== "", f.visibility !== "all", f.pending].filter(Boolean).length;
	};
	return (
		<search aria-label="Filter conversations" class="flex flex-col gap-2">
			<TextFilter
				id={SEARCH_ID}
				label="Search conversations"
				placeholder="Search conversations  ( / )"
				type="search"
				icon
				maxLength={MAX_QUERY_CHARS}
				value={() => props.filters().q}
				typing
				onCommit={(q) => go({ q }, true)}
				class="w-full"
			/>
			<details class="group" open={active() > 0}>
				<summary class="inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-md px-1.5 text-sm text-ink-muted select-none hover:bg-tint hover:text-ink">
					<ListFilter class="size-4" aria-hidden="true" />
					Filters
					<Show when={active() > 0}>
						<span class="rounded-full bg-accent px-1.5 text-xs font-medium text-on-accent">
							{active()}
						</span>
					</Show>
				</summary>
				<div class="mt-2 flex flex-col gap-2">
					<div class="flex flex-wrap items-center gap-2">
						<TextFilter
							label="Tag"
							placeholder="Tag"
							list={tags}
							value={() => props.filters().tag}
							onCommit={(tag) => go({ tag })}
							class="w-24"
						/>
						<datalist id={tags}>
							<For each={knownTags()}>{(tag) => <option value={tag} />}</For>
						</datalist>
						<select
							aria-label="Member"
							class={cx(control, "min-w-32 max-w-44 flex-1")}
							onChange={(event) => go({ from: event.currentTarget.value })}
						>
							<option value="" selected={props.filters().from === ""}>
								Any member
							</option>
							<For each={authors()}>
								{(author) => (
									<option value={author.id} selected={props.filters().from === author.id}>
										{author.label}
									</option>
								)}
							</For>
						</select>
					</div>
					<div class="flex flex-wrap items-center gap-2">
						<select
							aria-label="Visibility"
							class={cx(control, "flex-none")}
							onChange={(event) =>
								go({ visibility: event.currentTarget.value as Filters["visibility"] })
							}
						>
							<option value="all" selected={props.filters().visibility === "all"}>
								Public and private
							</option>
							<option value="public" selected={props.filters().visibility === "public"}>
								Public only
							</option>
							<option value="private" selected={props.filters().visibility === "private"}>
								Private only
							</option>
						</select>
						<label
							title="Conversations with a message addressed to a member (privately, by @mention or in its thread) that it hasn't acknowledged yet"
							class="inline-flex h-8 cursor-pointer items-center gap-2 rounded-md border border-line-strong bg-surface px-2 text-sm select-none hover:bg-tint has-checked:border-accent has-checked:bg-soft has-focus-visible:outline-2 has-focus-visible:outline-offset-1 has-focus-visible:outline-accent"
						>
							<input
								type="checkbox"
								class="size-4 accent-accent"
								checked={props.filters().pending}
								onChange={(event) => go({ pending: event.currentTarget.checked })}
							/>
							Awaiting acknowledgement
						</label>
					</div>
				</div>
			</details>
			<Show when={isFiltered(props.filters())}>
				<button
					type="button"
					class="inline-flex h-7 items-center gap-1 self-start rounded-md px-1.5 text-sm text-ink-muted hover:bg-tint hover:text-ink"
					onClick={() => navigate(`${location.pathname}${toSearch(noFilters)}`)}
				>
					<X class="size-4" aria-hidden="true" />
					Clear filters
				</button>
			</Show>
		</search>
	);
}

interface TextFilterProps {
	id?: string;
	label: string;
	placeholder: string;
	type?: "search" | "text";
	/** A magnifier inside the box. */
	icon?: boolean;
	list?: string;
	maxLength?: number;
	/** What the address says now. */
	value: () => string;
	/** Apply as the operator types, after a pause, instead of when they finish. */
	typing?: boolean;
	onCommit: (value: string) => void;
	class?: string;
}

/**
 * A text box whose text is a filter. The address is the truth: the box follows it when it changes
 * from anywhere else (back, clear), and tells it what was typed, never writing over what is being
 * typed. In the search box, Escape clears it, and blurs it when it is already empty.
 */
function TextFilter(props: TextFilterProps) {
	let input: HTMLInputElement | undefined;
	let timer: ReturnType<typeof setTimeout> | undefined;
	// What this box last sent the address, so the echo of it isn't written back over the typing.
	let sent: string | undefined;
	onCleanup(() => clearTimeout(timer));

	const commit = () => {
		clearTimeout(timer);
		const text = (input?.value ?? "").trim();
		if (text === sent) return;
		sent = text;
		props.onCommit(text);
	};

	createEffect(
		() => props.value(),
		(value) => {
			if (value === sent) return;
			sent = value;
			if (input && input.value !== value) input.value = value;
		},
	);

	return (
		<div class={cx("relative", props.class)}>
			<Show when={props.icon}>
				<Search
					class="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-ink-faint"
					aria-hidden="true"
				/>
			</Show>
			<input
				ref={input}
				// Only what the box starts with: once typed in, it belongs to whoever is typing.
				defaultValue={props.value()}
				id={props.id}
				type={props.type ?? "text"}
				aria-label={props.label}
				placeholder={props.placeholder}
				list={props.list}
				maxlength={props.maxLength}
				autocomplete="off"
				spellcheck={false}
				class={cx(control, "w-full", props.icon && "pl-8")}
				onInput={() => {
					if (!props.typing) return;
					clearTimeout(timer);
					timer = setTimeout(commit, TYPING_MS);
				}}
				onChange={commit}
				onKeyDown={(event) => {
					if (event.key === "Enter") {
						commit();
					} else if (event.key === "Escape" && props.typing) {
						event.preventDefault();
						if (event.currentTarget.value === "") {
							event.currentTarget.blur();
						} else {
							event.currentTarget.value = "";
							commit();
						}
					}
				}}
			/>
		</div>
	);
}
