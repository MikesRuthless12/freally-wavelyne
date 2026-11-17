/**
 * ⛔⛔ **THE CLIP REVISION FETCHES THE CLIPS, SO NO DOOR HAS TO REMEMBER** —
 * TASK-368A, M1's reviews of 2026-10-28.
 *
 * ▶ The arrangement's clip window is a separate read from the seam, and
 * `state/windows.ts` re-reads it only when the snapshot's serial is AHEAD of
 * what this window absorbed. A command that answers within a frame is absorbed
 * before the next snapshot, so nothing re-read: M1 routed eleven doors through
 * `projectChanged`, and the audio editor, the piano roll and the outline and
 * peak cache were still not among them.
 *
 * ⛔ **So each answer now says which clips it is about** (`clipRevision`), and
 * `absorb` fetches the window when that moves. ⚠ No snapshot is sent in this
 * file: every command answers at once, which is exactly the case the counter
 * cannot see.
 *
 * | What is asserted | ▶ Why |
 * |---|---|
 * | ⛔⛔ Each door that changes a clip redraws the arrangement | the audio editor's move-start, stretch, repeat and reverse, the roll's notes and a landed take never fetched it |
 * | ⛔⛔ A fader, a marker, a fader's undo and a peer's fader fetch nothing | the revision moves for clips only, and a clip read per fader frame is the cost the window exists to avoid |
 * | ⛔ The outline and peak caches are asked again when their SOURCE's token moves | they were cleared only when a project was replaced, so a roll edit left the arrangement drawing the old notes |
 * | ⛔⛔ A clip move asks for no outline or waveform; a note asks for its own pattern's alone | keyed by the one clip revision, every clip edit re-asked every source in the window (M2's `/simplify`, 2026-10-30) |
 * | ⚠ An answer for an older token never overwrites a newer one | re-asking per token is what makes two asks for one source race |
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { ArrangementClip } from '../bindings/ArrangementClip';
import type { ArrangementTrack } from '../bindings/ArrangementTrack';
import type { PatternOutline } from '../bindings/PatternOutline';
import type { Peaks } from '../bindings/Peaks';
import type { ProjectSummary } from '../bindings/ProjectSummary';
import type { RecordStatus } from '../bindings/RecordStatus';
import type { SeamState } from '../bindings/SeamState';
import { emptyView } from '../test/arrangement';
import type * as RoomModule from './room';

type Reply = { value?: unknown; error?: string };
type PeerEdits = (from: string, raw: string) => Promise<string | null>;

const { answers, callBackend, callBackendResult, peer } = vi.hoisted(() => {
  /** What each command answers with, by name. Anything unnamed answers nothing. */
  const answers: Record<string, unknown> = {};
  return {
    answers,
    callBackend: vi.fn((command: string, _args?: Record<string, unknown>) =>
      Promise.resolve<unknown>(command in answers ? answers[command] : undefined),
    ),
    callBackendResult: vi.fn((command: string, _args?: Record<string, unknown>) =>
      Promise.resolve<Reply>({ value: answers[command] }),
    ),
    /** ⚠ The handler `state/arrangement.ts` registers for a peer's operation. */
    peer: { edits: null as PeerEdits | null },
  };
});

vi.mock('../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: () => true,
}));

// ⚠ The room as it is, except that the handler for a peer's operation is kept
// where a case can call it: no data channel exists in a unit test.
vi.mock('./room', async (importOriginal) => {
  const actual = await importOriginal<typeof RoomModule>();
  return {
    ...actual,
    whenPeerEdits: (handler: PeerEdits) => {
      peer.edits = handler;
      actual.whenPeerEdits(handler);
    },
  };
});

