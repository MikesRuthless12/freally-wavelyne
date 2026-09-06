/**
 * ⛔⛔ **THE VIEW FOLLOWS THE PLAYHEAD, AND A PRODUCER CAN TURN IT OFF** —
 * owner's report, 2026-09-05.
 *
 * ▶ *"there should be a way to enable/disable following the playahead as it's
 * going through the arrangement view."*
 *
 * ## ⛔ The assertion that matters is the OFF one
 *
 * A follow that scrolls is easy to write and easy to see. The half a careless
 * implementation gets wrong is the other one: a toggle that flips a flag
 * nothing reads, or a scroll that happens anyway because the canvas already had
 * the playhead and never asked. So every case here publishes the **same**
 * snapshot and differs only in what the producer set — and `does NOT scroll`
 * runs the identical frames as `scrolls`.
 *
 * ⚠ **Everything drives the real toolbar and the real frame loop.** Calling the
 * state function directly would be green the day the toggle stopped reaching it
 * — trap 8, and this project is fourteen deep in it. The snapshot goes through
 * `publishSnapshot`, which is the path the meter poller drives.
 *
 * ## ⛔⛔ AND THE SECOND HALF: IT MUST NOT SCROLL UNDER A GESTURE
 *
 * ▶ Found by the adversarial review of the first version of this file. The
 * first version gated the toggle and the wheel and **never once pressed a
 * pointer down** — so the guard that keeps a follow from scrolling the surface
 * out from under a drag had no gate at all, on either canvas.
 *
 * ⛔ **That is not a cosmetic gap.** Every gesture on both surfaces commits by
 * converting a pointer x through the CURRENT scroll: `Timeline`'s clip drag
 * reads `xToTick(x, scrollTicks, …)` on each move against a `fromTick` captured
 * at the press, and `Ruler`'s loop and end-marker drags read it at pointer-UP.
 * A view that paged mid-drag would put the clip about twenty bars from where it
 * was dropped, and the loop end 5.75 bars from where the handle was released —
 * one undo step, silently. So both surfaces are pressed here, and pressed while
 * the playhead runs off the edge.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ArrangementView } from '../../bindings/ArrangementView';
import type { MeterSnapshot, TransportCode } from '../../lib/meterBridge';

vi.mock('../../lib/backend', () => ({
  // ⚠ A mock must describe the whole module or every call is an undefined.
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

const {
  DEFAULT_PIXELS_PER_TICK,
  SUBTICKS_PER_TICK,
  resetArrangementForTest,
  setCanvasWidth,
  useArrangement,
  visibleTickSpan,
} = await import('../../state/arrangement');
const { publishSnapshot, resetMetersForTest } = await import('../../state/meters');
const { Arrangement } = await import('./Arrangement');

/** How wide the surface pretends to be. ⚠ jsdom measures everything as zero. */
const WIDTH = 800;

const PPQ = 960;
const BAR = PPQ * 4;

/**
 * A tick well past the right-hand edge.
 *
 * ⚠ 800 px at 0.05 pixels a tick is 16 000 ticks on screen, so 40 000 is off
 * the end of the view by more than a screenful — not a rounding error at the
 * edge, which is the ambiguous case a follow could pass by accident.
 */
const OFF_THE_EDGE = 40_000;

function view(): ArrangementView {
  return {
    tracks: [],
    lengthTicks: BAR * 200,
    contentEndTicks: BAR * 200,
    maxLengthTicks: BAR * 4000,
    maxLengthMinutes: 120,
    ppq: PPQ,
    tempoMap: [{ tick: 0, bpm: 120, curve: 'instant' }],
    timeSigMap: [{ tick: 0, numerator: 4, denominator: 4 }],
    loopSpan: { start: 0, end: BAR * 4, enabled: false },
    markers: [],
    settings: { snapTicks: 0, metronome: false, scale: { root: 0, kind: 'major' }, seed: 0 },
    lengthSeconds: 400,
  };
}

