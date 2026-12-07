/**
 * ⛔ **Every sentence the grade says, by its catalog key** — TASK-364.
 *
 * ▶ Handscore built each key inside its `t()` call, from the check's id. Here
 * every key is written out, one table a kind of sentence, each keyed by
 * the bridge's own union: a check, outcome, group, gap or section kind the
 * Rust side adds without a sentence here fails `tsc`, and `found.test.ts`
 * resolves every key below in all eighteen languages — the same guarantee
 * the locale gate's templated groups give, held in this folder.
 *
 * ⚠ Handscore's own sentences are its `score` namespace (`score:grade.…`);
 * the panel's new ones are Wavelyne's (`gradePanel.…`).
 */

import type { TFunction } from 'i18next';

import type { Check, CheckId, Group, Missing, Outcome, SectionKind } from '../../../bindings/score';
import type { CraftPart, Ungraded } from '../../lib/bridge-types';

/** A check's three sentences: its name, what it aims for, what it found. */
interface CheckKeys {
  readonly name: string;
  readonly aim: string;
  readonly found: string;
}

const check = (id: CheckId): CheckKeys => ({
  name: `score:grade.check.${id}.name`,
  aim: `score:grade.check.${id}.aim`,
  found: `score:grade.check.${id}.found`,
});

/** Each of the twelve checks. */
export const CHECK_KEYS: Readonly<Record<CheckId, CheckKeys>> = {
  hookReturns: check('hookReturns'),
  chorusEarly: check('chorusEarly'),
  introLength: check('introLength'),
  variety: check('variety'),
  contrast: check('contrast'),
  tempo: check('tempo'),
  hookStrength: check('hookStrength'),
  melodyRange: check('melodyRange'),
  melodyContour: check('melodyContour'),
  syllables: check('syllables'),
  rhyme: check('rhyme'),
  refrain: check('refrain'),
};

/** What a check reads, as its heading. */
export const GROUP_KEYS: Readonly<Record<Group, string>> = {
  arrangement: 'score:grade.group.arrangement',
  parts: 'score:grade.group.parts',
  words: 'score:grade.group.words',
};

/** How a check came out, said. */
export const OUTCOME_KEYS: Readonly<Record<Outcome, string>> = {
  pass: 'score:grade.outcome.pass',
  partly: 'score:grade.outcome.partly',
  miss: 'score:grade.outcome.miss',
  notGraded: 'score:grade.outcome.notGraded',
};

/** What a check found missing from the song. */
export const MISSING_KEYS: Readonly<Record<Missing, string>> = {
  noHook: 'score:grade.missing.noHook',
  noVerse: 'score:grade.missing.noVerse',
  noMelody: 'score:grade.missing.noMelody',
  noWords: 'score:grade.missing.noWords',
  noStyle: 'score:grade.missing.noStyle',
};

/** A section's kind, by Handscore's own name for it. */
export const KIND_KEYS: Readonly<Record<SectionKind, string>> = {
  intro: 'score:song.kind.intro',
  verse: 'score:song.kind.verse',
  preChorus: 'score:song.kind.preChorus',
  hook: 'score:song.kind.hook',
  bridge: 'score:song.kind.bridge',
  outro: 'score:song.kind.outro',
};

/** A part, as the lessons name it in a sentence. */
export const PART_KEYS: Readonly<Record<CraftPart['part'], string>> = {
  chords: 'score:lessons.word.chords',
  melody: 'score:lessons.word.melody',
  counter: 'score:lessons.word.counter',
  bass: 'score:lessons.word.bass',
  drums: 'score:lessons.word.drums',
};

/** Why the arrangement has no grade, and what to do about it. */
export const UNGRADED_KEYS: Readonly<Record<Ungraded, string>> = {
  noNotes: 'gradePanel.ungraded.noNotes',
  noSections: 'gradePanel.ungraded.noSections',
  longSection: 'gradePanel.ungraded.longSection',
  tooBig: 'gradePanel.ungraded.tooBig',
};

/**
 * ⛔ **The bridge's own refusals**, said in Handscore's words; anything else
 * (a key a later bridge adds) falls back to the panel's own sentence rather
 * than to a raw key.
 */
const REFUSAL_KEYS: Readonly<Record<string, string>> = {
  'bridge.unavailable': 'score:bridge.unavailable',
  'bridge.refused': 'score:bridge.refused',
  'bridge.unknownCommand': 'score:bridge.unknownCommand',
  'bridge.badArgs': 'score:bridge.badArgs',
  'bridge.unreadable': 'score:bridge.unreadable',
};

/** Every key of the tables above, for the test that resolves them all. */
export const ALL_KEYS: readonly string[] = [
  ...Object.values(CHECK_KEYS).flatMap((keys) => [keys.name, keys.aim, keys.found]),
  ...Object.values(GROUP_KEYS),
  ...Object.values(OUTCOME_KEYS),
  ...Object.values(MISSING_KEYS),
  ...Object.values(KIND_KEYS),
  ...Object.values(PART_KEYS),
  ...Object.values(UNGRADED_KEYS),
  ...Object.values(REFUSAL_KEYS),
];

/** A check's sentence: what it measured, or what the song lacks for it. */
export function foundOf(check: Pick<Check, 'id' | 'missing' | 'found'>, t: TFunction): string {
  return check.missing
    ? t(MISSING_KEYS[check.missing])
    : t(CHECK_KEYS[check.id].found, check.found);
}

/** The bridge's refusal, as a sentence. */
export function refusalOf(
  refusal: { key: string; args?: Record<string, string> },
  t: TFunction,
): string {
  const key = REFUSAL_KEYS[refusal.key];
  // ⚠ A placeholder the refusal does not carry reads as nothing, never as `{{command}}`.
  return key === undefined
    ? t('gradePanel.unavailable')
    : t(key, { command: '', reason: '', ...refusal.args });
}
