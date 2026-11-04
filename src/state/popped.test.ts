/**
 * ⛔⛔ **A PANEL THAT LIVES IN A WINDOW OF ITS OWN** — TASK-398B (owner,
 * 2026-11-02).
 *
 * ▶ His words: the Mixer, the Explorer, the Editor and the Room *"start as
 * their own windows"*, **hidden until toggled**: *"each titlebar toggle opens
 * its panel's window, and the window's own close hides it again"*, and each
 * *"can still be docked back in, and popped out again"*.
 *
 * ⚠ So a toggle means two things now, by where the panel lives: docked, it
 * shows and hides the region as it always did; in a window, it opens and hides
 * that window — and the window's visibility is Rust's (the panel mask), never a
 * copy kept here. Every case drives the store and reads what was asked of the
 * backend, which is the seam a window is opened through.
 */

import { act, renderHook } from '@testing-library/react';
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

import {
  closePanelWindow,
  dockPanel,
  livesInWindow,
  panelIsLit,
  popOutPanel,
  revealArrangement,
  showPanel,
  togglePanel,
  useLitPanels,
  useShownPanels,
  useViewport,
} from './layout';
import { resetPanelsForTest, usePanels } from './panels';
import { DEFAULTS, resetPreferencesForTest, usePreferences } from './preferences';

/** What the window commands were asked, in order, by name and region. */
const windowCalls = (): string[] =>
  asked
    .filter((call) => call.name === 'panel_detach' || call.name === 'panel_attach')
    .map((call) => `${call.name}:${String(call.args.region)}`);

/** Rust's answer arriving: this region's window is showing, or not. */
function windowShowing(id: 'explorer' | 'patterns' | 'editor' | 'mixer' | 'room', on: boolean) {
  act(() => {
    usePanels.setState((state) => ({ away: { ...state.away, [id]: on } }));
  });
}

beforeEach(() => {
  asked.length = 0;
  resetPreferencesForTest();
  resetPanelsForTest();
  useViewport.getState().setWidth(1920);
});

describe('⛔ a panel that lives in its own window', () => {
  it('⛔ the four the owner named live in windows at the first run; the rack is docked', () => {
    for (const id of ['explorer', 'editor', 'mixer', 'room'] as const) {
      expect(livesInWindow(id), id).toBe(true);
    }
    expect(livesInWindow('patterns')).toBe(false);
    // ⚠ The stage, the sheets and the lessons are never windows.
    expect(livesInWindow('stage')).toBe(false);
    expect(livesInWindow('sheets')).toBe(false);
    expect(livesInWindow('lessons')).toBe(false);
  });

  it('⛔⛔ its toggle OPENS its window — hidden until toggled', () => {
    expect(panelIsLit('mixer'), 'the mixer’s window shows before anybody asked').toBe(false);
    togglePanel('mixer');
    expect(windowCalls()).toEqual(['panel_detach:mixer']);
    // ⚠ And it is not drawn docked as well: one mixer, in its window.
    const { result } = renderHook(() => useShownPanels());
    expect(result.current.mixer).toBe(false);
  });

  it('⛔ lit while its window shows, from Rust’s answer and nothing else', () => {
    const { result } = renderHook(() => useLitPanels());
    expect(result.current.mixer).toBe(false);
    windowShowing('mixer', true);
    expect(result.current.mixer).toBe(true);
    expect(panelIsLit('mixer')).toBe(true);
    // ⚠ The window's own ✕ (or Alt+F4) hid it: Rust says so, and the button goes out.
    windowShowing('mixer', false);
    expect(result.current.mixer).toBe(false);
  });

  it('⛔⛔ pressed again while its window shows, it HIDES the window — it stays a window', () => {
    windowShowing('mixer', true);
    togglePanel('mixer');
    expect(windowCalls()).toEqual(['panel_attach:mixer']);
    expect(usePreferences.getState().poppedOut.mixer, 'hiding it docked it').toBe(true);
  });

  it('⛔ the window’s own close hides it, and it still lives there', () => {
    windowShowing('room', true);
    closePanelWindow('room');
    expect(windowCalls()).toEqual(['panel_attach:room']);
    expect(usePreferences.getState().poppedOut.room).toBe(true);
    expect(usePreferences.getState().panels.room).toBe(DEFAULTS.panels.room);
  });

  it('⛔ a double-click on a clip opens the editor’s window rather than a docked copy', () => {
    showPanel('editor');
    expect(windowCalls()).toEqual(['panel_detach:editor']);
    expect(usePreferences.getState().panels.editor).toBe(DEFAULTS.panels.editor);
  });

  it('⛔⛔ docked back in: it lives in the main window again, SHOWING, and its window hides', () => {
    windowShowing('mixer', true);
    dockPanel('mixer');
    expect(usePreferences.getState().poppedOut.mixer).toBe(false);
    expect(usePreferences.getState().panels.mixer).toBe(true);
    expect(windowCalls()).toEqual(['panel_attach:mixer']);
    windowShowing('mixer', false);
    const { result } = renderHook(() => useShownPanels());
    expect(result.current.mixer, 'docked back in and not drawn').toBe(true);
  });

  it('⛔ docked, its toggle shows and hides the region as it always did', () => {
    dockPanel('mixer');
    asked.length = 0;
    togglePanel('mixer');
    expect(usePreferences.getState().panels.mixer).toBe(false);
    togglePanel('mixer');
    expect(usePreferences.getState().panels.mixer).toBe(true);
    expect(windowCalls(), 'a docked toggle opened a window').toEqual([]);
  });

  it('⛔ popped out again: it lives in a window, which opens', () => {
    popOutPanel('patterns');
    expect(usePreferences.getState().poppedOut.patterns).toBe(true);
    expect(windowCalls()).toEqual(['panel_detach:patterns']);
    // ⚠ And the rack's toggle now opens and hides that window.
    windowShowing('patterns', true);
    togglePanel('patterns');
    expect(windowCalls()).toEqual(['panel_detach:patterns', 'panel_attach:patterns']);
  });

  it('⚠ a panel whose stored flag says shown is still never drawn docked while it lives in a window', () => {
    act(() => {
      usePreferences.setState({ panels: { ...DEFAULTS.panels, explorer: true } });
    });
    const { result } = renderHook(() => useShownPanels());
    expect(result.current.explorer).toBe(false);
  });
});

describe('⚠ the arrangement and the prompter still detach as a session gesture', () => {
  it('pops out and back without a home to remember', () => {
    popOutPanel('arrangement');
    dockPanel('arrangement');
    expect(windowCalls()).toEqual(['panel_detach:arrangement', 'panel_attach:arrangement']);
    expect(Object.keys(usePreferences.getState().poppedOut)).not.toContain('arrangement');
  });

  it('⛔ "show the producer where it went" raises a detached arrangement, and is still otherwise', () => {
    revealArrangement();
    expect(windowCalls(), 'the arrangement is right there under the rack').toEqual([]);
    act(() => {
      usePanels.setState((state) => ({ away: { ...state.away, arrangement: true } }));
    });
    revealArrangement();
    expect(windowCalls()).toEqual(['panel_detach:arrangement']);
  });
});
