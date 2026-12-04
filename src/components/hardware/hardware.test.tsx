import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { Toggle } from '../controls/Toggle';

import { art, BUTTON, FRAME_MS, rowPosition, share, SLIDER, TOGGLE, toggleFrame } from './art';
import { HardButton, HardToggle } from './HardButton';
import { Range } from './Range';

/**
 * ⛔ **Freally Flipcopy's hardware, in Wavelyne** (owner, 2026-10-06: the same
 * Blender-rendered controls in every Freally app). Ported from Flipcopy's
 * `button.test.tsx` and `hardware.test.tsx`: each control stays the native
 * thing underneath — its role, its keys, its value — drawn with the renders.
 */

/** Under reduced motion or not, as the OS says. */
function motion(reduced: boolean) {
  window.matchMedia = (query: string) => ({
    matches: reduced && query.includes('prefers-reduced-motion'),
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
    addListener: () => {},
    removeListener: () => {},
    onchange: null,
    dispatchEvent: () => false,
  });
}

const frame = () => screen.getByTestId('key').getAttribute('data-frame');

describe('the command key', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    motion(false);
  });
  afterEach(() => {
    cleanup();
    vi.useRealTimers();
  });

  it('is a real button: it clicks and takes the keyboard', () => {
    const onClick = vi.fn();
    render(
      <HardButton data-testid="key" onClick={onClick}>
        Send
      </HardButton>,
    );
    const key = screen.getByRole('button', { name: 'Send' });
    fireEvent.click(key);
    expect(onClick).toHaveBeenCalledTimes(1);
    expect(key.tagName).toBe('BUTTON');
    expect(key.getAttribute('type')).toBe('button');
  });

  it('⛔ is one key: one class, whatever a caller would add', () => {
    // every key is drawn `--hard-key-w` wide (`e2e/hardware-keys.spec.ts`)
    render(<HardButton data-testid="key">Send</HardButton>);
    expect(screen.getByTestId('key').className).toBe('wavelyne-hard-button');
  });

  it("keeps a caller's own test id and attributes", () => {
    render(
      <HardButton data-testid="theirs" aria-pressed title="Hint">
        Radar
      </HardButton>,
    );
    const key = screen.getByTestId('theirs');
    expect(key.getAttribute('aria-pressed')).toBe('true');
    expect(key.getAttribute('title')).toBe('Hint');
  });

  it('wears the rendered key, three slices of one atlas', () => {
    const { container } = render(<HardButton data-testid="key">Send</HardButton>);
    const slices = container.querySelectorAll<HTMLElement>('.wavelyne-hard-button-face > span');
    expect(slices).toHaveLength(3);
    for (const slice of slices) expect(slice.style.backgroundImage).toBe(art(BUTTON.atlas));
    expect(container.querySelector('.wavelyne-hard-button-face')?.getAttribute('aria-hidden')).toBe(
      'true',
    );
  });

  it('plays the cap down with its bloom, holds, and plays it back', () => {
    render(<HardButton data-testid="key">Send</HardButton>);
    const key = screen.getByTestId('key');
    fireEvent.pointerEnter(key);
    expect(frame()).toBe('hover');
    fireEvent.pointerDown(key, { button: 0 });
    act(() => {
      vi.advanceTimersByTime(FRAME_MS * 3);
    });
    expect(frame()).toBe('press2');
    fireEvent.pointerUp(key);
    act(() => {
      vi.advanceTimersByTime(FRAME_MS);
    });
    expect(frame()).toBe('press4');
    act(() => {
      vi.advanceTimersByTime(FRAME_MS * 3);
    });
    expect(frame()).toBe('hover');
  });

  it('lets go when the pointer leaves held, or the press is cancelled', () => {
    render(<HardButton data-testid="key">Stop</HardButton>);
    const key = screen.getByTestId('key');
    fireEvent.pointerDown(key, { button: 0 });
    fireEvent.pointerLeave(key);
    act(() => {
      vi.advanceTimersByTime(FRAME_MS * 8);
    });
    expect(key.getAttribute('data-held')).toBe('false');
    expect(frame()).toBe('rest');
    fireEvent.pointerDown(key, { button: 0 });
    fireEvent.pointerCancel(key);
    act(() => {
      vi.advanceTimersByTime(FRAME_MS * 8);
    });
    expect(key.getAttribute('data-held')).toBe('false');
  });

  it('⛔ lets go when it loses the keyboard while held', () => {
    // ▶ Enter fires the click on key-DOWN. A click that moves focus — the crash
    // notice's *Open folder* hands it to Explorer, a dialog focuses its first
    // control — sends the key-up somewhere else, and the key stayed drawn
    // pressed, cap down and bloom lit, until a pointer happened to cross it.
    render(<HardButton data-testid="key">Open folder</HardButton>);
    const key = screen.getByTestId('key');
    fireEvent.keyDown(key, { key: 'Enter' });
    expect(key.getAttribute('data-held')).toBe('true');
    fireEvent.blur(key);
    act(() => {
      vi.advanceTimersByTime(FRAME_MS * 8);
    });
    expect(key.getAttribute('data-held')).toBe('false');
    expect(frame()).toBe('rest');
  });

  it('⛔ lets go when the window loses focus while held', () => {
    // ⚠ Space held and another application raised, or a press whose key never
    // took focus at all — WebKit does not focus a button it clicks.
    render(<HardButton data-testid="key">Send</HardButton>);
    const key = screen.getByTestId('key');
    fireEvent.pointerDown(key, { button: 0 });
    expect(key.getAttribute('data-held')).toBe('true');
    fireEvent.blur(window);
    act(() => {
      vi.advanceTimersByTime(FRAME_MS * 8);
    });
    expect(key.getAttribute('data-held')).toBe('false');
  });

  it("still calls a caller's own blur handler", () => {
    const onBlur = vi.fn();
    render(
      <HardButton data-testid="key" onBlur={onBlur}>
        Send
      </HardButton>,
    );
    fireEvent.blur(screen.getByTestId('key'));
    expect(onBlur).toHaveBeenCalledTimes(1);
  });

  it('under reduced motion keeps the press without the bloom', () => {
    motion(true);
    render(<HardButton data-testid="key">Send</HardButton>);
    const key = screen.getByTestId('key');
    fireEvent.pointerDown(key, { button: 0 });
    act(() => {
      vi.advanceTimersByTime(FRAME_MS * 6);
    });
    expect(frame()).toBe('rest');
    expect(key.getAttribute('data-held')).toBe('true');
    fireEvent.pointerUp(key);
    expect(key.getAttribute('data-held')).toBe('false');
  });

  it("reads the render's frames: one column, rest first", () => {
    expect(BUTTON.frames[0]).toBe('rest');
    expect(BUTTON.frames).toHaveLength(8);
    expect(rowPosition(0)).toBe('0%');
    expect(rowPosition(BUTTON.frames.length - 1)).toBe('100%');
  });
});