const { audioEdit, resetAudioEditorForTest } = await import('./audioEditor');
const { edit: rollEdit, resetEditorForTest } = await import('./editor');
const { refreshRecord, resetTransportForTest } = await import('./transport');
const { setGain } = await import('./mixer');
const { undo } = await import('./project');
const {
  edit: arrangementEdit,
  projectChanged,
  refreshArrangement,
  reloadClips,
  resetArrangementForTest,
  setCanvasWidth,
  useArrangement,
} = await import('./arrangement');
const { absorb, resetSeamForTest } = await import('./seam');

function track(id: string): ArrangementTrack {
  return {
    id,
    kind: 'audio',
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
    clipCount: 2,
    drumKit: false,
    comp: [],
  };
}

function summary(): ProjectSummary {
  return {
    name: 'Session',
    path: null,
    dirty: true,
    readOnly: false,
    trackCount: 1,
    clipCount: 2,
    patternCount: 1,
    canUndo: true,
    canRedo: false,
    undoLabelKey: null,
    redoLabelKey: null,
    operations: 1,
    flushIntervalMs: 2000,
  };
}

/**
 * ⚠ **A track on it**, because `reloadClips` asks for nothing over a project
 * with no tracks — and a case over one would pass whether the fetch was wired
 * or not. `clipRevision` is what Rust's `arrangement::clip_revision` answers.
 */
function seam(serial: number, clipRevision: string | undefined): SeamState {
  return {
    serial,
    summary: summary(),
    arrangement: emptyView({
      tracks: [track('vocal')],
      ...(clipRevision === undefined ? {} : { clipRevision }),
    }),
    mixer: { strips: [] },
  };
}

/** A clip on the one track. */
function clip(id: string, content: 'audio' | 'midi', sourceId: string): ArrangementClip {
  return {
    id,
    trackId: 'vocal',
    startTick: 0,
    lengthTicks: 960,
    contentOffsetTicks: 0,
    name: id,
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: false,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content,
    sourceId,
    transposeSemis: 0,
    placements: 1,
    takeLane: 0,
  };
}

/**
 * The take the audio editor works on, and the pattern the roll does — each
 * with its source's token as Rust's `arrangement::source_revision` gives it.
 */
const TAKE = { ...clip('clip-take', 'audio', 'take-1'), sourceRevision: 'take-a' };
const HOOK = { ...clip('clip-hook', 'midi', 'pattern-1'), sourceRevision: 'hook-a' };
/** A second pattern beside the hook, which a note in the hook leaves alone. */
const VERSE = { ...clip('clip-verse', 'midi', 'pattern-2'), sourceRevision: 'verse-a' };

/** `base` with its source at token `sourceRevision` — what an edit to the source answers. */
const at = (base: ArrangementClip, sourceRevision: string): ArrangementClip => ({
  ...base,
  sourceRevision,
});

function outline(highPitch: number, sourceId = 'pattern-1'): PatternOutline {
  return {
    sourceId,
    lengthTicks: 960,
    lowPitch: 60,
    highPitch,
    notes: [],
    truncated: false,
  };
}

function peaks(): Peaks {
  return {
    framesPerPeak: 512,
    frames: 1024,
    channels: 1,
    sampleRate: 48_000,
    low: [0, 0],
    high: [255, 255],
    rms: [],
    truncated: false,
    sha256: [],
  };
}

/** What the recorder reports once a take has been placed on `vocal`. */
function placed(): RecordStatus {
  return {
    armed: true,
    writing: false,
    lastTake: 'C:/takes/take-2.wav',
    lastFrames: 48_000,
    truncatedBy: null,
    dropped: 0,
    recordFromTick: 0,
    finishing: false,
    placedOn: 'vocal',
    placementProblem: null,
  };
}

/** How many times `command` was asked for, with `source` when it names one. */
function asks(command: string, source?: string): number {
  return callBackend.mock.calls.filter(
    ([name, args]) => name === command && (source === undefined || args?.source === source),
  ).length;
}

const clipReads = (): number => asks('arrangement_clips');

/** Lets every settled promise run its continuation. */
async function settle(): Promise<void> {
  for (let turn = 0; turn < 20; turn += 1) await Promise.resolve();
}

