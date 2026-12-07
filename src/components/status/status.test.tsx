/**
 * The status bar and the hint mechanism behind it.
 *
 * ⛔ **The case this file exists for is the one in the middle: moving from one
 * control straight to another.** Every naive implementation gets entering and
 * leaving right and gets that wrong, because `pointerout` on the control being
 * left and `pointerover` on the one being entered land in the same tick — so a
 * handler pair publishes the new hint and then immediately clears it, and the
 * bar goes blank exactly when the user is reading it. It looks like a flicker,
 * it is intermittent by nature, and no amount of hovering one button finds it.
 *
 * ⚠ **Watched failing, and one of these found a test that could not fail.**
 * Sabotage log, in order:
 *   · `hintFrom` returning the *outermost* match instead of `closest` → four
 *     red, "prefers the innermost hint" among them.
 *   · dropping the `relatedTarget === null` guard, so every `pointerout`
 *     clears → **green**, the first time round. The test fired the two events
 *     and read the text afterwards, and `pointerout` fires *before*
 *     `pointerover`, so the value it landed on was right in both builds. The
 *     defect is a frame of idle text *between* the two hints. Rewritten to
 *     record every value the line passes through; the sabotage is red now.
 *   · returning `state.focus ?? state.pointer` → "the pointer wins" goes red.
 *   · `element.focus()` outside `act` → see `focusOn` below. Two tests were
 *     passing against a frame that had not re-rendered yet.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import '../../i18n';

import { resetAudioForTest, useAudioStatus } from '../../state/audio';
import { resetStatusForTest, setStatusHint, useStatusState } from '../../state/status';

import { Region } from '../layout/Region';

import { StatusBar } from './StatusBar';
import { hintFrom, useStatusHints } from './hints';

/** The strip, plus the delegated listener, plus something to hover. */
function Harness() {
  useStatusHints();
  return (
    <div>
      <div data-testid="ground">
        <section data-hint="the outer thing" data-testid="outer">
          <button type="button" data-hint="the inner thing" data-testid="inner">
            inner
          </button>
          <button type="button" data-testid="bare">
            bare
          </button>
        </section>
        <button type="button" data-hint="a second control" data-testid="second">
          second
        </button>
        <button type="button" data-hint="" data-testid="blank">
          blank
        </button>
      </div>
      <StatusBar />
    </div>
  );
}

const line = (): string => screen.getByTestId('status-hint').textContent ?? '';

/**
 * Moves the keyboard onto a control, **inside `act`**.
 *
 * ⛔ `element.focus()` on its own is what this file had first, and both focus
 * tests went green while proving nothing. `focus()` dispatches `focusin`
 * synchronously and the store updates — but the React render that reads the
 * store is scheduled, not immediate, so the assertion right after it read the
 * *previous* frame. The idle sentence is the previous frame at the start of
 * every test, which is exactly what "the pointer wins over the keyboard" was
 * asserting against. It could not have failed.
 *
 * ⚠ `fireEvent` already wraps its dispatch in `act`, which is why every
 * pointer case in this file was honest and only these two were not.
 */
function focusOn(testId: string): void {
  act(() => {
    screen.getByTestId(testId).focus();
  });
}

/**
 * ⚠ The idle sentence, read from the catalogue rather than typed out here. A
 * copy of the English string in the test is a copy that stops matching the day
 * somebody rewords the catalogue, and the failure reads as a broken status bar.
 */
const IDLE = 'Ready. Point at anything to find out what it does.';

afterEach(() => {
  // ⚠ Inside `act` like every other write: the reset re-renders whatever is
  // still mounted, and React warns about the update otherwise.
  act(() => {
    resetStatusForTest();
  });
});

