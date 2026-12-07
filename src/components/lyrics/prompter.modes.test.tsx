/**
 * ⛔⛔ **ALL THREE OF § F-14'S DISPLAY MODES ARE REACHABLE, AND NONE OF THEM
 * NEEDS THE OTHERS** — TASK-119.
 *
 * § F-14: *"Three display modes: inline in the lane · a large floating prompter
 * · a detached window for a second display"*, and ⛔ *"Never require the second
 * window. Every mode works on one screen."*
 *
 * ⛔ **The tempting gates here are all worthless and each one has shipped in
 * this repository before.** `expect(source).toContain('detachPanel')` matches
 * the import line. `expect(button).toBeInTheDocument()` passes over a button
 * wired to the wrong region. `expect(mode).toBe('floating')` asserts a variable
 * rather than a picture. So every case below drives the **production surface** —
 * `TransportBar`, `AppFrame`, `PanelWindow` — and asserts on what came out the
 * other side: the argument the backend was actually called with, and the
 * elements actually in the document.
 *
 * ⛔ **Fake timers are installed and never advanced**, exactly as
 * `lyricsync.test.tsx` does, because the stage computes its own highlight now
 * and § F-14's *"never by a timer"* has to hold for it too — not only for the
 * lane.
 *
 * ▶ **Watch them go red** — each is recorded on the case it belongs to.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { LyricView } from '../../bindings/LyricView';
import type { MeterSnapshot } from '../../lib/meterBridge';
import { AppFrame } from '../layout/AppFrame';
import { PanelWindow } from '../layout/PanelWindow';
import { TransportBar } from '../transport/TransportBar';
import { FloatingPrompter } from './PrompterView';
import { useShortcuts } from '../../lib/useShortcuts';
import {
  SUBTICKS_PER_TICK,
  resetArrangementForTest,
  useArrangement,
} from '../../state/arrangement';
import { useViewport } from '../../state/layout';
import { resetLyricsForTest } from '../../state/lyrics';
import { publishSnapshot, resetMetersForTest } from '../../state/meters';
import { resetMixerForTest } from '../../state/mixer';
import { resetPanelsForTest } from '../../state/panels';
import {
  DEFAULTS,
  PROMPTER_MIN_PX,
  clampPrompterSize,
  resetPreferencesForTest,
  usePreferences,
} from '../../state/preferences';
import {
  resetPrompterForTest,
  setPrompterGlide,
  setPrompterSize,
  usePrompter,
} from '../../state/prompter';
import { useMixer } from '../../state/seam';

import { emptyView } from '../../test/arrangement';
import { idleSnapshot } from '../../test/snapshot';

const asked: { name: string; args: Record<string, unknown> }[] = [];

const PPQ = 960;
const TRACK = '11111111-2222-3333-4444-555555555555';

/**
 * One line of four syllables, a beat apart.
 *
 * ⚠ Real words rather than `a b c d`: the assertions read the rendered text, and
 * a fixture of single letters would pass over a stage that drew the wrong span
 * and happened to line up.
 */
function view(): LyricView {
  return {
    track: TRACK,
    trackName: 'Lead vocal',
    ppq: PPQ,
    punch: null,
    snapshots: 0,
    lyrics: {
      id: '99999999-8888-7777-6666-555555555555',
      linkedTrackId: TRACK,
      name: 'Verse A',
      lines: [
        {
          startTick: 0,
          endTick: PPQ * 4,
          text: 'cold iron under doors',
          syllables: [
            { tick: 0, text: 'cold ' },
            { tick: PPQ, text: 'iron ' },
            { tick: PPQ * 2, text: 'under ' },
            { tick: PPQ * 3, text: 'doors' },
          ],
        },
      ],
    },
  };
}

vi.mock('../../lib/backend', () => ({
  hasBackend: () => true,
  callBackend: vi.fn((name: string, args: Record<string, unknown> = {}) => {
    asked.push({ name, args });
    if (name === 'panels_detached') return Promise.resolve([]);
    // ⛔ **The real store path, not `useLyrics.setState`.** A test that wrote the
    // store directly would go green the day the prompter's own read broke, which
    // is exactly the class of bug this project keeps finding.
    if (name === 'lyrics_view') return Promise.resolve(view());
    return Promise.resolve(undefined);
  }),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown> = {}) => {
    asked.push({ name, args });
    return Promise.resolve({ value: undefined, error: undefined });
  }),
}));

function snapshot(ticks: number): MeterSnapshot {
  return idleSnapshot(
    {},
    {
      transport: {
        position: ticks * SUBTICKS_PER_TICK,
        state: 'playing',
        xruns: 0,
        seconds: 0,
        countIn: 0,
      },
    },
  );
}

