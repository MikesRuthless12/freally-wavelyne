import { describe, expect, it } from 'vitest';

import GENERATIONS from '../score/test/ipc-generations.json';
import type { Arrangement } from '../bindings/score';
import { partState, soundingAt, soundingParts } from './sounding';

const arrangement = (GENERATIONS.records[0]!.playable as unknown as { arrangement: Arrangement })
  .arrangement;

describe('the notes sounding at a tick', () => {
  it('are every note from its start up to its end, in every part that sounds', () => {
    for (let tick = 0; tick < arrangement.loopTicks; tick += 97) {
      // A drum hit is lit for a sixteenth at least (its head on the drum sheet, FR-140).
      const drums = (arrangement.drums?.notes ?? []).map((n) => ({
        ...n,
        lenTicks: Math.max(240, n.lenTicks),
      }));
      const expected = [...arrangement.parts.flatMap((p) => p.notes), ...drums]
        .filter((n) => n.startTick <= tick && tick < n.startTick + n.lenTicks)
        .map((n) => n.id)
        .sort((a, b) => a - b);
      expect([...soundingAt(arrangement, tick)].sort((a, b) => a - b)).toEqual(expected);
    }
  });

  it('leave a muted part out, and keep only a soloed one', () => {
    const muted = structuredClone(arrangement);
    muted.parts[0]!.muted = true;
    const mutedIds = new Set(muted.parts[0]!.notes.map((n) => n.id));
    for (let tick = 0; tick < muted.loopTicks; tick += 211) {
      for (const id of soundingAt(muted, tick)) expect(mutedIds.has(id)).toBe(false);
    }
    const solo = structuredClone(arrangement);
    solo.parts[1]!.solo = true;
    const soloIds = new Set(solo.parts[1]!.notes.map((n) => n.id));
    for (let tick = 0; tick < solo.loopTicks; tick += 211) {
      for (const id of soundingAt(solo, tick)) expect(soloIds.has(id)).toBe(true);
    }
  });

  it('let mute win over solo, as the plugin does (`Arrangement::heard`)', () => {
    const both = structuredClone(arrangement);
    both.parts[1]!.solo = true;
    both.parts[1]!.muted = true;
    expect(soundingParts(both).size).toBe(0);
    for (let tick = 0; tick < both.loopTicks; tick += 211)
      expect(soundingAt(both, tick).size).toBe(0);
    expect(partState(both.parts, both.parts[1]!.kind)).toBe('muted');
    expect(partState(both.parts, both.parts[0]!.kind)).toBe('muted');
    both.parts[0]!.solo = true;
    expect([...soundingParts(both)]).toEqual([both.parts[0]!.kind]);
    expect(partState(both.parts, both.parts[0]!.kind)).toBe('on');
  });
});

describe('the parts a guitar plays (PRD FR-063)', () => {
  const kinds = (plays: Parameters<typeof soundingParts>[1]) =>
    [...soundingParts(arrangement, plays)].sort();
  const every = [...new Set(arrangement.parts.map((p) => p.kind))].sort();

  it('leave the others silent with Backing off — a guitar’s, never a keyboard’s', () => {
    const neck = { tuning: [40, 45, 50, 55, 59, 64] };
    expect(kinds({ plays: ['chords'], backing: false, fretted: neck })).toEqual(['chords']);
    expect(kinds({ plays: ['chords'], backing: true, fretted: neck })).toEqual(every);
    // A keyboard sounds every part, whichever its hands play (the plugin's `mixer::silenced`).
    expect(kinds({ plays: ['melody'], backing: false, fretted: null })).toEqual(every);
  });
});
