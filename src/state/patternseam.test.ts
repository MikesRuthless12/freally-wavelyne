/**
 * ⛔⛔ **THE PATTERN'S PAYOFF, AT THE SEAM** — TASK-037A, owner 2026-09-15.
 *
 * ▶ *"if the patternoutline, midisource, etc. are built, can we test that e2e as
 * well to ensure that it all works"*.
 *
 * # ⛔ WHAT WAS AND WAS NOT ALREADY COVERED
 *
 * ✅ **The semantics are gated in Rust and gated well** —
 * `patterns_are_references.rs` places four bars of drums thirty-two times and
 * asks what a producer would see: one pattern behind thirty-two clips, one edit
 * changing all of them, *Make unique* forking exactly one, and a transpose on a
 * placement never reaching the others.
 *
 * ⛔⛔ **But NOTHING tested the seam**, and the seam is where the payoff is
 * spent. `loadContentFor` has two behaviours the Rust tests cannot see and that
 * Playwright cannot reach either:
 *
 * 1. ⛔ **One fetch per SOURCE, not per CLIP.** Thirty-two placements of one
 *    pattern are **one** round trip. ⚠ That is not an optimisation — it is what
 *    `state/arrangement.ts` calls *"what makes a pattern a pattern"*, and its
 *    own header records the version that was O(n²).
 * 2. ⛔ **A fetch that failed is UN-asked, so the next reload asks again.** ⚠
 *    This one has already shipped broken: `asked` is marked *before* the round
 *    trip, so a single transient refusal left that source marked for the life of
 *    the process and its clip drew **as an empty box, for ever, with no gesture
 *    that recovers**. Owner's report, 2026-08-26: *"there is [a waveform] in the
 *    file, but not in the DAW's arrangement view."*
 *
 * # ⚠ WHY THIS IS NOT A PLAYWRIGHT SPEC
 *
 * ⛔ **The e2e harness drives the built front end with NO Tauri backend**, so
 * `arrangement_outline` answers `undefined` for every source and there is no
 * pattern to observe at all — the same limit `e2e/split_sheet.spec.ts` and
 * `capturepanel.test.tsx` both record. ▶ A spec written there would assert that
 * nothing happened, which is true with the feature and true without it.
 *
 * ▶ So the gate for the seam lives here, driven against the real store through
 * `reloadClips` — its production entry point. **A test is not a caller.**
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { ArrangementClip } from '../bindings/ArrangementClip';
import type { PatternOutline } from '../bindings/PatternOutline';
import { FIXTURE_BAR, emptyView } from '../test/arrangement';

const { asks, reply } = vi.hoisted(() => ({
  asks: [] as { name: string; args: Record<string, unknown> }[],
  reply: { current: null as null | ((name: string) => unknown) },
}));

vi.mock('../lib/backend', () => ({
  callBackend: vi.fn((name: string, args: Record<string, unknown>) => {
    asks.push({ name, args });
    return Promise.resolve(reply.current?.(name));
  }),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => true),
}));

const { reloadClips, resetArrangementForTest, useArrangement } = await import('./arrangement');

/** A placement of `source` on the one track, starting at `bar`. */
function placement(id: string, source: string, bar: number): ArrangementClip {
  return {
    id,
    trackId: 'track-1',
    startTick: FIXTURE_BAR * bar,
    lengthTicks: FIXTURE_BAR * 4,
    contentOffsetTicks: 0,
    name: 'Drums',
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: false,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content: 'midi',
    sourceId: source,
    transposeSemis: 0,
    placements: 32,
    takeLane: 0,
  };
}

/** The outline the backend would answer for a four-bar drum pattern. */
function outline(source = 'pattern-drums'): PatternOutline {
  return {
    sourceId: source,
    lengthTicks: FIXTURE_BAR * 4,
    lowPitch: 36,
    highPitch: 38,
    notes: [
      { startTick: 0, lengthTicks: 240, pitch: 36 },
      { startTick: 480, lengthTicks: 240, pitch: 38 },
    ],
    truncated: false,
  };
}

/** Which sources `arrangement_outline` was asked for, in order. */
function outlinesAsked(): string[] {
  return asks
    .filter((ask) => ask.name === 'arrangement_outline')
    .map((ask) => String(ask.args.source));
}

/**
 * ⛔ **Waits for the content fetch that `reloadClips` fired off behind it.**
 *
 * ⚠ **A `waitFor` on "the ask happened" is NOT enough**, and the first draft of
 * the refusal case below used one and failed. The ask is recorded before the
 * round trip; what the next reload depends on is the *refusal being recorded
 * afterwards*, which is several microtask turns later and has no signal of its
 * own. ▶ A macrotask flushes the whole queue, which is the honest way to say
 * "everything that was going to happen has happened".
 */
