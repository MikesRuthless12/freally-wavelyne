/**
 * The six core controls, and the one gesture they share.
 *
 * ⛔ *"One `Knob`, used everywhere… two knob components is how two knobs start
 * behaving differently."* The gesture assertions run against **both** the Knob
 * and the Fader from the same table, so a divergence is a failure rather than a
 * discovery three phases later.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { Fader } from './Fader';
import { Knob } from './Knob';
import { Meter } from './Meter';
import { NumberField } from './NumberField';
import { Selector } from './Selector';
import { Toggle } from './Toggle';

/** A pointer drag of `dy` pixels — negative is upward, which increases. */
function drag(element: Element, dy: number, options: { shift?: boolean } = {}): void {
  fireEvent.pointerDown(element, { button: 0, clientY: 200, pointerId: 1 });
  fireEvent.pointerMove(element, {
    clientY: 200 - dy,
    pointerId: 1,
    shiftKey: options.shift ?? false,
  });
  fireEvent.pointerUp(element, { pointerId: 1 });
}

const CONTINUOUS = [
  {
    name: 'Knob',
    render: (onChange: (value: number) => void) => (
      <Knob
        label="Cutoff"
        value={50}
        min={0}
        max={100}
        defaultValue={20}
        step={1}
        format={(value) => `${value.toFixed(0)} Hz`}
        onChange={onChange}
        testId="control"
      />
    ),
  },
  {
    name: 'Fader',
    render: (onChange: (value: number) => void) => (
      <Fader
        label="Volume"
        value={50}
        min={0}
        max={100}
        defaultValue={20}
        step={1}
        format={(value) => `${value.toFixed(0)} dB`}
        onChange={onChange}
        testId="control"
      />
    ),
  },
] as const;

