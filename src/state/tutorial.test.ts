/**
 * ⛔⛔ **THE WALKTHROUGH'S PLACE, AND THAT IT IS REMEMBERED AS FINISHED** —
 * TASK-361G.
 *
 * ▶ Owner, 2026-10-28: *"i think i will have a tutorial or something so that
 * flipcopy and midi master can be used within Wavelyne"*; its form, 2026-10-29:
 * an in-app walkthrough. It opens from Help, goes forward and back one step at a
 * time, closes without a word, and **finishing it is remembered** in this
 * machine's preferences — and it opens again whenever it is asked for.
 */

import { beforeEach, describe, expect, it } from 'vitest';

import { DEFAULTS, parsePreferences, resetPreferencesForTest, usePreferences } from './preferences';
import {
  TUTORIAL_STEPS,
  closeTutorial,
  nextStep,
  openTutorial,
  previousStep,
  resetTutorialForTest,
  useTutorial,
} from './tutorial';

beforeEach(() => {
  resetPreferencesForTest();
  resetTutorialForTest();
});

const at = () => useTutorial.getState().step;
const isOpen = () => useTutorial.getState().open;

describe('⛔ the walkthrough steps through its six parts', () => {
  it('covers the brief: the browser, MIDI Master and the drop, Flipcopy, Takelight', () => {
    expect(TUTORIAL_STEPS.map((step) => step.id)).toEqual([
      'find',
      'addMidiMaster',
      'openMidiMaster',
      'dragSong',
      'dropNotice',
      'flipcopy',
      'takelight',
    ]);
  });

  it('opens at the first step, goes forward and back, and never past either end', () => {
    expect(isOpen()).toBe(false);
    openTutorial();
    expect(isOpen()).toBe(true);
    expect(at()).toBe(0);

    previousStep();
    expect(at(), 'Back on the first step went somewhere').toBe(0);

    nextStep();
    nextStep();
    expect(at()).toBe(2);
    previousStep();
    expect(at()).toBe(1);
  });

  it('⛔ reopens at the first step, whatever step it was closed on', () => {
    openTutorial();
    nextStep();
    nextStep();
    closeTutorial();
    expect(isOpen()).toBe(false);
    openTutorial();
    expect(at()).toBe(0);
  });
});

describe('⛔⛔ finishing is remembered — closing is not', () => {
  it('a closed walkthrough is not a finished one', () => {
    openTutorial();
    nextStep();
    closeTutorial();
    expect(usePreferences.getState().tutorialFinished).toBe(false);
  });

  it('Next on the last step closes it and remembers it was finished', () => {
    openTutorial();
    for (let step = 1; step < TUTORIAL_STEPS.length; step += 1) nextStep();
    expect(at()).toBe(TUTORIAL_STEPS.length - 1);
    expect(usePreferences.getState().tutorialFinished).toBe(false);

    nextStep();
    expect(isOpen()).toBe(false);
    expect(usePreferences.getState().tutorialFinished).toBe(true);

    // ⚠ And it still opens: finished is a mark, never a lock.
    openTutorial();
    expect(isOpen()).toBe(true);
    expect(at()).toBe(0);
  });

  it('is stored per machine, `=== true`, and off on a fresh install', () => {
    expect(DEFAULTS.tutorialFinished).toBe(false);
    expect(parsePreferences({}).tutorialFinished).toBe(false);
    expect(parsePreferences({ tutorialFinished: true }).tutorialFinished).toBe(true);
    for (const rubbish of ['yes', 1, null, {}, []]) {
      expect(
        parsePreferences({ tutorialFinished: rubbish }).tutorialFinished,
        JSON.stringify(rubbish),
      ).toBe(false);
    }
  });
});
