/**
 * ⛔⛔ **THE TITLEBAR'S NAME STANDS STILL, FACING FRONT** — TASK-679O, the fleet's rule (the
 * owner, 2026-11-22: nothing moves while idle; *"The family's turning wordmark stands still,
 * facing front"*). It turned for as long as the app was open — in the stylesheet, and since
 * TASK-679D sixty steps a second through `Element.animate` — and with the status strip's mark it
 * was most of the idle window's cost. It keeps its depth: the ten layers of the extrusion, square
 * to the viewer, as reduced motion always held it.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { stripComments } from '../../styles/tokens.parse';
import { DEFAULTS, usePreferences } from '../../state/preferences';
import { SpinningWordmark } from './SpinningWordmark';

const SHELL = stripComments(
  readFileSync(join(process.cwd(), 'src', 'styles', 'shell.css'), 'utf8'),
);

/** What `Element.animate` was asked. */
const animate = vi.fn();

beforeEach(() => {
  usePreferences.setState({ motion: DEFAULTS.motion, frameRate: DEFAULTS.frameRate });
  animate.mockReset();
  animate.mockImplementation(() => ({ cancel: vi.fn() }));
  // ⚠ jsdom has no `Element.animate`: the page's own is stood in for.
  Object.defineProperty(HTMLElement.prototype, 'animate', {
    configurable: true,
    writable: true,
    value: animate,
  });
  // ⚠ jsdom neither loads the stylesheets nor hands a custom property down the tree: every
  // `--duration-*` a page could still carry is answered, so a turn said from one would be seen.
  const real = window.getComputedStyle.bind(window);
  vi.spyOn(window, 'getComputedStyle').mockImplementation((element, pseudo) => {
    const style = real(element, pseudo);
    return new Proxy(style, {
      get(target, key) {
        if (key !== 'getPropertyValue') return Reflect.get(target, key) as unknown;
        return (name: string) =>
          name.startsWith('--duration') ? '7000ms' : target.getPropertyValue(name);
      },
    });
  });
});

afterEach(() => {
  Reflect.deleteProperty(HTMLElement.prototype, 'animate');
  vi.restoreAllMocks();
  usePreferences.setState({ motion: DEFAULTS.motion, frameRate: DEFAULTS.frameRate });
});

describe('⛔⛔ the wordmark stands still', () => {
  it('⛔ asks for no animation, at either frame rate and either speed', () => {
    const view = render(<SpinningWordmark version="0.20.0" />);
    act(() => {
      usePreferences.setState({ frameRate: 'display' });
    });
    act(() => {
      usePreferences.setState({ motion: { ...DEFAULTS.motion, speed: 'quick' } });
    });
    act(() => {
      usePreferences.setState({ frameRate: 'sixty' });
    });
    expect(animate).not.toHaveBeenCalled();
    view.unmount();
  });

  it('⛔ and its stylesheet turns nothing', () => {
    expect(SHELL).not.toMatch(/@keyframes\s+wavelyne-wordmark/);
    const animated = [...SHELL.matchAll(/([^{}]*wavelyne-wordmark[^{}]*)\{([^}]*)\}/g)]
      .filter(([, , body]) => /(^|[;\s])animation(-name)?\s*:\s*(?!none\b)/.test(body ?? ''))
      .map(([, selector]) => (selector ?? '').trim());
    expect(animated).toEqual([]);
  });

  it('keeps its depth and its build: ten layers, the version in each, read once', () => {
    render(<SpinningWordmark version="0.20.0" />);
    const mark = screen.getByRole('img');
    expect(mark.getAttribute('aria-label')).toMatch(/^Freally Wavelyne v0\.20\.0/);
    const layers = mark.querySelectorAll('.wavelyne-wordmark__layer');
    expect(layers).toHaveLength(10);
    for (const layer of layers) {
      expect(layer.getAttribute('aria-hidden')).toBe('true');
      expect(layer.querySelector('.wavelyne-wordmark__version')).not.toBeNull();
    }
  });
});