/** A snapshot carrying the playhead at `tick`, the way the poller publishes it. */
function at(tick: number, state: TransportCode = 'playing'): MeterSnapshot {
  return {
    channels: [],
    overflowed: false,
    transport: {
      position: tick * SUBTICKS_PER_TICK,
      state,
      xruns: 0,
      seconds: tick / (2 * PPQ),
      countIn: 0,
    },
    signals: {
      seam: 0,
      attention: 0,
      panels: 0,
      dropSerial: 0,
      dropState: 0,
      dropX: 0,
      dropY: 0,
      convertState: 0,
      convertPermille: 0,
    },
  };
}

/**
 * Seeds a project and puts the real arrangement on screen.
 *
 * ⚠ **`setCanvasWidth` AFTER the render.** `Timeline` publishes its holder's
 * `clientWidth` on mount and jsdom lays nothing out, so mounting sets the width
 * to 1 px — and a one-pixel view has the playhead off its edge from tick 1.
 */
function seed(): void {
  act(() => {
    useArrangement.setState({
      view: view(),
      pixelsPerTick: DEFAULT_PIXELS_PER_TICK,
      scrollTicks: 0,
    });
  });
  render(<Arrangement />);
  setCanvasWidth(WIDTH);
}

/** Publishes a snapshot and lets the canvas's frame loop run over it. */
async function play(snapshot: MeterSnapshot): Promise<void> {
  act(() => {
    publishSnapshot(snapshot);
  });
  await act(async () => {
    await new Promise((done) => {
      setTimeout(done, 40);
    });
  });
}

/** The toggle in the arrangement's toolbar. */
function toggle(): HTMLElement {
  return screen.getByTestId('arrangement-follow');
}

function scrollTicks(): number {
  return useArrangement.getState().scrollTicks;
}

/** The clip canvas, where a drag, a marquee, a blade stroke or a pencil lands. */
function canvas(): HTMLElement {
  return screen.getByTestId('arrangement-canvas');
}

/** The ruler, where a scrub, the loop brace and the end marker are dragged. */
function ruler(): HTMLElement {
  return screen.getByTestId('arrangement-ruler');
}

/**
 * A producer's own sideways scroll, on the wheel.
 *
 * ⚠ `deltaX` with `shiftKey`, which is what WebView2 actually sends for
 * `Shift`+wheel — see `Timeline.onWheel`.
 */
function wheelSideways(): void {
  act(() => {
    fireEvent.wheel(canvas(), { deltaX: 400, shiftKey: true });
  });
}

beforeEach(() => {
  resetArrangementForTest();
  resetMetersForTest();
});

afterEach(() => {
  resetArrangementForTest();
  resetMetersForTest();
});

