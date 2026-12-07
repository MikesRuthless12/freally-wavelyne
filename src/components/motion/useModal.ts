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

import { playMove } from '../../lib/interfaceSounds';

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

  // ⛔⛔ **FOCUS LOST TO `<body>` COMES BACK IN** — M3's closeout probe
  // (2026-10-31). ▶ A modal that stays open while its contents change can
  // unmount the very control that holds focus — Settings ▸ MIDI's *Learn* did —
  // and focus falls to `<body>`, where this dialog hears neither `Esc` nor
  // `Tab` while it still covers the window. The agreement (CRB18) and the update
  // prompt each patched that fall for themselves; this is the floor under all.
  //
  // ⚠ **Only a fall to nowhere** — `<body>`, or a control of this dialog that
  // was switched off while it held focus, which takes no keys either (React
  // reuses a button across two branches of one shape: Learn's Cancel became a
  // disabled Forget). Focus a component moved on purpose — into a nested
  // dialog, to the control that replaced the one it lost — is left where it
  // is: this runs after the DOM change that caused it, so any such move has
  // already landed. ⚠ No scroll, so a long panel stays where the producer had
  // it.
  useEffect(() => {
    const element = ref.current;
    if (!open || element === null) return undefined;
    const watch = new MutationObserver(() => {
      const active = document.activeElement;
      const lost =
        active === null ||
        active === document.body ||
        (element.contains(active) && active.matches(':disabled'));
      if (!lost || !element.isConnected) return;
      (focusableIn(element)[0] ?? element).focus({ preventScroll: true });
    });
    watch.observe(element, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['disabled', 'hidden', 'inert'],
    });
    return () => {
      watch.disconnect();
    };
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

/**
 * ⛔⛔ **A dialog's sounds: `modal.open` as it opens, `modal.close` as it
 * closes** — the Freally family's interface sounds (`lib/interfaceSounds.ts`).
 *
 * ⚠ **A separate hook from [[useModalKeys]], on purpose**: the menus share the
 * keyboard contract and are not dialogs, and a whoosh on every menu is a sound
 * a producer turns off.
 *
 * - **A change of `open` sounds; the first render does not.** A dialog already
 *   open when it mounts was not opened by a hand — the first-run agreement, the
 *   update question. ⚠ Pass `opensOnMount` for a dialog its parent mounts ON a
 *   press (the agreement's review, a crash report), which has no `false` to
 *   change from.
 * - **Unmounting while open is closing**: the agreement and the crash report
 *   simply disappear when answered.
 * - ⚠ **React's development double effects make no sound.** A mount's simulated
 *   unmount is followed at once by the remount, so the close it would play is
 *   deferred a microtask and dropped when the dialog turns out to be alive.
 */
export function useModalSound(open: boolean, opensOnMount = false): void {
  const was = useRef<boolean | null>(null);
  const alive = useRef(false);

  useEffect(() => {
    const before = was.current;
    was.current = open;
    if (before === null) {
      if (open && opensOnMount) playMove('modal.open');
      return;
    }
    if (before !== open) playMove(open ? 'modal.open' : 'modal.close');
  }, [open, opensOnMount]);

  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
      queueMicrotask(() => {
        if (!alive.current && was.current === true) playMove('modal.close');
      });
    };
  }, []);
}
