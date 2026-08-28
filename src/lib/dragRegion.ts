/**
 * ⛔ **What a custom titlebar's drag region must NOT swallow.**
 *
 * ⛔ **The classic bug in every custom titlebar ever written**: the drag
 * handler goes on the bar, the buttons are inside the bar, and the OS move loop
 * starts on `mousedown` — so the click never completes and the close button does
 * nothing. It is not subtle once you see it and it is invisible until you try to
 * press something.
 *
 * ⛔ **The list is by ROLE, not by tag name.** A `<div role="slider">` in the
 * transport is as interactive as a `<button>`, and the drag region swallowing it
 * would be the same bug wearing different markup.
 *
 * ⚠ **One copy, because there are two titlebars.** The application's and a
 * detached panel's — and the panel's was written with a `button`-only selector,
 * so the first non-button control added to it would have reintroduced the bug.
 * Found by the Phase Gate 5 review.
 */
export function isInteractive(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  return (
    target.closest(
      'button, a, input, select, textarea, [role="button"], [role="slider"], [role="menuitem"], [contenteditable="true"]',
    ) !== null
  );
}
