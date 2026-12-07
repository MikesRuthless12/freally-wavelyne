/**
 * ⛔ **The note transforms, from the keyboard and the toolbar** — TASK-056.
 *
 * ⚠ Trap 8 again: `transform.rs` is tested, the seam is tested, and neither
 * proves a producer can reach any of it. These are about what the store SENDS.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { EditorView } from '../bindings/EditorView';
import { commandFor } from '../components/editors/gestures';
import { emptyView } from '../test/arrangement';
import { emptyClip, fixtureNote } from '../test/editor';
import { useArrangement } from './arrangement';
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
    ...emptyClip({
      clip: 'clip-1',
      sourceId: 'pattern-1',
      name: 'Verse',
      lengthTicks: 3840,
      ppq: 960,
      notes: [
        fixtureNote({ id: 'note-1', startTick: 0, lengthTicks: 480, pitch: 60 }),
        fixtureNote({ id: 'note-2', startTick: 960, lengthTicks: 480, pitch: 67 }),
      ],
      track: 'track-1',
    }),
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
        transform: { do: 'quantize', grid: 960, offset: 0, strength: 1, swing: 0 },
      },
    ]);
  });

  it('⛔ never sends a grid of zero, even with the snap off', async () => {
    // ⛔ A grid of zero is the bar snap's, the bars alone (C10), so "snap off"
    // would make Quantize a bar quantize nobody chose. A quarter note is the
    // honest fallback.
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

  it('⛔⛔ sends NO axis, so the model folds each pattern about its own floor', async () => {
    // ⛔⛔ **THIS PANEL USED TO WORK THE AXIS OUT, AND THAT WAS A DESTRUCTIVE
    // BUG.** ▶ It sent the lowest note of the OPEN clip — and B5-8 then routed
    // the same transform at every selected pattern, folding a lead clip about a
    // bass clip's floor. `transform::invert` clamps to 0..=127, so whole
    // patterns flattened onto pitch 127, silently.
    //
    // ⚠ `null` carries the INTENT — *the lowest note of whichever pattern this
    // is about to transform* — and `editor::transformed` resolves it per
    // pattern. The Rust gate is `an_invert_folds_each_pattern_about_its_own_floor`.
    open();
    selectNotes(['note-2']);
    await runTransform('invert');
    expect(sent).toEqual([
      {
        do: 'transform',
        source: 'pattern-1',
        notes: ['note-2'],
        transform: { do: 'invert', axis: null },
      },
    ]);
  });

  it('⚠ still passes an axis the caller states outright', async () => {
    // ⚠ The explicit path is untouched: `null` means *work it out*, and a real
    // pitch still means that pitch.
    open();
    await runTransform('invert', 48);
    const first = sent[0] as { transform: { axis: number | null } };
    expect(first.transform.axis).toBe(48);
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

describe('B5-8 — when a transform reaches several clips', () => {
  beforeEach(() => {
    sent.length = 0;
    resetEditorForTest();
    // ⚠ The arrangement's selection is what decides this, so it is reset too.
    useArrangement.setState({ selection: [], clips: [] });
  });

  it('⛔⛔ does NOT, while notes are selected in the roll', async () => {
    // ⛔⛔ **`transformMany` CARRIES NO PER-CLIP NOTE LIST.** ▶ Taking that path
    // with three notes selected silently transformed **every** note of every
    // chosen pattern — while `Delete`, one key away, still honoured the three.
    // ⚠ Notes selected means *"this clip, these notes"*.
    open();
    useArrangement.setState({ selection: ['clip-a', 'clip-b', 'clip-c'] });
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

  it('⛔ sends the CLIP ids, not source ids worked out from the window', async () => {
    // ⛔⛔ **A SELECTION IS NOT WINDOWED; THE CLIP LIST IS.** ▶ The page used to
    // map the selection through `useArrangement.clips` — which holds only the
    // visible tick window — so scrolling away silently shrank what a transform
    // reached. The model holds the whole project and is the only place that can
    // resolve a selection without being wrong about it.
    open();
    useArrangement.setState({ selection: ['clip-a', 'clip-b'], clips: [] });
    selectNotes([]);
    await runTransform('reverse');

    expect(sent).toEqual([
      {
        do: 'transformMany',
        clips: ['clip-a', 'clip-b'],
        transform: { do: 'reverse' },
      },
    ]);
  });

  it('⚠ one selected clip is the ordinary single-clip path', async () => {
    // ⚠ The threshold lives in ONE place. There were three at one point — and
    // the gap between them let a transform land on a clip that was not open.
    open();
    useArrangement.setState({ selection: ['clip-a'] });
    selectNotes([]);
    await runTransform('reverse');

    expect(sent).toEqual([
      { do: 'transform', source: 'pattern-1', notes: [], transform: { do: 'reverse' } },
    ]);
  });
});

// ⛔⛔ C10 (488.2): **QUANTIZE ASKS FOR THE GRID THE ROLL DRAWS.** The roll draws the song's
// bars, the snap's step counted from each bar's start, the pattern's tick 0 where the clip puts
// it; a quantize that sent the step alone was counted from the pattern's own tick 0, so in a
// clip off the step, under the bar snap or in a 3/4 song it landed notes between the lines.
describe('C10 — a quantize carries the drawn grid: its step and where the clip sits', () => {
  /** The open clip, placed on bar 1's second beat of a 3/4 song. */
  function aWaltzClipOnBeatTwo(): EditorView {
    const view = open();
    useArrangement.setState({
      selection: [],
      clips: [
        {
          id: 'clip-1',
          trackId: 'track-1',
          startTick: 960,
          lengthTicks: 3_840,
          contentOffsetTicks: 0,
          name: 'Verse',
          color: null,
          muted: false,
          gainDb: 0,
          loopEnabled: false,
          fadeInTicks: 0,
          fadeOutTicks: 0,
          content: 'midi',
          sourceId: 'pattern-1',
          transposeSemis: 0,
          placements: 1,
          takeLane: 0,
        },
      ],
      view: emptyView({ timeSigMap: [{ tick: 0, numerator: 3, denominator: 4 }] }),
    } as never);
    return view;
  }

  beforeEach(() => {
    sent.length = 0;
    resetEditorForTest();
  });

  afterEach(() => {
    useArrangement.setState({ selection: [], clips: [], view: undefined } as never);
  });

  it('⛔ the snap’s step, and the song tick the clip puts the pattern’s 0 at', async () => {
    aWaltzClipOnBeatTwo();
    setSnap('half');
    await runTransform('quantize');
    expect(sent).toEqual([
      {
        do: 'transform',
        source: 'pattern-1',
        notes: [],
        transform: { do: 'quantize', grid: 1_920, offset: 960, strength: 1, swing: 0 },
      },
    ]);
  });

  it('⛔ the bar snap sends a grid of 0 — the bars alone, each the metre’s where it is', async () => {
    aWaltzClipOnBeatTwo();
    setSnap('bar');
    await runTransform('quantize');
    expect(sent[0]).toMatchObject({ transform: { do: 'quantize', grid: 0, offset: 960 } });
  });

  it('a rack part, on no timeline, sits at 0', async () => {
    const view = aWaltzClipOnBeatTwo();
    useEditor.setState({ view: { ...view, clip: null } });
    setSnap('half');
    await runTransform('quantize');
    expect(sent[0]).toMatchObject({ transform: { do: 'quantize', grid: 1_920, offset: 0 } });
  });
});
