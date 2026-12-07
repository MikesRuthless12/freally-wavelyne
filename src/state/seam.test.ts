/**
 * ⛔ **A mixer edit is a project edit, and every store has to hear about it.**
 *
 * ⚠ **This exists because of a bug that no test could see.** Until Phase Gate 4
 * the mixer's commands answered with `MixerState`, and `state/mixer.ts` wrote
 * that straight into `useMixer`. `MixerState` carries only strips — no
 * `summary` — so adding a track through the mixer moved the rack and nothing
 * else: `File ▸ Undo` stayed greyed out, the unsaved-changes dot never lit, and
 * the arrangement's track headers still showed the tracks from before the edit.
 * A producer who worked a whole session in the mixer and quit was never warned
 * they had unsaved work.
 *
 * ⛔ **The whole suite was green through all of it**, because every mixer test
 * mocks the backend to `undefined` and asserts on the command that was *sent*.
 * That is a test of the gesture, and the bug was in the landing. These are the
 * landing, and they are the reason the seam has exactly one door — see
 * `absorb` in `./seam.ts`.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

const { callBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
}));

vi.mock('../lib/backend', () => ({
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend,
  // ⚠ Mirrors the real door, refusal included: `callBackendResult` turns a
  // rejection into `{ error }` rather than letting it escape, and a mock that
  // re-threw would make the refusal test pass for the wrong reason.
  callBackendResult: (command: string, args?: Record<string, unknown>) =>
    callBackend(command, args).then(
      (value) => ({ value }),
      (error: unknown) => ({ error: error instanceof Error ? error.message : String(error) }),
    ),
  hasBackend: () => true,
}));

import type { ArrangementView } from '../bindings/ArrangementView';
import type { ProjectSummary } from '../bindings/ProjectSummary';
import type { SeamState } from '../bindings/SeamState';

import { addTrack, setGain } from './mixer';
import { openProject, undo } from './project';
import { useArrangement, useMixer, useProject } from './seam';

import { emptyView } from '../test/arrangement';

const TRACK = '11111111-1111-4111-8111-111111111111';

/** An arrangement with one track on it, spelled out rather than cast. */
function view(name: string): ArrangementView {
  return emptyView({
    tracks: [
      {
        id: TRACK,
        kind: 'audio',
        name,
        color: 0x4a_9e_ff,
        height: 72,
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
      },
    ],
    lengthTicks: 38_400,
    contentEndTicks: 0,
    maxLengthTicks: 460_800_000,
    maxLengthMinutes: 120,
    ppq: 960,
    tempoMap: [],
    timeSigMap: [],
    loopSpan: { start: 0, end: 0, enabled: false },
    markers: [],
    settings: {
      snap: 'sixteenth',
      metronome: false,
      scale: { root: 0, kind: 'major' },
      scaleLock: false,
      seed: 0,
      mixerView: 'full',
      masterEffectsOff: false,
    },
    lengthSeconds: 20,
  });
}

/** A summary that says an edit happened. */
function summary(overrides: Partial<ProjectSummary> = {}): ProjectSummary {
  return {
    name: 'Untitled',
    path: null,
    dirty: true,
    readOnly: false,
    trackCount: 1,
    clipCount: 0,
    patternCount: 0,
    canUndo: true,
    canRedo: false,
    undoLabelKey: 'gesture.addTrack',
    redoLabelKey: null,
    operations: 1,
    flushIntervalMs: 2000,
    ...overrides,
  };
}

/**
 * ⚠ Every fixture gets its own serial, ascending, because `absorb` drops an
 * answer older than one it has already taken — TASK-063A. A fixed number would
 * make the second `absorb` in any test a no-op.
 */
let serial = 0;

function answer(overrides: Partial<ProjectSummary> = {}, name = 'Kick'): SeamState {
  serial += 1;
  return {
    serial,
    summary: summary(overrides),
    arrangement: view(name),
    mixer: {
      strips: [
        {
          id: 1,
          trackId: TRACK,
          parentId: null,
          name,
          kind: 'audio',
          gainDb: 0,
          pan: 0,
          mute: false,
          solo: false,
          armed: false,
          monitor: false,
          audible: true,
          meter: 0,
          input: null,
          notesFrom: null,
        },
      ],
    },
  };
}

beforeEach(() => {
  callBackend.mockClear();
  callBackend.mockImplementation(() => Promise.resolve(undefined as unknown));
  useProject.setState({ summary: undefined, problem: undefined });
  useMixer.setState({ strips: [], loaded: false, problem: undefined });
  useArrangement.setState({ view: undefined, problem: undefined });
});

