/**
 * ⛔⛔ **THE CENTRE IS A SWITCH, AND EVERY WAY OF THROWING IT LANDS HERE.**
 *
 * ▶ Owner, 2026-09-16: *"ensure that the patterns and the arrangement view
 * replace each other and that they have toggles like the other buttons at the
 * top right"*. Three things throw that switch — the two titlebar buttons, the
 * `Mod+2` chord, and a detach taking the rack out of the window altogether —
 * and until 2026-09-17 they were three separate answers to one question.
 *
 * # ⛔ WHAT WAS ACTUALLY BROKEN, BECAUSE IT WAS NOT OBVIOUS
 *
 * The rack moved from the left column into the centre, and three readers did
 * not move with it:
 *
 * 1. ⛔ **`Mod+2` ran `togglePanel('patterns')`**, which flips `panels.patterns`
 *    — a preference the frame stopped reading. The chord was listed in Settings
 *    ▸ Shortcuts, printed in the Patterns button's own tooltip, and **did
 *    nothing at all**. This project's signature defect, from the other end: not
 *    a mechanism with no caller, but a caller with no mechanism.
 * 2. ⛔ **`shortcuts.panel.patterns` was in no catalogue**, in any of the
 *    eighteen languages, so that row of the shortcut table drew the literal
 *    string `shortcuts.panel.patterns` as its action name.
 * 3. ⛔ **Detaching the rack left a second copy in the centre**, because
 *    `centreView` knew nothing about `away`.
 *
 * ⚠ Every unit test in the product was green through all three.
 */

import { act, fireEvent, renderHook } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { useShortcuts } from '../lib/useShortcuts';
import { IS_APPLE, SHORTCUTS } from '../lib/shortcuts';

