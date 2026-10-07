/**
 * The first-run agreement — § F-27.
 *
 * ⛔ **Nothing works until the user chooses Agree.** No project opens, nothing
 * plays, nothing exports, nothing saves. This is full-window, above everything,
 * and it has **no dismiss and no `Esc`** — the two things every other modal in
 * Wavelyne has, deliberately absent here.
 *
 * ⛔ **The text is `EULA.md`'s text**, rendered from the file the repository
 * ships. Never a second copy in a component.
 *
 * ⚠ *Decline* is not a penalty. It leaves the application inert with the
 * agreement reopenable, and accepting later makes it usable immediately —
 * nothing already saved is touched.
 *
 * ⚠ **Scroll to the end before *Agree* enables.** ⛔ And it enables immediately
 * when the text is shorter than the box: a button that can never be reached
 * because there is nothing to scroll is a dead application, and that is exactly
 * what a large window on a short agreement would produce.
 */

import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { EULA_TEXT, acceptEula, declineEula } from '../../state/eula';
import { focusableIn, useModalKeys, useModalSound } from '../motion/useModal';
import { HardButton } from '../hardware/HardButton';

/** How close to the bottom counts as the end. ⚠ Sub-pixel scroll heights are real. */
const BOTTOM_SLACK = 8;

