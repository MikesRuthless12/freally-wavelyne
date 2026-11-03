/**
 * ⛔⛔ **THE CENTRE: THE RACK DOCKED ABOVE THE ARRANGEMENT, AND EVERY WAY OF
 * REACHING IT LANDS HERE** — TASK-398B/C.
 *
 * ▶ From 2026-09-16 to 2026-11-02 the centre was a SWITCH (owner: *"ensure that
 * the patterns and the arrangement view replace each other"*): a radio pair in
 * the titlebar, `Mod+2` flipping it, `centreView` remembering it. ⛔ The owner's
 * newer word (2026-10-31): *"the pattern rack docks above the arrangement just
 * like FL Studio's"* — both show, the rack's toggle shows and hides it there,
 * and the timeline still has no hide. The switch is retired; these cases hold
 * the new truth through the same three doors: the chord, the toggle, and a
 * window of the rack's own.
 *
 * # ⛔ WHAT THIS FILE CAUGHT BEFORE, AND STILL DOES
 *
 * 1. ⛔ **The chord reaches what it names.** `Mod+2` once flipped a preference
 *    nothing read — listed in Settings, printed in the button's tooltip, and
 *    doing nothing. It is asserted by what it changes, not by `actionFor`.
 * 2. ⛔ **A rack out in its own window is never drawn twice**, and its chord
 *    reaches that window.
 */

import { act, fireEvent, renderHook } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { useShortcuts } from '../lib/useShortcuts';
import { IS_APPLE, SHORTCUTS } from '../lib/shortcuts';

import { dockPanel, popOutPanel, showPanel, togglePanel, useShownPanels } from './layout';
import { resetPanelsForTest, usePanels } from './panels';
import { DEFAULTS, PANEL_IDS, resetPreferencesForTest, usePreferences } from './preferences';

/** Every command the store asked for, in order. */
const asked: { name: string; args: Record<string, unknown> }[] = [];

vi.mock('../lib/backend', () => ({
  hasBackend: () => true,
  callBackend: vi.fn((name: string, args: Record<string, unknown> = {}) => {
    asked.push({ name, args });
    return Promise.resolve(undefined);
  }),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown> = {}) => {
    asked.push({ name, args });
    return Promise.resolve({ value: undefined, error: undefined });
  }),
}));

/**
 * The chord as the dispatcher sees it: this platform's primary modifier and the
 * physical `2` key.
 *
 * ⚠ **`code`, not `key`.** On a French AZERTY layout the unshifted `2` key
 * produces `é`, which is why `matchesChord` matches digits by `code` — and a
 * test that sent only `key` would be testing a keystroke France never makes.
 *
 * ⛔ **One modifier, not both.** `matchesChord` refuses a chord that carries
 * the OTHER primary modifier as well, so that a macOS `Ctrl+2` cannot fire a
 * `Cmd+2` binding. Setting both here fails for that reason and not the one
 * under test.
 */
function pressRackChord(): void {
  fireEvent.keyDown(document.body, {
    key: '2',
    code: 'Digit2',
    ctrlKey: !IS_APPLE,
    metaKey: IS_APPLE,
  });
}

beforeEach(() => {
  asked.length = 0;
  resetPreferencesForTest();
  resetPanelsForTest();
});