async function settled(): Promise<void> {
  await new Promise((resolve) => {
    setTimeout(resolve, 0);
  });
}

/** Puts a one-track view on the store, so `reloadClips` has somewhere to look. */
function oneTrack(): void {
  useArrangement.setState({
    view: emptyView({
      tracks: [
        {
          id: 'track-1',
          kind: 'midi',
          name: 'Drums',
          color: 0,
          height: 80,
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
        },
      ],
    }),
  });
}

describe('⛔ thirty-two placements of one pattern', () => {
  beforeEach(() => {
    asks.length = 0;
    reply.current = null;
    resetArrangementForTest();
    useArrangement.setState({ outlines: {}, peaks: {}, clips: [] });
  });

  it('⛔⛔ are ONE outline fetch, not thirty-two', async () => {
    // ⛔ **This is the pattern's payoff, spent at the seam.** ▶ A producer who
    // builds a four-bar part and places it thirty-two times is asking the
    // backend for the same notes thirty-two times unless the fetch is keyed by
    // SOURCE — and `state/arrangement.ts` records the version that was.
    const clips = Array.from({ length: 32 }, (_, at) =>
      placement(`clip-${at}`, 'pattern-drums', at * 4),
    );
    reply.current = (name) => (name === 'arrangement_clips' ? clips : outline());
    oneTrack();

    await reloadClips(true);
    // ⚠ The outline fetch is fired off behind `reloadClips` rather than awaited
    // by it, so the store gets a turn of the microtask queue.
    await vi.waitFor(() => {
      expect(outlinesAsked().length).toBeGreaterThan(0);
    });

    expect(
      outlinesAsked(),
      `thirty-two placements asked for ${outlinesAsked().length} outlines`,
    ).toEqual(['pattern-drums']);
  });

  it('⚠ the negative control — two DIFFERENT patterns are two fetches', async () => {
    // ⛔ Without this the case above passes on a seam that fetches nothing at
    // all, which is trap 15: "one fetch" and "no fetches" look identical when
    // you only count up to one.
    const clips = [
      placement('clip-a', 'pattern-drums', 0),
      placement('clip-b', 'pattern-drums', 4),
      placement('clip-c', 'pattern-bass', 8),
    ];
    reply.current = (name) => (name === 'arrangement_clips' ? clips : outline());
    oneTrack();

    await reloadClips(true);
    await vi.waitFor(() => {
      expect(outlinesAsked().length).toBe(2);
    });
    expect([...outlinesAsked()].sort()).toEqual(['pattern-bass', 'pattern-drums']);
  });

  it('⛔⛔ a REFUSED outline is asked for again — the 2026-08-26 report', async () => {
    // ⛔ **This shipped broken once.** `asked` is marked BEFORE the round trip,
    // so one transient refusal left the source marked for the life of the
    // process and its clip drew as an empty box for ever, with no gesture that
    // recovers. ▶ The fix gives it back; this is what holds the fix.
    const clips = [placement('clip-a', 'pattern-drums', 0)];
    let refuse = true;
    reply.current = (name) => {
      if (name === 'arrangement_clips') return clips;
      return refuse ? undefined : outline();
    };
    oneTrack();

    await reloadClips(true);
    await settled();
    expect(outlinesAsked().length).toBe(1);
    expect(useArrangement.getState().outlines['pattern-drums']).toBeUndefined();

    // ▶ The backend comes back, and the next reload must ask again.
    refuse = false;
    await reloadClips(true);
    await vi.waitFor(() => {
      expect(useArrangement.getState().outlines['pattern-drums']).toBeDefined();
    });
    expect(outlinesAsked().length, 'the refused source was never asked for a second time').toBe(2);
  });

  it('⚠ and a source that ANSWERED is not asked twice', async () => {
    // ⛔ The other side of the same rule, and the reason `asked` exists: without
    // it every scroll is a fetch a frame for a pattern whose notes have not
    // changed.
    const clips = [placement('clip-a', 'pattern-drums', 0)];
    reply.current = (name) => (name === 'arrangement_clips' ? clips : outline());
    oneTrack();

    await reloadClips(true);
    await vi.waitFor(() => {
      expect(useArrangement.getState().outlines['pattern-drums']).toBeDefined();
    });
    await reloadClips(true);
    await reloadClips(true);

    expect(outlinesAsked()).toEqual(['pattern-drums']);
  });
});
