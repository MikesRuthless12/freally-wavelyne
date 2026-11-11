/**
 * ⛔⛔ **A SUGGESTION ON EVERY CARD** — Phase M6, TASK-420 (FR-128; Freally
 * Handscore's planned TASK-408).
 *
 * ▶ *"Each card measures what it is given and suggests, with Apply."* One key,
 * **Suggest**: the backend renders what arrives at the card, measures it and
 * reads it by the card's written rule (`wavelyne_app::suggest`) — **by rule
 * and measurement, no model** — and this draws what came back: why (each reason
 * a sentence in the producer's language, its numbers filled in), each control's
 * move from where it is to where it would go, and **Apply** (one undo step).
 *
 * ⛔ **Nothing changes until Apply.** ⚠ A suggestion with nothing to change says
 * why and offers no Apply — a button that can only do nothing is the control
 * this project refuses everywhere.
 *
 * ⚠ **The same drawing for a device and for the strip's knobs**: only where the
 * words for a control and its readout come from differ (`describe`).
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { Change } from '../../bindings/Change';
import type { Suggestion } from '../../bindings/Suggestion';
import type { Why } from '../../bindings/Why';
import type { WhyKind } from '../../bindings/WhyKind';
import { figure } from '../../finalcheck/report';
import type { Suggested } from '../../state/suggest';
import { HardButton } from '../hardware/HardButton';
import { IconButton } from '../kit/IconButton';

/** How a control of this card reads: its label, and its readout of a value. */
export interface Described {
  readonly label: string;
  readonly from: string;
  readonly to: string;
}

export interface SuggestionKeyProps {
  /** Asks the backend for the suggestion. */
  readonly measure: () => Promise<Suggested>;
  /** Applies it. ⛔ One undo step. Answers whether the model took it. */
  readonly apply: (suggestion: Suggestion) => Promise<boolean>;
  /** How each change reads — the card's own controls, or the strip's knobs. */
  readonly describe: (change: Change) => Described;
  /** What the key says, when not plain *Suggest* (the strip's names its knobs). */
  readonly label?: string;
  readonly testId: string;
}

/** How many decimals each reason's `value` is said with. */
const VALUE_DIGITS: Readonly<Record<WhyKind, number>> = {
  silent: 0,
  taste: 0,
  fine: 0,
  resonance: 1,
  rumble: 0,
  mud: 1,
  reduction: 1,
  sibilance: 0,
  noSibilance: 0,
  gate: 1,
  noGap: 1,
  limit: 1,
  clip: 1,
  punch: 1,
  tame: 1,
  levelMatch: 1,
  echo: 0,
  space: 0,
  rate: 0,
  polarity: 2,
  width: 2,
  lowEnd: 2,
  doubleWide: 2,
  doubleNarrow: 2,
  duck: 1,
  noKey: 0,
  noise: 1,
  boom: 0,
  dull: 0,
  harsh: 0,
};

/** A frequency with its unit — never translated (§ 3.4), its number in the language's. */
function hertz(hz: number | null, language: string): string {
  if (hz === null || !Number.isFinite(hz)) return '—';
  if (hz < 1_000) return `${figure(hz, language, 0)} Hz`;
  return `${figure(hz / 1_000, language, hz < 10_000 ? 2 : 1)} kHz`;
}

/** ⛔ **One reason, as a sentence** — the catalogue's, its numbers in the language's own. */
function useReason(): (why: Why) => string {
  const { t, i18n } = useTranslation();
  const language = i18n.language;
  return (why) =>
    t(`suggest.reason.${why.kind}`, {
      hz: hertz(why.hz, language),
      db: figure(why.db, language, why.kind === 'rumble' || why.kind === 'boom' ? 0 : 1),
      value: figure(why.value, language, VALUE_DIGITS[why.kind]),
    });
}