describe('the centre: the rack above the arrangement', () => {
  it('⛔ opens with the rack docked and showing over the arrangement', () => {
    expect(usePreferences.getState().panels.patterns).toBe(true);
    expect(usePreferences.getState().poppedOut.patterns).toBe(false);
    // ⛔ The switch is gone, and nothing remembers it.
    expect('centreView' in DEFAULTS).toBe(false);
  });

  it('⛔ the arrangement has no toggle: it is not a panel, so nothing can hide it', () => {
    expect((PANEL_IDS as readonly string[]).includes('arrangement')).toBe(false);
  });

  /**
   * ⛔⛔ **THE CHORD REACHES THE RACK.**
   *
   * ▶ The assertion that was missing once: `actionFor` resolving `Mod+2` to
   * `panel.patterns` was tested and passed; what the dispatcher then DID with it
   * was not.
   */
  it('⛔⛔ Mod+2 hides and shows the rack over the arrangement', () => {
    renderHook(() => useShortcuts(true));

    act(() => {
      pressRackChord();
    });
    expect(usePreferences.getState().panels.patterns).toBe(false);

    act(() => {
      pressRackChord();
    });
    expect(usePreferences.getState().panels.patterns).toBe(true);
    expect(asked.map((call) => call.name)).not.toContain('panel_detach');
  });

  it('⛔ the titlebar toggle and the chord are one: the frame draws what they set', () => {
    const { result } = renderHook(() => useShownPanels());
    expect(result.current.patterns).toBe(true);
    act(() => {
      togglePanel('patterns');
    });
    expect(result.current.patterns).toBe(false);
  });

  /**
   * ⛔ **A rack out in its own window is drawn there, and its chord reaches the
   * window** — the CRB16 shape, asked of the rack.
   */
  it('⛔ with the rack popped out, Mod+2 opens and hides its window', () => {
    renderHook(() => useShortcuts(true));
    act(() => {
      popOutPanel('patterns');
      usePanels.setState({ away: { ...usePanels.getState().away, patterns: true } });
    });
    asked.length = 0;

    act(() => {
      pressRackChord();
    });
    expect(
      asked
        .filter((call) => call.name.startsWith('panel_'))
        .map((call) => `${call.name}:${String(call.args.region)}`),
    ).toEqual(['panel_attach:patterns']);

    act(() => {
      usePanels.setState({ away: { ...usePanels.getState().away, patterns: false } });
      pressRackChord();
    });
    expect(asked.at(-1)).toEqual({ name: 'panel_detach', args: { region: 'patterns' } });
  });

  it('⛔ a rack out in its own window is not also drawn over the arrangement', () => {
    const { result } = renderHook(() => useShownPanels());
    act(() => {
      popOutPanel('patterns');
    });
    expect(result.current.patterns, 'two racks: one in its window, one docked').toBe(false);
    act(() => {
      dockPanel('patterns');
    });
    expect(result.current.patterns, 'docked back in, and not drawn').toBe(true);
  });

  it('⚠ asking for the rack while it lives in its window opens the window', () => {
    act(() => {
      popOutPanel('patterns');
    });
    asked.length = 0;
    act(() => {
      showPanel('patterns');
    });
    expect(asked.find((call) => call.name === 'panel_detach')?.args).toEqual({
      region: 'patterns',
    });
  });

  /**
   * ⛔ **The chord is not a chord nobody can read about.**
   *
   * ⚠ `locales.test.ts` proves `shortcuts.<id>` resolves in eighteen languages
   * for every id in the registry. This proves the id is still IN the registry,
   * on the key it always had.
   */
  it('⚠ is still a registered binding, on Mod+2', () => {
    const entry = SHORTCUTS.find((shortcut) => shortcut.id === 'panel.patterns');
    expect(entry, 'panel.patterns is no longer bound to anything').toBeDefined();
    expect(entry?.chord).toBe('Mod+2');
  });
});

/**
 * ⛔⛔ **CRB16: A DETACHED REGION'S UNLIT BUTTON DID NOTHING.**
 *
 * ▶ Found by the code review, 2026-09-24. A region out in its own window is not
 * seen here — and pressing its button "showed" a region whose preference was
 * already on. Nothing moved. ⚠ Since TASK-398B a docked panel is out only on its
 * way between homes, and raising it is still the answer.
 */
describe('a docked region that is out in a window', () => {
  it('⛔ its button raises the window the region is in', () => {
    act(() => {
      dockPanel('mixer');
      usePanels.setState({ away: { ...usePanels.getState().away, mixer: true } });
    });
    asked.length = 0;

    act(() => {
      togglePanel('mixer');
    });

    expect(asked.find((call) => call.name === 'panel_detach')?.args).toEqual({
      region: 'mixer',
    });
    // ⚠ And it does not hide the region's preference on the way: the region is
    // still wanted, just elsewhere.
    expect(usePreferences.getState().panels.mixer).toBe(true);
  });

  it('⚠ a region docked in the window still toggles as before', () => {
    act(() => {
      dockPanel('mixer');
    });
    asked.length = 0;
    act(() => {
      togglePanel('mixer');
    });

    expect(usePreferences.getState().panels.mixer).toBe(false);
    expect(asked.map((call) => call.name)).not.toContain('panel_detach');
  });
});
