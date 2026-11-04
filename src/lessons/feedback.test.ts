/**
 * ⛔ A take's feedback names the bar, the beat and the fix (TASK-406) — every issue the bridge can
 * choose, and what the learner reads. Carried from Freally Handscore's
 * `src/lessons/feedback.test.ts` at `7949472`, read through Wavelyne's shipped i18n instance and
 * its `score` namespace; then the drum take's drift, and the same sentences in all eighteen
 * languages (each says something, and never the bare key).
 */

import { describe, expect, it } from 'vitest';

import i18n from '../i18n';
import { LOCALE_CODES } from '../i18n/locales';
import type { Issue } from '../bindings/score';
import { driftText, issueText } from './feedback';

const t = i18n.getFixedT('en');

/** Every issue the bridge can choose, and what the learner reads. */
const SAID: [Issue, string][] = [
  [
    { kind: 'note', bar: 3, beat: 2, missed: 1, rightHand: true, from: 2, to: 4 },
    'Bar 3, beat 2: a note was missed or wrong — play bars 2–4 slowly, three times.',
  ],
  [
    { kind: 'time', bar: 1, beat: 2, ms: 180, late: false },
    'Bar 1, beat 2: early by about 180 ms — count the beat before it.',
  ],
  [
    { kind: 'time', bar: 1, beat: 3, ms: 200, late: true },
    'Bar 1, beat 3: late by about 200 ms — look ahead to the next note.',
  ],
  [{ kind: 'stops', count: 2 }, 'Stops in the music: 2 — keep going, even after a slip.'],
  [
    { kind: 'touch', bar: 2, staccato: false, rightHand: true },
    'Bar 2: join the notes — hold each until the next one sounds.',
  ],
  [
    { kind: 'touch', bar: 2, staccato: true, rightHand: false },
    'Bar 2: shorter — let each note go at once.',
  ],
  [{ kind: 'loudness', soft: true }, 'Softer overall: let the keys go down gently.'],
  [{ kind: 'loudness', soft: false }, "Fuller overall: let the arm's weight into the keys."],
  [
    { kind: 'balance', tuneInBass: false },
    'The tune is hidden — let the right hand sing over the left.',
  ],
  [
    { kind: 'balance', tuneInBass: true },
    'The tune is in the left hand this time — let it sing over the right.',
  ],
  [{ kind: 'top', bar: 4 }, 'Bar 4: the top note of the chord should sing over the others.'],
  [{ kind: 'held', bar: 5 }, 'Bar 5: hold the long notes their full length.'],
  [{ kind: 'together', bar: 6 }, "Bar 6: the chord's notes should sound together."],
  [{ kind: 'pedal', bar: 7, legato: false }, 'Bar 7: change the pedal as the harmony changes.'],
  [
    { kind: 'pedal', bar: 7, legato: true },
    'Bar 7: lift the pedal just after the new chord, then press it again.',
  ],
  [{ kind: 'shape', shape: 'crescendo' }, 'Shape it: grow louder towards the end.'],
  [{ kind: 'shape', shape: 'diminuendo' }, 'Shape it: grow softer towards the end.'],
  [{ kind: 'shape', shape: 'swell' }, 'Shape it: grow towards the middle, then fall away.'],
  [
    { kind: 'shape', shape: 'echo' },
    'Make the echo: the second half clearly softer than the first.',
  ],
  [{ kind: 'pulse', bar: 8 }, 'Bar 8: lean on the first beat.'],
  [{ kind: 'weight', bar: 9, ghost: true }, 'Bar 9: keep the ghost notes soft, barely there.'],
  [
    { kind: 'weight', bar: 9, ghost: false },
    'Bar 9: play the accents out, clearly louder than the hits round them.',
  ],
];

describe('⛔ a take’s feedback (TASK-406)', () => {
  it.each(SAID)('says %j as a teacher says it', (issue, said) => {
    expect(issueText(t, issue)).toBe(said);
  });

  it('places a drum take against the grid: early, late or on it, and its spread', () => {
    expect(driftText(t, { meanMs: 1.2, spreadMs: 9.6 })).toBe(
      'Your hits sat right on the grid on average, spread 10 ms.',
    );
    expect(driftText(t, { meanMs: 14, spreadMs: 8 })).toBe(
      'Your hits sat 14 ms late on average, spread 8 ms.',
    );
    expect(driftText(t, { meanMs: -14, spreadMs: 8 })).toBe(
      'Your hits sat 14 ms early on average, spread 8 ms.',
    );
  });

  it('⛔ says every issue in all eighteen languages, never as its bare key', () => {
    for (const code of LOCALE_CODES) {
      const said = i18n.getFixedT(code);
      for (const [issue] of SAID) {
        const text = issueText(said, issue);
        expect(text, `${code} · ${issue.kind}`).not.toMatch(/^(score:)?lessons\.fb\./);
        expect(text.trim(), `${code} · ${issue.kind}`).not.toBe('');
      }
    }
  });
});