/** ⛔ **A suggestion, drawn**: who it heard, why, each move, Apply and Dismiss. */
export function SuggestionBox({
  suggestion,
  describe,
  onApply,
  onDismiss,
  applying,
  testId,
}: {
  readonly suggestion: Suggestion;
  readonly describe: (change: Change) => Described;
  readonly onApply: () => void;
  readonly onDismiss: () => void;
  readonly applying: boolean;
  readonly testId: string;
}) {
  const { t } = useTranslation();
  const reason = useReason();
  return (
    <div className="wavelyne-suggestion-body" role="status" data-testid={`${testId}-body`}>
      <p className="wavelyne-suggestion-role" data-testid={`${testId}-role`}>
        {t('suggest.heardAs', { role: t(`suggest.role.${suggestion.role}`) })}
      </p>
      <ul className="wavelyne-suggestion-reasons">
        {suggestion.reasons.map((why, at) => (
          <li key={`${why.kind}-${at}`} data-testid={`${testId}-reason-${why.kind}`}>
            {reason(why)}
          </li>
        ))}
      </ul>
      {suggestion.changes.length > 0 && (
        <ul className="wavelyne-suggestion-changes" aria-label={t('suggest.changes')}>
          {suggestion.changes.map((change) => {
            const said = describe(change);
            return (
              <li key={change.id} data-testid={`${testId}-change-${change.id}`}>
                <span className="wavelyne-suggestion-control">{said.label}</span>
                <span className="wavelyne-suggestion-from">{said.from}</span>
                <span aria-hidden="true" className="wavelyne-suggestion-arrow">
                  →
                </span>
                <span className="wavelyne-suggestion-to">{said.to}</span>
              </li>
            );
          })}
        </ul>
      )}
      <div className="wavelyne-suggestion-actions">
        {suggestion.changes.length > 0 && (
          <HardButton
            primary
            disabled={applying}
            onClick={onApply}
            title={t('suggest.applyWhy')}
            data-testid={`${testId}-apply`}
          >
            {t('suggest.apply')}
          </HardButton>
        )}
        {/* ⚠ THE LAYOUT PASS (TASK-437I): a lesser act, worded — Apply is the one key. */}
        <button
          type="button"
          className="wavelyne-textbutton"
          onClick={onDismiss}
          data-testid={`${testId}-dismiss`}
        >
          {t('suggest.dismiss')}
        </button>
      </div>
    </div>
  );
}

/**
 * ⛔⛔ **THE KEY AND WHAT IT BRINGS BACK.** One measurement at a time; the
 * key says it is listening while it does. A refusal is the backend's sentence.
 */
export function SuggestionKey({ measure, apply, describe, label, testId }: SuggestionKeyProps) {
  const { t } = useTranslation();
  const [listening, setListening] = useState(false);
  const [applying, setApplying] = useState(false);
  const [suggestion, setSuggestion] = useState<Suggestion | undefined>(undefined);
  const [refusal, setRefusal] = useState<string | undefined>(undefined);

  async function ask(): Promise<void> {
    setListening(true);
    setRefusal(undefined);
    const answer = await measure();
    setListening(false);
    if (typeof answer === 'string') {
      setSuggestion(undefined);
      setRefusal(answer);
      return;
    }
    setSuggestion(answer);
  }

  async function put(): Promise<void> {
    if (suggestion === undefined) return;
    setApplying(true);
    const done = await apply(suggestion);
    setApplying(false);
    // ⚠ Applied, it is spent: the card now holds what it suggested.
    if (done) setSuggestion(undefined);
  }

  return (
    <section className="wavelyne-suggestion" data-testid={testId}>
      {/* ⛔⛔ THE LAYOUT PASS (TASK-437I): a small named icon, a wand — its name
          what the key said (*Listening…* while it measures), its why the
          description its tooltip used to carry. */}
      <IconButton
        glyph="suggest"
        size="sm"
        label={listening ? t('suggest.listening') : (label ?? t('suggest.suggest'))}
        description={t('suggest.why')}
        disabled={listening}
        aria-busy={listening}
        onClick={() => {
          void ask();
        }}
        testId={`${testId}-ask`}
      />
      {refusal !== undefined && (
        <p className="wavelyne-suggestion-refusal" role="alert" data-testid={`${testId}-refusal`}>
          {refusal}
        </p>
      )}
      {suggestion !== undefined && (
        <SuggestionBox
          suggestion={suggestion}
          describe={describe}
          applying={applying}
          onApply={() => {
            void put();
          }}
          onDismiss={() => setSuggestion(undefined)}
          testId={testId}
        />
      )}
    </section>
  );
}
