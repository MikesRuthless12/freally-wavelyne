/**
 * ⛔⛔ **THE WORDMARK'S TURN, AT SIXTY STEPS A SECOND** — TASK-679D. The turn is the family's
 * (`shell.css` › `wavelyne-wordmark-turn`: hold, turn, hold, turn, on one easing); these are the
 * same angles, said at the frame clock's pace, so a 240 Hz display draws it sixty times a second
 * and not two hundred and forty.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { TURN, turnAngle, turnFrames } from './wordmarkTurn';

const SHELL = readFileSync(join(process.cwd(), 'src', 'styles', 'shell.css'), 'utf8');

describe('⛔ the turn’s angles', () => {
  it('holds square, turns to the back, holds, and comes round', () => {
    expect(turnAngle(0)).toBe(0);
    expect(turnAngle(0.14)).toBe(0);
    expect(turnAngle(0.5)).toBeCloseTo(180, 6);
    expect(turnAngle(0.64)).toBeCloseTo(180, 6);
    expect(turnAngle(1)).toBeCloseTo(360, 6);
  });

  it('⛔ is slow through each face and quick through each edge: the easing the stylesheet names', () => {
    // The easing is symmetric, so half way through a turn is half way round.
    expect(turnAngle(0.32)).toBeCloseTo(90, 3);
    expect(turnAngle(0.82)).toBeCloseTo(270, 3);
    // ⚠ A tenth of the way into the turn it has barely left the face…
    expect(turnAngle(0.14 + 0.036)).toBeLessThan(8);
    // …and it is through the edge fastest: the middle fifth covers over a third of the turn.
    expect(turnAngle(0.14 + 0.36 * 0.6) - turnAngle(0.14 + 0.36 * 0.4)).toBeGreaterThan(64);
  });

  it('never turns back', () => {
    let before = -1;
    for (let at = 0; at <= 1_000; at += 1) {
      const angle = turnAngle(at / 1_000);
      expect(angle).toBeGreaterThanOrEqual(before);
      before = angle;
    }
  });

  // ⛔ TASK-679O (the fleet's rule, 2026-11-22): the wordmark stands still, so the stylesheet holds
  // no turn for this module to match any more, and nothing imports it. ⚠ It is kept, with its
  // tests, until the owner says it may be removed (his rule: nothing is deleted without his word).
  it('⛔ has no stylesheet turn left to match: the wordmark stands still (TASK-679O)', () => {
    expect(SHELL).not.toMatch(/@keyframes wavelyne-wordmark-turn/);
    expect(SHELL).not.toMatch(/animation:\s*wavelyne-wordmark-turn/);
  });
});

describe('⛔ the frames', () => {
  it('⛔ says sixty angles a second over the turn, each held until the next', () => {
    const frames = turnFrames(60, 7_000);
    // ⚠ The two holds are one frame each: nothing moves, so nothing is said.
    const moving = 7 * 60 * (1 - TURN.holdFront - (TURN.holdBack - TURN.back));
    expect(frames.length).toBeGreaterThan(moving * 0.9);
    expect(frames.length).toBeLessThanOrEqual(7 * 60 + 1);
    for (const frame of frames) expect(frame.easing).toBe('steps(1, end)');
    // No two frames closer than a sixtieth of a second.
    const closest = Math.min(
      ...frames.slice(1).map((frame, at) => (frame.offset - (frames[at]?.offset ?? 0)) * 7_000),
    );
    expect(closest).toBeGreaterThan(1_000 / 60 - 0.01);
  });

  it('starts square, ends where it started, and runs in order', () => {
    const frames = turnFrames(60, 7_000);
    expect(frames[0]).toMatchObject({ offset: 0, transform: 'rotateY(0deg)' });
    expect(frames.at(-1)).toMatchObject({ offset: 1, transform: 'rotateY(360deg)' });
    for (let at = 1; at < frames.length; at += 1) {
      expect(frames[at]?.offset ?? 0).toBeGreaterThan(frames[at - 1]?.offset ?? 1);
    }
  });

  it('follows the Quick speed: half the time, the same pace of frames', () => {
    const normal = turnFrames(60, 7_000);
    const quick = turnFrames(60, 3_500);
    expect(quick.length).toBeLessThan(normal.length * 0.6);
    expect(quick.length).toBeGreaterThan(normal.length * 0.4);
  });

  it('⚠ says nothing for a turn that takes no time (reduced motion)', () => {
    expect(turnFrames(60, 0)).toEqual([]);
  });
});
