/**
 * ⛔⛔ **THE PIECES OF AN UPDATE OFFER, ONE DEFINITION EACH** — TASK-128, § F-32.
 *
 * ▶ `UpdatesSection` draws an offer inline and `UpdatePrompt` draws the same
 * offer over the application at launch. Each spelled out the date, the size,
 * the notes and the two answers for itself — two renderings of one offer that
 * could disagree about what an unknown size or an empty changelog looks like,
 * which is the drift `format.ts` was written to stop for the date.
 *
 * ⚠ **Pieces rather than one block**, because the two lay the lines out in
 * different orders and under different test ids. Each caller arranges them;
 * neither can word one differently.
 */

import { useTranslation } from 'react-i18next';

import type { UpdateOffer } from '../../bindings/UpdateOffer';
import { installUpdate, useUpdates } from '../../state/updates';

import { HardButton } from '../hardware/HardButton';

import { readableBytes, readableDate } from './format';

interface OfferLineProps {
  readonly offer: UpdateOffer;
  readonly testId: string;
}

/**
 * When the release was published.
 *
 * ⚠ Dropped entirely when it will not parse — see `readableDate`. The date is
 * decoration beside the version; a line reading "Invalid Date" is worse than no
 * line.
 */
export function OfferDate({ offer, testId }: OfferLineProps) {
  const date = readableDate(offer.date, 'date');
  if (date === null) return null;
  return (
    <p className="wavelyne-field-description" data-testid={testId}>
      {date}
    </p>
  );
}

/**
 * How large the download is.
 *
 * ⚠ "The manifest says" rather than "it is". `latest.json` is not signed — only
 * the artifact it points at is — so the size is a claim, and it is shown as one.
 */
export function OfferSize({ offer, testId }: OfferLineProps) {
  const { t } = useTranslation();
  return (
    <p className="wavelyne-field-description" data-testid={testId}>
      {offer.declaredBytes === null
        ? t('updates.sizeUnknown')
        : t('updates.size', { size: readableBytes(offer.declaredBytes) })}
    </p>
  );
}

/**
 * What changed.
 *
 * ⛔⛔ **Text, never markup.** `offer.notes` comes off the network. React
 * escaping it is the whole of what stops a release note doing anything the page
 * can do, so there is deliberately no markdown renderer here. ⚠ `white-space:
 * pre-wrap` on `.wavelyne-update-notes` is what gives a list its line breaks —
 * the newlines come from `CHANGELOG.md`, not from markup.
 */
export function OfferNotes({ offer, testId }: OfferLineProps) {
  const { t } = useTranslation();
  return (
    <p className="wavelyne-update-notes" data-testid={testId}>
      {offer.notes === '' ? t('updates.noNotes') : offer.notes}
    </p>
  );
}

/**
 * *Install and restart* and *Not now*, as `<testId>-install` and
 * `<testId>-not-now`.
 *
 * ⚠ **Not now is a real answer and it costs nothing.** It puts the producer
 * back where they were and contacts nothing. It does not defer, schedule or
 * remember — the next launch asks again, because a dialog that silently stops
 * appearing is how somebody stays on a broken build.
 */
export function OfferAnswers({ testId }: { readonly testId: string }) {
  const { t } = useTranslation();
  return (
    // ⛔⛔ THE LAYOUT PASS (TASK-437I): *Install and restart* is the offer's ONE
    // rendered key, and *Not now* a worded text button beside it.
    <div className="wavelyne-crash-actions">
      <HardButton
        primary
        data-testid={`${testId}-install`}
        onClick={() => {
          void installUpdate();
        }}
      >
        {t('updates.install')}
      </HardButton>
      <button
        type="button"
        className="wavelyne-textbutton"
        data-testid={`${testId}-not-now`}
        onClick={() => {
          useUpdates.setState({ phase: { kind: 'idle' } });
        }}
      >
        {t('updates.notNow')}
      </button>
    </div>
  );
}
