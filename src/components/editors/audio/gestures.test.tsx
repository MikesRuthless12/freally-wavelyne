/**
 * ⛔⛔ **THE AUDIO EDITOR'S HANDLES, AS A PRODUCER DRAGS THEM.**
 *
 * ▶ Five defects found by the second code-review pass, all of them on the
 * surface rather than in the model:
 *
 * - **CRA1** — the trims and fades go through the ARRANGEMENT's edit, and the
 *   editor never re-read its view afterwards. A second trim was computed from
 *   the view as it was before the first, and overwrote it.
 * - **IB3** — a trim sent `contentOffsetTicks` as if the clip had never been
 *   trimmed before: the start sent the distance moved, the end sent zero, and
 *   an arrangement trim from earlier was thrown away with the audio shifting.
 * - **CRA13** — a zero-length fade's handle sits on the clip's edge, and the
 *   edge won, so a fade could never be started from here; and a press on an edge
 *   committed a trim on release with no travel at all.
 * - **IB5** — nothing drew a fade or an edge while it was being dragged.
 * - **CRA10** — an envelope sweep kept the committed points BETWEEN its own,
 *   so drawing over a curve left a zigzag of old and new.
 *
 * ⚠ **What is asserted is what is SENT and what is HANDED TO THE PAINTER**,
 * because jsdom lays nothing out and draws nothing. The painter is replaced by a
 * spy and `prepareCanvas` by a stub, so a frame can run at all.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { ArrangementClip } from '../../../bindings/ArrangementClip';
import type { AudioEditorView } from '../../../bindings/AudioEditorView';

import type { WavePaint } from './draw';

const sent = vi.hoisted(() => [] as unknown[]);
/** What `audio_editor_view` answers next — the view after the edit landed. */
const reread = vi.hoisted((): { current: unknown } => ({ current: undefined }));
const painted = vi.hoisted(() => [] as unknown[]);

vi.mock('../../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown>) => {
    if (name === 'audio_editor_edit') {
      sent.push(args.edit);
      return Promise.resolve({});
    }
    if (name === 'audio_editor_view') return Promise.resolve({ value: reread.current });
    return Promise.resolve({});
  }),
}));

vi.mock('../../../state/arrangement', () => ({
  peaksFor: vi.fn(() => Promise.resolve(undefined)),
  edit: vi.fn((change: unknown) => {
    sent.push(change);
    return Promise.resolve(true);
  }),
  SUBTICKS_PER_TICK: 16,
}));

vi.mock('../../arrangement/draw', () => ({
  prepareCanvas: vi.fn(() => ({ ctx: {}, width: 1_000, height: 200 })),
  readPalette: vi.fn(() => ({})),
}));

vi.mock('./draw', () => ({
  paintWave: vi.fn((paint: unknown) => {
    painted.push(paint);
  }),
}));

const { AudioClipEditor } = await import('./AudioClipEditor');
const { resetAudioEditorForTest, setCanvasWidth, useAudioEditor } =
  await import('../../../state/audioEditor');
const { useArrangement } = await import('../../../state/seam');

const WIDTH = 1_000;
const HEIGHT = 200;

function clipView(over: Partial<AudioEditorView> = {}): AudioEditorView {
  return {
    clip: 'clip-1',
    sourceId: 'take-1',
    name: 'Vocal 3',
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
    ...over,
  };
}

/** The same clip as the arrangement holds it. */
function placed(over: Partial<ArrangementClip> = {}): ArrangementClip {
  return {
    id: 'clip-1',
    trackId: 't1',
    startTick: 0,
    lengthTicks: 3840,
    contentOffsetTicks: 0,
    name: 'Vocal 3',
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: false,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content: 'audio',
    sourceId: 'take-1',
    transposeSemis: 0,
    placements: 1,
    takeLane: 0,
    ...over,
  };
}

/** Frames the rAF loop would run, captured so a test runs one on demand. */
let frames: FrameRequestCallback[] = [];