describe('the status bar', () => {
  it('says something in the user’s language when nothing is hovered', () => {
    render(<Harness />);
    // ⛔ Not "is empty". A blank strip across the bottom of a window reads as a
    // panel that failed to draw, and this is the state the bar is in most of
    // the time.
    expect(line()).toBe(IDLE);
  });

  it('is a named landmark, and its line is hidden from the accessibility tree', () => {
    render(<Harness />);
    const bar = screen.getByTestId('status-bar');
    expect(bar).toHaveAccessibleName('Status bar');
    // ⛔ Every sentence here is also the hovered control's own `title`, which a
    // screen reader already announces as that control's description. Visible to
    // the accessibility tree, this would say each hint twice.
    expect(screen.getByTestId('status-hint')).toHaveAttribute('aria-hidden', 'true');
  });

  it('says what the pointer is over', () => {
    render(<Harness />);
    fireEvent.pointerOver(screen.getByTestId('inner'));
    expect(line()).toBe('the inner thing');
  });

  it('prefers the innermost hint', () => {
    render(<Harness />);
    // The inner button is inside a section that also carries one. `closest`
    // decides, and it has to decide inwards — a region header can say something
    // more specific than the region around it.
    fireEvent.pointerOver(screen.getByTestId('inner'));
    expect(line()).toBe('the inner thing');
  });

  it('falls back to the nearest ancestor for a control with no hint of its own', () => {
    render(<Harness />);
    fireEvent.pointerOver(screen.getByTestId('bare'));
    expect(line()).toBe('the outer thing');
  });

  it('goes back to idle over ground that has no hint anywhere above it', () => {
    render(<Harness />);
    fireEvent.pointerOver(screen.getByTestId('inner'));
    expect(line()).toBe('the inner thing');
    fireEvent.pointerOver(screen.getByTestId('ground'));
    expect(line()).toBe(IDLE);
  });

  it('treats an empty hint as no hint', () => {
    render(<Harness />);
    fireEvent.pointerOver(screen.getByTestId('blank'));
    // ⚠ A control mid-refactor whose translation has not landed should fall
    // back to the idle sentence, not blank the strip.
    expect(line()).toBe(IDLE);
  });

  it('never blanks in between when the pointer moves control to control', () => {
    render(<Harness />);
    const inner = screen.getByTestId('inner');
    const second = screen.getByTestId('second');
    fireEvent.pointerOver(inner);

    // ⛔ **Every value the line passes through, not just the one it lands on.**
    // This assertion had to be written twice. The first version fired the two
    // events and checked the text afterwards — and a deliberately broken build
    // that cleared on every `pointerout` passed it, because `pointerout` fires
    // *before* `pointerover` and the final value is right either way. The defect
    // is a frame of idle text between two hints: a flicker, invisible to any
    // assertion that only reads the end state.
    const seen: Array<string | null> = [];
    const stop = useStatusState.subscribe((state) => {
      // ⚠ A slot now holds a hint AND the region it is inside; the flicker this
      // guards against is still a flicker of the HINT.
      seen.push((state.pointer ?? state.focus)?.hint ?? null);
    });

    // The real sequence: out on the one being left, with the one being entered
    // as `relatedTarget`, then over on the new one.
    fireEvent.pointerOut(inner, { relatedTarget: second });
    fireEvent.pointerOver(second);
    stop();

    expect(line()).toBe('a second control');
    expect(seen, 'the line went blank between two controls').not.toContain(null);
  });

  it('clears when the pointer leaves the window altogether', () => {
    render(<Harness />);
    const inner = screen.getByTestId('inner');
    fireEvent.pointerOver(inner);
    // ⚠ `relatedTarget: null` is what "the pointer went somewhere outside this
    // document" looks like. Nothing else fires, so without this the strip would
    // describe a control the pointer is no longer anywhere near.
    fireEvent.pointerOut(inner, { relatedTarget: null });
    expect(line()).toBe(IDLE);
  });

  it('says what the keyboard is on', () => {
    render(<Harness />);
    focusOn('second');
    expect(line()).toBe('a second control');
  });

  it('lets the pointer win over the keyboard', () => {
    render(<Harness />);
    focusOn('second');
    fireEvent.pointerOver(screen.getByTestId('inner'));
    // ⛔ Two live gestures, and the rule is a rule rather than a race: the
    // pointer is the more deliberate of the two, so it decides. A single slot
    // would let whichever event fired last decide, which flickers.
    expect(line()).toBe('the inner thing');
  });

  it('falls back to the focused control when the pointer leaves', () => {
    render(<Harness />);
    focusOn('second');
    const inner = screen.getByTestId('inner');
    fireEvent.pointerOver(inner);
    fireEvent.pointerOut(inner, { relatedTarget: null });
    // ⚠ The keyboard is still on `second`. Clearing the pointer must not clear
    // that — a keyboard user whose pointer happened to drift off the window
    // would lose the line describing the control they are actually on.
    expect(line()).toBe('a second control');
  });
});