describe('a mixer edit', () => {
  it('⛔ reaches the File menu, so Undo is available afterwards', async () => {
    callBackend.mockImplementation(() => Promise.resolve(answer()));

    await addTrack('audio', 'Kick');

    // ⛔ This is the assertion that was missing. Before the fix `summary` stayed
    // `undefined` here, and `FileMenu` reads `summary?.canUndo !== true` — so a
    // producer who had just added a track could not undo it.
    expect(useProject.getState().summary?.canUndo).toBe(true);
    expect(useProject.getState().summary?.undoLabelKey).toBe('gesture.addTrack');
  });

  it('⛔ lights the unsaved-changes marker', async () => {
    callBackend.mockImplementation(() => Promise.resolve(answer()));

    await setGain(TRACK, -6);

    // ⚠ The quit guard reads this. Dark after an edit means work is lost with
    // no warning, which is the one failure this application may not have.
    expect(useProject.getState().summary?.dirty).toBe(true);
  });

  it("⛔ moves the arrangement's track headers, not only the rack", async () => {
    callBackend.mockImplementation(() => Promise.resolve(answer({}, 'Renamed')));

    await addTrack('audio', 'Renamed');

    expect(useMixer.getState().strips.map((s) => s.name)).toEqual(['Renamed']);
    // ⚠ The same edit, seen from the other surface. A rename that moved the
    // strip and left the header behind is two views of one track disagreeing —
    // Build Philosophy § 5, which the seam exists to make impossible.
    expect(useArrangement.getState().view?.tracks.map((t) => t.name)).toEqual(['Renamed']);
  });

  it("⚠ clears the rack's own refusal once something succeeds", async () => {
    useMixer.setState({ problem: 'the master cannot be removed' });
    callBackend.mockImplementation(() => Promise.resolve(answer()));

    await setGain(TRACK, 0);

    // ⚠ Transient: a sentence about the gesture just refused. Leaving it up
    // through the next successful action makes it look like a permanent fault.
    expect(useMixer.getState().problem).toBeUndefined();
  });

  /**
   * ⛔ **A mixer success must not cancel the read-only offer.**
   *
   * ⚠ `useProject.problem` is not a transient refusal — *"that project was
   * saved by a newer Wavelyne"* is rendered with the `problem-read-only` button
   * beside it, and that button is the **only** route to `openReadOnly`.
   *
   * ⛔ `absorb` used to clear it, which was harmless while only project
   * commands landed there and became a real bug the moment every mixer command
   * started answering with a `SeamState`: opening the Mixer panel calls
   * `refreshMixer`, which landed here, which took the banner and the only way
   * to open the file away with it. ⚠ An earlier version of this very test
   * asserted the wrong behaviour — found by the Phase Gate 4 code review.
   */
  it("⛔ leaves the project's refusal alone — it is an offer, not a complaint", async () => {
    const offer = {
      message: 'that project was saved by a newer Wavelyne',
      path: '/songs/new.wavelyne',
    };
    useProject.setState({ problem: offer });
    callBackend.mockImplementation(() => Promise.resolve(answer()));

    await setGain(TRACK, 0);
    await addTrack('audio', 'Kick');

    expect(useProject.getState().problem).toEqual(offer);
  });

  it('⚠ leaves every store alone when the command refuses', async () => {
    callBackend.mockImplementation(() => Promise.reject(new Error('read-only project')));

    await addTrack('audio', 'Kick');

    expect(useProject.getState().summary).toBeUndefined();
    expect(useArrangement.getState().view).toBeUndefined();
    expect(useMixer.getState().strips).toEqual([]);
  });
});

describe('⛔⛔ IT1 — an answer that is not a plain edit still lands', () => {
  it('⛔ an undo reply lands: the File menu stops offering what was undone', async () => {
    // ▶ Rust moved the serial only in `commit`, so the undo's answer carried the
    // serial the window already held and `absorb` dropped it: Undo changed the
    // project and the screen stayed where it was. ⚠ The serial now moves with
    // every change — this is the page taking the answer that carries it.
    callBackend.mockImplementation(() => Promise.resolve(answer()));
    await addTrack('audio', 'Kick');
    expect(useProject.getState().summary?.canUndo).toBe(true);

    // ⚠ The clip window answers with clips: an undo fetches it now
    // (`projectChanged`), and a seam answer there is a shape no backend sends.
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'arrangement_clips'
          ? []
          : answer({ canUndo: false, canRedo: true, trackCount: 0 }),
      ),
    );
    await undo();

    expect(useProject.getState().summary?.canUndo).toBe(false);
    expect(useProject.getState().summary?.canRedo).toBe(true);
  });

  it('⛔⛔ CRPA1 — an open whose project crashed shows the offer, whatever door it came by', async () => {
    // ▶ The offer was read only when the File menu mounted, so a project opened
    // afterwards never offered its journal's work — and the next Save deleted it.
    const recovery = {
      name: 'Crashed',
      path: 'C:/songs/crashed.wavelyne',
      replayed: 8,
      endedMidRecord: true,
      skipped: 0,
      fromUnsavedSession: false,
    };
    // ⚠ The clip window answers with clips, as for the undo above.
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(command === 'arrangement_clips' ? [] : answer({ recovery })),
    );

    await openProject('C:/songs/crashed.wavelyne');

    expect(useProject.getState().recovery, '⛔ the open answered an offer nobody saw').toEqual(
      recovery,
    );
  });
});
