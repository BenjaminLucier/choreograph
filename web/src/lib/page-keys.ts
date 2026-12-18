// Copied, trimmed, from logos `behaviors/page-keys` and `behaviors/ime` (reference only): when the
// page's own shortcuts must leave a key press alone.

/** Whether keys from `target` are typing: a text field, a native select, or editable content. */
export function isTypingTarget(target: EventTarget | null): boolean {
	if (!(target instanceof HTMLElement)) return false;
	return (
		target.tagName === "INPUT" ||
		target.tagName === "TEXTAREA" ||
		target.tagName === "SELECT" ||
		target.isContentEditable
	);
}

/** Composite widgets whose arrows and letters are their own, not the page's. */
const OWNS_KEYS =
	'[role="combobox"], [role="listbox"], [role="menu"], [role="menubar"], [role="grid"], [role="tablist"], [role="radiogroup"], [role="slider"], [role="separator"][tabindex]';

/** What a focused Enter presses: that key there is the control's, not the page's. */
const ACTIVATES =
	'button, a[href], summary, [role="button"], [role="link"], [role="checkbox"], [role="switch"]';

export type PageKeyEvent = Pick<
	KeyboardEvent,
	| "defaultPrevented"
	| "target"
	| "key"
	| "isComposing"
	| "keyCode"
	| "ctrlKey"
	| "metaKey"
	| "altKey"
	| "shiftKey"
>;

/**
 * Whether the page's shortcuts should leave this key press alone: an input method's composition,
 * a modifier held, a text field, a key a widget already handled, Enter on a focused button or
 * link (which presses it), a composite widget's own keys, or a modal dialog or popover being open.
 */
export function isPageKeyTaken(event: PageKeyEvent): boolean {
	if (event.isComposing || event.keyCode === 229) return true;
	if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return true;
	if (event.defaultPrevented || isTypingTarget(event.target)) return true;
	if (event.target instanceof Element) {
		if (event.key === "Enter" && event.target.closest(ACTIVATES)) return true;
		if (event.target.closest(OWNS_KEYS)) return true;
	}
	// A popover that is open (the settings) has Escape and the arrows for itself.
	return document.querySelector("dialog:modal, :popover-open") !== null;
}
