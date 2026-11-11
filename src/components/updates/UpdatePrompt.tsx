/**
 * ⛔⛔ **THE UPDATE A PRODUCER MEETS AT LAUNCH — TASK-128, § F-32.**
 *
 * ▶ The version, what changed, how large it is, and two buttons. It is the same
 * offer `UpdatesSection` draws inline; the difference is that nothing on screen
 * asked for it, so it is drawn *over* the application rather than inside a panel
 * the producer chose to open.
 *
 * ## ⛔ WHEN IT APPEARS, AND WHEN IT MUST NOT
 *
 * Only for `phase.reason === 'launch'`. ⚠ A *pressed* check already has the
 * producer's eyes on the Settings panel that answered it — putting a modal over
 * that would interrupt somebody with the answer they just asked for.
 *
 * ⛔ **And a launch check only happens at all if the producer opted in.** Rust
 * refuses `update_check('launch')` before opening a socket unless
 * `updateCheckAtLaunch` is set — see `wavelyne_app::update::may_check`. So this
 * dialog cannot appear on a machine whose owner has not asked for it, and that
 * is enforced a layer below the page rather than here.
 *
 * ## ⛔⛔ THE NOTES ARE TEXT, AND THAT IS NOT A STYLE CHOICE
 *
 * `offer.notes` comes off the network, and `OfferNotes` — shared with Settings,
 * see `UpdateOffer.tsx` — is what keeps them text: no markdown renderer and no
 * `dangerouslySetInnerHTML`.
 *
 * ## ⚠ CANCEL IS A REAL ANSWER
 *
 * *Not now* puts the producer back where they were and contacts nothing — see
 * `OfferAnswers`.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { useUpdates, type UpdatePhase } from '../../state/updates';
import { HardButton } from '../hardware/HardButton';
import { focusableIn, useModalKeys, useModalSound } from '../motion/useModal';

import { OfferAnswers, OfferDate, OfferNotes, OfferSize } from './UpdateOffer';

/** *Not now* — the same answer `OfferAnswers` gives, for `Esc`. */
function notNow(): void {
  useUpdates.setState({ phase: { kind: 'idle' } });
}