/**
 * ⛔ **The arrangement as a producer has it**: the window drawn at `r1`, the
 * take's waveform and the hook's outline in the caches. ⚠ The counts start
 * from here, so a case sees only what its own door did.
 */
async function drawn(): Promise<void> {
  answers['arrangement_clips'] = [TAKE, HOOK, VERSE];
  answers['arrangement_peaks'] = peaks();
  answers['arrangement_outline'] = outline(64);
  absorb(seam(1, 'r1'));
  await reloadClips(true);
  await settle();
  expect(useArrangement.getState().peaks['take-1']).toBeDefined();
  expect(useArrangement.getState().outlines['pattern-1']).toBeDefined();
  callBackend.mockClear();
  callBackendResult.mockClear();
}

beforeEach(() => {
  for (const key of Object.keys(answers)) delete answers[key];
  // ⚠ **Reset, not cleared**: a case that holds a read open replaces the
  // implementation, and `mockClear` would hand that to every case after it.
  callBackend.mockReset();
  callBackendResult.mockReset();
  callBackend.mockImplementation((command: string) =>
    Promise.resolve<unknown>(command in answers ? answers[command] : undefined),
  );
  callBackendResult.mockImplementation((command: string) =>
    Promise.resolve<Reply>({ value: answers[command] }),
  );
  resetSeamForTest();
  resetArrangementForTest();
  resetAudioEditorForTest();
  resetEditorForTest();
  resetTransportForTest();
  setCanvasWidth(800);
});

afterEach(() => {
  resetArrangementForTest();
});

describe('⛔⛔ a door that changes a clip redraws the arrangement in the frame it answers', () => {
  it.each([
    [
      'the audio editor moving where the clip starts in its file',
      'audio_editor_edit',
      () => audioEdit({ do: 'moveStart', clip: TAKE.id, frame: 480 }),
    ],
    [
      'the audio editor fitting the clip to the tempo',
      'audio_editor_edit',
      () => audioEdit({ do: 'stretch', clip: TAKE.id, mode: 'stretch' }),
    ],
    [
      'the audio editor repeating the clip',
      'audio_editor_edit',
      () => audioEdit({ do: 'repeat', clip: TAKE.id, on: true }),
    ],
    [
      'the audio editor reversing the clip',
      'audio_editor_edit',
      () => audioEdit({ do: 'reverse', clip: TAKE.id, on: true }),
    ],
    [
      'the piano roll writing a note',
      'editor_edit',
      () =>
        rollEdit({
          do: 'addNotes',
          source: HOOK.sourceId,
          notes: [{ startTick: 0, lengthTicks: 240, pitch: 72, velocity: 100 }],
        }),
    ],
  ])('⛔⛔ %s', async (what, command, press) => {
    await drawn();
    answers[command] = seam(2, 'r2');

    expect(await press(), 'the fixture’s edit was meant to land').toBe(true);
    await settle();

    expect(clipReads(), `${what} left the arrangement drawing the clip as it was`).toBe(1);
  });

  it('⛔⛔ a take landing', async () => {
    // ⚠ The clip is placed by the thread that closes the file, after Stop has
    // answered — the recorder's poll is what sees it land.
    await drawn();
    answers['record_status'] = placed();
    answers['arrangement_state'] = seam(2, 'r2');

    await refreshRecord();
    await settle();

    expect(clipReads(), 'a landed take was not drawn on its track').toBe(1);
  });

  it('⛔ a peer’s clip, from the room', async () => {
    await drawn();
    answers['sync_admit'] = { state: seam(2, 'r2'), refused: null, failed: null };

    expect(await peer.edits?.('peer-1', '{}')).toBeNull();
    await settle();

    expect(clipReads()).toBe(1);
  });
});

