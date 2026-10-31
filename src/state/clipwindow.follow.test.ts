/**
 * ⛔⛔ **A COMMAND THAT CHANGED THE PROJECT HERE FETCHES THE CLIP WINDOW** —
 * `/code-review`, 2026-10-28.
 *
 * ▶ `state/windows.ts` re-reads the arrangement only when the snapshot's seam
 * counter is AHEAD of what this window absorbed. A command that answers within
 * a frame has already been absorbed by the time the next snapshot arrives, so
 * the counter is never ahead and nothing re-reads. ⚠ The seam answer carries
 * the tracks, not the clips (`refreshArrangement`'s note), so an undo of a clip
 * move put the header back and left the clip drawn where it had been moved to;
 * an open drew the old project's clips under the new one's tracks.
 *
 * ⛔ **So no snapshot is sent here at all.** Each command answers at once, which
 * is exactly the case the counter cannot see, and the clip window must be
 * fetched anyway.
 *
 * ⚠ And the other half of the same rule: bounce-to-audio reloaded the clip
 * window but never told an open editor the project had moved, which `edit()`
 * has done after every change since CRA1.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { ArrangementClip } from '../bindings/ArrangementClip';
import type { ArrangementTrack } from '../bindings/ArrangementTrack';
import type { PatternOutline } from '../bindings/PatternOutline';
import type { ProjectSummary } from '../bindings/ProjectSummary';
import type { SeamState } from '../bindings/SeamState';
import { emptyView } from '../test/arrangement';

type Reply = { value?: unknown; error?: string };

const { answers, callBackend, callBackendResult } = vi.hoisted(() => {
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
  };
});

vi.mock('../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: () => true,
}));

const { acceptRecovery, newProject, openProject, openReadOnly, redo, undo, undoTo } =
  await import('./project');
const { bounceToAudio, resetConvertForTest } = await import('./convert');
const { projectChanged, resetArrangementForTest, setCanvasWidth, useArrangement } =
  await import('./arrangement');
const { absorb, projectMovedUnder, resetSeamForTest, whenProjectMovesUnder } =
  await import('./seam');
const { adoptProject, takeIn } = await import('./room');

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
    clipCount: 1,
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
    clipCount: 1,
    patternCount: 0,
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
 * with no tracks — it empties the window locally — and a test over one would
 * pass whether the fetch was wired or not.
 */
function seam(serial: number): SeamState {
  return {
    serial,
    summary: summary(),
    arrangement: emptyView({ tracks: [track('vocal')] }),
    mixer: { strips: [] },
  };
}

/** What `arrangement_outline` answers for `sourceId`. */
function outline(sourceId: string): PatternOutline {
  return { sourceId, lengthTicks: 960, lowPitch: 60, highPitch: 64, notes: [], truncated: false };
}

/** A MIDI clip on the one track, drawn from `sourceId`'s outline. */
function clip(sourceId: string, startTick: number): ArrangementClip {
  return {
    id: 'clip-hook',
    trackId: 'vocal',
    startTick,
    lengthTicks: 960,
    contentOffsetTicks: 0,
    name: 'Hook',
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: false,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content: 'midi',
    sourceId,
    transposeSemis: 0,
    placements: 1,
    takeLane: 0,
  };
}

/** How many times the outline of `source` was asked for. */
function outlineAsks(source: string): number {
  return callBackend.mock.calls.filter(
    ([command, args]) => command === 'arrangement_outline' && args?.source === source,
  ).length;
}

/**
 * ⚠ The clip read held open by hand, so a test answers it when it chooses.
 * Every other command answers from `answers`, as it does by default.
 */
function holdClipReads(): ((clips: ArrangementClip[]) => void)[] {
  const held: ((clips: ArrangementClip[]) => void)[] = [];
  callBackend.mockImplementation((command: string) =>
    command === 'arrangement_clips'
      ? new Promise((resolve) => {
          held.push(resolve);
        })
      : Promise.resolve(command in answers ? answers[command] : undefined),
  );
  return held;
}

/** Every clip list the store took, in order, until `stop` is called. */
function watchDrawn(): { drawn: (readonly ArrangementClip[])[]; stop: () => void } {
  const drawn: (readonly ArrangementClip[])[] = [];
  const stop = useArrangement.subscribe((now, before) => {
    if (now.clips !== before.clips) drawn.push(now.clips);
  });
  return { drawn, stop };
}

/** How many times the clip window was asked for. */
function clipReads(): number {
  return callBackend.mock.calls.filter(([command]) => command === 'arrangement_clips').length;
}

/** Lets every settled promise run its continuation. */
async function settle(): Promise<void> {
  for (let turn = 0; turn < 10; turn += 1) await Promise.resolve();
}

const followed = vi.fn(() => Promise.resolve());
let stopFollowing = (): void => undefined;

