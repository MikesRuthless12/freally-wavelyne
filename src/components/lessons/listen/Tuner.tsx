/**
 * The tuner — Phase M5, TASK-405 (Handscore's PRD FR-163), in the Listen dialog: the note heard
 * and how far from it — on a needle from 50 cents flat to 50 sharp with the in-tune band marked,
 * and in words, never by colour alone — A4 from 415 to 466 Hz, and, tuning a guitar or a bass,
 * the nearest open string named. Showing it opens the input for the tuner; the bridge steadies
 * the reading (`wavelyne_score::listen::tuner`).
 *
 * ▶ Carried from Freally Handscore's `src/components/Listen/Tuner.tsx` at `7949472`. ⚠ What
 * changed, for Wavelyne's hardware set:
 *
 * - **A4 is the rendered slider** (`hardware/Range.tsx`, a native range: its arrows step 1 Hz,
 *   Home and End go to 415 and 466), where Handscore had a − and a + key — Wavelyne's command
 *   keys are all one width (260 px), two of them a third of the dialog for one number. It is held
 *   while its value is on its way, as the Sheets panel's balance slider is.
 * - **The strings are Wavelyne's selector** (`controls/Selector.tsx`), where Handscore drew a
 *   segmented control of three: three one-width keys would not fit beside A4.
 */

import type { TFunction } from 'i18next';
import { useEffect, useId, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { A4_RANGE, openListening, tune, useListen } from '../../../score/state/listen';
import { keyName } from '../../../stage/pianos/keys';
import { Selector } from '../../controls/Selector';
import { Range } from '../../hardware/Range';
import { CHOICE_KEYS, CHOICES, type Choice } from './keys';
import './listen.css';

/** Within this many cents of the note it is in tune: the needle's middle band. */
const IN_TUNE_CENTS = 3;
/** The needle's reach either side (cents). */
const REACH = 50;
const [A4_LOW, A4_HIGH] = A4_RANGE;

/** How the open strings are counted: from the highest, 1. */
const STRING_COUNT: Record<Exclude<Choice, 'chromatic'>, number> = { guitar: 6, bass: 4 };

/**
 * How many whole cents off `cents` is, as the words say it: the distance rounded, so flat and
 * sharp round alike (`Math.round` of a negative half rounds toward zero).
 */
const centsOff = (cents: number): number => Math.round(Math.abs(cents));

/**
 * ⛔ **Whether `cents` is in tune — the one rule** for the words and the needle (425.2, BR13): the
 * bridge reads fractions of a cent, and at 3.4 sharp the words (rounded) said *In tune* while the
 * needle (raw) said it was not.
 */
const inTune = (cents: number): boolean => centsOff(cents) <= IN_TUNE_CENTS;

/** How far off `cents` is, in words. */
function offBy(t: TFunction<'score'>, cents: number): string {
  if (inTune(cents)) return t('listen.tuner.inTune');
  const n = centsOff(cents);
  return cents > 0 ? t('listen.tuner.sharp', { count: n }) : t('listen.tuner.flat', { count: n });
}

/** ⛔ A4 — the slider, held at the hand's value until the newest one sent has landed. */
function A4() {
  const { t } = useTranslation('score');
  const label = useId();
  const stored = useListen((s) => s.devices?.settings.a4 ?? null);
  const [held, setHeld] = useState<number | null>(null);
  const a4 = held ?? stored ?? 440;
  const move = (next: number) => {
    const hz = Math.min(A4_HIGH, Math.max(A4_LOW, Math.round(next)));
    if (hz === a4) return;
    setHeld(hz);
    void tune({ a4: hz }).then(() => {
      // ⚠ Only the newest: a value overtaken by the hand is not let go of.
      setHeld((was) => (was === hz ? null : was));
    });
  };
  return (
    <div className="wavelyne-listen-a4">
      <span id={label} className="wavelyne-listen-label">
        {t('listen.tuner.a4')}
      </span>
      <Range
        value={a4}
        min={A4_LOW}
        max={A4_HIGH}
        step={1}
        disabled={stored === null}
        aria-labelledby={label}
        aria-valuetext={t('listen.tuner.a4Value', { hz: a4 })}
        data-testid="listen-a4-slider"
        onChange={(event) => {
          move(Number(event.target.value));
        }}
      />
      <output className="wavelyne-listen-a4-value" data-testid="listen-a4">
        {t('listen.tuner.a4Value', { hz: a4 })}
      </output>
    </div>
  );
}

export function Tuner() {
  const { t } = useTranslation('score');
  const reading = useListen((s) => (s.status.open ? s.status.tuner : null));
  const loaded = useListen((s) => s.devices !== null);
  const strings = useListen((s) => s.devices?.settings.strings ?? null);

  // A lesson listening, the bridge leaves its input the lesson's.
  useEffect(() => {
    void openListening('tuner', 'tuner');
  }, []);

  const cents = reading ? Math.max(-REACH, Math.min(REACH, reading.cents)) : 0;
  const string = reading?.string ?? null;

  return (
    <section className="wavelyne-listen-tuner" data-testid="listen-tuner">
      <div className="wavelyne-listen-tuner-controls">
        <Selector<Choice>
          label={t('listen.tuner.strings')}
          value={strings ?? 'chromatic'}
          options={CHOICES.map((value) => ({ value, label: t(CHOICE_KEYS[value]) }))}
          disabled={!loaded}
          onChange={(value) => void tune({ strings: value === 'chromatic' ? null : value })}
          testId="listen-tuner-strings"
        />
        <A4 />
      </div>

      <div className="wavelyne-listen-tuner-reading" data-heard={reading !== null}>
        <p className="wavelyne-listen-tuner-note" data-testid="listen-tuner-note">
          {reading ? keyName(reading.midi) : '—'}
        </p>
        <div className="wavelyne-listen-tuner-scale" aria-hidden="true">
          <span
            className="wavelyne-listen-tuner-band"
            style={{ inlineSize: `${(IN_TUNE_CENTS / REACH) * 100}%` }}
          />
          <span className="wavelyne-listen-tuner-centre" />
          {reading && (
            <span
              className="wavelyne-listen-tuner-needle"
              data-in-tune={inTune(reading.cents)}
              // ⚠ Left to right in every language: flat is left, as on every tuner (the scale is
              // a picture of one, `direction: ltr` in `listen.css`).
              style={{ left: `${((cents + REACH) / (2 * REACH)) * 100}%` }}
              data-testid="listen-tuner-needle"
            />
          )}
        </div>
        <div className="wavelyne-listen-tuner-ends" aria-hidden="true">
          <span>−{REACH}</span>
          <span>0</span>
          <span>+{REACH}</span>
        </div>
        <p className="wavelyne-listen-tuner-words" data-testid="listen-tuner-words">
          {reading ? offBy(t, reading.cents) : t('listen.tuner.waiting')}
        </p>
        {string && (
          <p className="wavelyne-listen-quiet" data-testid="listen-tuner-string">
            {string.midi === reading?.midi
              ? t('listen.tuner.string', {
                  number: STRING_COUNT[string.strings] - string.index,
                  name: keyName(string.midi),
                })
              : t('listen.tuner.stringOff', {
                  number: STRING_COUNT[string.strings] - string.index,
                  name: keyName(string.midi),
                  off: offBy(t, string.cents),
                })}
          </p>
        )}
      </div>
    </section>
  );
}