export function UpdatePrompt() {
  const { t } = useTranslation();
  const phase = useUpdates((state) => state.phase);

  // ⛔⛔ **CR8 — A FAILED INSTALL MADE THE DIALOG VANISH.** Only `found` and
  // `installing` drew anything, so when `update_install` failed the phase
  // became `failed` and the prompt the producer had just pressed *Install* in
  // simply went away: no reason, no sign it had not worked. ▶ The failure is
  // now drawn here, with its reason and a Close.
  //
  // ⚠ **Only a failure of THIS prompt's install.** `failed` carries no check
  // reason, so which failures belong here is decided by the phase before it:
  // a `failed` straight after a *launch* `installing`. A pressed check or
  // install that fails is drawn inline by `UpdatesSection`, and a scrim over
  // that is the interruption the header forbids. ⚠ Tracked by adjusting state
  // during render (React's pattern for "state that follows a prop"), so the
  // failure is on screen in the same commit as the phase change.
  const [previous, setPrevious] = useState<UpdatePhase>(phase);
  const [failure, setFailure] = useState<string | null>(null);
  if (phase !== previous) {
    setPrevious(phase);
    setFailure(
      phase.kind === 'failed' && previous.kind === 'installing' && previous.reason === 'launch'
        ? phase.reason
        : null,
    );
  }

  // ⛔ The offer is only drawn for a launch check. `installing` keeps the dialog
  // up — the producer pressed *Install*, and on Windows the application does not
  // come back from that call, so removing the dialog would leave them looking at
  // an app that appears to have ignored them.
  //
  // ⛔⛔ **AND `installing` IS CHECKED FOR THE REASON AS WELL.** It was not:
  // the clause was unconditional, so pressing *Install* on an inline check in
  // Settings threw this scrim over the whole application — the interruption
  // this module's own header says must not happen for a pressed check, and on
  // top of the inline busy line `UpdatesSection` draws for the same phase.
  const offering =
    (phase.kind === 'found' || phase.kind === 'installing') && phase.reason === 'launch';
  const showing = offering || failure !== null;

  // ⛔⛔ **SB4 — BOTH HALVES BOUND.** This moved focus to itself and did
  // nothing else: no trap, and nothing stopping the application's shortcut
  // dispatcher, so `Space` over the offer started playback behind the scrim.
  // ⚠ `Esc` answers what the dialog is asking: *Not now* over an offer, Close
  // over a failure — and nothing while installing, which cannot be walked away
  // from (on Windows the installer is about to exit the application).
  const keys = useModalKeys<HTMLDivElement>(
    showing,
    failure !== null
      ? () => {
          setFailure(null);
        }
      : phase.kind === 'found'
        ? notNow
        : undefined,
  );
  // ⛔ Its interface sounds: `modal.open` and `modal.close`. ⚠ An offer the
  // launch check finds before anybody has pressed anything appears silently.
  useModalSound(showing);

  // ⛔ **Focus follows the dialog's contents, not only its opening.**
  // `useModalKeys` focuses the first control when the dialog appears; but
  // *Install* replaces the buttons with a busy line, and a failure brings a
  // Close — so the element focus was on is gone, focus falls to `<body>`, and
  // every key after that reaches the application behind the scrim. ▶ Re-seated
  // on the first control, or on the dialog itself when it has none.
  const content = failure !== null ? 'failed' : phase.kind;
  useEffect(() => {
    const element = keys.ref.current;
    if (!showing || element === null) return;
    const active = document.activeElement;
    if (active !== element && element.contains(active)) return;
    (focusableIn(element)[0] ?? element).focus();
  }, [showing, content, keys.ref]);

  if (!showing) return null;

  // ⚠ `installing` has no offer of its own — it is drawn as the same dialog with
  // its buttons replaced, so the version being installed stays on screen.
  const offer = failure === null && phase.kind === 'found' ? phase.offer : null;

  return (
    <div className="wavelyne-modal-scrim" data-testid="update-prompt-scrim">
      <div
        ref={keys.ref}
        role="dialog"
        aria-modal="true"
        aria-label={t('updates.check')}
        tabIndex={-1}
        className="wavelyne-modal wavelyne-update-prompt"
        data-testid="update-prompt"
        onKeyDown={keys.onKeyDown}
      >
        <header className="wavelyne-modal-header" data-fluid-row>
          <h2 className="wavelyne-modal-title" data-testid="update-prompt-version">
            {failure !== null
              ? t('updates.installFailedTitle')
              : offer === null
                ? t('updates.installing')
                : t('updates.found', { version: offer.version })}
          </h2>
        </header>

        {offer !== null && (
          <>
            <OfferDate offer={offer} testId="update-prompt-date" />
            <OfferNotes offer={offer} testId="update-prompt-notes" />
            <OfferSize offer={offer} testId="update-prompt-size" />
          </>
        )}

        {failure !== null ? (
          <>
            {/* ⛔ With the reason. A failure with no reason reads as a broken
                button, and the next launch offers the same install again. */}
            <p
              className="wavelyne-field-description"
              role="alert"
              data-testid="update-prompt-failed"
            >
              {t('updates.installFailed', { reason: failure })}
            </p>
            {/* ⛔ THE LAYOUT PASS (TASK-437I): the one thing left to press is the
                failure's ONE rendered key. */}
            <div className="wavelyne-crash-actions">
              <HardButton
                primary
                data-testid="update-prompt-close"
                onClick={() => {
                  setFailure(null);
                }}
              >
                {t('updates.close')}
              </HardButton>
            </div>
          </>
        ) : phase.kind === 'installing' ? (
          <p className="wavelyne-field-description" role="status" data-testid="update-prompt-busy">
            {t('updates.installing')}
          </p>
        ) : (
          <OfferAnswers testId="update-prompt" />
        )}
      </div>
    </div>
  );
}
