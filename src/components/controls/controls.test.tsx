/**
 * The six core controls, and the one gesture they share.
 *
 * ⛔ *"One `Knob`, used everywhere… two knob components is how two knobs start
 * behaving differently."* The gesture assertions run against **both** the Knob
 * and the Fader from the same table, so a divergence is a failure rather than a
 * discovery three phases later.
 */

import {
  act,
  cleanup,
  createEvent,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { MAX_FADER_DB, MIN_FADER_DB } from '../../state/mixer';
import { DEFAULTS, usePreferences } from '../../state/preferences';
import { stripComments } from '../../styles/tokens.parse';
import { FADER } from '../hardware/art';

import { Fader } from './Fader';
import { ltr } from './figure';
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

  it('⛔ says its description with the switch, not only beside it', () => {
    // ▶ The line under the label is where the *why* goes, and the switch's
    // `aria-label` made it a sibling nothing pointed at — a screen reader heard
    // "Metronome, switch, off" and never the reason.
    render(
      <Toggle
        label="Metronome"
        description="Clicks on every beat."
        checked={false}
        onChange={vi.fn()}
      />,
    );
    expect(
      screen.getByRole('switch', { name: 'Metronome', description: 'Clicks on every beat.' }),
    ).toBeInTheDocument();
    expect(screen.getByText('Clicks on every beat.')).toBeVisible();
  });

  it('⛔ says a hint it has no room to draw, and shows it to the pointer', () => {
    // ▶ The scale lock's explanation was a `title` on a span round the switch:
    // a tooltip for the mouse, and nothing at all for a screen reader.
    render(
      <Toggle
        label="Lock to key"
        hint="Every note lands in the scale."
        checked={false}
        onChange={vi.fn()}
      />,
    );
    const toggle = screen.getByRole('switch', {
      name: 'Lock to key',
      description: 'Every note lands in the scale.',
    });
    expect(toggle.closest('label')).toHaveAttribute('title', 'Every note lands in the scale.');
  });

  it('says both, the line it draws first', () => {
    render(
      <Toggle
        label="Lock to key"
        description="Drawn."
        hint="Not drawn."
        checked={false}
        onChange={vi.fn()}
      />,
    );
    expect(screen.getByRole('switch')).toHaveAccessibleDescription('Drawn. Not drawn.');
  });

  it('describes nothing it was not given', () => {
    render(<Toggle label="Metronome" checked={false} onChange={vi.fn()} />);
    expect(screen.getByRole('switch')).not.toHaveAttribute('aria-describedby');
  });
});

/**
 * ⛔ **A captioned knob shows its value while it is turned — by any hand.**
 *
 * ▶ Freally Flipcopy's caption shows the knob's name at rest and its value
 * while it turns, and "turns" meant only a pointer drag: a producer tabbing to
 * a strip's Pan and pressing the arrows, or rolling the wheel over its Low,
 * read "Pan" / "Low" the whole time and never the value (DoD review,
 * 2026-10-09). The pan readout had always shown L25 / C / R50 before.
 */