describe('following the playhead', () => {
  it('⛔ scrolls the view when the playhead leaves it', async () => {
    seed();

    await play(at(OFF_THE_EDGE));

    expect(scrollTicks()).toBeGreaterThan(0);
    // ⛔ And it is actually ON SCREEN afterwards — a scroll that moved the view
    // somewhere else would pass the assertion above and fail the producer.
    const from = scrollTicks();
    expect(OFF_THE_EDGE).toBeGreaterThanOrEqual(from);
    expect(OFF_THE_EDGE).toBeLessThan(from + visibleTickSpan());
  });

  it('⛔⛔ does NOT scroll when the producer has turned it off', async () => {
    // ⛔ **This is the case a careless implementation gets wrong**, and it is
    // the owner's actual request: *"a way to enable/disable"*. The snapshot,
    // the frames and the project are identical to the case above.
    seed();
    act(() => {
      fireEvent.click(toggle());
    });

    await play(at(OFF_THE_EDGE));

    expect(scrollTicks()).toBe(0);
  });

  it('⚠ the toggle says which way it is set, and goes both ways', () => {
    seed();
    // ⚠ On by default, for the reason `preferences.keyboardOpen` is: a
    // behaviour that defaults to off is one most producers never find.
    expect(toggle()).toHaveAttribute('aria-pressed', 'true');

    act(() => {
      fireEvent.click(toggle());
    });
    expect(toggle()).toHaveAttribute('aria-pressed', 'false');

    act(() => {
      fireEvent.click(toggle());
    });
    expect(toggle()).toHaveAttribute('aria-pressed', 'true');
  });

  it('⚠ a stopped transport is not followed anywhere', async () => {
    // ▶ *"as it's going through the arrangement view"* — following is a
    // playback behaviour. A stopped playhead that dragged the view about would
    // move it while nobody asked for anything.
    seed();

    await play(at(OFF_THE_EDGE, 'stopped'));

    expect(scrollTicks()).toBe(0);
  });

  it('⚠ it pages rather than chasing: a playhead already in view moves nothing', async () => {
    seed();
    await play(at(OFF_THE_EDGE));
    const paged = scrollTicks();
    // ⚠ The presence half: without it this case is green over a follow that
    // never scrolls at all, which is the shape of a vacuous gate.
    expect(paged).toBeGreaterThan(0);

    // One beat later, still comfortably on screen.
    await play(at(OFF_THE_EDGE + PPQ));

    expect(scrollTicks()).toBe(paged);
  });

  it('⛔ it does not fight a producer who has just scrolled', async () => {
    // ⚠ The requirement is that following must not take the view back off
    // somebody who is looking somewhere on purpose. A wheel scroll is the
    // cheapest way for them to say so, and it is the gesture `Timeline`
    // already has.
    seed();
    wheelSideways();
    const chosen = scrollTicks();
    expect(chosen).toBeGreaterThan(0);

    // The playhead is now behind the view, at bar 1.
    await play(at(0));

    expect(scrollTicks()).toBe(chosen);
  });

  it('⛔⛔ and it does not UNDO that scroll a moment later, however long it plays', async () => {
    // ⛔⛔ **THE HALF A TIMER GETS WRONG.** ▶ Found by the adversarial review:
    // the first version held the follow off for 1 200 ms and then resumed —
    // and it resumed straight into a page, because the playhead is off screen
    // precisely *because* the producer scrolled away from it. The effect was
    // not *"following loses to the producer"* but *"the producer's scroll is
    // undone after 1.2 seconds"*: shift-wheel back to bar 5 to read a clip
    // name during playback and the view snatches itself back to bar 60 before
    // you have finished reading.
    //
    // ⚠ **So the clock is moved forward here on purpose.** Under a timed hold
    // this case is red; under the latch that replaced it there is no clock to
    // move, and the view stays where it was put until the playhead comes back
    // to it — the re-catch the next case drives.
    seed();
    wheelSideways();
    const chosen = scrollTicks();
    expect(chosen).toBeGreaterThan(0);

    const realNow = Date.now();
    const clock = vi.spyOn(Date, 'now').mockReturnValue(realNow + 3_600_000);
    try {
      // The transport keeps rolling, further and further from where they are
      // looking. ⚠ Two frames of it, so a hold that expired between them would
      // have both the chance and the reason to page.
      await play(at(OFF_THE_EDGE));
      await play(at(OFF_THE_EDGE + BAR * 8));

      expect(scrollTicks()).toBe(chosen);
    } finally {
      clock.mockRestore();
    }
  });

  it('⚠ following comes back when the playhead returns to where they are looking', async () => {
    // ⛔ **The re-catch, and it is what makes the latch liveable.** A producer
    // who scrolled away is left alone for as long as they want — but the
    // moment the transport brings the playhead back through the view they
    // chose (a loop wrapping round, a locate, a rewind), following is theirs
    // again with nothing to press.
    seed();
    wheelSideways();
    const chosen = scrollTicks();

    // Still off in front of them: nothing moves.
    await play(at(OFF_THE_EDGE));
    expect(scrollTicks()).toBe(chosen);

    // ⚠ Back inside the view they are looking at — the re-catch.
    await play(at(chosen + visibleTickSpan() / 2));
    expect(scrollTicks()).toBe(chosen);

    // ⛔ And now it follows again, with no gesture in between.
    await play(at(chosen + visibleTickSpan() * 4));
    expect(scrollTicks()).toBeGreaterThan(chosen);
  });

  it('⚠ holding the view is a PLAYBACK behaviour — a stop hands following back', async () => {
    // ⛔ **The latch exists so the song cannot run the view out from under
    // somebody.** With the transport stopped there is nothing running, so there
    // is nothing to lose to — and a producer who scrolled during the last pass
    // must not find the next press of Play refusing to follow, with a toggle
    // sitting unlit for a reason that ended when they pressed Stop.
    seed();
    await play(at(BAR * 2));
    wheelSideways();
    const chosen = scrollTicks();
    expect(toggle()).toHaveAttribute('aria-pressed', 'false');

    await play(at(BAR * 2, 'stopped'));

    expect(toggle()).toHaveAttribute('aria-pressed', 'true');
    // ⚠ **And stopping moved nothing.** Handing following back is not the same
    // as jumping the view, and a stop that scrolled would be a view moving
    // while nobody asked for anything.
    expect(scrollTicks()).toBe(chosen);

    // ⛔ The next pass follows, with no gesture in between.
    await play(at(OFF_THE_EDGE));
    expect(scrollTicks()).toBeGreaterThan(chosen);
  });

  it('⚠ the toggle reads UNPRESSED while the view is theirs, and pressing it resumes', async () => {
    // ⛔ **No hidden state.** ▶ The review's objection to a silent suspension
    // was fair: a producer must be able to see that the view is not currently
    // following. So the button draws *is it following right now* rather than
    // *was the setting ever switched on* — and pressing it is the explicit
    // re-catch, exactly like Live's Follow.
    seed();
    expect(toggle()).toHaveAttribute('aria-pressed', 'true');

    wheelSideways();
    const chosen = scrollTicks();
    expect(toggle()).toHaveAttribute('aria-pressed', 'false');

    act(() => {
      fireEvent.click(toggle());
    });
    expect(toggle()).toHaveAttribute('aria-pressed', 'true');

    await play(at(OFF_THE_EDGE));
    expect(scrollTicks()).toBeGreaterThan(chosen);
  });
});

