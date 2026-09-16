/**
 * ⛔ **The note transforms, from the keyboard and the toolbar** — TASK-056.
 *
 * ⚠ Trap 8 again: `transform.rs` is tested, the seam is tested, and neither
 * proves a producer can reach any of it. These are about what the store SENDS.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { EditorView } from '../bindings/EditorView';
import { commandFor } from '../components/editors/gestures';
import {
  resetEditorForTest,
  runRollCommand,
  runTransform,
  selectNotes,
  setSnap,
  useEditor,
} from './editor';

const sent: unknown[] = [];

vi.mock('../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown>) => {
    if (name === 'editor_edit') sent.push(args.edit);
    // ⚠ Answered with nothing, so the store does not re-read the view and
    // replace the one this test set up. What is asserted is what was SENT.
    return Promise.resolve({ value: undefined, error: undefined });
  }),
}));

/** One open pattern with two notes. */
function open(): EditorView {
  const view: EditorView = {
    clip: 'clip-1',
    sourceId: 'pattern-1',
    name: 'Verse',
    lengthTicks: 3840,
    ppq: 960,
    notes: [
      {
        id: 'note-1',
        startTick: 0,
        lengthTicks: 480,
        pitch: 60,
        velocity: 100,
      },
      {
        id: 'note-2',
        startTick: 960,
        lengthTicks: 480,
        pitch: 67,
        velocity: 100,
      },
    ],
    ccLanes: [],
    scale: { root: 0, kind: 'chromatic' },
    truncated: false,
    track: 'track-1',
    drumKit: false,
    drumLanes: [],
    automation: [],
    automationMode: 'read',
    katas: [],
    windowStartTick: 0,
    windowLengthTicks: 3840,
    looping: false,
    resolved: [],
  };
  useEditor.setState({ view, selection: [], problem: undefined });
  return view;
}

describe('the note transforms', () => {
  beforeEach(() => {
    sent.length = 0;
    resetEditorForTest();
  });

  it('⛔ sends an empty selection, which the seam reads as the whole pattern', async () => {
    // ⛔ A producer who presses Quantize with nothing selected means *this
    // phrase*. The rule lives at the seam; what this asserts is that the store
    // does not second-guess it by refusing.
    open();
    await runTransform('legato');
    expect(sent).toEqual([
      { do: 'transform', source: 'pattern-1', notes: [], transform: { do: 'legato' } },
    ]);
  });

  it('sends only what is selected when something is', async () => {
    open();
    selectNotes(['note-2']);
    await runTransform('reverse');
    expect(sent).toEqual([
      {
        do: 'transform',
        source: 'pattern-1',
        notes: ['note-2'],
        transform: { do: 'reverse' },
      },
    ]);
  });

  it('⛔ quantizes to the snap the producer set, not to a fixed grid', async () => {
    // ⛔ Otherwise the picker beside it is decorative — trap 10. A quantize
    // that ignored the snap would put a triplet phrase on sixteenths.
    open();
    setSnap('quarter');
    await runTransform('quantize');
    expect(sent).toEqual([
      {
        do: 'transform',
        source: 'pattern-1',
        notes: [],
        transform: { do: 'quantize', grid: 960, strength: 1, swing: 0 },
      },
    ]);
  });

  it('⛔ never sends a grid of zero, even with the snap off', async () => {
    // ⛔ The seam refuses a grid of zero, so "snap off" would make Quantize a
    // button that always failed. A quarter note is the honest fallback.
    open();
    setSnap('off');
    await runTransform('quantize');
    const first = sent[0] as { transform: { grid: number } };
    expect(first.transform.grid).toBe(960);
  });

  it('⛔ sends a seed with a humanize, and a different one each press', async () => {
    // ⛔ The transform is pure and reproducible; what makes two presses differ
    // is two seeds. Sending it means the operation in the LOG says which one,
    // so a replay gives back the same music.
    open();
    await runTransform('humanize');
    await runTransform('humanize');
    const seeds = sent.map((each) => (each as { transform: { seed: number } }).transform.seed);
    expect(seeds).toHaveLength(2);
    expect(seeds[0]).not.toBe(seeds[1]);
    for (const seed of seeds) {
      expect(Number.isInteger(seed)).toBe(true);
      expect(seed).toBeGreaterThanOrEqual(0);
    }
  });

  it('⚠ inverts about the lowest note in the selection', async () => {
    // ⚠ The axis a producer can see. Folding about "the middle" gives a
    // different answer every time the selection changes by one note.
    open();
    selectNotes(['note-2']);
    await runTransform('invert');
    expect(sent).toEqual([
      {
        do: 'transform',
        source: 'pattern-1',
        notes: ['note-2'],
        transform: { do: 'invert', axis: 67 },
      },
    ]);
  });

  it('inverts about the lowest note of the whole pattern when nothing is selected', async () => {
    open();
    await runTransform('invert');
    const first = sent[0] as { transform: { axis: number } };
    expect(first.transform.axis).toBe(60);
  });

  it('takes the stretch factor it is given', async () => {
    open();
    await runTransform('stretch', 0.5);
    const first = sent[0] as { transform: { factor: number } };
    expect(first.transform.factor).toBe(0.5);
  });

  it('does nothing at all with no clip open', async () => {
    expect(await runTransform('legato')).toBe(false);
    expect(sent).toEqual([]);
  });

  it('⛔ reaches the five keyboard transforms through the ONE shortcut table', async () => {
    // ⛔ `lib/shortcuts.ts` is the only table allowed to name a chord, and
    // `commandFor` is the only thing allowed to turn an action into a command.
    // This asserts the whole path, not just the last step.
    open();
    for (const [action, expected] of [
      ['editor.quantize', 'quantize'],
      ['editor.humanize', 'humanize'],
      ['editor.legato', 'legato'],
      ['editor.reverseNotes', 'reverse'],
      ['editor.toScale', 'toScale'],
    ] as const) {
      const command = commandFor(action);
      expect(command, `${action} has no command`).toEqual({
        kind: 'transform',
        transform: expected,
      });
      expect(command !== undefined && runRollCommand(command)).toBe(true);
    }
    // ⚠ Awaited through a microtask, because `runRollCommand` fires and forgets.
    await Promise.resolve();
    await Promise.resolve();
    expect(sent).toHaveLength(5);
  });

  it('answers false for a transform command with nothing open', () => {
    // ⚠ So the ARRANGEMENT still gets the key. A roll that swallowed it with no
    // clip open would take five chords away from the surface that has notes on
    // screen — the rule `App.tsx` is written around.
    const command = commandFor('editor.legato');
    expect(command !== undefined && runRollCommand(command)).toBe(false);
  });
});