describe('the caption', () => {
  function Low({ value, onChange }: { value: number; onChange: (value: number) => void }) {
    return (
      <Knob
        label="Low"
        caption="Low"
        value={value}
        min={-12}
        max={12}
        defaultValue={0}
        step={0.1}
        format={(at) => `${at.toFixed(1)} dB`}
        onChange={onChange}
        testId="low"
      />
    );
  }

  it('names the knob at rest', () => {
    render(<Low value={0} onChange={vi.fn()} />);
    expect(screen.getByTestId('low')).toHaveAccessibleDescription('Low');
  });

  it('⛔ shows the value when the keyboard turns it, then the name again', () => {
    vi.useFakeTimers();
    try {
      const onChange = vi.fn();
      const { rerender } = render(<Low value={0} onChange={onChange} />);
      const knob = screen.getByTestId('low');
      fireEvent.keyDown(knob, { key: 'ArrowUp' });
      expect(onChange).toHaveBeenLastCalledWith(0.1);
      rerender(<Low value={0.1} onChange={onChange} />);
      expect(knob).toHaveAccessibleDescription('0.1 dB');
      act(() => {
        vi.advanceTimersByTime(500);
      });
      expect(knob).toHaveAccessibleDescription('0.1 dB');
      act(() => {
        vi.advanceTimersByTime(1000);
      });
      expect(knob).toHaveAccessibleDescription('Low');
    } finally {
      vi.useRealTimers();
    }
  });

  it('⛔ shows the value when the wheel turns it', () => {
    vi.useFakeTimers();
    try {
      const onChange = vi.fn();
      render(<Low value={0} onChange={onChange} />);
      const knob = screen.getByTestId('low');
      fireEvent.wheel(knob, { deltaY: -100 });
      expect(onChange).toHaveBeenLastCalledWith(0.1);
      expect(knob).toHaveAccessibleDescription('0.0 dB');
    } finally {
      vi.useRealTimers();
    }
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

  it('is described by its description, so a screen reader reads it with the choice', () => {
    // ⛔ The Speed and Reduced motion rows explain themselves only through this.
    render(
      <Selector
        label="Speed"
        description="How fast the title turns."
        value="normal"
        options={[
          { value: 'normal', label: 'Normal' },
          { value: 'quick', label: 'Quick' },
        ]}
        onChange={() => undefined}
        testId="selector"
      />,
    );
    expect(screen.getByTestId('selector')).toHaveAccessibleDescription('How fast the title turns.');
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

  it('⛔ commits on the step it was given, not whatever was typed', () => {
    // ⛔ `step` reached only the HTML attribute, so the audio editor's slip
    // field — a whole number of FRAMES — committed `7.6` to a Rust `u64`.
    const onChange = vi.fn();
    render(
      <NumberField
        label="Slip"
        value={0}
        min={0}
        max={1000}
        step={1}
        onChange={onChange}
        testId="n"
      />,
    );
    const field = screen.getByTestId('n');
    fireEvent.change(field, { target: { value: '7.6' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    expect(onChange).toHaveBeenLastCalledWith(8);
  });

  it('⚠ lands a decimal step on its own grid, with no floating-point dust', () => {
    // ⚠ −24 + 208 × 0.1 is −3.1999999999999993 in binary. A clip gain that
    // reads back like that is a clip gain nobody typed.
    const onChange = vi.fn();
    render(
      <NumberField
        label="Gain"
        value={0}
        min={-24}
        max={24}
        step={0.1}
        onChange={onChange}
        testId="n"
      />,
    );
    const field = screen.getByTestId('n');
    fireEvent.change(field, { target: { value: '-3.26' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    expect(onChange).toHaveBeenLastCalledWith(-3.3);
  });

  it('⛔ shows the real value again when the commit is refused', async () => {
    // ⛔ The field used to keep showing what was typed after the backend said
    // no — the value never changed, so nothing ever put the real one back.
    const onChange = vi.fn(() => Promise.resolve());
    render(
      <NumberField label="Tempo" value={120} min={20} max={300} onChange={onChange} testId="n" />,
    );
    const field = screen.getByTestId('n');
    fireEvent.change(field, { target: { value: '200' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    expect(onChange).toHaveBeenCalledWith(200);
    await waitFor(() => {
      expect(field).toHaveValue(120);
    });
  });
});

/**
 * ⛔⛔ **A TYPED VALUE IS IN THE UNITS THE READOUT SHOWS** — CRB6.
 *
 * ▶ A device knob's value is TRAVEL, 0…1, and the typed editor committed what
 * was typed straight into it — so a producer typing `6` for +6 dB got the top of
 * the range, clamped, every time. ⚠ The mixer's pan is −1…+1 and reads `R50`,
 * so typing `50` gave R100.
 */
describe('the typed value, in the units the readout shows', () => {
  /** A travel-valued knob over a −24…+12 dB law — the shape `ParamKnob` draws. */
  const DECIBELS = {
    toTyped: (travel: number) => -24 + travel * 36,
    fromTyped: (db: number) => (db + 24) / 36,
  };

  function travelKnob(onChange: (value: number) => void) {
    return render(
      <Knob
        label="Gain"
        value={0.5}
        min={0}
        max={1}
        defaultValue={0.5}
        step={0.01}
        format={(travel) => `${DECIBELS.toTyped(travel).toFixed(1)} dB`}
        typed={DECIBELS}
        onChange={onChange}
        testId="db"
      />,
    );
  }

  it("⛔ opens showing the readout's number, not the travel", () => {
    travelKnob(vi.fn());
    fireEvent.contextMenu(screen.getByTestId('db'));
    expect(screen.getByRole('textbox')).toHaveValue('-6');
  });

  it('⛔ reads a typed 6 as +6 dB, not as the whole travel', () => {
    const onChange = vi.fn();
    travelKnob(onChange);
    fireEvent.contextMenu(screen.getByTestId('db'));
    const field = screen.getByRole('textbox');
    fireEvent.change(field, { target: { value: '6' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    expect(onChange).toHaveBeenCalledTimes(1);
    expect(onChange.mock.calls[0]?.[0]).toBeCloseTo(30 / 36, 10);
  });

  it('⚠ still clamps to the range, after converting', () => {
    const onChange = vi.fn();
    travelKnob(onChange);
    fireEvent.contextMenu(screen.getByTestId('db'));
    const field = screen.getByRole('textbox');
    fireEvent.change(field, { target: { value: '400' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    expect(onChange).toHaveBeenLastCalledWith(1);
  });
});

/**
 * ⛔ **The typed editor hands the keyboard back.** It took focus to be typed
 * into, and closing it with a key dropped focus on `<body>` — a keyboard user's
 * next arrow press moved nothing, and their place in the rack was gone.
 */
describe('the typed editor gives the keyboard back', () => {
  for (const key of ['Enter', 'Escape'] as const) {
    it(`⛔ returns focus to the control after ${key}`, () => {
      render(
        <Knob
          label="Cutoff"
          value={50}
          min={0}
          max={100}
          defaultValue={20}
          step={1}
          format={(value) => `${value.toFixed(0)} Hz`}
          onChange={vi.fn()}
          testId="control"
        />,
      );
      const knob = screen.getByTestId('control');
      act(() => {
        knob.focus();
      });
      fireEvent.contextMenu(knob);
      const field = screen.getByRole('textbox');
      act(() => {
        field.focus();
      });
      fireEvent.change(field, { target: { value: '75' } });
      fireEvent.keyDown(field, { key });
      expect(screen.queryByRole('textbox')).not.toBeInTheDocument();
      expect(document.activeElement).toBe(knob);
    });
  }

  it('⚠ leaves focus where the producer clicked when it commits on blur', () => {
    render(
      <>
        <Knob
          label="Cutoff"
          value={50}
          min={0}
          max={100}
          defaultValue={20}
          step={1}
          format={(value) => `${value.toFixed(0)} Hz`}
          onChange={vi.fn()}
          testId="control"
        />
        <button type="button">elsewhere</button>
      </>,
    );
    fireEvent.contextMenu(screen.getByTestId('control'));
    const field = screen.getByRole('textbox');
    act(() => {
      field.focus();
    });
    const elsewhere = screen.getByRole('button', { name: 'elsewhere' });
    act(() => {
      elsewhere.focus();
    });
    expect(document.activeElement).toBe(elsewhere);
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

  it('⛔ marks a held over on the top LED while the level falls', () => {
    // ▶ The peak LED went dark for any peak above +1.25 dBFS, so a +3 dBFS
    // over held for 1.5 s was marked by nothing — the one moment the marker is
    // for. ⚠ Under the producer's Reduce, `settle` steps to each level with no
    // clock to run, so the peak is held exactly where the over put it.
    usePreferences.setState({ motion: { speed: 'normal', reduce: 'reduce' } });
    try {
      const { rerender } = render(<Meter label="Master" level={3} testId="meter" />);
      rerender(<Meter label="Master" level={-20} testId="meter" />);
      const meter = screen.getByTestId('meter');
      const leds = [...meter.querySelectorAll('.wavelyne-meter-led')];
      expect(leds).toHaveLength(24);
      // −20 dBFS lights the bottom sixteen, up to the LED at −20 itself…
      expect(meter).toHaveAttribute('data-lit', '16');
      expect(leds[15]).toHaveAttribute('data-lit', 'true');
      expect(leds[16]).toHaveAttribute('data-lit', 'false');
      // …and the +3 peak is held on the top one.
      expect(leds[23]).toHaveAttribute('data-lit', 'true');
    } finally {
      usePreferences.setState({ motion: DEFAULTS.motion });
    }
  });
});

/**
 * ⛔ **The fader's printed scale says where each level is.**
 *
 * The track is the Freally playbook's render (`hardware/art.ts`), with +6, 0,
 * −10 … −60 and −∞ printed on it. ⚠ The history this replaces: a hand-drawn
 * scale whose unity mark sat at the literal `0.94` and matched nothing, so no
 * fader in the mixer drew one — and then at the nearest tick, ~1.2 dB out on a
 * −60…+12 law. ⛔ *A mark that claims to say where unity is has to be where
 * unity is*: so every printed mark is held here to the mixer's own law, and
 * the cap is held to the mark it sits on.
 */
describe('the fader scale', () => {
  const { travel, marks, minDb, maxDb, track } = FADER;
  /** Where the mixer's law puts `db` on the render's travel, in its pixels. */
  const yOf = (db: number) =>
    travel.bottom -
    ((db - MIN_FADER_DB) / (MAX_FADER_DB - MIN_FADER_DB)) * (travel.bottom - travel.top);

  it("⛔ is printed for the mixer's law: −96 … +6 dB", () => {
    expect(minDb).toBe(MIN_FADER_DB);
    expect(maxDb).toBe(MAX_FADER_DB);
  });

  it.each(marks.filter((mark) => mark.db !== null))(
    '⛔ prints $db dB where the law puts it',
    ({ db, y }) => {
      expect(y).toBeCloseTo(yOf(db ?? 0), 1);
    },
  );

  it('⚠ prints −∞ at the bottom of the travel', () => {
    expect(marks.find((mark) => mark.db === null)?.y).toBe(travel.bottom);
  });

  it('⛔ sets the cap on the printed unity mark at 0 dB, and on its ends at the ends', () => {
    const top = (db: number) => {
      cleanup();
      render(
        <Fader
          label="Volume"
          value={db}
          min={MIN_FADER_DB}
          max={MAX_FADER_DB}
          defaultValue={0}
          step={0.1}
          format={(value) => `${value.toFixed(1)} dB`}
          onChange={() => undefined}
          testId="scale"
        />,
      );
      const cap = screen.getByTestId('scale').querySelector<HTMLElement>('.wavelyne-fader-cap');
      // the cap's centre, in the track render's pixels
      return (parseFloat(cap?.style.insetBlockStart ?? 'NaN') / 100) * track.h + FADER.cap.h / 2;
    };
    expect(top(0)).toBeCloseTo(FADER.unity, 1);
    expect(top(MAX_FADER_DB)).toBeCloseTo(travel.top, 1);
    expect(top(MIN_FADER_DB)).toBeCloseTo(travel.bottom, 1);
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

  it('⛔ carries on from the detent when it lets go, rather than jumping', () => {
    // ⛔ The released value was worked out from the GRAB, so every pixel the
    // detent had swallowed arrived at once: −12…+12 over 200 px is 0.12 a
    // pixel, and one pixel past the resistance jumped the knob from 0 to +1.76.
    const onChange = vi.fn();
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
    // Crosses zero at 190 and sticks there…
    fireEvent.pointerMove(knob, { clientY: 190, pointerId: 1 });
    expect(onChange).toHaveBeenLastCalledWith(0);
    // …and one pixel past the twelve of resistance is one pixel's worth.
    fireEvent.pointerMove(knob, { clientY: 177, pointerId: 1 });
    expect(onChange.mock.calls.at(-1)?.[0]).toBeCloseTo(0.12, 5);
  });

  it('⚠ does not stick again the moment it has let go', () => {
    // ⚠ The failure a naive rebase has: released exactly AT the detent, the
    // next pixel reads as "leaving the centre" and it catches again, for ever.
    const onChange = vi.fn();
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
    fireEvent.pointerMove(knob, { clientY: 190, pointerId: 1 });
    fireEvent.pointerMove(knob, { clientY: 178, pointerId: 1 });
    fireEvent.pointerMove(knob, { clientY: 177, pointerId: 1 });
    expect(onChange.mock.calls.at(-1)?.[0]).toBeCloseTo(0.12, 5);
  });
});

/**
 * ⛔ **The wheel, on a listener that can actually say no.** React attaches
 * `wheel` as a PASSIVE listener at the root, so `preventDefault` there is
 * ignored — a producer turning a knob in the device rack scrolled the rack
 * under it. ⚠ And Chromium delivers `Shift`+wheel as `deltaX` with `deltaY` 0,
 * so fine mode was not merely scrolling: it was the ONLY thing that happened.
 */
describe('the wheel', () => {
  function knob(onChange: (value: number) => void) {
    render(
      <Knob
        label="Attack"
        value={0}
        min={-12}
        max={12}
        defaultValue={0}
        step={0.1}
        format={(value) => `${value.toFixed(1)} dB`}
        onChange={onChange}
        testId="wheel"
      />,
    );
    return screen.getByTestId('wheel');
  }

  it('⛔ stops the page scrolling when it turns the control', () => {
    const onChange = vi.fn();
    const element = knob(onChange);
    const event = createEvent.wheel(element, { deltaY: -100, cancelable: true });
    fireEvent(element, event);
    expect(onChange).toHaveBeenLastCalledWith(0.1);
    expect(event.defaultPrevented).toBe(true);
  });

  it('⛔ reads Shift+wheel, which arrives as deltaX, as a fine step', () => {
    const onChange = vi.fn();
    const element = knob(onChange);
    const event = createEvent.wheel(element, {
      deltaX: -100,
      deltaY: 0,
      shiftKey: true,
      cancelable: true,
    });
    fireEvent(element, event);
    expect(onChange).toHaveBeenLastCalledWith(0.025);
    expect(event.defaultPrevented).toBe(true);
  });

  it('⚠ lets a plain sideways scroll through to the page', () => {
    const onChange = vi.fn();
    const element = knob(onChange);
    const event = createEvent.wheel(element, { deltaX: -100, deltaY: 0, cancelable: true });
    fireEvent(element, event);
    expect(onChange).not.toHaveBeenCalled();
    expect(event.defaultPrevented).toBe(false);
  });

  it('⛔ listens on the control itself, and not passively', () => {
    const listen = vi.spyOn(EventTarget.prototype, 'addEventListener');
    const element = knob(vi.fn());
    const wheel = listen.mock.calls.filter(
      (call, index) => call[0] === 'wheel' && listen.mock.contexts[index] === element,
    );
    listen.mockRestore();
    expect(wheel).toHaveLength(1);
    expect(wheel[0]?.[2]).toMatchObject({ passive: false });
  });
});

/**
 * ⛔ **The reflow hold is released however the drag ends** — CRB11.
 *
 * ▶ `holdReflow('control')` was released on `pointerup` and `pointercancel`
 * only. A control unmounted mid-drag — a device removed by a peer, a panel
 * closed by a shortcut — or one whose capture was taken away never released
 * it, and `uiScale` deferred every rescale of the window for the rest of the
 * session.
 */
describe('the reflow hold', () => {
  function control(testId: string) {
    return (
      <Knob
        label={testId}
        value={50}
        min={0}
        max={100}
        defaultValue={20}
        step={1}
        format={(value) => `${value.toFixed(0)}`}
        onChange={vi.fn()}
        testId={testId}
      />
    );
  }

  it('⛔ is released when the control unmounts mid-drag', () => {
    const { unmount } = render(control('a'));
    fireEvent.pointerDown(screen.getByTestId('a'), { button: 0, clientY: 200, pointerId: 1 });
    expect(document.body.getAttribute('data-dragging')).toBe('control');
    unmount();
    expect(document.body.hasAttribute('data-dragging')).toBe(false);
  });

  it('⛔ is released when the pointer capture is lost', () => {
    render(control('a'));
    const element = screen.getByTestId('a');
    fireEvent.pointerDown(element, { button: 0, clientY: 200, pointerId: 1 });
    fireEvent.lostPointerCapture(element, { pointerId: 1 });
    expect(document.body.hasAttribute('data-dragging')).toBe(false);
  });

  it("⛔ is not released by a pointer-up the control never started — that is another drag's hold", () => {
    // ⚠ The hold is COUNTED. A release with no grab behind it — the up after an
    // Alt-click reset, or the `lostpointercapture` a real browser fires right
    // after `pointerup` — took one away from a drag still in progress.
    render(
      <>
        {control('a')}
        {control('b')}
      </>,
    );
    fireEvent.pointerDown(screen.getByTestId('a'), { button: 0, clientY: 200, pointerId: 1 });
    fireEvent.pointerUp(screen.getByTestId('b'), { pointerId: 2 });
    expect(document.body.getAttribute('data-dragging')).toBe('control');
    fireEvent.pointerUp(screen.getByTestId('a'), { pointerId: 1 });
    expect(document.body.hasAttribute('data-dragging')).toBe(false);
  });
});

/**
 * ⛔⛔ **A FIGURE READS LEFT TO RIGHT IN EVERY LANGUAGE** — the owner's Arabic finding
 * (2026-11-14): every knob read −18 as *"18−"*. A minus sign takes the direction of the text
 * around it, so a right-to-left page drew it on the far side of the digits. `figure.ts` says
 * how each readout is isolated; this holds the shared controls and their stylesheet to it.
 */
describe('a figure reads left to right in every language', () => {
  it('isolates the knob’s figure, and leaves its caption the page’s way round', () => {
    vi.useFakeTimers();
    try {
      const props = {
        label: 'Gain',
        value: -18,
        min: -24,
        max: 12,
        defaultValue: 0,
        step: 0.1,
        format: (at: number) => `${at.toFixed(1)} dB`,
        onChange: vi.fn(),
        testId: 'gain',
      } as const;
      const { container, rerender } = render(<Knob {...props} />);
      const readout = () => container.querySelector('.wavelyne-knob-readout');
      expect(readout()?.textContent).toBe('-18.0 dB');
      expect(readout()?.getAttribute('dir')).toBe('ltr');
      rerender(<Knob {...props} caption="Gain" />);
      expect(readout()?.textContent).toBe('Gain');
      expect(readout()?.hasAttribute('dir')).toBe(false);
      // ⚠ A knob over a selector reads a word too, and keeps the page's direction.
      rerender(<Knob {...props} format={() => 'Glocke'} words />);
      expect(readout()?.textContent).toBe('Glocke');
      expect(readout()?.hasAttribute('dir')).toBe(false);
    } finally {
      vi.useRealTimers();
    }
  });

  it('isolates the fader’s figure and every typed figure', () => {
    const { container } = render(
      <>
        <Fader
          label="Volume"
          value={-18}
          min={-60}
          max={6}
          defaultValue={0}
          step={0.1}
          format={(at) => `${at.toFixed(1)} dB`}
          onChange={vi.fn()}
          testId="fader"
        />
        <NumberField label="Offset" value={-18} min={-24} max={24} onChange={vi.fn()} testId="n" />
      </>,
    );
    expect(container.querySelector('.wavelyne-fader-readout')?.getAttribute('dir')).toBe('ltr');
    expect(screen.getByTestId('n').getAttribute('dir')).toBe('ltr');
  });

  it('isolates every readout’s class in the stylesheet, for a readout drawn anywhere', () => {
    const css = stripComments(readFileSync(join(__dirname, '../../styles/controls.css'), 'utf8'));
    const rule = /([^{}]+)\{([^}]*direction:\s*ltr;[^}]*)\}/g;
    const isolated = new Set<string>();
    for (const [, selectors = '', body = ''] of css.matchAll(rule)) {
      if (!/unicode-bidi:\s*isolate/.test(body)) continue;
      for (const selector of selectors.split(',')) isolated.add(selector.trim());
    }
    for (const selector of [
      ".wavelyne-knob-readout:not([data-caption='true']):not([data-words='true'])",
      '.wavelyne-fader-readout',
      '.wavelyne-face-figure',
      '.wavelyne-typed-value',
      '.wavelyne-number',
      '.wavelyne-kit-number',
    ]) {
      expect([...isolated], selector).toContain(selector);
    }
  });

  it('wraps a figure for a translated sentence in a left-to-right isolate', () => {
    expect(ltr('-18.0')).toBe('⁦-18.0⁩');
    expect(ltr(440)).toBe('⁦440⁩');
  });
});