/**
 * Mounts a surface and lets its first `lyrics_view` settle.
 *
 * ⛔ The pending promise is flushed with **microtasks**, never a timer — the
 * fake timers below are never advanced and must never need to be, or this file
 * would stop being an anti-timer gate.
 */
async function mount(element: React.ReactElement): Promise<void> {
  act(() => {
    render(element);
  });
  await settle();
}

/**
 * Lets whatever a gesture started land.
 *
 * ⚠ **Microtasks, never a timer.** `detachPanel` and `refreshLyrics` both answer
 * on a promise, and their `setState` arrives after the synchronous half of a
 * `fireEvent` — which React reports on stderr and which would leave an assertion
 * racing a read. ⛔ The fake timers installed above are never advanced here or
 * anywhere else in this file.
 */
async function settle(): Promise<void> {
  await act(async () => {
    for (let flush = 0; flush < 6; flush += 1) await Promise.resolve();
  });
}

beforeEach(() => {
  // ⛔⛔ **FAKE TIMERS, INSTALLED AND NEVER ADVANCED.**
  vi.useFakeTimers();
  asked.length = 0;
  resetPanelsForTest();
  resetPreferencesForTest();
  resetPrompterForTest();
  resetMixerForTest();
  resetArrangementForTest();
  resetLyricsForTest();
  resetMetersForTest();
  act(() => {
    useMixer.setState({ selected: TRACK });
  });
});

afterEach(() => {
  vi.useRealTimers();
  // ⚠ **Inside `act`, and that is not decoration.** Vitest runs this file's
  // `afterEach` *before* the testing library's own cleanup, so the surfaces are
  // still mounted when these stores are emptied — and a `setState` into a
  // mounted tree outside `act` is a React warning on stderr for every case that
  // drew a prompter. ▶ Found by the warnings, not by a failure: the suite was
  // green through all nine of them.
  act(() => {
    resetPrompterForTest();
    resetMetersForTest();
    resetLyricsForTest();
  });
});

describe('the prompter’s three modes', () => {
  it('⛔ asks Rust for the PROMPTER when the window button is pressed', async () => {
    // ▶ **Watch it go red**: change `detachPanel('prompter')` in `TransportBar`
    // to `detachPanel('mixer')`. A grep for the identifier would not catch that;
    // this reads the argument the backend was handed.
    await mount(<TransportBar />);
    fireEvent.click(screen.getByTestId('detach-prompter'));
    await settle();
    const call = asked.find((entry) => entry.name === 'panel_detach');
    expect(call, 'nothing was ever asked to open a window').toBeDefined();
    expect(call?.args.region).toBe('prompter');
  });

  it('⛔⛔ a detached window DRAWS the prompter rather than an empty region', async () => {
    // ⛔⛔ **THIS IS THE PHASE 9 GATE, ONE LAYER DOWN.** `contentFor` used to end
    // `default: return null`, so a region in `DETACHABLE_IDS` with no case arm
    // opened a real window and drew `Region`'s honest empty state, for ever,
    // with nothing going red anywhere.
    //
    // ▶ **Watch it go red**: delete `case 'prompter':` from
    // `regionContent.tsx`. It now fails to COMPILE at the `never` binding, which
    // is better than this test failing — and if the `never` arm were ever
    // softened back to `return null`, this case is what would catch it.
    await mount(<PanelWindow region="prompter" />);
    expect(screen.getByTestId('panel-window')).toHaveAttribute('data-panel', 'prompter');
    expect(screen.getByTestId('prompter-view')).toBeInTheDocument();
  });

  it('⛔ the floating prompter is mounted by the application frame', async () => {
    // ▶ **Watch it go red**: delete `<FloatingPrompter />` from `AppFrame`. The
    // store still flips, the button still lights, and nothing draws — which is
    // this project's most-recorded defect exactly.
    act(() => {
      usePrompter.setState({ floating: true });
    });
    await mount(<AppFrame />);
    act(() => {
      useViewport.getState().setWidth(1920);
    });
    expect(screen.getByTestId('prompter-float-layer')).toBeInTheDocument();
    expect(screen.getByTestId('prompter-view')).toHaveAttribute('data-mode', 'floating');
  });

  it('⛔ the transport button raises it and Esc puts it away', async () => {
    // ⛔ § F-15's rule, applied here: *"never trap the user"*. ▶ **Watch it go
    // red**: drop the `keydown` effect from `PrompterView`, or point the button
    // at `dismissFloatingPrompter` instead of the toggle.
    await mount(<AppFrame />);
    act(() => {
      useViewport.getState().setWidth(1920);
    });
    expect(screen.queryByTestId('prompter-view')).toBeNull();

    fireEvent.click(screen.getByTestId('prompter-float'));
    await settle();
    expect(screen.getByTestId('prompter-view')).toBeInTheDocument();
    expect(screen.getByTestId('prompter-float')).toHaveAttribute('aria-pressed', 'true');

    fireEvent.keyDown(document, { key: 'Escape' });
    await settle();
    expect(screen.queryByTestId('prompter-view')).toBeNull();
  });

  /**
   * ⛔⛔ **SB16 — PUTTING THE PROMPTER AWAY THREW AWAY THE SELECTION.**
   *
   * ▶ The prompter's `Esc` and the window's shortcut dispatcher both heard the
   * key, and to the dispatcher `Escape` is `editor.clearSelection`. A singer's
   * producer closing the prompter lost the clips they had selected to comp.
   * ⚠ The real dispatcher is mounted here — a test without it passes over the
   * very collision it is about.
   */
  it('⛔ Esc puts it away WITHOUT clearing the arrangement selection', async () => {
    function Keys() {
      useShortcuts(true);
      return null;
    }
    act(() => {
      useArrangement.setState({ view: emptyView(), selection: ['clip-1', 'clip-2'] });
      usePrompter.setState({ floating: true });
    });
    await mount(
      <>
        <Keys />
        <FloatingPrompter />
      </>,
    );
    expect(screen.getByTestId('prompter-view')).toBeInTheDocument();

    fireEvent.keyDown(document, { key: 'Escape' });
    await settle();
    expect(screen.queryByTestId('prompter-view')).toBeNull();
    expect(
      useArrangement.getState().selection,
      'the Esc that closed the prompter also cleared the selection',
    ).toEqual(['clip-1', 'clip-2']);

    // ⚠ And with the prompter gone, `Esc` is the editor's again.
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(useArrangement.getState().selection).toEqual([]);
  });
});