describe('⛔⛔ what does not touch a clip fetches no clip window', () => {
  it('⛔⛔ a fader drag', async () => {
    // ▶ Fader moves move the serial on every frame. The window is fetched when
    // the REVISION moves, which a fader never does.
    await drawn();
    let serial = 1;
    callBackendResult.mockImplementation((command: string) =>
      Promise.resolve<Reply>({
        value: command === 'mixer_set_gain' ? seam((serial += 1), 'r1') : answers[command],
      }),
    );

    for (const gainDb of [-1, -2, -3, -4, -5]) await setGain('vocal', gainDb);
    await settle();

    expect(serial, 'the fixture’s drag was meant to land every frame').toBe(6);
    expect(clipReads(), 'a fader drag fetched the clip window').toBe(0);
    expect(asks('arrangement_peaks'), 'a fader drag asked for the waveforms again').toBe(0);
  });

  it('⛔ an undo of a fader move', async () => {
    // ▶ `projectChanged` fetched the clips after every undo, because nothing
    // could say whether the clips had moved. The revision says so now.
    await drawn();
    answers['project_undo'] = seam(2, 'r1');

    await undo();
    await settle();

    expect(clipReads()).toBe(0);
  });

  it('⛔ a marker dropped on the ruler', async () => {
    await drawn();
    answers['arrangement_edit'] = seam(2, 'r1');

    expect(await arrangementEdit({ do: 'setMarkers', markers: [] })).toBe(true);
    await settle();

    expect(clipReads()).toBe(0);
  });

  it('⛔ a peer’s fader, from the room', async () => {
    // ▶ The room's door fetched the window after every peer operation, so a
    // collaborator dragging a fader was a clip read per frame here.
    await drawn();
    answers['sync_admit'] = { state: seam(2, 'r1'), refused: null, failed: null };

    expect(await peer.edits?.('peer-1', '{}')).toBeNull();
    await settle();

    expect(clipReads()).toBe(0);
  });

  it('⚠ a window read while Session Rewind shows the past is read again on the way back', async () => {
    // ▶ A scrub puts a replay's view in the store without absorbing it, and a
    // scroll during it reads the window for the PAST's track list. ⚠ *Return to
    // now* re-reads the seam, which is dropped as not newer — so unless that
    // read counted for nothing, the clips stayed the past's tracks' clips.
    await drawn();
    const live = useArrangement.getState().view;
    useArrangement.setState({
      view: emptyView({ tracks: [track('vocal')], clipRevision: 'r0-the-past' }),
    });
    await reloadClips(true);
    useArrangement.setState({ view: live });
    callBackend.mockClear();
    answers['arrangement_state'] = seam(1, 'r1');

    await refreshArrangement();
    await settle();

    expect(clipReads(), 'the live clips were never read again after the scrub').toBe(1);
  });

  it('⚠ but a door whose answer names no revision still reads the clips itself', async () => {
    // ⚠ A seam with nothing to compare — a build older than the field — can
    // not say the clips stood still, so the door that changed the project is
    // taken at its word.
    await drawn();

    await projectChanged(seam(2, undefined));
    await settle();

    expect(clipReads()).toBe(1);
  });
});

