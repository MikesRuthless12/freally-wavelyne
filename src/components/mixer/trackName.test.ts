/**
 * ⛔ **A new track's name** — the one rule the mixer's *Add track* and the
 * Track menu's *New track* share.
 */

import { beforeAll, describe, expect, it } from 'vitest';

import i18n from '../../i18n';

import { freshTrackName } from './trackName';

const t = i18n.getFixedT('en');

describe('freshTrackName', () => {
  // ⚠ TASK-679D: each language is a chunk loaded when chosen; `getFixedT` reads only what is loaded.
  beforeAll(async () => {
    await i18n.loadLanguages(['de', 'ja']);
  });

  it('starts at 1 in an empty session', () => {
    expect(freshTrackName(t, [])).toBe('Track 1');
  });

  it('⛔ follows the highest number in use, so it never repeats one', () => {
    // ⛔ By COUNT this was "Track 3" — which is already there.
    expect(freshTrackName(t, ['Track 1', 'Track 3'])).toBe('Track 4');
  });

  it('⛔ does not hand back a freed number either', () => {
    // ⚠ "Track 3" deleted and "Track 5" kept: reusing 3 would be a name a
    // producer remembers as belonging to a different part.
    expect(freshTrackName(t, ['Track 5', 'Track 1'])).toBe('Track 6');
  });

  it('ignores names that only look like the template', () => {
    expect(freshTrackName(t, ['Track 2b', 'My Track 9', 'Track', 'Kick'])).toBe('Track 1');
  });

  it('⚠ reads the template in the producer’s own language', () => {
    const de = i18n.getFixedT('de');
    expect(freshTrackName(de, ['Spur 2', 'Track 7'])).toBe('Spur 3');
    const ja = i18n.getFixedT('ja');
    expect(freshTrackName(ja, ['トラック 4'])).toBe('トラック 5');
  });
});