describe('the toggle key', () => {
  afterEach(() => cleanup());

  it('shows off, on and each pressed, and says its state and its name', () => {
    expect(TOGGLE.frames[toggleFrame(false, false)]).toBe('off');
    expect(TOGGLE.frames[toggleFrame(true, true)]).toBe('onPressed');
    render(
      <HardToggle data-testid="key" on label="Solo Bassline" data-role="solo">
        S
      </HardToggle>,
    );
    const key = screen.getByRole('button', { name: 'Solo Bassline' });
    expect(key.getAttribute('aria-pressed')).toBe('true');
    expect(key.getAttribute('data-role')).toBe('solo');
    expect(key.style.backgroundImage).toBe(art(TOGGLE.atlas));
    fireEvent.pointerDown(key);
    expect(TOGGLE.frames[Number(key.getAttribute('data-frame'))]).toBe('onPressed');
    fireEvent.pointerUp(key);
    expect(TOGGLE.frames[Number(key.getAttribute('data-frame'))]).toBe('on');
  });

  it('⛔ disabled, a press shows nothing and reaches no handler (TASK-430A)', () => {
    // owner, 2026-11-04: "when a button is disabled, you should not be able to click it whatsoever"
    const handler = vi.fn();
    render(
      <HardToggle
        data-testid="key"
        on={false}
        label="Solo Bassline"
        disabled
        onPointerDown={handler}
        onPointerUp={handler}
        onClick={handler}
      >
        S
      </HardToggle>,
    );
    const key = screen.getByRole('button', { name: 'Solo Bassline' });
    fireEvent.pointerDown(key);
    expect(TOGGLE.frames[Number(key.getAttribute('data-frame'))]).toBe('off');
    fireEvent.pointerUp(key);
    fireEvent.click(key);
    expect(handler).not.toHaveBeenCalled();
  });
});