describe('⛔⛔ it never scrolls the surface out from under a gesture', () => {
  it('⛔⛔ a drag in flight on the CLIP CANVAS is not paged away from', async () => {
    // ⛔ `Timeline.onPointerMove` computes `xToTick(x, scrollTicks, …)` against
    // a `fromTick` captured at the press. Page the view between the two and
    // `deltaTicks` jumps by the page distance with no pointer movement at all,
    // and `onPointerUp` commits `moveClips` putting the clip about twenty bars
    // from where it was dropped — one undo step, silently.
    seed();
    act(() => {
      fireEvent.pointerDown(canvas(), { button: 0, clientX: 100, clientY: 40, pointerId: 1 });
    });

    await play(at(OFF_THE_EDGE));

    expect(scrollTicks()).toBe(0);

    // ⛔ **And the release proves the case is not vacuous.** Without this the
    // assertion above would be green over a follow that never scrolls at all.
    act(() => {
      fireEvent.pointerUp(canvas(), { button: 0, clientX: 100, clientY: 40, pointerId: 1 });
    });
    await play(at(OFF_THE_EDGE));

    expect(scrollTicks()).toBeGreaterThan(0);
  });

  it('⛔⛔ a drag in flight on the RULER is not paged away from either', async () => {
    // ⛔⛔ **THE SIBLING SURFACE, AND IT IS WHERE THE PLAYHEAD LIVES.** ▶ Found
    // by the adversarial review: the first version guarded the clip canvas's
    // own gesture ref and knew nothing about the ruler's, which holds `scrub`,
    // `end`, `loop-start`, `loop-end`, `loop-move` and `loop-draw`.
    //
    // ⛔ `Ruler.onPointerUp` reads `xToTick(x, scrollTicks, …)` from the
    // subscribed scroll at the moment of RELEASE, so a page landing mid-drag
    // commits `setLoop` — or `setLength`, which is the project's own length —
    // a whole screenful from where the handle was let go. ⚠ And a scrub is
    // worse than a one-shot error: it locates to the tick under the pointer on
    // every move, so a page makes the same screen x name a later tick, which
    // pages again — the view and the playhead running away together at gesture
    // rate.
    seed();
    act(() => {
      // ⚠ Below the loop strip (`offsetY > LOOP_HANDLE`) and nowhere near the
      // end marker, so this is the plain scrub — the ruler's commonest drag.
      fireEvent.pointerDown(ruler(), { clientX: 200, clientY: 18, offsetY: 18, pointerId: 1 });
    });

    await play(at(OFF_THE_EDGE));

    expect(scrollTicks()).toBe(0);

    act(() => {
      fireEvent.pointerUp(ruler(), { clientX: 200, clientY: 18, offsetY: 18, pointerId: 1 });
    });
    await play(at(OFF_THE_EDGE));

    expect(scrollTicks()).toBeGreaterThan(0);
  });
});