beforeEach(() => {
  for (const key of Object.keys(answers)) delete answers[key];
  answers['arrangement_clips'] = [];
  // ⚠ **Reset, not cleared**: a case that holds the clip read open replaces the
  // implementation, and `mockClear` would hand that to every case after it.
  callBackend.mockReset();
  callBackendResult.mockReset();
  followed.mockClear();
  resetSeamForTest();
  resetArrangementForTest();
  resetConvertForTest();
  setCanvasWidth(800);
  // ⚠ What `state/windows.ts` registers in every window: the open editors and
  // the device panel. A spy stands in for them here.
  stopFollowing = whenProjectMovesUnder(followed);
});

afterEach(() => {
  stopFollowing();
  resetArrangementForTest();
});

describe('a command that answers within a frame', () => {
  it.each([
    ['an undo', 'project_undo', () => undo()],
    ['a redo', 'project_redo', () => redo()],
    ['an undo to here', 'project_undo_to', () => undoTo(3)],
    ['a new project', 'project_new', () => newProject()],
    ['an open', 'project_open', () => openProject('/songs/next.wavelyne')],
    ['an open read-only', 'project_open_read_only', () => openReadOnly('/songs/new.wavelyne')],
    ['a crash recovery', 'project_recovery_accept', () => acceptRecovery()],
  ])(
    '⛔⛔ %s fetches the clip window, and the open editors follow',
    async (_what, command, press) => {
      answers[command] = seam(1);

      await press();

      expect(clipReads(), `${command} left the clip window as it was before it`).toBe(1);
      expect(followed).toHaveBeenCalled();
    },
  );

  it('⛔ the open editors follow without waiting for the clip read', async () => {
    // ▶ The follow ran after the clip read was awaited, so the open editors
    // waited a round trip to catch up, and for ever if the read stalled. Both
    // are coalesced; neither has to wait for the other.
    holdClipReads();

    void projectChanged(seam(6));
    await settle();

    expect(
      followed,
      'a clip read that never answered held the open editors back',
    ).toHaveBeenCalled();
  });

  it('⛔⛔ bounce-to-audio follows the project, as well as fetching the clip window', async () => {
    // ▶ It replaces the MIDI clips it bounced, so an open roll on one of them
    // was drawing a clip the project no longer had.
    answers['clips_to_audio'] = {
      name: 'Keys',
      notes: 0,
      unpitched: 0,
      voice: null,
      voiceIsDefault: false,
      effects: [],
      seam: seam(2),
    };

    await bounceToAudio(['clip-midi']);

    expect(followed, 'an open editor went on drawing the clip that was bounced').toHaveBeenCalled();
    expect(clipReads()).toBe(1);
  });

  it('⛔⛔ a project that arrives from the room fetches its clip window', async () => {
    // ⚠ The room's answer is absorbed in THIS window, so the counter it
    // publishes is never ahead of it either.
    answers['room_adopt_snapshot'] = { state: seam(4), refused: null, failed: null };
    answers['room_needs'] = [];

    expect(await adoptProject('{"schemaVersion":1}')).toBeNull();
    await settle();

    expect(clipReads(), 'the adopted project drew the clips of the one it replaced').toBe(1);
    expect(followed).toHaveBeenCalled();
  });
});

describe('⛔⛔ a change that lands while a clip read is out', () => {
  // ▶ Coalesced, a change that lands while a read is out only OWES the next
  // read, and the one out was sent before the change — so its reply landed and
  // drew the project as it had been, for a round trip. ⚠ Every edit's forced
  // read used to replace the one in flight, and the newest-request check
  // dropped the old reply; that guarantee has to survive the coalescing.

  it('⛔⛔ drops that read: a dragged clip is never drawn where it was', async () => {
    const held = holdClipReads();
    const { drawn, stop } = watchDrawn();

    // ▶ A read is out (a peer's operation sent it) when the producer drags.
    const peer = projectChanged(seam(6));
    const drag = projectChanged(seam(7));
    // ⚠ The read sent before the drag answers after it, with the clip where it was.
    held.shift()?.([clip('hook', 0)]);
    await settle();
    held.shift()?.([clip('hook', 960)]);
    await Promise.all([peer, drag]);
    stop();

    expect(drawn, 'a read sent before the drag drew the clip where it had been').toEqual([
      [clip('hook', 960)],
    ]);
  });

  it('⛔⛔ drops that read: an open never fills the outlines with the old project’s sources', async () => {
    answers['project_open'] = seam(8);
    const held = holdClipReads();
    const { drawn, stop } = watchDrawn();

    const peer = projectChanged(seam(6));
    const open = openProject('/songs/next.wavelyne');
    await settle();
    held.shift()?.([clip('old-song', 0)]);
    await settle();
    held.shift()?.([clip('next-song', 0)]);
    await Promise.all([peer, open]);
    await settle();
    stop();

    expect(drawn, 'the old project’s clips were drawn under the new one').toEqual([
      [clip('next-song', 0)],
    ]);
    expect(outlineAsks('old-song'), 'the old project’s outline refilled the cache').toBe(0);
    expect(outlineAsks('next-song')).toBe(1);
  });
});

