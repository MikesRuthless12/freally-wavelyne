/**
 * ⛔⛔ **A LESSON LIGHTS THE STAGE IT ASKS FOR** — Phase M5, TASK-401 (Handscore's FR-096, FR-098,
 * FR-137, TASK-314): Wait mode's next keys lit, the keys' names fading as the learner comes on, a
 * guitar lesson's dots on the neck and a finger-drumming lesson's pads — sent to the stage the
 * stage panel shows, and taken off again when the lesson leaves.
 *
 * ▶ The four were ported and tested in the lessons' store (`litKeys`, `labelFade`, `neckGuide`,
 * `padsGuide`) but no stage was ever told them. ⛔ The store reaches the stage through
 * `state/lessonGuides.ts`, never by an import of the store: the lessons load with their panel, the
 * stage with the window (`components/lessons/lazy.test.ts`, `stage/lazy.test.ts`).
 */

import { act, render, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../i18n';
import { resetLessonsForTest, useLessons, type TakeState } from '../score/state/lessons';
import type { CourseView } from '../score/lib/bridge-types';
import { resetPreferencesForTest } from '../state/preferences';
import { useLiveStage } from './live';
import type { StageInput } from './input';
import { DEFAULT_PAD_NOTES } from './pads/layout';
import { calls, fakeModule, told, webgl2 } from './test/fakeStage';
import { resetViewsForTest } from './views';
import { StageView } from './StageView';

const door = vi.hoisted(() => ({ loadStage: vi.fn() }));
vi.mock('./open', () => door);
const backend = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>): Promise<unknown> =>
    Promise.resolve(undefined),
  ),
}));
vi.mock('../lib/backend', () => backend);
vi.mock('../lib/paints3d', () => ({ paints3d: () => true }));

beforeEach(() => {
  told.length = 0;
  resetViewsForTest();
  resetLessonsForTest();
  useLiveStage.setState({ stage: null });
  door.loadStage.mockReset();
  door.loadStage.mockResolvedValue(fakeModule());
  backend.callBackend.mockReset();
  backend.callBackend.mockResolvedValue(undefined);
  resetPreferencesForTest();
  webgl2(true);
});

afterEach(() => {
  resetLessonsForTest();
  vi.restoreAllMocks();
});

/** A course's map, `passed` Days passed. */
function course(id: string, passed: number): CourseView {
  return {
    course: id,
    courses: [],
    sections: [],
    days: [],
    passed: Array.from({ length: passed }, (_, i) => i + 1),
    place: null,
    placeText: '',
    clocks: { perDay: {}, total: 0, daysPractised: [] },
    readAloud: { on: false, voice: null, pace: 1 },
  };
}

/** A lesson of `id` open, its run at `take`. */
function lesson(id: string, take: TakeState, passed = 0): void {
  act(() => {
    useLessons.setState({ open: true, course: course(id, passed), take });
  });
}

const last = (name: string) => calls(name).at(-1);

async function standing(input?: StageInput) {
  render(<StageView input={input} />);
  await waitFor(() => expect(told.some(([name]) => name === 'start')).toBe(true));
}

describe('⛔ a lesson’s guides reach the stage (TASK-401)', () => {
  it('lights Wait mode’s next keys, and none once the lesson leaves', async () => {
    await standing();
    lesson('piano', { kind: 'waiting', next: [60, 64], wrong: null });
    await waitFor(() => expect(last('setLit')).toEqual([[60, 64]]));
    act(() => {
      useLessons.setState({ open: false, course: null, take: { kind: 'idle' } });
    });
    await waitFor(() => expect(last('setLit')).toEqual([[]]));
  });

  it('fades the keys’ names as the learner comes on, and shows them whole outside a lesson', async () => {
    await standing();
    lesson('piano', { kind: 'idle' }, 37);
    await waitFor(() => expect(last('setLabelFade')?.[0]).toBeCloseTo(0.5));
    act(() => {
      useLessons.setState({ open: false });
    });
    await waitFor(() => expect(last('setLabelFade')).toEqual([1]));
  });

  it('puts a guitar lesson’s next notes on the neck, and takes them off when it leaves', async () => {
    await standing();
    lesson('guitar', { kind: 'waiting', next: [64, 67], wrong: null });
    await waitFor(() =>
      expect(last('setNeckGuide')).toEqual([{ mode: 'next', pitches: [64, 67] }]),
    );
    // Between takes, the exercise's whole shape.
    lesson('guitar', { kind: 'idle' });
    await waitFor(() => expect(last('setNeckGuide')).toEqual([{ mode: 'whole' }]));
    act(() => {
      useLessons.setState({ open: false, course: null, take: { kind: 'idle' } });
    });
    await waitFor(() => expect(last('setNeckGuide')).toEqual([{ mode: 'off' }]));
  });

  it('puts nothing on the neck in a lesson that is not a guitar’s', async () => {
    await standing();
    lesson('piano', { kind: 'waiting', next: [64, 67], wrong: null });
    await waitFor(() => expect(last('setLit')).toEqual([[64, 67]]));
    expect(last('setNeckGuide')).toEqual([{ mode: 'off' }]);
  });

  it('lights a finger-drumming lesson’s next pads by the stage’s own layout, a wrong one flagged', async () => {
    // The pads stand on the layout the bridge gave them: the snare (38) is pads 5 and 6 there.
    const layout = [45, 36, 36, 41, 39, 38, 38, 37, 46, 42, 42, 46, 49, 50, 47, 51];
    await standing({ song: null, instrument: { kind: 'pads', notes: layout } });
    lesson('fingerdrumming', { kind: 'waiting', next: [38], wrong: 42 });
    await waitFor(() =>
      expect(last('setPadsGuide')).toEqual([{ mode: 'wait', next: [5, 6] }, [9, 10]]),
    );
    act(() => {
      useLessons.setState({ open: false, course: null, take: { kind: 'idle' } });
    });
    await waitFor(() => expect(last('setPadsGuide')).toEqual([{ mode: 'off' }, []]));
  });

  it('guides the pads by the common default when the stand names no layout', async () => {
    await standing({ song: null, instrument: { kind: 'pads' } });
    lesson('fingerdrumming', { kind: 'waiting', next: [DEFAULT_PAD_NOTES[3]!], wrong: null });
    await waitFor(() => expect(last('setPadsGuide')).toEqual([{ mode: 'wait', next: [3] }, []]));
  });
});