export function Eula({
  review = false,
  onClose,
}: {
  /**
   * Reading it again from Settings → About rather than being asked to agree.
   *
   * ⚠ The same component, because the *text* must be the same text — a
   * separate "view the agreement" screen is a second place the agreement can be
   * rendered, and one of them will eventually be the stale one.
   */
  review?: boolean;
  onClose?: () => void;
}) {
  const { t } = useTranslation();
  const [reachedEnd, setReachedEnd] = useState(false);
  const [declined, setDeclined] = useState(false);
  const body = useRef<HTMLDivElement>(null);
  // ⛔ **`onClose` only in review mode.** `Esc` closes the agreement when it is
  // being read again; § F-27's first-run gate deliberately has no way out, and
  // passing `undefined` gives it the focus trap without giving it a dismissal.
  const keys = useModalKeys<HTMLDivElement>(true, review ? onClose : undefined);
  // ⛔ Its interface sounds. ⚠ The review is mounted ON a press, so it opens
  // with `modal.open`; the first-run gate is there when the window opens and
  // only closes with a sound, once agreed to.
  useModalSound(true, review);

  /** ⛔ Enables immediately when there is nothing to scroll. */
  const checkEnd = useCallback(() => {
    const element = body.current;
    if (element === null) return;
    const atEnd =
      element.scrollTop + element.clientHeight >= element.scrollHeight - BOTTOM_SLACK ||
      element.scrollHeight <= element.clientHeight;
    if (atEnd) setReachedEnd(true);
  }, []);

  useEffect(() => {
    checkEnd();
  }, [checkEnd, declined]);

  // ⛔⛔ CRB18: **the card changes, so focus has to be put back inside it.**
  // `useModalKeys` focuses the first control when the dialog OPENS, and this
  // one is open the whole time — so *Decline* unmounted the focused button,
  // left focus on `<body>`, and the next `Tab` walked out through the opaque
  // scrim into the titlebar (the trap only runs on a key pressed inside the
  // dialog). Same on *Read it again*.
  const dialog = keys.ref;
  useEffect(() => {
    const element = dialog.current;
    if (element !== null) focusableIn(element)[0]?.focus();
  }, [dialog, declined]);

  if (review) {
    return (
      <div className="wavelyne-modal-scrim wavelyne-eula-scrim" data-testid="eula-scrim">
        <div
          ref={keys.ref}
          role="dialog"
          aria-modal="true"
          aria-label={t('eula.title')}
          data-testid="eula"
          className="wavelyne-modal wavelyne-eula"
          onKeyDown={keys.onKeyDown}
        >
          <header className="wavelyne-modal-header" data-fluid-row>
            <h2 className="wavelyne-modal-title">{t('eula.title')}</h2>
            <span className="wavelyne-region-fill" aria-hidden="true" />
            <button
              type="button"
              className="wavelyne-modal-close"
              aria-label={t('settings.close')}
              data-testid="eula-close"
              onClick={onClose}
            >
              ✕
            </button>
          </header>
          <div
            tabIndex={0}
            role="document"
            aria-label={t('eula.title')}
            data-testid="eula-text"
            className="wavelyne-eula-body"
          >
            <pre className="wavelyne-eula-pre">{EULA_TEXT}</pre>
          </div>
        </div>
      </div>
    );
  }

  if (declined) {
    return (
      <div className="wavelyne-modal-scrim wavelyne-eula-scrim" data-testid="eula-declined">
        <div
          // ⛔ The trap belongs here too. `App`'s `if (!accepted) return` gates
          // the **shortcut dispatcher**, not focusable controls — so without
          // this a keyboard user could Tab straight out of the declined card,
          // through the opaque scrim, into the titlebar's panel buttons and the
          // window controls, and press them. § F-27's "nothing works until
          // Agree" held by mouse and not by keyboard, in this one state.
          ref={keys.ref}
          role="dialog"
          aria-modal="true"
          aria-label={t('eula.declinedTitle')}
          className="wavelyne-modal wavelyne-eula wavelyne-eula-inert"
          onKeyDown={keys.onKeyDown}
        >
          <h2 className="wavelyne-modal-title">{t('eula.declinedTitle')}</h2>
          <p className="wavelyne-field-description">{t('eula.declinedBody')}</p>
          {/* ⚠ A single button. The application is inert, not broken, and there
              is exactly one thing to do from here. */}
          <HardButton
            primary
            data-testid="eula-reopen"
            title={t('eula.readAgainHint')}
            onClick={() => {
              setDeclined(false);
              setReachedEnd(false);
            }}
          >
            {t('eula.readAgain')}
          </HardButton>
        </div>
      </div>
    );
  }

  return (
    <div className="wavelyne-modal-scrim wavelyne-eula-scrim" data-testid="eula-scrim">
      <div
        role="dialog"
        aria-modal="true"
        aria-label={t('eula.title')}
        ref={keys.ref}
        data-testid="eula"
        className="wavelyne-modal wavelyne-eula"
        // ⛔ The trap and the focus handling, but **no `Esc`** — `useModalKeys`
        // was passed no `onClose`, so there is deliberately no way out. § F-27:
        // a first-run gate a stray key press gets past is not a gate.
        onKeyDown={keys.onKeyDown}
      >
        <header className="wavelyne-modal-header" data-fluid-row>
          <h2 className="wavelyne-modal-title">{t('eula.title')}</h2>
          <span className="wavelyne-region-fill" aria-hidden="true" />
        </header>

        {/* ⚠ `tabIndex={0}`: a scrollable region has to be reachable from the
            keyboard, or *Agree* can never be enabled without a mouse — which
            would make the whole application unusable for a keyboard user. */}
        <div
          ref={body}
          tabIndex={0}
          role="document"
          aria-label={t('eula.title')}
          data-testid="eula-text"
          className="wavelyne-eula-body"
          onScroll={checkEnd}
        >
          {/* ⛔ The file's text, verbatim. It is Markdown and it is shown as
              plain text on purpose: rendering it would mean a Markdown renderer
              deciding what a legal document looks like, and any renderer bug
              becomes a clause nobody can read. */}
          <pre className="wavelyne-eula-pre">{EULA_TEXT}</pre>
        </div>

        <footer className="wavelyne-eula-actions" data-fluid-row>
          <span className="wavelyne-field-description" data-testid="eula-hint">
            {reachedEnd ? t('eula.readIt') : t('eula.scrollToEnd')}
          </span>
          <span className="wavelyne-region-fill" aria-hidden="true" />
          <HardButton
            data-testid="eula-decline"
            onClick={() => {
              declineEula();
              setDeclined(true);
            }}
          >
            {t('eula.decline')}
          </HardButton>
          <HardButton
            primary
            data-testid="eula-agree"
            disabled={!reachedEnd}
            onClick={() => {
              acceptEula();
            }}
          >
            {t('eula.agree')}
          </HardButton>
        </footer>
      </div>
    </div>
  );
}
