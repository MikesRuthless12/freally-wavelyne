/**
 * ⛔⛔ **S1-3 (the M3 review): THE HANDS' PLAN FOR A LONG SONG ASKS THE KEYS' INDEX ONCE A NOTE.**
 *
 * ▶ `timeline` asked when each note is let go (`NoteIndex.noteAt`) once an anchor for every note
 * struck before it (`heldAt`: O(anchors × notes)) and once a pair of notes (the passing check:
 * O(notes²)) — on the page's one thread, as the stage opens a song. Measured on 1,024 bars of eighth
 * notes (9,216 notes, 3,072 anchors): `handSong` 9.3 s, `heldAt` 1.0 s of it and the passing check
 * 5.4 s; on 512 bars (4,608 notes, about the stage's bound: `score/stage.rs`, 4,096 a part) 1.6 s,
 * 0.16 s and 0.75 s. Each note is asked once now, and read from what it answered.
 */

import { describe, expect, it } from 'vitest';

import type { FingerEvent, HandAnchor, HandPlan } from '../../bindings/score';
import { songIndex } from '../noteIndex';
import { parseHands } from '../../score/test/models';
import { driver, handSong } from './pose';

const EIGHTH = 480;
const SCALE = [60, 62, 64, 65, 67, 69, 71, 72];
const FINGERS = [1, 2, 3, 1, 2, 3, 4, 5];

/**
 * `bars` bars of eighth notes up the C scale in the right hand — a new place at its first note and
 * at its second thumb — over a whole note a bar in the left, as the planner would hand them.
 */
function longSong(bars: number): HandPlan {
  const events: FingerEvent[] = [];
  const anchors: HandAnchor[] = [];
  let noteId = 0;
  const note = (
    startTick: number,
    lenTicks: number,
    pitch: number,
    hand: 'left' | 'right',
    finger: number,
  ) =>
    events.push({
      noteId: noteId++,
      part: 'melody',
      startTick,
      lenTicks,
      pitch,
      vel: 90,
      hand,
      finger,
    });
  for (let bar = 0; bar < bars; bar++) {
    const at = bar * 8 * EIGHTH;
    anchors.push({ tick: at, hand: 'left', thumbPitch: 48, spanLow: 36, spanHigh: 48 });
    note(at, 8 * EIGHTH, 36, 'left', 5);
    for (let i = 0; i < 8; i++) {
      const tick = at + i * EIGHTH;
      if (i === 0 || i === 3)
        anchors.push({
          tick,
          hand: 'right',
          thumbPitch: SCALE[i]!,
          spanLow: SCALE[i]!,
          spanHigh: SCALE[Math.min(7, i + 4)]!,
        });
      note(tick, EIGHTH, SCALE[i]!, 'right', FINGERS[i]!);
    }
  }
  events.sort((a, b) => a.startTick - b.startTick);
  return {
    arrangementId: 'long',
    instrument: { piano: 'grand' },
    events,
    frets: [],
    strokes: [],
    pads: [],
    offPads: [],
    anchors,
    unreachable: [],
    cost: 0,
  } as unknown as HandPlan;
}

describe('⛔ the hands’ plan for a long song (S1-3)', () => {
  it('asks the keys’ index once a note, however long the song', async () => {
    const plan = longSong(256);
    const hands = await parseHands();
    const drivers = { right: driver(hands.right), left: driver(hands.left) };
    const index = songIndex(plan, 120);
    const noteAt = index.noteAt.bind(index);
    let asked = 0;
    index.noteAt = (pitch, time) => {
      asked += 1;
      return noteAt(pitch, time);
    };
    handSong(plan, 120, 0, drivers, index);
    expect(asked).toBeLessThanOrEqual(plan.events.length);
  });
});