describe('the prompter follows the published playhead', () => {
  it('⛔⛔ lights the syllable the snapshot is on, and moves when it moves', async () => {
    // ⛔ **The second publish is the assertion a timer cannot satisfy.** The fake
    // timers above never run, so a stage driven by `setInterval` never moves.
    //
    // ▶ **Watch it go red**: replace the `onSnapshot(...)` subscription in
    // `highlight.ts`'s `useLit` with a `setInterval` counter.
    await mount(<PanelWindow region="prompter" />);

    act(() => {
      publishSnapshot(snapshot(PPQ + 10));
    });
    expect(screen.getByTestId('prompter-syllable-active').textContent).toBe('iron ');

    act(() => {
      publishSnapshot(snapshot(PPQ * 3 + 5));
    });
    expect(screen.getByTestId('prompter-syllable-active').textContent).toBe('doors');
  });

  it('⛔ the detached window reads the words for ITSELF', async () => {
    // ⛔ **The defect this catches is the one that would make the second display
    // useless**: a prompter that only ever showed what the Lyric Lane had
    // already fetched would be empty in a window where no lane exists. Nothing
    // but `PanelWindow` is rendered here, and there is no lane in it.
    await mount(<PanelWindow region="prompter" />);
    const read = asked.find((entry) => entry.name === 'lyrics_view');
    expect(read, 'the detached prompter never read any words').toBeDefined();
    expect(read?.args).toEqual({ track: TRACK });
  });
});

