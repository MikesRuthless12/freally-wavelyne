/**
 * ⛔ **Detachable panels, as a producer uses them** — TASK-063A, FR-008.
 *
 * *"Multi-window — editors, mixer and room detachable to a second display."*
 *
 * ⚠ **Trap 8 is the whole risk here.** Every piece of this can be built,
 * unit-tested and green while the feature does not work at all: a button that
 * asks the wrong window, a region drawn twice, a detached mixer showing the
 * faders as they stood when it was opened. So these drive the surfaces and
 * assert on the *other* one — the only shape that can fail when two windows
 * come apart.
 */

import { act, fireEvent, render, renderHook, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { AppFrame } from './AppFrame';
import { PanelWindow } from './PanelWindow';
import { MenuBar } from '../menus/MenuBar';
import { resetMenusForTest } from '../menus/openMenu';
import { PanelButtons } from '../titlebar/PanelButtons';
import { IS_APPLE, SHORTCUTS } from '../../lib/shortcuts';
import { useShortcuts } from '../../lib/useShortcuts';
import { resetPanelsForTest, takePanelMask, usePanels } from '../../state/panels';
import {
  DEFAULTS,
  DETACHABLE_IDS,
  KEY_COLUMN_MIN,
  PANEL_IDS,
  POPPABLE_IDS,
  resetPreferencesForTest,
  usePreferences,
} from '../../state/preferences';
import { regionMeta, useViewport } from '../../state/layout';
import { resetMixerForTest } from '../../state/mixer';
import { resetArrangementForTest } from '../../state/arrangement';

const asked: { name: string; args: Record<string, unknown> }[] = [];

vi.mock('../../lib/backend', () => ({
  hasBackend: () => true,
  callBackend: vi.fn((name: string, args: Record<string, unknown> = {}) => {
    asked.push({ name, args });
    if (name === 'panels_detached') return Promise.resolve([]);
    return Promise.resolve(undefined);
  }),
  callBackendResult: vi.fn((name: string, args: Record<string, unknown> = {}) => {
    asked.push({ name, args });
    return Promise.resolve({ value: undefined, error: undefined });
  }),
}));

/**
 * Every region showing, every one docked.
 *
 * ⚠ **Docked too, since TASK-398B**: the first-run layout puts four panels in
 * windows of their own, and a case about the frame's regions needs them in it.
 */
function everythingOpen(): void {
  usePreferences.setState({
    panels: Object.fromEntries(PANEL_IDS.map((id) => [id, true])) as Record<
      (typeof PANEL_IDS)[number],
      boolean
    >,
    poppedOut: Object.fromEntries(POPPABLE_IDS.map((id) => [id, false])) as Record<
      (typeof POPPABLE_IDS)[number],
      boolean
    >,
  });
}

/**
 * Renders the frame at a width that fits every region.
 *
 * ⚠ **After the render, not before.** `AppFrame`'s own `ResizeObserver`
 * publishes its element's width on mount, and in jsdom that is zero — which is
 * below every collapse breakpoint, so every region would be reported as not
 * fitting and none of them would be drawn.
 */
function frameAtFullWidth(): void {
  render(<AppFrame />);
  act(() => {
    useViewport.getState().setWidth(1920);
  });
}

/** How long a lazily loaded panel may take to first appear (a cold chunk, the suite at full load). */
const LAZY_PANEL = { timeout: 10_000 };
// …and the test around such a wait may run past vitest's 5 s.
vi.setConfig({ testTimeout: 20_000 });

describe('detachable panels', () => {
  beforeEach(() => {
    asked.length = 0;
    resetPanelsForTest();
    resetPreferencesForTest();
    resetMixerForTest();
    resetArrangementForTest();
    everythingOpen();
  });

  it('⛔ offers every detachable region a way out, the arrangement included', () => {
    // ⛔ FR-008 names editors, mixer and room; the five panel buttons are the
    // five togglable regions, so all five get it.
    //
    // ⛔⛔ **AND THE ARRANGEMENT, SINCE 2026-09-02** — owner: *"i want the
    // arrangment view to be able to pop out ... i mean detach from the app"*.
    // ⚠ This test used to assert the opposite, and the old reasoning was only
    // half right: hiding the arrangement would leave a DAW with nowhere to put a
    // clip, which is why it still has **no titlebar button**. Detaching moves it
    // to another display rather than taking it away, which is the first thing a
    // producer with two screens wants.
    frameAtFullWidth();
    // ⛔ **One sweep, every region at once**, since TASK-398B: the rack docks
    // above the arrangement, so both are in the document together (from
    // 2026-09-16 the centre held one or the other, and this ran under each).
    for (const id of DETACHABLE_IDS) {
      expect(screen.getByTestId(`detach-${id}`), id).toBeInTheDocument();
    }
  });

  it('⛔⛔ the Pattern Rack region has CONTENT, not just a title and a button', () => {
    // ⛔⛔ **THE EXACT SHAPE OF THE FIFTEENTH.** `RoomPanel` was written, tested
    // and reachable by nobody: its `Region` reserved the width, drew the title
    // and the detach button, and passed **no children**. Every unit test stayed
    // green and the whole of Phase 9 was invisible.
    //
    // ⚠ **`detach-patterns` existing proves the REGION exists**, which is what
    // the case above checks and is not the same claim. ▶ This looks for the
    // rack's own testid — the thing `contentFor('patterns')` returns — because
    // a region with no children looks exactly like a region that is switched
    // off.
    //
    // ⚠ With no backend the rack draws its reading state, which is its honest
    // first answer and is still proof that the content was called.
    frameAtFullWidth();
    expect(
      screen.queryByTestId('pattern-rack') ?? screen.queryByTestId('pattern-rack-reading'),
      'the Pattern Rack region drew no content — `contentFor` was never called',
    ).not.toBeNull();
  });

  it('⛔ the arrangement detaches but still cannot be HIDDEN', () => {
    // ⛔⛔ **THE HALF OF THE OLD RULE THAT SURVIVED, AND IT MATTERS.** The two
    // lists are different lengths on purpose: a titlebar button for the
    // arrangement would let a producer hide the one region a DAW cannot do
    // without. `PANEL_IDS` is what draws that row.
    frameAtFullWidth();
    expect(screen.getByTestId('detach-arrangement')).toBeInTheDocument();
    expect((PANEL_IDS as readonly string[]).includes('arrangement')).toBe(false);
  });

  it('⛔ asks for the arrangement by name when its button is pressed', () => {
    // ⚠ The same failure the mixer's test names: a button that detached
    // whichever region happens to be first would look right until somebody
    // pressed this one.
    frameAtFullWidth();
    fireEvent.click(screen.getByTestId('detach-arrangement'));
    const call = asked.find((entry) => entry.name === 'panel_detach');
    expect(call?.args.region).toBe('arrangement');
  });

  it('⛔ asks for the region the button belongs to', () => {
    // ⚠ The failure this catches is a button that detaches whichever region
    // happens to be first — which would look completely right until a producer
    // pressed the second one.
    frameAtFullWidth();
    fireEvent.click(screen.getByTestId('detach-mixer'));
    const call = asked.find((entry) => entry.name === 'panel_detach');
    expect(call?.args.region).toBe('mixer');
  });

  it('⛔⛔ popping a panel out makes its window its HOME, remembered (TASK-398B)', () => {
    // ▶ Owner, 2026-11-02: each panel *"can still be docked back in, and popped
    // out again"*, remembered per machine — so ⇱ is a move of home, and the
    // panel's toggle opens and hides that window from then on.
    frameAtFullWidth();
    fireEvent.click(screen.getByTestId('detach-mixer'));
    expect(usePreferences.getState().poppedOut.mixer).toBe(true);
    // ⚠ The arrangement has no toggle, so its pop-out remembers nothing.
    fireEvent.click(screen.getByTestId('detach-arrangement'));
    expect(Object.keys(usePreferences.getState().poppedOut)).not.toContain('arrangement');
  });

  it('⛔ a region that is OUT is not also drawn inside the application', async () => {
    // ⛔ **The bug this feature would otherwise ship.** Detaching the mixer
    // while the frame went on drawing one in its place leaves a producer with
    // two mixers, one of which no gesture reaches.
    frameAtFullWidth();
    expect(screen.getByTestId('region-mixer')).toBeInTheDocument();

    act(() => {
      usePanels.setState({ away: { ...usePanels.getState().away, mixer: true } });
    });
    // ⚠ `waitFor`, because a region leaves on the cut — § F-22. It is still
    // mounted for the length of its exit, which is what an exit animation means.
    await waitFor(() => {
      expect(screen.queryByTestId('region-mixer')).toBeNull();
    });
    // ⚠ And only that one: detaching the mixer must not take the editor with it.
    expect(screen.getByTestId('region-editor')).toBeInTheDocument();
  });

  it('⛔ a detached window draws ONE region and none of the application chrome', () => {
    // ⛔ § F-34's *"the button IS the state"*: a second row of panel buttons in
    // every detached window is that rule broken five ways at once. The
    // transport belongs to the application for the same reason.
    render(<PanelWindow region="mixer" />);
    expect(screen.getByTestId('region-mixer')).toBeInTheDocument();
    expect(screen.queryByTestId('region-editor')).toBeNull();
    expect(screen.queryByTestId('titlebar')).toBeNull();
    expect(screen.queryByTestId('transport-bar')).toBeNull();
    // ⚠ And it cannot detach itself further — the way back is the bar's button.
    expect(screen.queryByTestId('detach-mixer')).toBeNull();
  });

  it("⛔ a detached window's region is the window's, named for the stylesheet to fill it", () => {
    // ▶ M3's closeout probe, run 10: the arrangement no longer grows with its
    // tracks, so a region as tall as its content left a detached window's foot
    // empty. ⚠ `layout.holds.test.ts` holds the rule this class carries.
    render(<PanelWindow region="mixer" />);
    const window = screen.getByTestId('panel-window');
    expect(window).toHaveClass('wavelyne-panel-window');
    expect(screen.getByTestId('region-mixer').parentElement).toBe(window);
  });

  it('⛔ the detached window PUTS THE REGION BACK rather than destroying it', () => {
    // ⛔ Owner's rule, 2026-08-26: closing a detached panel hides its window,
    // so geometry, scroll position and every store in that webview survive.
    render(<PanelWindow region="editor" />);
    fireEvent.click(screen.getByTestId('panel-attach'));
    const call = asked.find((entry) => entry.name === 'panel_attach');
    expect(call?.args.region).toBe('editor');
    expect(asked.every((entry) => entry.name !== 'panel_destroy')).toBe(true);
    // ⛔ TASK-398B: and it is docked now — its home is the main window, showing.
    expect(usePreferences.getState().poppedOut.editor).toBe(false);
    expect(usePreferences.getState().panels.editor).toBe(true);
  });

  it('⛔⛔ the window’s own ✕ HIDES it, and the panel still lives there (TASK-398B)', () => {
    // ▶ Owner, 2026-11-02: *"the window's own close hides it again"*.
    act(() => {
      usePreferences.setState({ poppedOut: { ...DEFAULTS.poppedOut, mixer: true } });
    });
    render(<PanelWindow region="mixer" />);
    fireEvent.click(screen.getByTestId('panel-close'));
    expect(asked.find((entry) => entry.name === 'panel_attach')?.args.region).toBe('mixer');
    expect(usePreferences.getState().poppedOut.mixer, '✕ docked the mixer').toBe(true);
    // ⚠ Named for what it does, apart from the dock-in beside it.
    expect(screen.getByTestId('panel-close')).toHaveAccessibleName(/hide/i);
  });

  it('⚠ the arrangement’s and the prompter’s windows have no ✕: their way back is the dock', () => {
    // ⚠ Neither has a toggle to open it again, so a ✕ that hid one would hide
    // the timeline with nothing in the main window to bring it back.
    for (const region of ['arrangement', 'prompter'] as const) {
      const { unmount } = render(<PanelWindow region={region} />);
      expect(screen.queryByTestId('panel-close'), region).toBeNull();
      expect(screen.getByTestId('panel-attach'), region).toBeInTheDocument();
      unmount();
    }
  });

  it('⚠ a detached window can be moved, because nothing else can move it', () => {
    // ⚠ Every Wavelyne window is borderless. A panel that drew no drag region
    // would be a rectangle a producer could not put on the other display —
    // which is the entire point of the feature.
    render(<PanelWindow region="room" />);
    fireEvent.mouseDown(screen.getByTestId('panel-titlebar'), { button: 0 });
    expect(asked.some((entry) => entry.name === 'window_start_drag')).toBe(true);
  });

  it('⛔ the drag region stops at the button, or the button never fires', () => {
    // ⛔ The classic custom-titlebar bug, written up at length in `Titlebar`:
    // the OS move loop starts on `mousedown`, so a press that begins a drag
    // never completes as a click and the close button does nothing.
    render(<PanelWindow region="room" />);
    fireEvent.mouseDown(screen.getByTestId('panel-attach'), { button: 0 });
    expect(asked.every((entry) => entry.name !== 'window_start_drag')).toBe(true);
  });

  it('⚠ a right-press does not start a drag', () => {
    // ⚠ Starting the OS move loop on a right-click swallows the system menu
    // Windows and most Linux window managers put there.
    render(<PanelWindow region="room" />);
    fireEvent.mouseDown(screen.getByTestId('panel-titlebar'), { button: 2 });
    expect(asked.every((entry) => entry.name !== 'window_start_drag')).toBe(true);
  });

  it('⛔ the status bar comes with the panel and answers about it', () => {
    // ⛔ A detached window is the one place in the product where a producer
    // could otherwise point at a control and be told nothing. The region names
    // itself, so `closest` finds the answer from anywhere inside it.
    render(<PanelWindow region="mixer" />);
    expect(screen.getByTestId('status-bar')).toBeInTheDocument();
    expect(screen.getByTestId('region-mixer').getAttribute('data-region')).not.toBe('');
    expect(screen.getByTestId('region-mixer').getAttribute('data-hint')).not.toBe('');
  });

  it('⛔ Rust is the one answer to which regions are out', async () => {
    // ⛔ A producer can close a detached window with its own button, and no
    // page ever hears about that. If the front end kept its own copy, the main
    // window would go on believing the region was elsewhere and would never draw
    // it again — a region that cannot be got back without restarting.
    frameAtFullWidth();

    act(() => {
      // ⛔⛔ **BIT 4 NOW, AND IT HAS MOVED TWICE — the mask is POSITIONAL.**
      // `DETACHABLE` is [explorer, patterns, editor, mixer, room, arrangement,
      // prompter]. ▶ `generators` left with the feature (TASK-099) and `room`
      // went from bit 4 to bit 3; the Pattern Rack was inserted second
      // (OWNER-B3) and put it back at bit 4. ⚠ **This gate went red on BOTH
      // changes**, which is the whole reason it exists — `window.rs` warns that
      // a list which disagreed would light the wrong region in every window,
      // and it is the only check that can see it.
      takePanelMask(0b0001_0000);
    });
    expect(usePanels.getState().away.room).toBe(true);
    await waitFor(() => {
      expect(screen.queryByTestId('region-room')).toBeNull();
    });

    // ⚠ And the way back: the window closed, so the region is drawn here again.
    act(() => {
      takePanelMask(0);
    });
    expect(usePanels.getState().away.room).toBe(false);
    expect(screen.getByTestId('region-room')).toBeInTheDocument();
  });

  /**
   * ⛔⛔ **AN EMPTY LEFT COLUMN IS A GUTTER, AND IT LASTS ALL SESSION.**
   *
   * ▶ The rack moved to the centre on 2026-09-16 and this line did not move
   * with it: `leftColumn = shown.explorer || shown.patterns`. ⛔ `panels.patterns`
   * **defaults to `true`** and nothing clears it, so the column drew itself
   * with no child inside — 280 CSS px of nothing beside the arrangement, plus a
   * splitter that resized it. A producer met that by hiding the File Explorer,
   * or simply by using a window narrower than 980 px, where the explorer
   * collapses on its own.
   *
   * ⚠ The column has no testid of its own, so this asks the question the
   * producer asks: *is there a splitter there?* A splitter with nothing on its
   * start side is the visible half of the defect.
   */
  it('⛔⛔ draws no left column, and no splitter, once the File Explorer is hidden', () => {
    frameAtFullWidth();
    expect(screen.getByTestId('region-explorer')).toBeInTheDocument();
    expect(document.querySelector('.wavelyne-column')).not.toBeNull();

    act(() => {
      const { panels, update } = usePreferences.getState();
      update({ panels: { ...panels, explorer: false } });
    });

    expect(screen.queryByTestId('region-explorer')).toBeNull();
    // ⛔ The column itself, not just its child. It went on being drawn.
    expect(
      document.querySelector('.wavelyne-column'),
      'the left column is still drawn with nothing in it — an empty gutter beside the arrangement',
    ).toBeNull();
    expect(
      document.querySelector('[data-testid="splitter-explorer"]'),
      'a splitter is still drawn for a column that is not there',
    ).toBeNull();
  });

  /**
   * ⛔⛔ **A DETACHED RACK IS NOT ALSO OVER THE ARRANGEMENT.**
   *
   * ⚠ The case above — *"a region that is OUT is not also drawn inside the
   * application"* — asked of the rack. From 2026-09-16 the rack was a centre
   * VIEW and this was the switch falling back to the timeline; since TASK-398B
   * it is a panel again, so it is the same rule, and the arrangement under it
   * is there either way.
   */
  it('⛔⛔ a rack out in its own window is not drawn over the arrangement', async () => {
    frameAtFullWidth();
    expect(screen.getByTestId('region-patterns')).toBeInTheDocument();

    act(() => {
      usePanels.setState({ away: { ...usePanels.getState().away, patterns: true } });
    });

    await waitFor(() => {
      expect(
        screen.queryByTestId('region-patterns'),
        'the rack is out in its own window AND still drawn over the arrangement',
      ).toBeNull();
    });
    expect(
      screen.queryByTestId('splitter-patterns'),
      'a splitter for a rack that is not here',
    ).toBeNull();
    expect(screen.getByTestId('region-arrangement')).toBeInTheDocument();
  });
});

describe('⛔⛔ the Pattern Rack docks above the arrangement (TASK-398B/C)', () => {
  beforeEach(() => {
    asked.length = 0;
    resetPanelsForTest();
    resetPreferencesForTest();
    resetMixerForTest();
    resetArrangementForTest();
  });

  it('⛔ both show: the rack, a splitter, then the arrangement — as FL Studio’s sits', () => {
    // ▶ Owner, 2026-10-31: *"the pattern rack docks above the arrangement just
    // like FL Studio's"*. From 2026-09-16 the two replaced each other.
    frameAtFullWidth();
    const rack = screen.getByTestId('region-patterns');
    const splitter = screen.getByTestId('splitter-patterns');
    const arrangement = screen.getByTestId('region-arrangement');
    expect(rack.compareDocumentPosition(splitter)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    expect(splitter.compareDocumentPosition(arrangement)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    // ⚠ Compact: a band of its own stored height; the timeline takes the rest.
    expect(rack).toHaveAttribute('data-size', 'patterns');
    expect(arrangement).not.toHaveAttribute('data-size');
  });

  it('⛔ its toggle hides it there, and the arrangement stays — it has no hide', async () => {
    frameAtFullWidth();
    act(() => {
      const { panels, update } = usePreferences.getState();
      update({ panels: { ...panels, patterns: false } });
    });
    await waitFor(() => {
      expect(screen.queryByTestId('region-patterns')).toBeNull();
    });
    expect(screen.queryByTestId('splitter-patterns')).toBeNull();
    expect(screen.getByTestId('region-arrangement')).toBeInTheDocument();
  });

  it('⚠ with the arrangement out in its own window, the rack takes the centre’s room', () => {
    // ⚠ A rack of fixed height over nothing would leave the centre's foot empty.
    frameAtFullWidth();
    act(() => {
      usePanels.setState({ away: { ...usePanels.getState().away, arrangement: true } });
    });
    expect(screen.getByTestId('region-patterns')).not.toHaveAttribute('data-size');
    expect(screen.queryByTestId('splitter-patterns')).toBeNull();
  });
});

describe('⛔⛔ the first-run layout (TASK-398B)', () => {
  beforeEach(() => {
    asked.length = 0;
    resetPanelsForTest();
    resetPreferencesForTest();
    resetMixerForTest();
    resetArrangementForTest();
  });

  it('⛔ the main window opens clean: the transport, the rack and the arrangement', () => {
    // ▶ Owner, 2026-10-31: *"right now it looks too packed in and atrocious"*.
    frameAtFullWidth();
    expect(screen.getByTestId('transport')).toBeInTheDocument();
    expect(screen.getByTestId('region-patterns')).toBeInTheDocument();
    expect(screen.getByTestId('region-arrangement')).toBeInTheDocument();
    for (const id of [
      'explorer',
      'editor',
      'mixer',
      'room',
      'stage',
      'sheets',
      'lessons',
      // ⛔ Phase M6: a window of its own, like the Mixer.
      'finalcheck',
    ] as const) {
      expect(screen.queryByTestId(`region-${id}`), `${id} opened in the main window`).toBeNull();
    }
    // ⚠ And no empty left column waiting for an explorer that lives elsewhere.
    expect(document.querySelector('.wavelyne-column')).toBeNull();
  });

  it('⛔ a panel that lives in a window is never drawn docked, whatever its flag says', () => {
    act(() => {
      usePreferences.setState({
        panels: {
          ...DEFAULTS.panels,
          mixer: true,
          explorer: true,
          room: true,
          editor: true,
          finalcheck: true,
        },
      });
    });
    frameAtFullWidth();
    for (const id of ['explorer', 'editor', 'mixer', 'room', 'finalcheck'] as const) {
      expect(screen.queryByTestId(`region-${id}`), id).toBeNull();
    }
  });
});

describe('⛔⛔ the Sheets panel (TASK-390, TASK-398B)', () => {
  beforeEach(() => {
    asked.length = 0;
    resetPanelsForTest();
    resetPreferencesForTest();
    resetMixerForTest();
    resetArrangementForTest();
  });

  it('opens hidden, and once shown sits under the stage and over the editor, with its CONTENT', async () => {
    expect(DEFAULTS.panels.sheets).toBe(false);
    everythingOpen();
    act(() => {
      usePreferences.setState({ panels: { ...usePreferences.getState().panels, sheets: false } });
    });
    frameAtFullWidth();
    expect(screen.queryByTestId('region-sheets')).toBeNull();
    act(() => {
      const { panels, update } = usePreferences.getState();
      update({ panels: { ...panels, sheets: true } });
    });
    const region = screen.getByTestId('region-sheets');
    expect(region).toHaveAccessibleName('Sheets');
    // ⛔ Not a title and a button: the panel itself — ⚠ loaded when first shown (EFF#18).
    expect(await screen.findByTestId('sheets-panel', {}, LAZY_PANEL)).toBeInTheDocument();
    // ⛔ The stage keeps its place under the arrangement (its ruler's preview);
    // the sheets sit over the piano roll that edits what they engrave.
    expect(screen.getByTestId('region-stage').compareDocumentPosition(region)).toBe(
      Node.DOCUMENT_POSITION_FOLLOWING,
    );
    expect(region.compareDocumentPosition(screen.getByTestId('region-editor'))).toBe(
      Node.DOCUMENT_POSITION_FOLLOWING,
    );
    expect(screen.getByTestId('splitter-sheets')).toBeInTheDocument();
  });

  it('⛔ has no way out to a window of its own: its clock is this window’s', () => {
    everythingOpen();
    frameAtFullWidth();
    expect(screen.getByTestId('region-sheets')).toBeInTheDocument();
    expect(screen.queryByTestId('detach-sheets')).toBeNull();
    expect((DETACHABLE_IDS as readonly string[]).includes('sheets')).toBe(false);
  });
});

describe('⛔⛔ the Lessons panel (TASK-401)', () => {
  // ▶ TASK-400's answer (owner, 2026-11-04): *"A Lessons panel of its own, like
  // the Stage and Sheets: a titlebar key, View ▸ Lessons, a `Mod+` number,
  // hidden by default."*
  beforeEach(() => {
    asked.length = 0;
    resetPanelsForTest();
    resetPreferencesForTest();
    resetMixerForTest();
    resetArrangementForTest();
    resetMenusForTest();
  });

  /** Shows the Lessons the way a store change does (a layout restore, another window). */
  function showLessons(): void {
    act(() => {
      const { panels, update } = usePreferences.getState();
      update({ panels: { ...panels, lessons: true } });
    });
  }

  it('⛔ is registered: the eighth panel, on Mod+8, with its own glyph and name', () => {
    // ⚠ The eighth: the Final check window (Phase M6) is the ninth.
    expect(PANEL_IDS[7]).toBe('lessons');
    expect(SHORTCUTS.find((shortcut) => shortcut.id === 'panel.lessons')?.chord).toBe('Mod+8');
    expect(regionMeta('lessons')).toMatchObject({
      glyph: 'lessons',
      labelKey: 'panels.lessons',
      hintKey: 'panels.lessonsHint',
    });
  });

  it('opens hidden, and once shown is a COLUMN right of the File Explorer and left of the centre, with its CONTENT', async () => {
    expect(DEFAULTS.panels.lessons).toBe(false);
    everythingOpen();
    act(() => {
      usePreferences.setState({ panels: { ...usePreferences.getState().panels, lessons: false } });
    });
    frameAtFullWidth();
    expect(screen.queryByTestId('region-lessons')).toBeNull();
    expect(
      screen.queryByTestId('splitter-lessons'),
      'a splitter for a column not there',
    ).toBeNull();

    showLessons();
    const region = screen.getByTestId('region-lessons');
    expect(region).toHaveAccessibleName('Lessons');
    // ⛔ Not a title and a button: the panel itself — ⚠ loaded when first shown.
    // ⚠ A lazily loaded chunk's first load is a cold module transform: 1 s (Testing Library's
    // default) was not enough with the whole suite running on half the CPU (425.4).
    expect(await screen.findByTestId('lessons-panel', {}, LAZY_PANEL)).toBeInTheDocument();
    // ⛔ A column of the frame's row, sized by its own width — never a band in the centre.
    expect(region).toHaveAttribute('data-size', 'lessons');
    expect(region.parentElement).toHaveClass('wavelyne-frame-body');
    expect(region.closest('.wavelyne-centre')).toBeNull();
    // The explorer's column and its splitter, then the lessons and theirs, then the centre.
    const splitter = screen.getByTestId('splitter-lessons');
    const centre = document.querySelector('.wavelyne-centre');
    expect(centre).not.toBeNull();
    expect(screen.getByTestId('splitter-explorer').compareDocumentPosition(region)).toBe(
      Node.DOCUMENT_POSITION_FOLLOWING,
    );
    expect(region.compareDocumentPosition(splitter)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    expect(splitter.compareDocumentPosition(centre as Element)).toBe(
      Node.DOCUMENT_POSITION_FOLLOWING,
    );
    // ⚠ A vertical boundary, floored at one command key.
    expect(splitter).toHaveAttribute('aria-orientation', 'vertical');
    expect(splitter).toHaveAttribute('aria-valuemin', String(KEY_COLUMN_MIN));
  });

  it('⚠ its splitter grows the column as it moves toward the centre', () => {
    everythingOpen();
    frameAtFullWidth();
    const before = usePreferences.getState().panelSizes.lessons;
    // ⚠ `grows="start"`: the column is on the boundary's left, as the explorer's is.
    fireEvent.keyDown(screen.getByTestId('splitter-lessons'), { key: 'ArrowRight' });
    expect(usePreferences.getState().panelSizes.lessons).toBe(before + 8);
    fireEvent.keyDown(screen.getByTestId('splitter-lessons'), { key: 'Home' });
    expect(usePreferences.getState().panelSizes.lessons).toBe(KEY_COLUMN_MIN);
  });

  it('⛔ is opened by its titlebar key, by View ▸ Lessons and by Mod+8 — each drawing it here', async () => {
    renderHook(() => useShortcuts(true));
    render(
      <>
        <PanelButtons />
        <MenuBar />
        <AppFrame />
      </>,
    );
    act(() => {
      useViewport.getState().setWidth(1920);
    });
    const shown = () => screen.queryByTestId('region-lessons') !== null;
    expect(shown()).toBe(false);

    // The titlebar key.
    fireEvent.click(screen.getByTestId('panel-button-lessons'));
    expect(shown(), 'the titlebar key drew nothing').toBe(true);
    fireEvent.click(screen.getByTestId('panel-button-lessons'));
    await waitFor(() => {
      expect(shown()).toBe(false);
    });

    // View ▸ Lessons.
    fireEvent.click(screen.getByTestId('view-menu-button'));
    fireEvent.click(screen.getByTestId('menu-view-lessons'));
    expect(shown(), 'View ▸ Lessons drew nothing').toBe(true);
    fireEvent.click(screen.getByTestId('view-menu-button'));
    fireEvent.click(screen.getByTestId('menu-view-lessons'));
    await waitFor(() => {
      expect(shown()).toBe(false);
    });

    // Mod+8 — ⚠ the physical key (`code`), and this platform's one modifier.
    const press = () => {
      act(() => {
        fireEvent.keyDown(document.body, {
          key: '8',
          code: 'Digit8',
          ctrlKey: !IS_APPLE,
          metaKey: IS_APPLE,
        });
      });
    };
    press();
    expect(shown(), 'Mod+8 drew nothing').toBe(true);
    press();
    await waitFor(() => {
      expect(shown()).toBe(false);
    });
    // ⛔ Never a window: no door of the three asked Rust for one.
    expect(asked.filter((call) => call.name.startsWith('panel_'))).toEqual([]);
  });

  it('⛔ has no way out to a window of its own: its clock and its stage are this window’s', () => {
    everythingOpen();
    frameAtFullWidth();
    expect(screen.getByTestId('region-lessons')).toBeInTheDocument();
    expect(screen.queryByTestId('detach-lessons')).toBeNull();
    expect((DETACHABLE_IDS as readonly string[]).includes('lessons')).toBe(false);
    expect((POPPABLE_IDS as readonly string[]).includes('lessons')).toBe(false);
  });
});

describe('⛔⛔ the stage’s region (TASK-372)', () => {
  beforeEach(() => {
    asked.length = 0;
    resetPanelsForTest();
    resetPreferencesForTest();
    resetMixerForTest();
    resetArrangementForTest();
  });

  it('opens hidden, and once shown is drawn under the arrangement with its CONTENT', () => {
    frameAtFullWidth();
    // ⛔ Hidden by default: three and the models load the first time it opens.
    expect(screen.queryByTestId('region-stage')).toBeNull();
    act(() => {
      usePreferences.getState().update({
        panels: { ...usePreferences.getState().panels, stage: true },
      });
    });
    const region = screen.getByTestId('region-stage');
    expect(region).toHaveAccessibleName('Stage');
    // ⛔ Not a title and a button: the panel itself — here asking for a MIDI track, which a
    // project with none has not got.
    expect(screen.getByTestId('stage-panel')).toBeInTheDocument();
    expect(screen.getByTestId('stage-empty')).toBeInTheDocument();
    // Under the arrangement, its splitter between them.
    expect(screen.getByTestId('region-arrangement').compareDocumentPosition(region)).toBe(
      Node.DOCUMENT_POSITION_FOLLOWING,
    );
  });

  it('⛔ has no way out to a window of its own: its clock and its track are this window’s', () => {
    everythingOpen();
    frameAtFullWidth();
    expect(screen.getByTestId('region-stage')).toBeInTheDocument();
    expect(screen.queryByTestId('detach-stage')).toBeNull();
    expect((DETACHABLE_IDS as readonly string[]).includes('stage')).toBe(false);
    expect((PANEL_IDS as readonly string[]).includes('stage')).toBe(true);
  });
});
