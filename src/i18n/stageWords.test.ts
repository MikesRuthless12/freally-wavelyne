/**
 * ⛔ **The stage's two notices speak of the tracks it TICKS** — C2 (488.2). Since TASK-437J the
 * stage panel's header ticks MIDI tracks (*Follow*, `src/stage/StagePanel.tsx`), and on a piano
 * every ticked track plays with the lead (`stage.rs`' `band_song`).
 *
 * - **Empty** (`emptyBody`): no MIDI track to follow is no track ticked, or none in the
 *   arrangement — and selecting one does nothing until one is ticked. ▶ It said *"or pick one
 *   above"*, from the single track picker the header no longer has.
 * - **Too many** (`tooManyBody`): with a band, the track past the stage's bound is the busiest
 *   ticked, which need not be the one the stage follows, and the way out is to untick it. ▶ It
 *   said *"This track plays N notes … or follow another"*.
 */

import { describe, expect, it } from 'vitest';

import i18n from './index';
import { LOCALE_CODES } from './locales';

describe('the stage’s notices (C2)', () => {
  const t = i18n.getFixedT('en');

  it('⛔ asks for a ticked track when none is followed, never a pick', () => {
    const body = t('panels.stageView.emptyBody');
    expect(body).not.toMatch(/pick one/i);
    expect(body).toMatch(/\btick\b/i);
  });

  it('⛔ says the busiest track the stage plays is past its bound, and to untick it', () => {
    const body = t('panels.stageView.tooManyBody', { notes: '5,000', most: '4,096' });
    expect(body).not.toMatch(/^This track/);
    expect(body).not.toMatch(/follow another/i);
    expect(body).toMatch(/\buntick\b/i);
    expect(body).toContain('5,000');
    expect(body).toContain('4,096');
  });

  it('says both in every language, each figure in its place', () => {
    for (const code of LOCALE_CODES) {
      const fixed = i18n.getFixedT(code);
      const empty = fixed('panels.stageView.emptyBody');
      const tooMany = fixed('panels.stageView.tooManyBody', { notes: '5000', most: '4096' });
      expect(empty, code).not.toMatch(/panels\./);
      expect(tooMany, code).toContain('5000');
      expect(tooMany, code).toContain('4096');
    }
  });
});