for (const control of CONTINUOUS) {
  describe(`${control.name}: the one gesture`, () => {
    it('increases when dragged upward', () => {
      const onChange = vi.fn();
      render(control.render(onChange));
      drag(screen.getByTestId('control'), 100);
      // ⚠ Up increases, on both controls. Screen Y grows downward, so the sign
      // is inverted exactly once, in the shared hook.
      expect(onChange).toHaveBeenCalled();
      expect(onChange.mock.calls.at(-1)?.[0]).toBeGreaterThan(50);
    });

    it('decreases when dragged downward', () => {
      const onChange = vi.fn();
      render(control.render(onChange));
      drag(screen.getByTestId('control'), -100);
      expect(onChange.mock.calls.at(-1)?.[0]).toBeLessThan(50);
    });

    it('moves a quarter as far with Shift held', () => {
      const coarse = vi.fn();
      const { unmount } = render(control.render(coarse));
      drag(screen.getByTestId('control'), 100);
      unmount();

      const fine = vi.fn();
      render(control.render(fine));
      drag(screen.getByTestId('control'), 100, { shift: true });

      const coarseDelta = (coarse.mock.calls.at(-1)?.[0] ?? 50) - 50;
      const fineDelta = (fine.mock.calls.at(-1)?.[0] ?? 50) - 50;
      expect(fineDelta).toBeCloseTo(coarseDelta * 0.25, 5);
    });

    it('returns to the default on a double click', () => {
      const onChange = vi.fn();
      render(control.render(onChange));
      fireEvent.doubleClick(screen.getByTestId('control'));
      expect(onChange).toHaveBeenCalledWith(20);
    });

    it('clamps to the range', () => {
      const onChange = vi.fn();
      render(control.render(onChange));
      drag(screen.getByTestId('control'), 5000);
      expect(onChange.mock.calls.at(-1)?.[0]).toBe(100);
    });

    it('opens a typed-value editor on a right click, not a native prompt', () => {
      // ⛔ `window.prompt` blocks the whole webview — in a DAW that means it
      // would stop the user pressing *stop* while it is up.
      const prompt = vi.spyOn(window, 'prompt');
      render(control.render(vi.fn()));
      fireEvent.contextMenu(screen.getByTestId('control'));
      expect(prompt).not.toHaveBeenCalled();
      expect(screen.getByRole('textbox')).toBeInTheDocument();
      prompt.mockRestore();
    });

    it('commits a typed value and refuses one that is not a number', () => {
      const onChange = vi.fn();
      render(control.render(onChange));
      fireEvent.contextMenu(screen.getByTestId('control'));

      const field = screen.getByRole('textbox');
      fireEvent.change(field, { target: { value: '75' } });
      fireEvent.keyDown(field, { key: 'Enter' });
      expect(onChange).toHaveBeenCalledWith(75);

      onChange.mockClear();
      fireEvent.contextMenu(screen.getByTestId('control'));
      const again = screen.getByRole('textbox');
      // ⛔ `Number('')` is 0 and `Number('1e400')` is Infinity. Neither is a
      // value anybody typed on purpose.
      fireEvent.change(again, { target: { value: '1e400' } });
      fireEvent.keyDown(again, { key: 'Enter' });
      expect(onChange).not.toHaveBeenCalled();
    });

    it('is a slider to a screen reader, with a value it can read out', () => {
      render(control.render(vi.fn()));
      const slider = screen.getByRole('slider');
      expect(slider).toHaveAttribute('aria-valuenow', '50');
      // ⛔ The value a person would read, not the raw number: "50" alone does
      // not say decibels.
      expect(slider.getAttribute('aria-valuetext')).toMatch(/50/);
      expect(slider.getAttribute('aria-label')).toBeTruthy();
    });

    it('answers the keyboard', () => {
      const onChange = vi.fn();
      render(control.render(onChange));
      const slider = screen.getByRole('slider');
      fireEvent.keyDown(slider, { key: 'ArrowUp' });
      expect(onChange).toHaveBeenLastCalledWith(51);
      fireEvent.keyDown(slider, { key: 'ArrowDown' });
      expect(onChange).toHaveBeenLastCalledWith(49);
      fireEvent.keyDown(slider, { key: 'Home' });
      expect(onChange).toHaveBeenLastCalledWith(0);
      fireEvent.keyDown(slider, { key: 'End' });
      expect(onChange).toHaveBeenLastCalledWith(100);
    });

    it('marks the body as dragging, so nothing reflows under the hand', () => {
      // ⛔ § F-35: never reflow mid-drag. `uiScale` watches for this attribute.
      render(control.render(vi.fn()));
      const element = screen.getByTestId('control');
      fireEvent.pointerDown(element, { button: 0, clientY: 200, pointerId: 1 });
      expect(document.body.getAttribute('data-dragging')).toBe('control');
      fireEvent.pointerUp(element, { pointerId: 1 });
      expect(document.body.hasAttribute('data-dragging')).toBe(false);
    });

    it('leaves the right button to the context menu handler', () => {
      const onChange = vi.fn();
      render(control.render(onChange));
      fireEvent.pointerDown(screen.getByTestId('control'), {
        button: 2,
        clientY: 200,
        pointerId: 1,
      });
      fireEvent.pointerMove(screen.getByTestId('control'), { clientY: 100, pointerId: 1 });
      expect(onChange).not.toHaveBeenCalled();
    });
  });
}

describe('Toggle', () => {
  it('is a switch that reports its state', () => {
    const onChange = vi.fn();
    render(<Toggle label="Metronome" checked={false} onChange={onChange} testId="toggle" />);
    const toggle = screen.getByRole('switch', { name: 'Metronome' });
    expect(toggle).toHaveAttribute('aria-checked', 'false');
    fireEvent.click(toggle);
    expect(onChange).toHaveBeenCalledWith(true);
  });

  it('does nothing when disabled', () => {
    const onChange = vi.fn();
    render(<Toggle label="Metronome" checked={false} onChange={onChange} disabled testId="t" />);
    fireEvent.click(screen.getByRole('switch'));
    expect(onChange).not.toHaveBeenCalled();
  });
});