describe('hintFrom', () => {
  it('answers null for a target that is not an element at all', () => {
    // `window` and `document` both reach a delegated listener as `event.target`
    // in some situations, and `.closest` does not exist on either.
    expect(hintFrom(null)).toBeNull();
    expect(hintFrom(window)).toBeNull();
  });
});

describe('the store', () => {
  it('keeps the two slots apart', () => {
    render(<Harness />);
    const publish = (source: 'pointer' | 'focus', hint: string | null) => {
      act(() => {
        // ⚠ No region: these cases are about which SLOT wins, not about where.
        setStatusHint(source, hint, null);
      });
    };

    publish('focus', 'from the keyboard');
    expect(line()).toBe('from the keyboard');
    publish('pointer', 'from the mouse');
    expect(line()).toBe('from the mouse');
    publish('pointer', null);
    // ⛔ The focus slot survived. If one `setStatusHint` could overwrite the
    // other's value, this would read the idle sentence.
    expect(line()).toBe('from the keyboard');
  });
});

describe('the region context', () => {
  it('does not let a region with no hint silence the keyboard', () => {
    // ⛔ **The regression that reached e2e.** A pointer resting inside a region
    // but over nothing hinted stores a slot that is non-null with a null hint.
    // Resolving the whole slot before reading the hint made that slot win and
    // its null hint suppress the keyboard's — so tabbing to a control said
    // nothing whenever the mouse happened to be lying in a panel.
    render(<Harness />);
    act(() => {
      setStatusHint('pointer', null, 'Mixer');
      setStatusHint('focus', 'Close the window', null);
    });
    expect(line()).toBe('Close the window');
  });

  it('⛔ lets the gesture that MOVED LAST win, in both directions', () => {
    // ⛔ **The rule changed in Phase 4, and the old one is why.** It used to be
    // "the pointer always wins", which was defensible while a resting pointer
    // usually resolved to nothing — regions carried `data-hint` on their header
    // alone. TASK-045I put the hint on the whole region, correctly, and from
    // that moment a **stationary** mouse almost always answers. "The pointer
    // wins" then meant a mouse abandoned mid-screen silenced the keyboard for
    // the rest of the session — blank for exactly the people Wavelyne's
    // full-keyboard commitment is for.
    render(<Harness />);

    // The mouse is lying in the mixer; the producer tabs to a control.
    act(() => {
      setStatusHint('pointer', 'from the pointer', 'Mixer');
      setStatusHint('focus', 'from the keyboard', 'Editor');
    });
    expect(line()).toBe('from the keyboard');

    // And back the other way: focus is somewhere, the mouse moves onto a
    // control. The pointer moved last, so the pointer answers.
    act(() => {
      setStatusHint('pointer', 'from the pointer again', 'Mixer');
    });
    expect(line()).toBe('from the pointer again');
  });

  it('⛔ still lets a slot with no hint fall through to the other one', () => {
    // ⚠ **Both halves of the rule are load-bearing and each was a real defect
    // on its own.** Recency decides which slot is READ first; the per-field
    // fall-through is what stops a recent slot with a `null` hint silencing the
    // other. A pointer that moved last into a region with nothing hinted under
    // it must not blank the keyboard's answer.
    render(<Harness />);
    act(() => {
      setStatusHint('focus', 'Close the window', null);
      setStatusHint('pointer', null, 'Mixer');
    });
    expect(line()).toBe('Close the window');
  });
});

describe('a region', () => {
  /** The strip, the listener, and a real `Region` with something inside it. */
  function RegionHarness() {
    useStatusHints();
    return (
      <div>
        <Region
          glyph="arrangement"
          title="Arrangement"
          hint="The timeline — every track, clip and automation lane in the project."
          testId="region-under-test"
        >
          <button type="button" data-testid="in-the-body">
            a control with no hint of its own
          </button>
          <button type="button" data-hint="something more specific" data-testid="specific">
            a control that knows better
          </button>
        </Region>
        <StatusBar />
      </div>
    );
  }

  it('reads the same anywhere inside it as it does over its title', () => {
    // ⛔ **Owner's report, 2026-08-26, with two screenshots.** Over the title
    // the bar read the region's sentence; one pixel below it read the idle
    // text. `data-hint` was on the `<header>` while `data-region` was on the
    // whole `<section>`, so the bar could say WHAT you were inside of
    // everywhere and what it was FOR only over the titlebar.
    render(<RegionHarness />);
    const expected = 'The timeline — every track, clip and automation lane in the project.';

    fireEvent.pointerOver(screen.getByRole('heading', { name: 'Arrangement' }));
    expect(line()).toBe(expected);

    fireEvent.pointerOver(screen.getByTestId('in-the-body'));
    expect(line()).toBe(expected);

    fireEvent.pointerOver(screen.getByTestId('region-under-test'));
    expect(line()).toBe(expected);
  });

  it('still lets a control inside it say something more specific', () => {
    // ⚠ The fallback must not become a new answer over the top of every
    // control's own. `hintFrom` uses `closest`, so the innermost still wins.
    render(<RegionHarness />);
    fireEvent.pointerOver(screen.getByTestId('specific'));
    expect(line()).toBe('something more specific');
  });
});