import { setCentreView, toggleCentreView, togglePanel, useCentreView } from './layout';
import { resetPanelsForTest, usePanels } from './panels';
import { resetPreferencesForTest, usePreferences } from './preferences';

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
function pressCentreChord(): void {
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

describe('the centre view', () => {
  it('⚠ starts on the arrangement', () => {
    expect(usePreferences.getState().centreView).toBe('arrangement');
  });

  it('⛔ toggles both ways, because a chord has no lit state to read', () => {
    // ⛔ `Mod+1…5` is derived from `PANEL_IDS` and the arrangement is
    // deliberately not in it, so there is no second chord to come back on. A
    // `Mod+2` that only ever SET the rack would be a one-way door.
    act(() => {
      toggleCentreView();
    });
    expect(usePreferences.getState().centreView).toBe('patterns');
    act(() => {
      toggleCentreView();
    });
    expect(usePreferences.getState().centreView).toBe('arrangement');
  });

  /**
   * ⛔⛔ **THE CHORD REACHES THE SWITCH.**
   *
   * ▶ This is the assertion that was missing. `actionFor` resolving `Mod+2` to
   * `panel.patterns` was tested and passed; what the dispatcher then DID with
   * it was not, and what it did was flip a preference nothing reads.
   */
  it('⛔⛔ Mod+2 switches the centre, rather than toggling a dead preference', () => {
    renderHook(() => useShortcuts(true));

    const panelsBefore = usePreferences.getState().panels;
    act(() => {
      pressCentreChord();
    });
    expect(usePreferences.getState().centreView).toBe('patterns');

    act(() => {
      pressCentreChord();
    });
    expect(usePreferences.getState().centreView).toBe('arrangement');

    // ⚠ And it left the region preference alone. The rack is no longer a
    // region you hide, so writing that flag would be a second, stale answer to
    // "is the rack showing?".
    expect(usePreferences.getState().panels).toEqual(panelsBefore);
  });

  /**
   * ⛔ **Asking for a rack that is out in its own window RAISES that window.**
   *
   * ⚠ Exactly what `showPanel` does for every other region, and for the same
   * reason: setting the preference would put a second rack inside the
   * application and leave the producer looking at the one their gesture did not
   * reach.
   */
  it('⛔ raises the detached window instead of drawing a second rack', () => {
    act(() => {
      usePanels.setState({ away: { ...usePanels.getState().away, patterns: true } });
    });

    act(() => {
      setCentreView('patterns');
    });

    expect(
      usePreferences.getState().centreView,
      'the centre switched to a rack that is not here',
    ).toBe('arrangement');
    expect(asked.map((call) => call.name)).toContain('panel_detach');
    expect(asked.find((call) => call.name === 'panel_detach')?.args).toEqual({
      region: 'patterns',
    });
  });

  it('⛔ reports the arrangement while the rack is away, whatever was chosen', () => {
    act(() => {
      usePreferences.getState().update({ centreView: 'patterns' });
    });
    const { result } = renderHook(() => useCentreView());
    expect(result.current).toBe('patterns');

    act(() => {
      usePanels.setState({ away: { ...usePanels.getState().away, patterns: true } });
    });
    expect(result.current, 'a detached rack is still reported as filling the centre').toBe(
      'arrangement',
    );
  });

  /**
   * ⛔⛔ **THE CHORD FLIPS WHAT IS ON SCREEN, NOT WHAT WAS SAVED.**
   *
   * ▶ Found by the code review, 2026-09-24. With the rack out in its own window
   * and `centreView` still saved as `patterns`, the centre draws the
   * arrangement — and `Mod+2` read the SAVED view, "flipped" it to the
   * arrangement that was already showing, and did nothing a producer could see.
   * The press they meant was *show me the rack*, and the rack was one raise away.
   */
  it('⛔ Mod+2 with the rack detached raises it, on the first press', () => {
    act(() => {
      usePreferences.getState().update({ centreView: 'patterns' });
      usePanels.setState({ away: { ...usePanels.getState().away, patterns: true } });
    });

    act(() => {
      toggleCentreView();
    });

    expect(asked.find((call) => call.name === 'panel_detach')?.args).toEqual({
      region: 'patterns',
    });
  });

  it('⚠ Mod+2 on the rack in the centre still goes back to the arrangement', () => {
    act(() => {
      usePreferences.getState().update({ centreView: 'patterns' });
    });

    act(() => {
      toggleCentreView();
    });

    expect(usePreferences.getState().centreView).toBe('arrangement');
    expect(asked.map((call) => call.name)).not.toContain('panel_detach');
  });

  /**
   * ⛔ **The chord is not a chord nobody can read about.**
   *
   * ⚠ `locales.test.ts` proves `shortcuts.<id>` resolves in eighteen languages
   * for every id in the registry. This proves the id is still IN the registry —
   * so that if the rack ever stops being one of `PANEL_IDS`, the binding and its
   * description go together rather than one outliving the other.
   */
  it('⚠ is still a registered binding', () => {
    const entry = SHORTCUTS.find((shortcut) => shortcut.id === 'panel.patterns');
    expect(entry, 'panel.patterns is no longer bound to anything').toBeDefined();
    expect(entry?.chord).toBe('Mod+2');
  });
});

/**
 * ⛔⛔ **CRB16: A DETACHED REGION'S UNLIT BUTTON DID NOTHING.**
 *
 * ▶ Found by the code review, 2026-09-24. `togglePanel` reads what the producer
 * SEES, and a region out in its own window is not seen here — so the button is
 * unlit, and pressing it "showed" a region whose preference was already on.
 * Nothing moved. The producer's mixer was on the other display, behind
 * something, and the one button that names it could not bring it forward.
 */
describe('a detached region’s button', () => {
  it('⛔ raises the window the region is in', () => {
    act(() => {
      usePanels.setState({ away: { ...usePanels.getState().away, mixer: true } });
    });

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

  it('⚠ a region in the window still toggles as before', () => {
    act(() => {
      togglePanel('mixer');
    });

    expect(usePreferences.getState().panels.mixer).toBe(false);
    expect(asked.map((call) => call.name)).not.toContain('panel_detach');
  });
});
