/**
 * ⛔⛔ **THE ONE QUESTION, ASKED ONCE** — TASK-128, § F-32, charter rule 3.
 *
 * ▶ **Owner's decision, 2026-09-16.** A producer should meet the update prompt
 * at launch the way they do in Freally Capture — but the launch check is an
 * automatic connection, and Wavelyne's About page says *"no automatic
 * connections of any kind"* in eighteen languages. Defaulting it on would have
 * made that sentence false and cost a rewrite of all eighteen.
 *
 * ⛔ **So nothing is contacted until somebody answers this.** That is what keeps
 * the sentence literally true rather than true-with-an-asterisk: on a fresh
 * install the stored flag is `false`, `may_check` refuses in Rust before a
 * socket is opened, and this dialog is the only thing that ever changes it
 * without the producer going to look for it.
 *
 * ## ⛔ ASKED ONCE, AND "NO" IS AN ANSWER
 *
 * `updateCheckAsked` records that the question was *put*, separately from what
 * was *said*. ⚠ Folding the two would mean somebody who declined is asked again
 * at every launch until they give in, which is not consent — it is nagging with
 * a dialog. Settings → Updates is where either answer can be changed afterwards.
 *
 * ## ⚠ WHY IT CHECKS IMMEDIATELY ON "YES"
 *
 * A producer who has just said *check at startup* and then sees nothing has been
 * given no sign it worked. ▶ The check they consented to is run there and then,
 * so the answer arrives on the launch they asked about rather than the next one.
 */

import { useTranslation } from 'react-i18next';

import { flushPreferences, usePreferences } from '../../state/preferences';
import { checkAtLaunch } from '../../state/updates';
import { HardButton } from '../hardware/HardButton';
import { useModalKeys, useModalSound } from '../motion/useModal';

export function UpdateConsent() {
  const { t } = useTranslation();
  const asked = usePreferences((state) => state.updateCheckAsked);
  const update = usePreferences((state) => state.update);

  // ⛔⛔ **SB4 — BOTH HALVES BOUND.** This focused itself and did nothing else,
  // so `Space` over the question started playback behind the scrim and `Tab`
  // walked out into the titlebar. ⚠ No `onClose`: "no" is an answer that is
  // recorded, and an `Esc` that closed without writing it would ask again at
  // the next launch — see the second button.
  const keys = useModalKeys<HTMLDivElement>(!asked);
  // ⛔ Its interface sounds. ⚠ Open when it mounts on a first run, so it
  // opens silently and closes with `modal.close` once answered.
  useModalSound(!asked);

  if (asked) return null;

  return (
    <div className="wavelyne-modal-scrim" data-testid="update-consent-scrim">
      <div
        ref={keys.ref}
        role="dialog"
        aria-modal="true"
        aria-label={t('updates.askTitle')}
        tabIndex={-1}
        className="wavelyne-modal wavelyne-update-prompt"
        data-testid="update-consent"
        onKeyDown={keys.onKeyDown}
      >
        <header className="wavelyne-modal-header" data-fluid-row>
          <h2 className="wavelyne-modal-title">{t('updates.askTitle')}</h2>
        </header>

        {/* ⛔ What is sent and what is not, because that is the whole basis on
            which somebody can answer the question. The same sentence Settings
            carries, rather than a shorter one written for a dialog. */}
        <p className="wavelyne-field-description" data-testid="update-consent-body">
          {t('updates.askBody')}
        </p>

        {/* ⛔⛔ THE LAYOUT PASS (TASK-437I): *Yes* is the question's ONE rendered
            key, and *No* a worded text button — a real answer, just a lesser one. */}
        <div className="wavelyne-crash-actions">
          <HardButton
            primary
            data-testid="update-consent-yes"
            onClick={() => {
              update({ updateCheckAtLaunch: true, updateCheckAsked: true });
              // ⛔⛔ **CRB7 — FLUSHED FIRST, OR THE CHECK IS REFUSED.** Rust's
              // `may_check` reads the flag off DISK, and `update()` only
              // schedules that write for 250 ms from now — so the check fired
              // here met a flag that was still off, answered `refused`, and the
              // producer who had just said yes saw nothing at all. ▶ The write
              // is sent now, ahead of the check, and both ride the same ordered
              // IPC queue (`preferences_write` is a synchronous command).
              // ⚠ `flushPreferences` does not hand back the write's promise, so
              // "sent first" is the strongest ordering available from here.
              flushPreferences();
              // ⚠ See the module header — the launch they consented to is this one.
              void checkAtLaunch();
            }}
          >
            {t('updates.askYes')}
          </HardButton>
          {/* ⛔ **"No" is recorded, not merely dismissed.** A dialog that closed
              without writing `updateCheckAsked` would ask again next launch,
              which is how a refusal becomes a war of attrition. */}
          <button
            type="button"
            className="wavelyne-textbutton"
            data-testid="update-consent-no"
            onClick={() => {
              update({ updateCheckAtLaunch: false, updateCheckAsked: true });
            }}
          >
            {t('updates.askNo')}
          </button>
        </div>
      </div>
    </div>
  );
}