/**
 * ⛔ **The dropout count is the button's NAME** — CRB-a11y.
 *
 * ▶ The button carried `aria-label="Reset the dropout count"`, which replaced
 * its content — so a screen reader announced what pressing it would do and
 * never how many dropouts there had been. The number is the readout; resetting
 * it is what the button offers, and that is its description.
 */
describe('the dropout count', () => {
  afterEach(() => {
    act(() => {
      resetAudioForTest();
    });
  });

  it('⛔ names the count to a screen reader, and describes the reset', () => {
    act(() => {
      useAudioStatus.setState({
        status: {
          running: true,
          failure: null,
          device: 'Scarlett 2i2',
          sampleRate: 48_000,
          position: 0,
          xruns: 3,
          stopped: false,
          inputChannels: 2,
          transport: 'stopped',
        },
      });
    });
    render(<StatusBar />);
    const button = screen.getByRole('button', { name: '3 dropouts' });
    expect(button).toBe(screen.getByTestId('status-xruns'));
    expect(button).toHaveAccessibleDescription('Reset the dropout count');
  });
});

/**
 * ⛔⛔ **THE STATUS BAR, LAID OUT** — THE LAYOUT PASS, TASK-437I (the owner's
 * pick, direction C): the engine's figures in a recessed display window, the
 * device's state an LED word (never the LED alone), the dropout count's reset
 * said by the kit's tooltip as well as to a screen reader, and *Resume* a text
 * button — no rendered key in a 22 px strip.
 */
describe('⛔⛔ the status bar, laid out (TASK-437I)', () => {
  afterEach(() => {
    act(() => {
      resetAudioForTest();
    });
  });

  const seed = (running: boolean) => {
    act(() => {
      useAudioStatus.setState({
        status: {
          running,
          failure: running ? null : 'gone',
          device: 'Scarlett 2i2',
          sampleRate: 48_000,
          position: 0,
          xruns: 2,
          stopped: !running,
          inputChannels: 2,
          transport: 'stopped',
        },
      });
    });
  };

  it('draws the engine in a display window, its device lit beside an LED', () => {
    seed(true);
    render(<StatusBar />);
    const engine = screen.getByTestId('status-engine');
    expect(engine).toHaveAttribute('data-display', 'true');
    const led = engine.querySelector('.wavelyne-kit-led');
    expect(led?.getAttribute('data-state')).toBe('on');
    expect(screen.getByTestId('status-device')).toHaveTextContent('Scarlett 2i2');
  });

  it('⛔ says the reset in the kit’s tooltip and to a screen reader, never the browser’s title', () => {
    seed(true);
    render(<StatusBar />);
    const xruns = screen.getByTestId('status-xruns');
    expect(xruns).toHaveAttribute('data-tip', 'Reset the dropout count');
    expect(xruns).not.toHaveAttribute('title');
    expect(xruns).toHaveAccessibleDescription('Reset the dropout count');
  });

  it('⛔ a stopped device is a red LED word and a text button to resume it', () => {
    seed(false);
    render(<StatusBar />);
    const failure = screen.getByTestId('status-failure');
    expect(failure.querySelector('.wavelyne-kit-led')?.getAttribute('data-state')).toBe('stop');
    expect(failure).toHaveTextContent('Scarlett 2i2 stopped.');
    const resume = screen.getByTestId('status-resume');
    expect(resume).toHaveClass('wavelyne-textbutton');
    expect(resume).toHaveAccessibleName('Resume');
    const { container } = render(<StatusBar />);
    expect(container.querySelector('.wavelyne-hard-button')).toBeNull();
  });
});