describe('the keyboard shortcut', () => {
  // ⛔⛔ **DEFERRED, AND THE DEBT IS RECORDED HERE RATHER THAN IN A REPORT.**
  //
  // The brief asked for the fit action to carry a chord as well as a button,
  // and it does not. ⚠ **Not because a local listener would be hard** — because
  // it would be wrong: `lib/shortcuts.ts`'s own note says *"a local listener on
  // the arrangement would be a second place that knows a chord, which is the
  // exact thing this file exists to prevent"*, and Settings ▸ Shortcuts — the
  // one place a producer who *"forgot exactly how to zoom out"* goes to look —
  // lists only what is in that table.
  //
  // ⛔ **It needs four files this change does not own**, two of which are being
  // edited by other agents in this same working tree as it is written:
  //   1. `src/lib/shortcuts.ts` — `| 'arrangement.fit'` and
  //      `| 'arrangement.followPlayhead'` on `ShortcutId`, and two rows in
  //      `SHORTCUTS`: `{ id: 'arrangement.fit', chord: 'F', group:
  //      'arrangement' }` and `{ id: 'arrangement.followPlayhead', chord:
  //      'Shift+F', group: 'arrangement' }`. ⚠ Bare `F` and `Shift+F` are both
  //      unused in the whole table, and bare keys are already the arrangement
  //      group's pattern (`B`, `V`, `Home`, `End`), guarded by `isTyping` and
  //      `defaultPrevented`.
  //   2. `src/lib/useShortcuts.ts` — two branches beside the existing
  //      `arrangement.home` / `arrangement.end` pair: `zoomToFit()` and
  //      `setFollowPlayhead(!useFollowPlayhead.getState().following)`. Both are
  //      already exported from `state/arrangement.ts` for exactly this.
  //   3. `src/i18n/locales.test.ts` — the hand-kept `shortcuts: [...]` list, or
  //      the gate that proves a shortcut label resolves in eighteen languages
  //      will not be looking at these two.
  //   4. the eighteen catalogues — `shortcuts.arrangement.fit` and
  //      `shortcuts.arrangement.followPlayhead`.
  //
  // ⚠ `it.skip` and not a comment, so it is listed by the runner every time
  // this file runs — the same way `previewsurvives.test.tsx` carries TASK-088.
  it.skip('⛔ DEFERRED — `F` fits the song and `Shift+F` toggles the follow', () => {
    // Un-skip once the four files above carry the two entries.
  });
});
