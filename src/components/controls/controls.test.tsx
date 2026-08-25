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
