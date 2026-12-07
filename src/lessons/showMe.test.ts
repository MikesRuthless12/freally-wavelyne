/**
 * Show me's arithmetic (TASK-403; Handscore's TASK-376): the shot, the bars an upbeat makes
 * uneven, the text's place — carried from Freally Handscore's `src/lessons/showMe.test.ts` at
 * `7949472`, unchanged.
 */

import { describe, expect, it } from 'vitest';

import { sentenceStarts } from './readAloud';
import {
  barAt,
  loopSpan,
  previewBarStep,
  previewShot,
  sentenceForTick,
  SPEEDS,
  speedBpm,
} from './showMe';

/** A beat's upbeat, then three bars of 4/4 (960 ticks a beat). */
const BARS = [0, 960, 4800, 8640];
const LENGTH = 12480;

describe('Show me (TASK-403)', () => {
  it('watches the drums’ hands, a fretted instrument’s fretting hand, a keyboard’s playing hand', () => {
    expect(previewShot('drumkit', 'both')).toBe('hands');
    expect(previewShot('fingerdrumming', 'right')).toBe('hands');
    expect(previewShot('bass', 'both')).toBe('frettingHand');
    expect(previewShot('classicalguitar', 'right')).toBe('frettingHand');
    expect(previewShot('piano', 'left')).toBe('leftHand');
    expect(previewShot('piano', 'both')).toBe('rightHand');
    expect(previewShot('theory', 'right')).toBe('rightHand');
  });

  it('finds the bar a tick is in, an upbeat counted', () => {
    expect(barAt(BARS, 0)).toBe(0);
    expect(barAt(BARS, 959)).toBe(0);
    expect(barAt(BARS, 960)).toBe(1);
    expect(barAt(BARS, 9000)).toBe(3);
  });

  it('steps a bar on and back by the exercise’s own bars, round the ends', () => {
    expect(previewBarStep(BARS, 0, LENGTH, 1)).toBe(960);
    expect(previewBarStep(BARS, 1000, LENGTH, 1)).toBe(4800);
    expect(previewBarStep(BARS, 9000, LENGTH, 1)).toBe(0);
    // Well into a bar: back to its start; just past it, the bar before; from the upbeat, the end.
    expect(previewBarStep(BARS, 6000, LENGTH, -1)).toBe(4800);
    expect(previewBarStep(BARS, 4900, LENGTH, -1)).toBe(960);
    expect(previewBarStep(BARS, 10, LENGTH, -1)).toBe(8640);
    expect(previewBarStep([], 10, LENGTH, 1)).toBe(0);
  });

  it('loops from the first bar asked to the end of the last', () => {
    // Bars numbered from 0 (the upbeat): bars 1–2 are [960, 8640).
    expect(loopSpan(BARS, 0, [1, 2], LENGTH)).toEqual([960, 8640]);
    // The last bar runs to the exercise's end.
    expect(loopSpan(BARS, 0, [2, 3], LENGTH)).toEqual([4800, LENGTH]);
    expect(loopSpan(BARS, 0, null, LENGTH)).toBeNull();
  });

  it('reads the text through as the exercise plays through', () => {
    const text = 'Place the hand. Play the first note. Then the rest, slowly.';
    const starts = sentenceStarts(text);
    expect(sentenceForTick(text, 0, LENGTH)).toBe(starts[0]);
    expect(sentenceForTick(text, LENGTH / 2, LENGTH)).toBe(starts[1]);
    expect(sentenceForTick(text, LENGTH, LENGTH)).toBe(starts[2]);
    expect(sentenceForTick(text, 100, 0)).toBe(0);
  });

  it('plays at half, three quarters or the whole tempo, within the stage’s range', () => {
    expect(SPEEDS).toEqual([0.5, 0.75, 1]);
    expect(speedBpm(66, 0.5)).toBe(33);
    expect(speedBpm(66, 0.75)).toBe(50);
    expect(speedBpm(30, 0.5)).toBe(20);
    expect(speedBpm(280, 1)).toBe(280);
  });
});
