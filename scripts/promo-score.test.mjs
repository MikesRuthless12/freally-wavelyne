import { describe, expect, it } from 'vitest';

import { BPM, CHORDS, HUMAN, barOf, promoScore, scoreSaid } from './lib/promo-score.mjs';

const S16 = 60 / BPM / 4;
const BAR = 16 * S16;
/** Whether `at` lies on the sixteenth grid that starts at `from`. */
const onSixteenth = (at, from) =>
  Math.abs((at - from) / S16 - Math.round((at - from) / S16)) < 1e-9;

const take = { seconds: 52, drop: 9.3, end: 47.5 };

describe('the score', () => {
  it('⛔ drops on the mark: the crash, the kick and the 808 together', () => {
    const { hits } = promoScore(take);
    const at = (sound) => hits.filter((hit) => hit.sound === sound).map((hit) => hit.at);
    expect(at('crash')).toContain(take.drop);
    expect(at('kick')).toContain(take.drop);
    expect(at('808')).toContain(take.drop);
    // nothing of the drop's own before it: no kick, no 808, no clap
    for (const sound of ['kick', '808', 'clap']) {
      expect(Math.min(...at(sound))).toBeGreaterThanOrEqual(take.drop);
    }
  });

  it('⛔ builds through the bar before the drop: a riser and a snare roll, 8ths to 32nds', () => {
    const { hits } = promoScore(take);
    const buildAt = take.drop - BAR;
    const riser = hits.find((hit) => hit.sound === 'riser');
    expect(riser).toMatchObject({ at: buildAt, length: BAR - S16 });
    const roll = hits
      .filter((hit) => hit.sound === 'snare' && hit.at < take.drop)
      .map((hit) => hit.at);
    expect(roll).toHaveLength(14);
    expect(roll[0]).toBeCloseTo(buildAt, 9);
    expect(roll.at(-1)).toBeCloseTo(buildAt + 14.5 * S16, 9);
    const gaps = roll.slice(1).map((at, i) => Math.round(((at - roll[i]) / S16) * 2) / 2);
    expect(gaps).toEqual([2, 2, 2, 2, 1, 1, 1, 1, 0.5, 0.5, 0.5, 0.5, 0.5]);
    expect(roll.every((at) => at < take.drop)).toBe(true);
  });

  it('⛔ stops the drums on the end card, which lands a crash, a kick and one long 808', () => {
    const { hits, end } = promoScore(take);
    expect(end).toBe(take.end);
    const after = hits.filter((hit) => ['drums', 'bass'].includes(hit.bus) && hit.at >= take.end);
    expect(after.map((hit) => hit.sound).sort()).toEqual(['808', 'crash', 'kick']);
    expect(after.every((hit) => hit.at === take.end)).toBe(true);
    const long = after.find((hit) => hit.sound === '808');
    expect(long).toMatchObject({ note: 'F1', decay: 2.6 });
    expect(long.length).toBeCloseTo(take.seconds - take.end - 0.2, 9);
    // the chord rings out under the card
    expect(hits.find((hit) => hit.sound === 'pad' && hit.at === take.end)).toMatchObject({
      notes: CHORDS[0],
      cutoff: 700,
    });
  });

  it('runs the drop to the take’s end when there is no end card', () => {
    const { hits, end } = promoScore({ seconds: 30, drop: 6 });
    expect(end).toBeNull();
    const drums = hits.filter((hit) => hit.bus === 'drums' && hit.at >= 6);
    expect(Math.max(...drums.map((hit) => hit.at))).toBeLessThan(30);
    expect(Math.max(...drums.map((hit) => hit.at))).toBeGreaterThan(30 - BAR);
  });

  it('⛔ keeps the kick, the clap and the 808 on the sixteenths from the drop', () => {
    const { hits } = promoScore(take);
    for (const hit of hits.filter((h) => ['kick', 'clap', '808'].includes(h.sound))) {
      expect(onSixteenth(hit.at, take.drop) || hit.at === take.end).toBe(true);
    }
  });

  it('⛔ sings the lead only over whole bars before the card, from the drop', () => {
    const { phrases } = promoScore(take);
    const lead = phrases.find((phrase) => phrase.bus === 'lead');
    expect(lead.gain).toBe(0.42);
    expect(lead.notes[0].at).toBe(take.drop);
    for (const note of lead.notes) {
      expect(note.at).toBeGreaterThanOrEqual(take.drop);
      expect(note.at + note.length).toBeLessThanOrEqual(take.end + 1e-9);
    }
    // in time order, which the lead's legato reads
    expect(lead.notes.every((note, i) => i === 0 || note.at >= lead.notes[i - 1].at)).toBe(true);
  });

  it('⛔ starts the intro under the take’s first frame, its filter opening to the build', () => {
    const score = promoScore(take);
    const intro = score.hits.filter((hit) => hit.bus === 'intro');
    expect(intro.length).toBeGreaterThan(0);
    expect(Math.min(...intro.map((hit) => hit.at))).toBeLessThanOrEqual(0);
    // the intro's bars end where the build begins
    expect(Math.max(...intro.map((hit) => hit.at))).toBeCloseTo(take.drop - 2 * BAR, 9);
    expect(score.sweep).toEqual({ from: 420, to: 5200, over: take.drop - BAR });
    const lead = score.phrases.find((phrase) => phrase.bus === 'intro');
    expect(lead.gain).toBe(0.6);
    expect(lead.notes.at(-1).at).toBeLessThan(take.drop - BAR);
  });

  it('counts the bars before the drop around the loop: the build is the dark V', () => {
    expect(barOf(-1)).toBe(3);
    expect(barOf(-4)).toBe(0);
    expect(barOf(5)).toBe(1);
    const { hits } = promoScore(take);
    const padAt = (at) => hits.find((hit) => hit.sound === 'pad' && Math.abs(hit.at - at) < 1e-9);
    expect(padAt(take.drop - BAR).notes).toEqual(['C2', 'E2', 'G2']);
    expect(padAt(take.drop - 2 * BAR).notes).toEqual(['Bb1', 'Db2', 'F2']);
    expect(padAt(take.drop).notes).toEqual(['F2', 'Ab2', 'C3']);
  });

  it('ducks the 808 under every kick', () => {
    const { hits, duck } = promoScore(take);
    expect(duck.sort((a, b) => a - b)).toEqual(
      hits
        .filter((hit) => hit.sound === 'kick')
        .map((hit) => hit.at)
        .sort((a, b) => a - b),
    );
  });

  it('plays the hats like a person: each within its spread of the written level', () => {
    const { hits } = promoScore(take);
    // the drop's first bar, before its roll on beat 4: six eighth-note hats written at 0.42
    const eighths = hits.filter(
      (hit) => hit.sound === 'hat' && hit.at >= take.drop && hit.at < take.drop + 12 * S16,
    );
    expect(eighths.map((hit) => Math.round((hit.at - take.drop) / S16))).toEqual([
      0, 2, 4, 6, 8, 10,
    ]);
    for (const hat of eighths) {
      expect(hat.gain).toBeGreaterThanOrEqual(0.42 * (1 - HUMAN) - 1e-12);
      expect(hat.gain).toBeLessThanOrEqual(0.42 * (1 + HUMAN) + 1e-12);
    }
    expect(new Set(eighths.map((hit) => hit.gain)).size).toBeGreaterThan(1);
  });

  it('is the same beat every time for the same take, and another seed is another', () => {
    expect(promoScore(take)).toEqual(promoScore(take));
    expect(promoScore({ ...take, seed: 7 })).not.toEqual(promoScore(take));
  });

  it('ignores an end card that is not after the drop', () => {
    expect(promoScore({ seconds: 40, drop: 8, end: 5 }).end).toBeNull();
  });

  it('refuses a take it cannot lay a beat on', () => {
    expect(() => promoScore({ seconds: 0, drop: 1 })).toThrow(/take/);
    expect(() => promoScore({ seconds: 30, drop: 30 })).toThrow(/drop at 30 s is not inside/);
    expect(() => promoScore({ seconds: 30, drop: Number.NaN })).toThrow(/drop/);
    expect(() => promoScore({ seconds: 30, drop: 5, bpm: 0 })).toThrow(/tempo/);
  });

  it('says itself in a line', () => {
    expect(scoreSaid(promoScore(take))).toMatch(
      /^140 BPM, the build from 7\.59 s, the drop at 9\.30 s, 23 bars to the end card at 47\.50 s, \d+ hits, \d+ lead notes$/,
    );
  });
});