describe('the four controls', () => {
  it('⛔⛔ the type size CANNOT be dragged below the floor', async () => {
    // ⛔ § F-14's one hard measurement: *"the minimum prompter type size is much
    // larger than the app's body size"*. ⚠ This asserts the **computed** answer
    // and the **rendered** custom property, never the token — a slider whose
    // `min` attribute somebody widened must still not be able to write 11 px.
    //
    // ▶ **Watch it go red**: make `clampPrompterSize` return its argument.
    expect(clampPrompterSize(11)).toBe(PROMPTER_MIN_PX);
    expect(clampPrompterSize(Number.NaN)).toBe(PROMPTER_MIN_PX);
    expect(clampPrompterSize(10_000)).toBeLessThanOrEqual(160);

    // ⛔⛔ **THE SLIDER CANNOT BE THE GATE HERE, AND FINDING THAT OUT COST A
    // BROKEN CLAMP THAT STAYED GREEN.** jsdom sanitises a range input's value
    // into its own `min`/`max` before any handler sees it, so
    // `fireEvent.change(..., '8')` arrives as 48 whatever the clamp does — a
    // gate that could never fail. So this drives `setPrompterSize`, which is the
    // function the slider's `onChange` calls, with a number no input would let
    // through, and then reads the property the element actually rendered.
    await mount(<PanelWindow region="prompter" />);
    act(() => {
      setPrompterSize(8);
    });
    await settle();
    expect(screen.getByTestId('prompter-view').style.getPropertyValue('--prompter-size')).toBe(
      `${PROMPTER_MIN_PX}px`,
    );
    // ⚠ And the slider is still wired to that function rather than to a copy of
    // it — the half a direct call cannot prove.
    fireEvent.change(screen.getByTestId('prompter-size'), { target: { value: '96' } });
    await settle();
    expect(usePreferences.getState().prompter.size).toBe(96);
  });

  it('⛔ mirror and high contrast reach the element that draws the words', async () => {
    // ⚠ jsdom has no CSS, so this asserts only that the state reaches the
    // attribute the stylesheet keys off. **The picture itself is measured in
    // `e2e/prompter.spec.ts`**, which is the only place it can be — and this
    // case exists so that a broken toggle fails fast in the unit suite too.
    //
    // ▶ **Watch it go red**: have either button write the other's field.
    await mount(<PanelWindow region="prompter" />);
    const stage = () => screen.getByTestId('prompter-view');
    expect(stage()).toHaveAttribute('data-mirror', 'false');
    // ⛔ THE LAYOUT PASS (TASK-437I): the two are the kit's icon toggles, named, an LED pip each.
    for (const [id, name] of [
      ['prompter-mirror', 'Mirror'],
      ['prompter-contrast', 'High contrast'],
    ] as const) {
      const toggle = screen.getByTestId(id);
      expect(toggle.className).toBe('wavelyne-kit-cap');
      expect(toggle.getAttribute('aria-label')).toBe(name);
      expect(toggle.getAttribute('aria-pressed')).toBe('false');
      expect(toggle.querySelector('.wavelyne-kit-pip')).not.toBeNull();
    }

    fireEvent.click(screen.getByTestId('prompter-mirror'));
    await settle();
    expect(stage()).toHaveAttribute('data-mirror', 'true');
    expect(stage()).toHaveAttribute('data-contrast', 'false');

    fireEvent.click(screen.getByTestId('prompter-contrast'));
    await settle();
    expect(stage()).toHaveAttribute('data-contrast', 'true');
    expect(stage()).toHaveAttribute('data-mirror', 'true');
    expect(screen.getByTestId('prompter-mirror').getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByTestId('prompter-contrast').getAttribute('aria-pressed')).toBe('true');
  });

  it('⛔ the scroll speed is a TRANSITION, and it is bounded', async () => {
    // ⛔ § F-14: *"never by a timer"*. The control writes a duration the
    // stylesheet spends on a transform; it never advances a line. ⚠ The upper
    // bound is asserted against a value the slider could not produce, because
    // the slider's `max` is not the thing being tested.
    //
    // ▶ **Watch it go red**: drop the `Math.min` from `setPrompterGlide`.
    // ⚠ **Through `setPrompterGlide`, for the same reason the size case is** —
    // jsdom sanitises the range input, so a `fireEvent.change` with 99999 can
    // never reach the bound being tested.
    await mount(<PanelWindow region="prompter" />);
    act(() => {
      setPrompterGlide(99_999);
    });
    await settle();
    const glide = screen.getByTestId('prompter-view').style.getPropertyValue('--prompter-glide');
    expect(Number.parseInt(glide, 10)).toBeLessThanOrEqual(400);
    expect(usePreferences.getState().prompter.glideMs).toBeLessThanOrEqual(400);

    // ⚠ And the slider reaches it: a bound with no control on it is a number
    // nobody can change.
    fireEvent.change(screen.getByTestId('prompter-speed'), { target: { value: '0' } });
    await settle();
    expect(usePreferences.getState().prompter.glideMs).toBe(0);
  });

  it('⛔ the stored defaults are a prompter somebody can already read', () => {
    // ⚠ Not a constant compared with itself: this puts the shipped default
    // through the same clamp the slider goes through and asserts the answer is
    // unchanged. A default below the floor would be silently corrected on the
    // first read and nobody would ever see the number they configured.
    expect(clampPrompterSize(DEFAULTS.prompter.size)).toBe(DEFAULTS.prompter.size);
    expect(DEFAULTS.prompter.size).toBeGreaterThan(PROMPTER_MIN_PX);
  });
});