describe('Selector', () => {
  it('renders its options and reports a choice', () => {
    const onChange = vi.fn();
    render(
      <Selector
        label="Buffer size"
        value="256"
        options={[
          { value: '128', label: '128' },
          { value: '256', label: '256' },
        ]}
        onChange={onChange}
        testId="selector"
      />,
    );
    fireEvent.change(screen.getByTestId('selector'), { target: { value: '128' } });
    expect(onChange).toHaveBeenCalledWith('128');
  });
});

describe('NumberField', () => {
  it('commits on Enter, clamped to the range', () => {
    const onChange = vi.fn();
    render(
      <NumberField label="Tempo" value={120} min={20} max={300} onChange={onChange} testId="n" />,
    );
    const field = screen.getByTestId('n');
    fireEvent.change(field, { target: { value: '9999' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    expect(onChange).toHaveBeenCalledWith(300);
  });

  it('does not commit an empty field as zero', () => {
    // ⛔ `Number('')` is 0, and 0 is a real value on most of these ranges — so
    // an empty field would silently commit zero rather than doing nothing.
    const onChange = vi.fn();
    render(
      <NumberField label="Tempo" value={120} min={0} max={300} onChange={onChange} testId="n" />,
    );
    const field = screen.getByTestId('n');
    fireEvent.change(field, { target: { value: '' } });
    fireEvent.blur(field);
    expect(onChange).not.toHaveBeenCalled();
  });

  it('does not commit while the user is still typing', () => {
    // ⚠ `4` is a valid value on the way to `440`, and committing it would be an
    // audible jump to the bottom of the range for as long as the next digit
    // takes.
    const onChange = vi.fn();
    render(
      <NumberField label="Tempo" value={120} min={20} max={300} onChange={onChange} testId="n" />,
    );
    fireEvent.change(screen.getByTestId('n'), { target: { value: '4' } });
    expect(onChange).not.toHaveBeenCalled();
  });
});

describe('Meter', () => {
  it('exposes a number, not just a picture', () => {
    render(<Meter label="Master" level={-12} testId="meter" />);
    const meter = screen.getByRole('meter', { name: 'Master' });
    expect(meter).toHaveAttribute('aria-valuenow');
    expect(meter.getAttribute('aria-valuetext')).toMatch(/dBFS/);
  });

  it('offers a way to clear the clip latch from the keyboard', () => {
    // ⛔ A marker that can only be cleared with a mouse stays lit for some users
    // for ever.
    render(<Meter label="Master" level={-12} testId="meter" />);
    expect(screen.getByRole('button', { name: /Master/ })).toBeInTheDocument();
  });
});

/**
 * ⛔ **The fader's unity mark, which no fader in the mixer ever drew.**
 *
 * ⚠ The scale used to carry `strong: true` on the literal `0.94`, and the
 * caller's `unity` was then matched against it with `===`. `ChannelStrip`
 * computes unity from the travel — `(0 − −96) / (6 − −96) = 0.9411764705882353`
 * — deliberately, so the mark follows a change to either end. That is not
 * `0.94`, so the comparison was false for every mark and passing `unity`
 * **cleared the emphasis instead of placing it**: eight identical ticks and no
 * unity line, which is the opposite of what the caller asked for.
 *
 * ⛔ Two files each locally correct, one wrong product — and the owner's
 * requirement that a fader "look a heck of a lot more realistic" is exactly the
 * mark that went missing.
 */
describe('the fader scale', () => {
  const MIXER_UNITY = (0 - -96) / (6 - -96);

  function ticks(unity?: number) {
    // ⚠ Spread rather than `unity={unity}`: with `exactOptionalPropertyTypes`,
    // "no unity at all" and "unity set to undefined" are different types, and
    // the first is the case this has to cover.
    const optional = unity === undefined ? {} : { unity };
    render(
      <Fader
        label="Volume"
        value={0}
        min={-96}
        max={6}
        defaultValue={0}
        step={0.1}
        format={(value) => `${value.toFixed(1)} dB`}
        onChange={() => undefined}
        testId="scale"
        {...optional}
      />,
    );
    return [...screen.getByTestId('scale').querySelectorAll('.wavelyne-fader-tick')];
  }

  it("⛔ emphasises exactly one mark at the mixer's real unity", () => {
    const strong = ticks(MIXER_UNITY).filter((tick) => tick.getAttribute('data-strong') === 'true');
    expect(strong).toHaveLength(1);
  });

  it('⚠ still emphasises one mark when the caller names no unity', () => {
    const strong = ticks().filter((tick) => tick.getAttribute('data-strong') === 'true');
    expect(strong).toHaveLength(1);
  });

  it('⚠ moves the emphasis when unity is genuinely elsewhere', () => {
    // A control whose unity sits at the bottom of its travel — a clip gain of
    // 0 dB on a 0…+12 dB range — must mark the bottom, not the top.
    const strong = ticks(0).filter((tick) => tick.getAttribute('data-strong') === 'true');
    expect(strong).toHaveLength(1);
    expect(strong[0]?.getAttribute('style')).toContain('0%');
  });

  /**
   * ⛔ **Unity that matches no scale position at all.**
   *
   * ⚠ A −12…+12 dB control has unity at exactly the middle of its travel, and
   * `SCALE` has no entry there. A fix that emphasises the *nearest* fixed mark
   * draws nothing here — the original bug, arrived at a second way.
   */
  it('⛔ still marks unity when no scale position is near it', () => {
    const strong = ticks(0.5).filter((tick) => tick.getAttribute('data-strong') === 'true');
    expect(strong).toHaveLength(1);
    expect(strong[0]?.getAttribute('style')).toContain('50%');
  });

  /**
   * ⛔ **And it marks where unity IS, not where a tick happens to be.**
   *
   * ⚠ A −60…+12 dB fader has unity at 0.8333. The nearest scale position is
   * 0.85 — close enough for a tolerance test to pass, and about 1.2 dB wrong.
   * A scale that says "0 dB is here" and is out by 1.2 dB is worse than one
   * with no mark at all.
   */
  it('⛔ draws the mark at unity rather than at the nearest tick', () => {
    const unity = (0 - -60) / (12 - -60);
    const strong = ticks(unity).filter((tick) => tick.getAttribute('data-strong') === 'true');
    expect(strong).toHaveLength(1);
    const bottom = strong[0]?.getAttribute('style') ?? '';
    const drawn = Number(/calc\((?<at>[\d.]+)%/u.exec(bottom)?.groups?.at ?? '0');
    expect(drawn).toBeCloseTo(unity * 100, 4);
  });
});

/**
 * ⛔ **§ 3.3's control standard — the parts that are FEEL rather than drawing.**
 *
 * `build-stock-plugins-prompts.md` § 3.3 is where "ULTRA-REALISTIC" cashes out,
 * and its own summary of why it matters is that a producer's hands are on these
 * for hours. Each of these is one of its bullets.
 */
describe('the control standard', () => {
  /** A knob from −12 to +12, defaulting to 0 — a bipolar control. */
  function bipolar(onChange: (value: number) => void, detent?: number) {
    return render(
      <Knob
        label="Attack"
        value={0}
        min={-12}
        max={12}
        defaultValue={0}
        step={0.1}
        format={(value, fine) => `${value.toFixed(fine ? 2 : 1)} dB`}
        onChange={onChange}
        detent={detent}
        testId="feel"
      />,
    );
  }

  it('resets on Alt-click as well as on double-click', () => {
    // ⛔ Both, because producers arrive from different tools.
    const onChange = vi.fn();
    bipolar(onChange);
    const knob = screen.getByTestId('feel');
    fireEvent.pointerDown(knob, { button: 0, clientY: 200, pointerId: 1, altKey: true });
    expect(onChange).toHaveBeenCalledWith(0);
    fireEvent.doubleClick(knob);
    expect(onChange).toHaveBeenCalledTimes(2);
  });

  it('does not start a drag on the Alt-click that reset it', () => {
    // ⚠ Otherwise the reset is immediately followed by a one-pixel drag away
    // from the default, and the control lands somewhere nobody asked for.
    const onChange = vi.fn();
    bipolar(onChange);
    const knob = screen.getByTestId('feel');
    fireEvent.pointerDown(knob, { button: 0, clientY: 200, pointerId: 1, altKey: true });
    onChange.mockClear();
    fireEvent.pointerMove(knob, { clientY: 100, pointerId: 1 });
    expect(onChange).not.toHaveBeenCalled();
  });

  it('moves one step per wheel notch, and a quarter of one under Shift', () => {
    // ⛔ § 3.3 lists the wheel, and a trackpad user has no third hand.
    const onChange = vi.fn();
    bipolar(onChange);
    const knob = screen.getByTestId('feel');
    // ⚠ `deltaY` is negative upward and up increases — the same rule the drag
    // follows, inverted in exactly one place.
    fireEvent.wheel(knob, { deltaY: -100 });
    expect(onChange).toHaveBeenLastCalledWith(0.1);
    fireEvent.wheel(knob, { deltaY: 100 });
    expect(onChange).toHaveBeenLastCalledWith(-0.1);
    fireEvent.wheel(knob, { deltaY: -100, shiftKey: true });
    expect(onChange).toHaveBeenLastCalledWith(0.025);
  });

  it('ignores a wheel event that carries no movement', () => {
    const onChange = vi.fn();
    bipolar(onChange);
    fireEvent.wheel(screen.getByTestId('feel'), { deltaY: 0 });
    expect(onChange).not.toHaveBeenCalled();
  });

  it('shows a decimal more while the drag is fine', () => {
    // ⛔ § 3.3: "the readout gains a decimal place so the producer can see the
    // precision they just bought." A fine mode nothing reflects is a secret.
    const onChange = vi.fn();
    bipolar(onChange);
    const knob = screen.getByTestId('feel');
    expect(screen.getByText('0.0 dB')).toBeInTheDocument();
    fireEvent.pointerDown(knob, { button: 0, clientY: 200, pointerId: 1 });
    fireEvent.pointerMove(knob, { clientY: 200, pointerId: 1, shiftKey: true });
    expect(screen.getByText('0.00 dB')).toBeInTheDocument();
    fireEvent.pointerUp(knob, { pointerId: 1 });
    expect(screen.getByText('0.0 dB')).toBeInTheDocument();
  });

  it('resists a detent and lets a longer drag through it', () => {
    // ⛔ **Resistance, not a snap.** § 3.3: "it must be overridable by
    // continuing to drag, never a hard snap; a control that cannot be set to
    // +0.3 dB because it wants 0 is broken."
    const onChange = vi.fn();
    // The knob is at −1 and the detent is at 0; dragging up crosses it.
    render(
      <Knob
        label="Attack"
        value={-1}
        min={-12}
        max={12}
        defaultValue={0}
        step={0.1}
        format={(value) => `${value.toFixed(1)} dB`}
        onChange={onChange}
        detent={0}
        testId="detent"
      />,
    );
    const knob = screen.getByTestId('detent');
    fireEvent.pointerDown(knob, { button: 0, clientY: 200, pointerId: 1 });
    // Far enough up to cross zero: it sticks there.
    fireEvent.pointerMove(knob, { clientY: 190, pointerId: 1 });
    expect(onChange).toHaveBeenLastCalledWith(0);
    // A few more pixels and it is still held.
    fireEvent.pointerMove(knob, { clientY: 186, pointerId: 1 });
    expect(onChange).toHaveBeenLastCalledWith(0);
    // Keep going, and it releases rather than staying stuck.
    fireEvent.pointerMove(knob, { clientY: 160, pointerId: 1 });
    expect(onChange.mock.calls.at(-1)?.[0]).toBeGreaterThan(0);
  });

  it('a control with no detent never sticks', () => {
    // ⚠ The control for the check above: without this, a detent that always
    // engaged would look like a detent that worked.
    const onChange = vi.fn();
    bipolar(onChange);
    const knob = screen.getByTestId('feel');
    fireEvent.pointerDown(knob, { button: 0, clientY: 200, pointerId: 1 });
    fireEvent.pointerMove(knob, { clientY: 190, pointerId: 1 });
    expect(onChange.mock.calls.at(-1)?.[0]).toBeGreaterThan(0);
  });
});