describe('a disabled command key (TASK-430A)', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    motion(false);
  });
  afterEach(() => {
    cleanup();
    vi.useRealTimers();
  });

  it('⛔ shows no hover, no press and no bloom, and reaches no handler', () => {
    const handler = vi.fn();
    render(
      <HardButton
        data-testid="key"
        disabled
        onPointerEnter={handler}
        onPointerDown={handler}
        onPointerUp={handler}
        onClick={handler}
      >
        Export
      </HardButton>,
    );
    const key = screen.getByTestId('key');
    fireEvent.pointerEnter(key);
    expect(frame()).toBe('rest');
    fireEvent.pointerDown(key, { button: 0 });
    act(() => {
      vi.advanceTimersByTime(FRAME_MS * 10);
    });
    expect(frame()).toBe('rest');
    expect(key.getAttribute('data-held')).toBe('false');
    fireEvent.pointerUp(key);
    fireEvent.click(key);
    expect(handler).not.toHaveBeenCalled();
  });

  it('⛔ a key disabled while hovered or held goes back to rest', () => {
    const { rerender } = render(<HardButton data-testid="key">Export</HardButton>);
    const key = screen.getByTestId('key');
    fireEvent.pointerEnter(key);
    fireEvent.pointerDown(key, { button: 0 });
    act(() => {
      vi.advanceTimersByTime(FRAME_MS * 10);
    });
    expect(frame()).not.toBe('rest');
    rerender(
      <HardButton data-testid="key" disabled>
        Export
      </HardButton>,
    );
    expect(frame()).toBe('rest');
    expect(key.getAttribute('data-held')).toBe('false');
  });
});

describe('the slider', () => {
  afterEach(() => cleanup());

  it('lights its groove up to the value, as a share of its range', () => {
    expect(share(-60, -60, 0)).toBe(0);
    expect(share(-15, -60, 0)).toBe(0.75);
    expect(share(0, -60, 0)).toBe(1);
    // out of range, or no range at all, never past the ends
    expect(share(9, 0, 4)).toBe(1);
    expect(share(-1, 0, 4)).toBe(0);
    expect(share(3, 3, 3)).toBe(0);
    expect(share(Number.NaN, 0, 4)).toBe(0);
  });

  it('is still the native range input, wearing the rendered thumb', () => {
    const change = vi.fn();
    render(<Range aria-label="Level" min={-60} max={0} value={-15} onChange={change} />);
    const slider = screen.getByRole('slider', { name: 'Level' });
    expect(slider.getAttribute('type')).toBe('range');
    expect(slider.className).toBe('wavelyne-hard-range');
    expect(slider.style.getPropertyValue('--range-ratio')).toBe('0.75');
    expect(slider.style.getPropertyValue('--range-thumb')).toBe(art(SLIDER.thumb.file));
    fireEvent.change(slider, { target: { value: '-30' } });
    expect(change).toHaveBeenCalled();
  });
});

describe('the on/off switch', () => {
  afterEach(() => cleanup());

  /** The word the switch shows (both are laid, so it is as wide as the longer). */
  const shown = () =>
    document.querySelector('.wavelyne-toggle-word[data-shown="true"]')?.textContent;

  it('is a switch said by its label, and shows the word for its state', () => {
    const change = vi.fn();
    const { rerender } = render(
      <Toggle label="Interface sounds" checked={false} onChange={change} testId="s" />,
    );
    const toggle = screen.getByRole('switch', { name: 'Interface sounds' });
    expect(toggle.getAttribute('aria-checked')).toBe('false');
    expect(shown()).toBe('Off');
    fireEvent.click(toggle);
    expect(change).toHaveBeenCalledWith(true);
    rerender(<Toggle label="Interface sounds" checked onChange={change} testId="s" />);
    expect(screen.getByRole('switch').getAttribute('aria-checked')).toBe('true');
    expect(shown()).toBe('On');
  });

  it('keeps one width whichever word it says: both are laid, one is shown', () => {
    const { container } = render(<Toggle label="x" checked={false} onChange={() => undefined} />);
    const words = [...container.querySelectorAll('.wavelyne-toggle-word')];
    expect(words.map((w) => w.getAttribute('data-shown'))).toEqual(['false', 'true']);
    // the drawing is said by the button alone
    expect(container.querySelector('.wavelyne-toggle-body')?.getAttribute('aria-hidden')).toBe(
      'true',
    );
  });
});
