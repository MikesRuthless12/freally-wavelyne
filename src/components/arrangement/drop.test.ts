/**
 * ⛔⛔ **WHERE A DRAGGED FILE WOULD LAND, AND WHETHER IT MAY** — TASK-049.
 *
 * ▶ **This task has been ticked and unchecked twice**, and both times the reason
 * was that nothing could see the drop: Phase 4 shipped forty lines of
 * `onDragOver`/`onDrop` that cannot fire in a Tauri window, and the one test
 * that touched the preview passed `dropAt: null`, so **the rectangle had never
 * been drawn once in three phases**.
 *
 * ⛔ **So these assert the arithmetic the canvas draws and the drop acts on**,
 * which is one function on purpose — the target a producer aims at and the tick
 * the files land on must be the same answer, or the feature lies.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import { acceptsDrop, resetDropForTest } from '../../state/drop';

import { dropLanding, NEW_TRACK_HEIGHT, type CanvasBox, type DragAt } from './dropTarget';
import { rowsOf, type Row } from './layout';

import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import type { DropCandidate } from '../../bindings/DropCandidate';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  // ⚠ **A mock must describe the WHOLE module.** Without this the meter poller's
  // `readMeters` throws asynchronously, which vitest reports as an unhandled
  // rejection long after the test that caused it has passed.
  hasBackend: vi.fn(() => false),
}));

function track(id: string, kind: string): ArrangementTrack {
  return {
    id,
    kind,
    name: id,
    color: 0,
    height: 100,
    parentId: null,
    depth: 0,
    muted: false,
    soloed: false,
    armed: false,
    monitor: false,
    frozen: false,
    hasGenerator: false,
    clipCount: 0,
    drumKit: false,
    comp: [],
  };
}

const ROWS: Row[] = rowsOf([track('audio-a', 'audio'), track('midi-b', 'midi')]);

/** The canvas, offset from the window's corner the way a real one is. */
const BOX: CanvasBox = { left: 240, top: 120, width: 800, height: 400 };

const WAV: DropCandidate = { name: 'Kick.wav', kind: 'audio' };
const MID: DropCandidate = { name: 'Verse.mid', kind: 'midi' };
const PDF: DropCandidate = { name: 'Contract.pdf', kind: 'unknown' };

/** A drag at a position measured from the WINDOW's corner, as Rust reports it. */
function at(x: number, y: number, files: readonly DropCandidate[]): DragAt {
  return { x, y, files };
}

/** ⚠ The identity snap, so a test about position is not also about the grid. */
const noSnap = (tick: number): number => tick;

beforeEach(() => {
  resetDropForTest();
});

