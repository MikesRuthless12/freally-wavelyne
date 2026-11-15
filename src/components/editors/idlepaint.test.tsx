/**
 * ⛔⛔ **THE EDITORS PAINT WHEN THEIR PICTURE CHANGED, NOT EVERY FRAME** —
 * TASK-679D (the owner, 2026-11-14: *"fast and nimble, not slow and hogging the
 * ram and cpu usage"*).
 *
 * ▶ The roll, its ruler, its lanes, the audio editor and the automation lane
 * each painted their whole canvas sixty times a second while open, nothing
 * moving. See `lib/paintGate.ts` and `arrangement/idlepaint.test.tsx`, its
 * twin for the arrangement.
 *
 * What is asserted is how many drawing calls reached each canvas, frame by
 * frame, through a counting 2D context (`test/paintCount.ts`). Coverage id:
 * `@perf.idle`.
 */

import { act, fireEvent, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { AudioEditorView } from '../../bindings/AudioEditorView';

import { emptyClip, fixtureNote } from '../../test/editor';
import { countPaints, type PaintCount } from '../../test/paintCount';
import { idleSnapshot } from '../../test/snapshot';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => true),
}));

const { resetEditorForTest, useEditor } = await import('../../state/editor');
const { resetAudioEditorForTest, useAudioEditor } = await import('../../state/audioEditor');
const { SUBTICKS_PER_TICK } = await import('../../state/arrangement');
const { publishSnapshot, resetMetersForTest } = await import('../../state/meters');
const { PianoRoll } = await import('./pianoroll/PianoRoll');
const { RollRuler } = await import('./pianoroll/RollRuler');
const { VelocityLane } = await import('./pianoroll/VelocityLane');
const { CcLane } = await import('./pianoroll/CcLane');
const { AudioClipEditor } = await import('./audio/AudioClipEditor');
const { AutomationPanel } = await import('./automation/AutomationPanel');

function audioView(): AudioEditorView {
  return {
    clip: 'clip-a',
    sourceId: 'take-1',
    name: 'Vocal',
    lengthTicks: 3840,
    startTick: 0,
    looping: false,
    clipFrames: 96_000,
    sourceStartFrame: 0,
    contentOffsetTicks: 0,
    sourceFrames: 96_000,
    sourceRate: 48_000,
    sessionRate: 48_000,
    ppq: 960,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    gainDb: 0,
    reversed: false,
    normalized: false,
    gainPoints: [],
    dcOffset: 0,
    stretch: 'off',
    warpBars: 0,
    canRepitch: true,
    pitchMoves: [],
  };
}

let count: PaintCount;

/** Every editor surface, mounted and settled; each canvas that painted. */
function surfaces(): HTMLCanvasElement[] {
  act(() => {
    useEditor.setState({
      view: emptyClip({
        notes: [fixtureNote({ id: 'a' }), fixtureNote({ id: 'b', startTick: 960, pitch: 64 })],
        ccLanes: [{ controller: 1, points: [{ tick: 0, value: 64 }] }],
      }),
      pixelsPerTick: 0.1,
      scrollTicks: 0,
      scrollY: 0,
    });
    useAudioEditor.setState({ view: audioView(), problem: undefined });
  });
  const { container } = render(
    <>
      <RollRuler />
      <PianoRoll />
      <VelocityLane />
      <CcLane controller={1} />
      <AutomationPanel />
      <AudioClipEditor />
    </>,
  );
  // ⚠ Three frames for the picture to settle: the audio editor tells its store the width it
  // drew at on its first frame, and the render that follows paints it once more.
  count.frames(3);
  const painted = [...container.querySelectorAll('canvas')].filter(
    (canvas) => count.paints(canvas) > 0,
  );
  return painted;
}

beforeEach(() => {
  resetEditorForTest();
  resetAudioEditorForTest();
  resetMetersForTest();
  count = countPaints();
});

afterEach(() => {
  count.restore();
  vi.restoreAllMocks();
  resetEditorForTest();
  resetAudioEditorForTest();
  resetMetersForTest();
});

describe('⛔ an open editor with nothing moving is not painted again', () => {
  it('⛔ six canvases paint their first frame, and thirty still frames paint none of them', () => {
    const canvases = surfaces();
    expect(canvases).toHaveLength(6);
    count.clear();
    count.frames(30);
    for (const canvas of canvases) expect(count.paints(canvas)).toBe(0);
  });

  it('⛔ a pointer moving over the window paints each of them on the next frame', () => {
    const canvases = surfaces();
    count.clear();
    fireEvent.pointerMove(document.body, { clientX: 40, clientY: 20 });
    count.frame();
    for (const canvas of canvases) expect(count.paints(canvas)).toBeGreaterThan(0);
  });

  it('⛔ a playhead that moved is painted where it is drawn — the roll and the audio editor', () => {
    const canvases = surfaces();
    count.clear();
    act(() => {
      publishSnapshot(
        idleSnapshot(
          {},
          {
            transport: {
              position: 480 * SUBTICKS_PER_TICK,
              state: 'playing',
              xruns: 0,
              seconds: 0.25,
              countIn: 0,
            },
          },
        ),
      );
    });
    count.frame();
    expect(canvases.filter((canvas) => count.paints(canvas) > 0).length).toBeGreaterThanOrEqual(2);
  });

  it('⛔ an edit that changed the clip is painted on the next frame', () => {
    const canvases = surfaces();
    count.clear();
    act(() => {
      useEditor.setState((state) =>
        state.view === undefined
          ? {}
          : { view: { ...state.view, notes: [fixtureNote({ id: 'a', pitch: 67 })] } },
      );
    });
    count.frame();
    expect(canvases.filter((canvas) => count.paints(canvas) > 0).length).toBeGreaterThan(0);
  });
});
