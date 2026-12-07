/**
 * ⛔⛔ **THE WALKTHROUGH BORROWS THE PANELS IT POINTS INTO** — TASK-398B's follow-up (2026-11-02).
 *
 * ▶ The walkthrough rings real controls in the window it runs in (`state/tutorial.ts`): the
 * browser's rows in the Explorer, the rack's cards in the Editor. Since TASK-398B those two start
 * in windows of their own, where no ring from the main window can reach. So while it is open it
 * docks them in, and when it closes — ✕, `Esc` or *Finish* — each goes back to its window, shown
 * or hidden as it was. A panel already docked is left as it is.
 *
 * ⛔⛔ **AND THE LENDING IS THIS SESSION'S, NEVER THE SAVED LAYOUT'S** (M4's `/simplify`,
 * 2026-11-02). It used to write the preferences — docked, then popped out again on close — so a
 * crash or a quit mid-walkthrough left both panels docked on this machine for good, the layout the
 * owner asked to get away from, and closing it overwrote any dock or pop-out the producer made
 * meanwhile. Now nothing it does reaches the preferences.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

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

import { livesInWindow, panelIsShown, popOutPanel, togglePanel } from './layout';
import { resetPanelsForTest, usePanels } from './panels';
import { flushPreferences, resetPreferencesForTest, usePreferences } from './preferences';
import {
  closeTutorial,
  finishTutorial,
  openTutorial,
  resetTutorialForTest,
  useTutorial,
} from './tutorial';

/** Lets the window commands' promises settle. */
const settled = () => new Promise((done) => setTimeout(done, 0));

/** The layout as this machine has it saved. */
const saved = () => {
  const { poppedOut, panels } = usePreferences.getState();
  return { poppedOut, panels };
};

beforeEach(() => {
  asked.length = 0;
  resetPreferencesForTest();
  resetPanelsForTest();
  resetTutorialForTest();
});

describe('the walkthrough and the panels in windows (TASK-398B)', () => {
  it('docks the Explorer and the Editor in while it runs, from their windows', async () => {
    expect(livesInWindow('explorer')).toBe(true);
    expect(livesInWindow('editor')).toBe(true);
    openTutorial();
    await settled();
    expect(useTutorial.getState().open).toBe(true);
    expect(livesInWindow('explorer'), 'the Explorer docked for the walkthrough').toBe(false);
    expect(livesInWindow('editor'), 'the Editor docked for the walkthrough').toBe(false);
    expect(panelIsShown('explorer'), 'the Explorer shown here').toBe(true);
    expect(panelIsShown('editor'), 'the Editor shown here').toBe(true);
    // ⚠ Only what it points into: the Mixer and the Room stay in their windows.
    expect(livesInWindow('mixer')).toBe(true);
    expect(livesInWindow('room')).toBe(true);
  });

  it('⛔⛔ writes nothing to the saved layout: a crash mid-walkthrough leaves it as it was', async () => {
    const before = saved();
    openTutorial();
    await settled();
    expect(livesInWindow('explorer')).toBe(false);
    // ⛔ What a quit now would leave on disk: the layout as it was before it opened.
    flushPreferences();
    expect(saved(), '⛔⛔ the walkthrough wrote the saved layout').toEqual(before);
    expect(
      asked.filter((call) => call.name === 'preferences_write'),
      '⛔⛔ the walkthrough sent a preferences write',
    ).toEqual([]);
  });

  it('puts each back in its window when it closes, hidden as it was', async () => {
    const before = saved();
    openTutorial();
    await settled();
    asked.length = 0;
    closeTutorial();
    await settled();
    expect(livesInWindow('explorer')).toBe(true);
    expect(livesInWindow('editor')).toBe(true);
    expect(saved()).toEqual(before);
    // ⛔ Hidden as they were: whatever opened a window to take the panel back, it ends hidden.
    const last = (id: string) =>
      asked.filter((call) => call.args.region === id || call.args.id === id).at(-1)?.name ?? '';
    expect(last('explorer')).not.toBe('panel_detach');
    expect(last('editor')).not.toBe('panel_detach');
  });

  it('puts a window that was showing back showing', async () => {
    usePanels.setState((state) => ({ away: { ...state.away, editor: true } }));
    openTutorial();
    await settled();
    finishTutorial();
    await settled();
    expect(livesInWindow('editor')).toBe(true);
    const shown = asked.filter(
      (call) =>
        (call.args.region === 'editor' || call.args.id === 'editor') &&
        /detach|show/.test(call.name),
    );
    expect(shown.length).toBeGreaterThan(0);
  });

  it('leaves a panel already docked as it is', async () => {
    usePreferences
      .getState()
      .update({ poppedOut: { ...usePreferences.getState().poppedOut, explorer: false } });
    usePreferences
      .getState()
      .update({ panels: { ...usePreferences.getState().panels, explorer: false } });
    openTutorial();
    await settled();
    closeTutorial();
    await settled();
    expect(livesInWindow('explorer')).toBe(false);
    expect(usePreferences.getState().panels.explorer).toBe(false);
  });

  it('⛔ a lent panel’s toggle hides and shows it here, and writes nothing', async () => {
    const before = saved();
    openTutorial();
    await settled();
    togglePanel('explorer');
    expect(panelIsShown('explorer'), 'the toggle hid the lent Explorer').toBe(false);
    expect(livesInWindow('explorer'), 'and it stays docked while lent').toBe(false);
    togglePanel('explorer');
    expect(panelIsShown('explorer'), 'the toggle showed it here again').toBe(true);
    expect(saved()).toEqual(before);
    closeTutorial();
    await settled();
    expect(livesInWindow('explorer')).toBe(true);
    expect(saved()).toEqual(before);
  });

  it('⛔⛔ a dock or a pop-out made while it runs survives its close', async () => {
    usePanels.setState((state) => ({ away: { ...state.away, editor: true } }));
    openTutorial();
    await settled();
    // ⚠ The Editor docked in from its own window: the main window hears it as a preferences
    // write from another window (`state/windows.ts`).
    const { poppedOut, panels } = usePreferences.getState();
    usePreferences.setState({
      poppedOut: { ...poppedOut, editor: false },
      panels: { ...panels, editor: true },
    });
    // ⚠ And the Explorer popped out again from its region header here.
    popOutPanel('explorer');
    await settled();
    asked.length = 0;
    closeTutorial();
    await settled();
    expect(livesInWindow('editor'), '⛔⛔ the close undid the producer’s dock').toBe(false);
    expect(usePreferences.getState().panels.editor).toBe(true);
    expect(
      asked.some((call) => call.name === 'panel_detach' && call.args.region === 'editor'),
      '⛔ a docked Editor’s window was opened again',
    ).toBe(false);
    expect(livesInWindow('explorer'), 'the pop-out stands').toBe(true);
  });
});
