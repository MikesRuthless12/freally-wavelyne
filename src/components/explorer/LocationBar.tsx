/**
 * Where the browser is, and the two arrows that move it — EXP-02.
 *
 * ⛔ **`docs/build-explorer-prompts.md` § 2 rule 4: both arrows are ALWAYS
 * drawn, disabled at the ends.** Not hidden. *"A control that appears and
 * disappears is one a user has to look for twice"* — and a browser whose Back
 * button is sometimes absent reads as a browser that sometimes cannot go back.
 *
 * ⛔ **Rule 6: the pane names where it is, BETWEEN the two arrows.** Two arrows
 * with nothing between them do not say where you are, and an open folder and the
 * Categories screen look alike at a glance.
 *
 * ⚠ **The readout is a live region.** Navigating moves focus nowhere, so
 * without it the whole gesture is silent to a screen reader: the producer
 * presses an arrow and is told nothing at all.
 *
 * ⚠ **This component owns no state.** § 2's closing rule is that the current
 * destination is the single source of truth for what the pane draws; a bar that
 * kept its own idea of "where" would be the second value that can disagree.
 */

import { useTranslation } from 'react-i18next';

import { canGoBack, canGoForward, type History } from './navigation';

export interface LocationBarProps {
  /** The cursor. ⚠ Read, never written — `onBack`/`onForward` own the moves. */
  readonly history: History;
  /** What to call where we are. Resolved by the pane, which knows folder names. */
  readonly name: string;
  readonly onBack: () => void;
  readonly onForward: () => void;
}

export function LocationBar({ history, name, onBack, onForward }: LocationBarProps) {
  const { t } = useTranslation();
  const back = canGoBack(history);
  const ahead = canGoForward(history);

  return (
    <div className="wavelyne-explorer-bar" data-testid="explorer-bar">
      <button
        type="button"
        className="wavelyne-explorer-arrow"
        onClick={onBack}
        disabled={!back}
        // ⚠ Found by the walkthrough (TASK-361G): from inside a folder, it is
        // the way back to the categories and Plugins.
        data-testid="explorer-back"
        aria-label={t('explorer.back')}
        title={t('explorer.back')}
      >
        ‹
      </button>

      {/*
        ⚠ `aria-live` sits on the element whose TEXT changes, not on a wrapper.
        A live region announces its own subtree; putting it on the bar would
        re-announce the arrows every move.
      */}
      <span
        className="wavelyne-explorer-where"
        data-testid="explorer-location"
        aria-live="polite"
        aria-label={t('explorer.location')}
        title={name}
      >
        {name}
      </span>

      <button
        type="button"
        className="wavelyne-explorer-arrow"
        onClick={onForward}
        disabled={!ahead}
        aria-label={t('explorer.forward')}
        title={t('explorer.forward')}
      >
        ›
      </button>
    </div>
  );
}
