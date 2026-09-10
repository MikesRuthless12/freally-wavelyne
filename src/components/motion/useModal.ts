/**
 * The keyboard contract every modal in Wavelyne owes its user.
 *
 * ⛔ **One implementation, three dialogs.** Settings solved this properly —
 * focus the first thing on the way in, trap `Tab` inside, restore focus on the
 * way out, close on `Esc`, and stop the application's shortcut dispatcher
 * seeing keys meant for the dialog. The agreement's review mode and the crash
 * report each re-implemented only the `Esc` half and got no trap and no focus
 * return, so a keyboard user could `Tab` out of a dialog that was still
 * covering the window and then had nothing to `Tab` back to.
 *
 * ⚠ The cut is already shared this way — `useCut` is one implementation for
 * three shapes. The keyboard contract is the piece of the same contract that
 * stayed local, which is why the next modal inherited the motion for free and
 * the accessibility not at all.
 *
 * ⚠ **Wrapping, not blocking.** `Tab` at the last control has to go somewhere;
 * going nowhere reads as a frozen dialog.
 */

import { useCallback, useEffect, useRef } from 'react';

/**
 * Everything focusable inside an element, in tab order.
 *
 * ⚠ `:not(:disabled)` and `[tabindex="-1"]` both matter: a disabled button is
 * not a stop, and neither is something only reachable programmatically. The
 * agreement's *Agree* button is disabled until the text has been read, so a
 * trap that counted it would park focus on a control that cannot be pressed.
 */
export function focusableIn(root: HTMLElement): HTMLElement[] {
  return [
    ...root.querySelectorAll<HTMLElement>(
      'a[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])',
    ),
  ];
}

export interface ModalKeys<T extends HTMLElement> {
  /** Put this on the dialog element. */
  readonly ref: React.RefObject<T | null>;
  readonly onKeyDown: (event: React.KeyboardEvent<T>) => void;
}

/**
 * Focus, the trap, and `Esc`.
 *
 * @param open whether the dialog is on screen
 * @param onClose what `Esc` does — ⛔ pass `undefined` for a dialog that must
 *   not be dismissible, which is § F-27's first-run gate. It still gets the
 *   trap and the focus handling; it simply has no way out.
 */
export function useModalKeys<T extends HTMLElement>(
  open: boolean,
  onClose?: () => void,
): ModalKeys<T> {
  const ref = useRef<T>(null);

  // ⚠ Remembered on the way in, restored on the way out. Without it a keyboard
  // user lands at the top of the document and has to find their place again.
  //
  // ⛔ **Restored from the cleanup, so an unmount counts as closing.** Settings
  // stays mounted and flips `open`, but the agreement and the crash report are
  // rendered conditionally by their parents and simply disappear — so a version
  // of this that only watched `open` go false returned focus for one modal out
  // of three, and looked correct in the one place it was tested.
  useEffect(() => {
    if (!open) return;
    const opener = document.activeElement;
    return () => {
      if (opener instanceof HTMLElement) opener.focus();
    };
  }, [open]);

  useEffect(() => {
    if (!open) return;
    // The first focusable thing, so the modal is usable from the keyboard the
    // instant it appears.
    const element = ref.current;
    if (element !== null) focusableIn(element)[0]?.focus();
  }, [open]);

  const onKeyDown = useCallback(
    (event: React.KeyboardEvent<T>) => {
      // ⛔ Stops the application's dispatcher seeing keys meant for the modal.
      event.stopPropagation();

      if (event.key === 'Escape' && onClose !== undefined) {
        event.preventDefault();
        onClose();
        return;
      }
      if (event.key !== 'Tab' || ref.current === null) return;

      const focusable = focusableIn(ref.current);
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (first === undefined || last === undefined) return;

      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    },
    [onClose],
  );

  return { ref, onKeyDown };
}