describe('⛔ the outline and peak caches follow their source’s token', () => {
  it('⛔⛔ a clip moved asks for no outline and no waveform: its source did not change', async () => {
    // ▶ M2's `/simplify`, 2026-10-30. Keyed by the one clip revision, every
    // clip edit — a nudge, a fade, a gain — asked again for the outline and
    // the waveform of every source in the window.
    await drawn();
    answers['arrangement_edit'] = seam(2, 'r2');

    expect(
      await arrangementEdit({
        do: 'moveClips',
        moves: [{ clip: HOOK.id, track: 'vocal', startTick: 960 }],
      }),
    ).toBe(true);
    await settle();

    expect(clipReads(), 'the moved clip is drawn where it went').toBe(1);
    expect(asks('arrangement_outline'), 'a clip move asked for an outline again').toBe(0);
    expect(asks('arrangement_peaks'), 'a clip move asked for a waveform again').toBe(0);
  });

  it('⛔⛔ a note asks again for its own pattern’s outline, and for nothing else', async () => {
    // ▶ The roll edits the PATTERN, not the clip, and the outline cache was
    // cleared only when a project was replaced — so the arrangement went on
    // drawing the notes from before the edit for the rest of the session. ⚠
    // And only that pattern: the verse beside it and the take did not change.
    await drawn();
    answers['editor_edit'] = seam(2, 'r2');
    answers['arrangement_clips'] = [TAKE, at(HOOK, 'hook-b'), VERSE];
    answers['arrangement_outline'] = outline(72);

    expect(
      await rollEdit({
        do: 'addNotes',
        source: HOOK.sourceId,
        notes: [{ startTick: 0, lengthTicks: 240, pitch: 72, velocity: 100 }],
      }),
    ).toBe(true);
    await settle();

    expect(asks('arrangement_outline', 'pattern-1')).toBe(1);
    expect(
      useArrangement.getState().outlines['pattern-1']?.highPitch,
      'the arrangement drew the notes from before the edit',
    ).toBe(72);
    expect(asks('arrangement_outline', 'pattern-2'), 'one note re-asked every pattern').toBe(0);
    expect(asks('arrangement_peaks'), 'one note re-asked every waveform').toBe(0);
  });

  it('⛔ Reverse redraws the clip window and asks no waveform again: the file is the same', async () => {
    await drawn();
    answers['audio_editor_edit'] = seam(2, 'r2');

    expect(await audioEdit({ do: 'reverse', clip: TAKE.id, on: true })).toBe(true);
    await settle();

    expect(clipReads()).toBe(1);
    expect(asks('arrangement_peaks', 'take-1')).toBe(0);
  });

  it('⛔ a take’s file changing asks for its waveform again', async () => {
    await drawn();
    answers['arrangement_clips'] = [at(TAKE, 'take-b'), HOOK, VERSE];
    absorb(seam(2, 'r2'));
    await settle();

    expect(asks('arrangement_peaks', 'take-1'), 'a new file left the old waveform drawn').toBe(1);
  });

  it('⚠ the drawn waveform stays on screen while it is asked for again', async () => {
    // ⚠ A refetch that emptied the cache first would draw every clip on screen
    // blank for a round trip after every change to a file.
    await drawn();
    const held = useArrangement.getState().peaks['take-1'];
    callBackend.mockImplementation((command: string) =>
      command === 'arrangement_peaks'
        ? new Promise(() => undefined)
        : Promise.resolve<unknown>(command in answers ? answers[command] : undefined),
    );
    answers['arrangement_clips'] = [at(TAKE, 'take-b'), HOOK, VERSE];
    absorb(seam(2, 'r2'));
    await settle();

    expect(asks('arrangement_peaks', 'take-1')).toBe(1);
    expect(useArrangement.getState().peaks['take-1']).toBe(held);
  });

  it('⚠ an outline asked for at an older token never lands over a newer one', async () => {
    // ▶ Asking again per token means two asks for one source can be out at
    // once, and the older can answer last.
    const held: ((found: PatternOutline) => void)[] = [];
    callBackend.mockImplementation((command: string) =>
      command === 'arrangement_outline'
        ? new Promise((resolve) => {
            held.push(resolve);
          })
        : Promise.resolve<unknown>(command in answers ? answers[command] : undefined),
    );

    answers['arrangement_clips'] = [HOOK];
    absorb(seam(1, 'r1'));
    await settle();
    answers['arrangement_clips'] = [at(HOOK, 'hook-b')];
    absorb(seam(2, 'r2'));
    await settle();
    expect(held, 'both tokens were meant to ask for the outline').toHaveLength(2);

    held[1]?.(outline(72));
    await settle();
    held[0]?.(outline(64));
    await settle();

    expect(
      useArrangement.getState().outlines['pattern-1']?.highPitch,
      'the older token’s outline landed over the newer one',
    ).toBe(72);
  });
});