describe('where a drag would land', () => {
  it('⛔⛔ measures from the CANVAS, not from the window', () => {
    // ⛔ **The snapshot carries CSS pixels from the WINDOW's top-left**, and
    // every other number on this surface is measured from the canvas. Forget
    // the subtraction and a drop lands on whatever row happens to be 120 pixels
    // higher — which on a two-track session is *the other track*, and on a
    // one-track session is silently a new track.
    const landing = dropLanding(at(240, 120 + 50, [WAV]), ROWS, BOX, 0, 0, 0.05, noSnap);
    expect(landing?.row?.track.id).toBe('audio-a');

    const lower = dropLanding(at(240, 120 + 150, [MID]), ROWS, BOX, 0, 0, 0.05, noSnap);
    expect(lower?.row?.track.id).toBe('midi-b');
  });

  it('is nothing at all outside the canvas', () => {
    // ⚠ A drag over the transport bar or the track headers is not a drop on the
    // arrangement, and drawing a target for it would invite one.
    expect(dropLanding(at(10, 10, [WAV]), ROWS, BOX, 0, 0, 0.05, noSnap)).toBeNull();
    expect(dropLanding(at(2_000, 300, [WAV]), ROWS, BOX, 0, 0, 0.05, noSnap)).toBeNull();
  });

  it('⛔ refuses MIDI over an audio lane, and audio over a MIDI one', () => {
    // ▶ The roadmap's own sentence: it *"shows a refusal cursor and does
    // nothing — it does not create a track silently"*.
    const onAudio = dropLanding(at(300, 120 + 50, [MID]), ROWS, BOX, 0, 0, 0.05, noSnap);
    expect(onAudio?.refused).toBe(true);
    expect(onAudio?.rect.refused).toBe(true);

    const onMidi = dropLanding(at(300, 120 + 150, [WAV]), ROWS, BOX, 0, 0, 0.05, noSnap);
    expect(onMidi?.refused).toBe(true);
  });

  it('accepts a file the lane can hold', () => {
    expect(dropLanding(at(300, 120 + 50, [WAV]), ROWS, BOX, 0, 0, 0.05, noSnap)?.refused).toBe(
      false,
    );
    expect(dropLanding(at(300, 120 + 150, [MID]), ROWS, BOX, 0, 0, 0.05, noSnap)?.refused).toBe(
      false,
    );
  });

  it('⛔ empty ground is a phantom row and is NOT a refusal', () => {
    // ▶ *"Dropping into empty space DOES create the correct track kind, named
    // after the file."* So the target has to be somewhere the producer can aim:
    // drawing nothing would leave the one gesture that makes a lane as the only
    // one with no feedback.
    const landing = dropLanding(at(300, 120 + 350, [MID]), ROWS, BOX, 0, 0, 0.05, noSnap);
    expect(landing?.row).toBeNull();
    expect(landing?.refused).toBe(false);
    expect(landing?.rect.top).toBe(200);
    expect(landing?.rect.height).toBe(NEW_TRACK_HEIGHT);
  });

  it('⛔ a file Wavelyne cannot read is refused even on empty ground', () => {
    const landing = dropLanding(at(300, 120 + 350, [PDF]), ROWS, BOX, 0, 0, 0.05, noSnap);
    expect(landing?.refused).toBe(true);
  });

  it('⛔ one unreadable file refuses the whole drag', () => {
    // ⚠ A drop that landed two of three leaves a producer counting clips to
    // find out what happened. ▶ `wavelyne_app::drop::plan` refuses the whole drag
    // for the same reason.
    const landing = dropLanding(at(300, 120 + 50, [WAV, PDF]), ROWS, BOX, 0, 0, 0.05, noSnap);
    expect(landing?.refused).toBe(true);
  });

  it('lands on the grid rather than where the pointer happened to be', () => {
    const snapped = dropLanding(at(300, 120 + 50, [WAV]), ROWS, BOX, 0, 0, 0.05, () => 960);
    expect(snapped?.tick).toBe(960);
    // ⚠ And the drawn line is at the SNAPPED tick, not the raw one — a target
    // drawn where the pointer is and a clip landing on the bar line would be
    // the interface disagreeing with itself.
    expect(snapped?.rect.x).toBeCloseTo(960 * 0.05, 6);
  });

  it('⛔ never before the start of the song', () => {
    // ⚠ A drag entering from the left edge reports a position outside the
    // window, which is a negative tick.
    const landing = dropLanding(at(240, 120 + 50, [WAV]), ROWS, BOX, 0, 0, 0.05, noSnap);
    expect(landing?.tick).toBe(0);
  });

  it('follows the scroll, both ways', () => {
    // ⚠ The canvas is virtualised and scrolled; a target that ignored either
    // scroll would be right only at the top-left of the session.
    const landing = dropLanding(at(300, 120 + 10, [MID]), ROWS, BOX, 0, 100, 0.05, noSnap);
    expect(landing?.row?.track.id).toBe('midi-b');
    const later = dropLanding(at(300, 120 + 50, [WAV]), ROWS, BOX, 1_920, 0, 0.05, noSnap);
    expect(later?.tick).toBeGreaterThanOrEqual(1_920);
  });
});

describe('⛔⛔ the rule the page draws is the rule Rust enforces', () => {
  /**
   * ⛔ **The same table `wavelyne_app::drop::accepts` is driven with.** Two
   * spellings of one rule is how a cursor that says yes meets an importer that
   * says no — and the producer sees a target light up and nothing happen.
   */
  const CASES: ReadonlyArray<{ file: DropCandidate; lane: string | null; allowed: boolean }> = [
    { file: WAV, lane: 'audio', allowed: true },
    { file: MID, lane: 'midi', allowed: true },
    { file: WAV, lane: 'midi', allowed: false },
    { file: MID, lane: 'audio', allowed: false },
    { file: WAV, lane: 'group', allowed: false },
    { file: WAV, lane: 'master', allowed: false },
    { file: PDF, lane: 'audio', allowed: false },
    { file: PDF, lane: null, allowed: false },
    // ⚠ Empty ground takes anything Wavelyne can read, and makes the lane for it.
    { file: WAV, lane: null, allowed: true },
    { file: MID, lane: null, allowed: true },
  ];

  it('answers what accepts() answers, case for case', () => {
    for (const one of CASES) {
      expect(acceptsDrop([one.file], one.lane), JSON.stringify(one)).toBe(one.allowed);
    }
  });

  it('⛔ nothing being dragged is not something that can land', () => {
    // ⚠ An empty drag would otherwise draw an accepting target over every lane.
    expect(acceptsDrop([], 'audio')).toBe(false);
    expect(acceptsDrop([], null)).toBe(false);
  });
});