describe('⛔⛔ a project from the room is a whole other project', () => {
  /** Draws this project's `pattern-1` once, so its outline is cached. */
  async function drawPatternOne(): Promise<void> {
    answers['arrangement_clips'] = [clip('pattern-1', 0)];
    answers['arrangement_outline'] = outline('pattern-1');
    await projectChanged(seam(1));
    await settle();
    expect(outlineAsks('pattern-1')).toBe(1);
  }

  it('⛔⛔ an adopted project asks again for an outline whose source id it reuses', async () => {
    // ▶ Source ids are a project's own, and a peer's project can hold a
    // `pattern-1` too. ⚠ An open forgets what it fetched; the room's door did
    // not, so the outline cached for THIS project's pattern was drawn over the
    // peer's clip.
    await drawPatternOne();

    answers['room_adopt_snapshot'] = { state: seam(4), refused: null, failed: null };
    answers['room_needs'] = [];
    expect(await adoptProject('{"schemaVersion":1}')).toBeNull();
    await settle();

    expect(
      outlineAsks('pattern-1'),
      'the adopted project drew the outline of the project it replaced',
    ).toBe(2);
  });

  it('⚠ a take that lands from the room keeps the outlines this project has', async () => {
    // ▶ It comes through the same door and adds a recording to THIS project,
    // so nothing cached is the wrong project's. ⚠ Forgetting here would draw
    // every clip on screen blank for a round trip and read every file again.
    await drawPatternOne();

    answers['room_take_in'] = { state: seam(4), refused: null, failed: null };
    answers['room_needs'] = [];
    expect(await takeIn('take-1', '{}')).toBeNull();
    await settle();

    expect(outlineAsks('pattern-1')).toBe(1);
  });
});

describe('what it must not cost', () => {
  it('⛔ an answer absorbed on its own — a fader move — fetches no clip window', async () => {
    // ▶ Fader moves move the serial too. ⚠ Since TASK-368A `absorb` fetches the
    // window when an answer's clip REVISION moves, and a fader moves none — see
    // `cliprevision.test.ts`; an answer naming no revision fetches nothing here.
    absorb(seam(5));
    await settle();

    expect(clipReads()).toBe(0);
    expect(followed).not.toHaveBeenCalled();
  });

  it('⚠ a burst of changes is one more clip read after the one in flight, not one each', async () => {
    // ⚠ A peer dragging a fader is an operation per frame, and each one lands
    // here. Held open by hand, so the burst arrives while the first read is out.
    const held: ((clips: unknown) => void)[] = [];
    callBackend.mockImplementation((command: string) =>
      command === 'arrangement_clips'
        ? new Promise((resolve) => {
            held.push(resolve);
          })
        : Promise.resolve(undefined),
    );

    const first = projectChanged(seam(6));
    const burst = [7, 8, 9].map((serial) => projectChanged(seam(serial)));
    expect(clipReads()).toBe(1);

    held.shift()?.([]);
    await settle();
    expect(clipReads(), 'the burst after the read in flight was never read').toBe(2);

    held.shift()?.([]);
    await Promise.all([first, ...burst]);
    expect(clipReads()).toBe(2);
    expect(useArrangement.getState().clips).toEqual([]);
  });
});

describe('⛔ between one test and the next', () => {
  // ▶ `resetSeamForTest` and `resetArrangementForTest` cleared the follow's
  // `running` and `owed` by hand, and both moved into `lib/coalesced.ts` where
  // nothing reached them: a read or a follow one case left pending was still in
  // flight in the next, which took its call as owed and never made it.

  it('⛔ a clip read left pending does not swallow the next case’s', () => {
    callBackend.mockImplementation((command: string) =>
      command === 'arrangement_clips' ? new Promise(() => undefined) : Promise.resolve(undefined),
    );
    void projectChanged(seam(1));
    expect(clipReads()).toBe(1);

    // ▶ What `beforeEach` does between one case and the next.
    resetSeamForTest();
    resetArrangementForTest();

    void projectChanged(seam(1));
    expect(clipReads(), 'the read the last case left pending swallowed this one').toBe(2);
  });

  it('⛔ a follow left pending does not swallow the next case’s', () => {
    stopFollowing();
    const stopStuck = whenProjectMovesUnder(() => new Promise(() => undefined));
    projectMovedUnder();
    stopStuck();

    resetSeamForTest();
    stopFollowing = whenProjectMovesUnder(followed);
    projectMovedUnder();

    expect(followed, 'the follow the last case left pending swallowed this one').toHaveBeenCalled();
  });
});