function surface(): HTMLElement {
  const element = screen.getByTestId('audio-editor-canvas');
  element.getBoundingClientRect = () =>
    ({
      left: 0,
      top: 0,
      width: WIDTH,
      height: HEIGHT,
      right: WIDTH,
      bottom: HEIGHT,
      x: 0,
      y: 0,
    }) as DOMRect;
  return element;
}

function open(over: Partial<AudioEditorView> = {}): HTMLElement {
  act(() => {
    useAudioEditor.setState({ view: clipView(over), problem: undefined });
  });
  render(<AudioClipEditor />);
  act(() => {
    setCanvasWidth(WIDTH);
  });
  return surface();
}

/** Runs the newest animation frame and answers what it handed the painter. */
function paintNow(): WavePaint {
  painted.length = 0;
  const next = frames.at(-1);
  frames = [];
  next?.(0);
  const last = painted.at(-1);
  if (last === undefined) throw new Error('no frame was painted');
  return last as WavePaint;
}

async function settle(): Promise<void> {
  await act(async () => {
    for (let turn = 0; turn < 10; turn += 1) await Promise.resolve();
  });
}

beforeEach(() => {
  sent.length = 0;
  painted.length = 0;
  reread.current = undefined;
  frames = [];
  resetAudioEditorForTest();
  useArrangement.setState({ clips: [] });
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((callback) => {
    frames.push(callback);
    return frames.length;
  });
  vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(() => undefined);
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe('⛔ CRA1 — the editor re-reads itself after an arrangement-routed edit', () => {
  it('⛔ a SECOND trim is computed from the view the first one left', async () => {
    const canvas = open();

    // The first trim takes a bar off the front: 250 px of 1 000 is 960 ticks.
    reread.current = clipView({ startTick: 960, lengthTicks: 2880 });
    useArrangement.setState({ clips: [placed()] });
    fireEvent.pointerDown(canvas, { button: 0, clientX: 2, clientY: 150 });
    fireEvent.pointerMove(canvas, { clientX: 250, clientY: 150 });
    fireEvent.pointerUp(canvas, { clientX: 250, clientY: 150 });
    await settle();
    expect(sent.at(-1)).toMatchObject({ do: 'trimClip', startTick: 960, lengthTicks: 2880 });

    // The model now says the clip starts at 960 and is 2 880 long. The second
    // trim, 250 px into THAT view, is 720 more ticks.
    useArrangement.setState({
      clips: [placed({ startTick: 960, lengthTicks: 2880, contentOffsetTicks: 960 })],
    });
    fireEvent.pointerDown(canvas, { button: 0, clientX: 2, clientY: 150 });
    fireEvent.pointerMove(canvas, { clientX: 250, clientY: 150 });
    fireEvent.pointerUp(canvas, { clientX: 250, clientY: 150 });
    await settle();
    expect(sent.at(-1)).toMatchObject({
      do: 'trimClip',
      startTick: 1680,
      lengthTicks: 2160,
    });
  });
});

describe('⛔ IB3 — a trim keeps the offset an earlier trim left', () => {
  // ⚠ The offset now comes from the VIEW. These tests read it off the
  // arrangement's loaded clips before, which was the partial fix; they were
  // changed with the move, and the arrangement is left EMPTY on purpose.
  it('⛔ trimming the START adds to the offset rather than replacing it', async () => {
    const canvas = open({ contentOffsetTicks: 480 });
    fireEvent.pointerDown(canvas, { button: 0, clientX: 2, clientY: 150 });
    fireEvent.pointerMove(canvas, { clientX: 250, clientY: 150 });
    fireEvent.pointerUp(canvas, { clientX: 250, clientY: 150 });
    await settle();
    expect(sent.at(-1)).toMatchObject({ do: 'trimClip', contentOffsetTicks: 480 + 960 });
  });

  it('⛔ trimming the END leaves the offset exactly where it was', async () => {
    const canvas = open({ contentOffsetTicks: 480 });
    fireEvent.pointerDown(canvas, { button: 0, clientX: 998, clientY: 150 });
    fireEvent.pointerMove(canvas, { clientX: 750, clientY: 150 });
    fireEvent.pointerUp(canvas, { clientX: 750, clientY: 150 });
    await settle();
    expect(sent.at(-1)).toMatchObject({
      do: 'trimClip',
      lengthTicks: 2880,
      contentOffsetTicks: 480,
    });
  });
});

describe("⛔ IB3 — the offset is the VIEW's, not the arrangement's", () => {
  it('⛔ a detached editor whose arrangement has not loaded the clip still keeps it', async () => {
    // ▶ The partial fix read the offset off the arrangement's LOADED clips; a
    // detached window has none, fell back to zero, and slid the audio.
    useArrangement.setState({ clips: [] });
    const canvas = open({ contentOffsetTicks: 480 });
    fireEvent.pointerDown(canvas, { button: 0, clientX: 2, clientY: 150 });
    fireEvent.pointerMove(canvas, { clientX: 250, clientY: 150 });
    fireEvent.pointerUp(canvas, { clientX: 250, clientY: 150 });
    await settle();
    expect(sent.at(-1)).toMatchObject({ do: 'trimClip', contentOffsetTicks: 480 + 960 });
  });

  it('⚠ an arrangement that disagrees with the view does not win', async () => {
    useArrangement.setState({ clips: [placed({ contentOffsetTicks: 9_999 })] });
    const canvas = open({ contentOffsetTicks: 480 });
    fireEvent.pointerDown(canvas, { button: 0, clientX: 998, clientY: 150 });
    fireEvent.pointerMove(canvas, { clientX: 750, clientY: 150 });
    fireEvent.pointerUp(canvas, { clientX: 750, clientY: 150 });
    await settle();
    expect(sent.at(-1)).toMatchObject({ do: 'trimClip', contentOffsetTicks: 480 });
  });
});

describe('⛔ CRA13 — the handles a producer can actually reach', () => {
  it('⛔ a press on an edge that never travels trims NOTHING', async () => {
    const canvas = open();
    fireEvent.pointerDown(canvas, { button: 0, clientX: 4, clientY: 150 });
    fireEvent.pointerUp(canvas, { clientX: 4, clientY: 150 });
    await settle();
    expect(sent).toEqual([]);
  });

  it('⛔ a ZERO-length fade-in is grabbed from the top corner, and drawn out', async () => {
    const canvas = open();
    fireEvent.pointerDown(canvas, { button: 0, clientX: 2, clientY: 2 });
    fireEvent.pointerMove(canvas, { clientX: 250, clientY: 2 });
    fireEvent.pointerUp(canvas, { clientX: 250, clientY: 2 });
    await settle();
    expect(sent).toEqual([
      { do: 'setClipFades', clip: 'clip-1', fadeInTicks: 960, fadeOutTicks: 0, curve: 'linear' },
    ]);
  });

  it('⛔ and a zero-length fade-OUT from the other corner', async () => {
    const canvas = open();
    fireEvent.pointerDown(canvas, { button: 0, clientX: 998, clientY: 2 });
    fireEvent.pointerMove(canvas, { clientX: 750, clientY: 2 });
    fireEvent.pointerUp(canvas, { clientX: 750, clientY: 2 });
    await settle();
    expect(sent).toEqual([
      { do: 'setClipFades', clip: 'clip-1', fadeInTicks: 0, fadeOutTicks: 960, curve: 'linear' },
    ]);
  });
});

describe('⛔ IB5 — a dragged handle is drawn where it is, before it is let go', () => {
  it('⛔ a fade being dragged is painted at the pointer', () => {
    const canvas = open({ fadeInTicks: 960 });
    expect(paintNow().view.fadeInTicks).toBe(960);
    fireEvent.pointerDown(canvas, { button: 0, clientX: 250, clientY: 150 });
    fireEvent.pointerMove(canvas, { clientX: 500, clientY: 150 });
    expect(paintNow().view.fadeInTicks).toBe(1920);
  });

  it('⛔ an edge being dragged paints the part it would cut away', () => {
    const canvas = open();
    fireEvent.pointerDown(canvas, { button: 0, clientX: 2, clientY: 150 });
    fireEvent.pointerMove(canvas, { clientX: 250, clientY: 150 });
    expect(paintNow().trim).toEqual({ fromTick: 960, toTick: 3840 });
  });

  it('⚠ the negative control — nothing held, nothing previewed', () => {
    open({ fadeInTicks: 960 });
    const paint = paintNow();
    expect(paint.view.fadeInTicks).toBe(960);
    expect(paint.trim).toBeUndefined();
  });
});

describe('⛔ CRA10 — an envelope sweep replaces what it swept over', () => {
  it('⛔ the committed points BETWEEN the sweep’s own are gone, not zigzagged', async () => {
    // Points every 60 ticks at unity; the sweep samples every 30 at zero-ish.
    const committed = Array.from({ length: 64 }, (_, at) => ({ tick: at * 60, gain: 1 }));
    const canvas = open({ gainPoints: committed });
    // ⚠ `Alt` draws the envelope — see the panel.
    fireEvent.pointerDown(canvas, { button: 0, altKey: true, clientX: 250, clientY: 190 });
    fireEvent.pointerMove(canvas, { altKey: true, clientX: 300, clientY: 190 });
    fireEvent.pointerMove(canvas, { altKey: true, clientX: 350, clientY: 190 });
    fireEvent.pointerUp(canvas, { altKey: true, clientX: 350, clientY: 190 });
    await settle();

    const edit = sent.at(-1) as { do: string; points: { tick: number; gain: number }[] };
    expect(edit.do).toBe('drawEnvelope');
    const swept = edit.points.filter((point) => point.tick >= 960 && point.tick <= 1344);
    // Every point inside the sweep is one the sweep drew.
    for (const point of swept) expect(point.gain).toBeLessThan(0.5);
    // ⚠ And the ones outside it survive.
    expect(edit.points.find((point) => point.tick === 900)?.gain).toBe(1);
    expect(edit.points.find((point) => point.tick === 1380)?.gain).toBe(1);
  });
});

describe('⛔ a gesture whose pointer is lost leaves nothing held — 425.2', () => {
  // ▶ Only `pointercancel` let go of a gesture. A capture lost any other way
  // (the window losing the pointer, the element taken from under it) left the
  // grip held: the next hover — no button down — went on dragging the
  // selection, and a stray release later committed a trim nobody was making.
  it('⛔ hovering after the capture is lost selects nothing', () => {
    const canvas = open();
    fireEvent.pointerDown(canvas, { button: 0, clientX: 400, clientY: 150 });
    fireEvent.pointerMove(canvas, { clientX: 500, clientY: 150 });
    const chosen = useAudioEditor.getState().selection;
    expect(chosen).toBeDefined();
    fireEvent.lostPointerCapture(canvas);
    fireEvent.pointerMove(canvas, { clientX: 800, clientY: 150 });
    expect(useAudioEditor.getState().selection).toEqual(chosen);
  });

  it('⛔ an edge whose capture is lost trims nothing on a later release', async () => {
    const canvas = open();
    fireEvent.pointerDown(canvas, { button: 0, clientX: 2, clientY: 150 });
    fireEvent.pointerMove(canvas, { clientX: 250, clientY: 150 });
    fireEvent.lostPointerCapture(canvas);
    fireEvent.pointerUp(canvas, { clientX: 250, clientY: 150 });
    await settle();
    expect(sent).toEqual([]);
  });

  it('⚠ the ordinary release still lands — the capture is let go AFTER it', async () => {
    const canvas = open();
    fireEvent.pointerDown(canvas, { button: 0, clientX: 2, clientY: 150 });
    fireEvent.pointerMove(canvas, { clientX: 250, clientY: 150 });
    fireEvent.pointerUp(canvas, { clientX: 250, clientY: 150 });
    fireEvent.lostPointerCapture(canvas);
    await settle();
    expect(sent.at(-1)).toMatchObject({ do: 'trimClip', startTick: 960 });
  });
});
