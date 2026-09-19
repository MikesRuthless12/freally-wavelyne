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
 * `offer.notes` comes off the network. React escaping it is the whole of what
 * stops a release note doing anything the page can do, so there is deliberately
 * no markdown renderer and no `dangerouslySetInnerHTML` anywhere in this file.
 * ⚠ `white-space: pre-wrap` on `.wavelyne-update-notes` is what gives a list
 * its line breaks — the newlines come from `CHANGELOG.md`, not from markup.
 *
 * ## ⚠ CANCEL IS A REAL ANSWER
 *
 * *Not now* puts the producer back where they were and contacts nothing. It does
 * not defer, schedule, or remember — the next launch asks again, because a
 * dialog that silently stops appearing is how somebody stays on a broken build.
 */

import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import { installUpdate, useUpdates } from '../../state/updates';

import { readableBytes, readableDate } from './format';

export function UpdatePrompt() {
  const { t } = useTranslation();
  const phase = useUpdates((state) => state.phase);
  const dialog = useRef<HTMLDivElement>(null);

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
  const showing =
    (phase.kind === 'found' || phase.kind === 'installing') && phase.reason === 'launch';

  // ⚠ Focus moves to the dialog when it opens. Without this the producer's
  // keyboard is still in the application behind a modal that owns the screen.
  useEffect(() => {
    if (showing) dialog.current?.focus();
  }, [showing]);

  if (!showing) return null;

  // ⚠ `installing` has no offer of its own — it is drawn as the same dialog with
  // its buttons replaced, so the version being installed stays on screen.
  const offer = phase.kind === 'found' ? phase.offer : null;
  const date = offer === null ? null : readableDate(offer.date, 'date');

  return (
    <div className="wavelyne-modal-scrim" data-testid="update-prompt-scrim">
      <div
        ref={dialog}
        role="dialog"
        aria-modal="true"
        aria-label={t('updates.check')}
        tabIndex={-1}
        className="wavelyne-modal wavelyne-update-prompt"
        data-testid="update-prompt"
      >
        <header className="wavelyne-modal-header" data-fluid-row>
          <h2 className="wavelyne-modal-title" data-testid="update-prompt-version">
            {offer === null
              ? t('updates.installing')
              : t('updates.found', { version: offer.version })}
          </h2>
        </header>

        {offer !== null && (
          <>
            {/* ⚠ Dropped entirely when it will not parse — see `readableDate`.
                A line reading "Invalid Date" is worse than no line. */}
            {date !== null && (
              <p className="wavelyne-field-description" data-testid="update-prompt-date">
                {date}
              </p>
            )}

            {/* ⛔ Text, never markup. See the module header. */}
            <p className="wavelyne-update-notes" data-testid="update-prompt-notes">
              {offer.notes === '' ? t('updates.noNotes') : offer.notes}
            </p>

            <p className="wavelyne-field-description" data-testid="update-prompt-size">
              {/* ⚠ "The list says" rather than "it is". `latest.json` is not
                  signed — only the artifact it points at is — so the size is a
                  claim, and it is shown as one. */}
              {offer.declaredBytes === null
                ? t('updates.sizeUnknown')
                : t('updates.size', { size: readableBytes(offer.declaredBytes) })}
            </p>
          </>
        )}

        {phase.kind === 'installing' ? (
          <p className="wavelyne-field-description" role="status" data-testid="update-prompt-busy">
            {t('updates.installing')}
          </p>
        ) : (
          <div className="wavelyne-crash-actions">
            <button
              type="button"
              className="wavelyne-shortcut-chord"
              data-testid="update-prompt-install"
              onClick={() => {
                void installUpdate();
              }}
            >
              {t('updates.install')}
            </button>
            {/* ⚠ Contacts nothing, remembers nothing, and the next launch asks
                again. See the module header. */}
            <button
              type="button"
              className="wavelyne-shortcut-chord"
              data-testid="update-prompt-not-now"
              onClick={() => {
                useUpdates.setState({ phase: { kind: 'idle' } });
              }}
            >
              {t('updates.notNow')}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
