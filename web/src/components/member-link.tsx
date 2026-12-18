import type { JSX } from "@solidjs/web";
import { useFilterSearch } from "~/board/filters";
import { memberPath } from "~/board/selection";
import { cx } from "~/ui/cx";

export interface MemberLinkProps {
	id: string;
	class?: string | undefined;
	children: JSX.Element;
}

/**
 * A link to a member in the inspector. Above the stretched link a feed card puts over its whole
 * area, so it takes the click that is on the name and the card takes the rest.
 */
export function MemberLink(props: MemberLinkProps) {
	const search = useFilterSearch();
	return (
		<a
			href={memberPath(props.id) + search()}
			class={cx("relative z-10 hover:underline focus-visible:underline", props.class)}
		>
			{props.children}
		</a>
	);
}
