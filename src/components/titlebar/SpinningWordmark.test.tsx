/**
 * ⛔⛔ **THE TITLEBAR'S NAME TURNS SIXTY TIMES A SECOND** — TASK-679D (the owner, 2026-11-16:
 * *"60 fps everywhere"*). The turn is said in steps through `Element.animate`, and the
 * stylesheet's own turn stands down while it is; at the display's rate, under reduced motion,
 * and where a page cannot animate that way, the stylesheet's runs as it always did.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { DEFAULTS, usePreferences } from '../../state/preferences';
import { SpinningWordmark } from './SpinningWordmark';
import { millisecondsOf } from './wordmarkTurn';

const SHELL = readFileSync(join(process.cwd(), 'src', 'styles', 'shell.css'), 'utf8');

/** What `Element.animate` was asked, and the animation it answered. */
const animate = vi.fn();
const cancel = vi.fn();

function turnOf(): HTMLElement {
  const mark = screen.getByTestId('spinning-wordmark');
  const turn = mark.querySelector<HTMLElement>('.wavelyne-wordmark__spin');
  if (turn === null) throw new Error('the wordmark has no turning part');
  return turn;
}

beforeEach(() => {
  usePreferences.setState({ motion: DEFAULTS.motion, frameRate: DEFAULTS.frameRate });
  animate.mockReset();
  cancel.mockReset();
  animate.mockImplementation(() => ({ cancel }));
  // ⚠ jsdom has no `Element.animate`: the page's own is stood in for.
  Object.defineProperty(HTMLElement.prototype, 'animate', {
    configurable: true,
    writable: true,
    value: animate,
  });
  // ⚠ And it neither loads the stylesheets nor hands a custom property down the tree, as a
  // browser does: the token as `tokens.css` sets it on the root, answered for every element.
  document.documentElement.style.setProperty('--duration-wordmark', '7000ms');
  const real = window.getComputedStyle.bind(window);
  vi.spyOn(window, 'getComputedStyle').mockImplementation((element, pseudo) => {
    const style = real(element, pseudo);
    return new Proxy(style, {
      get(target, key) {
        if (key !== 'getPropertyValue') return Reflect.get(target, key) as unknown;
        return (name: string) =>
          name.startsWith('--')
            ? document.documentElement.style.getPropertyValue(name)
            : target.getPropertyValue(name);
      },
    });
  });
});

afterEach(() => {
  Reflect.deleteProperty(HTMLElement.prototype, 'animate');
  document.documentElement.style.removeProperty('--duration-wordmark');
  vi.restoreAllMocks();
  usePreferences.setState({ motion: DEFAULTS.motion, frameRate: DEFAULTS.frameRate });
});

describe('⛔ the wordmark’s turn', () => {
  it('⛔ is said sixty steps a second, for ever, and the stylesheet’s turn is stood down', () => {
    render(<SpinningWordmark version="0.20.0" />);
    expect(animate).toHaveBeenCalledTimes(1);
    const [frames, timing] = animate.mock.calls[0] as [
      { offset: number; transform: string; easing: string }[],
      KeyframeAnimationOptions,
    ];
    expect(timing).toEqual({ duration: 7_000, iterations: Infinity });
    // ⚠ Never two steps closer than a sixtieth of a second: sixty a second, not the display's.
    const closest = Math.min(
      ...frames.slice(1).map((frame, at) => (frame.offset - (frames[at]?.offset ?? 0)) * 7_000),
    );
    expect(closest).toBeGreaterThan(1_000 / 60 - 0.01);
    expect(frames.length).toBeGreaterThan(250);
    expect(frames.every((frame) => frame.easing === 'steps(1, end)')).toBe(true);
    expect(turnOf().getAttribute('data-turn')).toBe('stepped');
  });

  it('⛔ and the stylesheet stands its own turn down for an element so marked', () => {
    expect(SHELL).toMatch(
      /\.wavelyne-wordmark__spin\[data-turn='stepped'\] \{\s*animation: none;\s*\}/,
    );
  });

  it('⛔ leaves the stylesheet’s turn alone at the display’s own rate', () => {
    usePreferences.setState({ frameRate: 'display' });
    render(<SpinningWordmark version="0.20.0" />);
    expect(animate).not.toHaveBeenCalled();
    expect(turnOf().hasAttribute('data-turn')).toBe(false);
  });

  it('⛔ turns nothing under reduced motion', () => {
    usePreferences.setState({ motion: { ...DEFAULTS.motion, reduce: 'reduce' } });
    render(<SpinningWordmark version="0.20.0" />);
    expect(animate).not.toHaveBeenCalled();
    expect(turnOf().hasAttribute('data-turn')).toBe(false);
  });

  it('takes the turn back when the frame rate is given to the display, and when it goes', () => {
    const view = render(<SpinningWordmark version="0.20.0" />);
    expect(cancel).not.toHaveBeenCalled();
    act(() => {
      usePreferences.setState({ frameRate: 'display' });
    });
    expect(cancel).toHaveBeenCalledTimes(1);
    expect(turnOf().hasAttribute('data-turn')).toBe(false);
    act(() => {
      usePreferences.setState({ frameRate: 'sixty' });
    });
    expect(animate).toHaveBeenCalledTimes(2);
    view.unmount();
    expect(cancel).toHaveBeenCalledTimes(2);
  });

  it('says the turn again at the Quick speed’s length', () => {
    render(<SpinningWordmark version="0.20.0" />);
    document.documentElement.style.setProperty('--duration-wordmark', '3500ms');
    act(() => {
      usePreferences.setState({ motion: { ...DEFAULTS.motion, speed: 'quick' } });
    });
    expect(animate).toHaveBeenCalledTimes(2);
    expect((animate.mock.calls[1] as [unknown, KeyframeAnimationOptions])[1]).toEqual({
      duration: 3_500,
      iterations: Infinity,
    });
  });

  it('⚠ leaves the stylesheet’s turn where the page cannot animate this way', () => {
    Reflect.deleteProperty(HTMLElement.prototype, 'animate');
    render(<SpinningWordmark version="0.20.0" />);
    expect(turnOf().hasAttribute('data-turn')).toBe(false);
  });

  it('reads a CSS time in milliseconds or seconds, and nothing else', () => {
    expect(millisecondsOf(' 7000ms')).toBe(7_000);
    expect(millisecondsOf('3.5s')).toBe(3_500);
    expect(millisecondsOf('0ms')).toBe(0);
    expect(millisecondsOf('')).toBe(0);
    expect(millisecondsOf('fast')).toBe(0);
  });
});
