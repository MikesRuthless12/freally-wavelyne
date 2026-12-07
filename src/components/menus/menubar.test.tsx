/**
 * ⛔⛔ **THE MENU BAR'S ITEMS REACH WHAT THEY NAME** — and the surface an Edit
 * command acts on is the one the producer was working in.
 *
 * ▶ CRB2: Transport ▸ Home, End, Pointer and Blade were wired through
 * `runFromMenu('arrangement.*')`, and `commandFor` knows only the `editor.*`
 * gesture set — so all four answered `undefined` and did nothing, while the menu
 * drew them as working items. ⚠ The signature defect in its mirror image: a
 * caller with no mechanism behind it.
 *
 * ▶ CR5: moving the pointer from one open menu to the next re-captured the
 * focused surface *while focus was inside the menu that was open*, so
 * `openedInRoll` came back `false` and *Quantize* chosen from the piano roll
 * quantised the arrangement's clips instead.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ChannelStrip as Strip } from '../../bindings/ChannelStrip';
import type * as ArrangementModule from '../../state/arrangement';
import type * as EditorModule from '../../state/editor';

const { runRollCommand, runEditorCommand } = vi.hoisted(() => ({
  runRollCommand: vi.fn((_command: unknown) => true),
  runEditorCommand: vi.fn((_command: unknown) => undefined),
}));

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

// ⚠ Only the two dispatchers are replaced — `scrollToStart`, `scrollToEnd` and
// `setTool` stay REAL, because what the Transport cases assert is their effect
// on the store, not that something was called.
vi.mock('../../state/editor', async (importOriginal) => ({
  ...(await importOriginal<typeof EditorModule>()),
  runRollCommand,
}));
vi.mock('../../state/arrangement', async (importOriginal) => ({
  ...(await importOriginal<typeof ArrangementModule>()),
  runEditorCommand,
}));

const { MenuBar } = await import('./MenuBar');
const { resetMenusForTest } = await import('./openMenu');
const { resetArrangementForTest } = await import('../../state/arrangement');
const { useArrangement } = await import('../../state/seam');
const { emptyView, FIXTURE_BAR } = await import('../../test/arrangement');
const { useMixer } = await import('../../state/seam');

beforeEach(() => {
  resetMenusForTest();
  resetArrangementForTest();
  runRollCommand.mockClear();
  runEditorCommand.mockClear();
});

/** Opens Transport and presses one of its items. */
function transport(item: string): void {
  fireEvent.click(screen.getByTestId('transport-menu-button'));
  fireEvent.click(screen.getByTestId(item));
}

describe('⛔⛔ Transport ▸ the four items do what they say', () => {
  it('⛔ Home scrolls the arrangement back to bar 1', () => {
    useArrangement.setState({ view: emptyView(), scrollTicks: FIXTURE_BAR * 20 });
    render(<MenuBar />);
    transport('menu-home');
    expect(useArrangement.getState().scrollTicks, 'Home did not move the view').toBe(0);
  });

  it('⛔ End scrolls the arrangement to the end of the content', () => {
    useArrangement.setState({
      view: emptyView({ lengthTicks: FIXTURE_BAR * 400, contentEndTicks: FIXTURE_BAR * 400 }),
      scrollTicks: 0,
    });
    render(<MenuBar />);
    transport('menu-end');
    expect(useArrangement.getState().scrollTicks, 'End did not move the view').toBeGreaterThan(0);
  });

  it('⛔ Pointer takes the pointer tool back from the blade', () => {
    useArrangement.setState({ tool: 'blade' });
    render(<MenuBar />);
    transport('menu-pointer');
    expect(useArrangement.getState().tool).toBe('pointer');
  });

  it('⛔ Blade picks up the blade', () => {
    useArrangement.setState({ tool: 'pointer' });
    render(<MenuBar />);
    transport('menu-blade');
    expect(useArrangement.getState().tool).toBe('blade');
  });
});

describe('⛔⛔ Track ▸ New names the track past the highest number in use', () => {
  // ▶ The menu named a new track by COUNT, exactly as the rack's button did: with
  // "Track 1" and "Track 3" left after deleting Track 2, the next one added was a
  // second "Track 3". ⚠ The rack was fixed through `freshTrackName`; the menu is
  // the other caller of the same rule, and a track added from either place must
  // be indistinguishable from one added from the other.
  it('⛔ adds "Track 4", not a second "Track 3"', async () => {
    const backend = await import('../../lib/backend');
    const asked = vi.mocked(backend.callBackendResult);
    asked.mockClear();
    const strip = (id: number, trackId: string | null, name: string): Strip => ({
      id,
      trackId,
      parentId: null,
      name,
      kind: trackId === null ? 'master' : 'audio',
      gainDb: 0,
      pan: 0,
      mute: false,
      solo: false,
      audible: true,
      meter: null,
      input: null,
      notesFrom: null,
      monitor: false,
      armed: false,
    });
    useMixer.setState({
      strips: [
        strip(0, null, 'Master'),
        strip(1, 'track-a', 'Track 1'),
        strip(3, 'track-c', 'Track 3'),
      ],
      loaded: true,
    });

    render(<MenuBar />);
    fireEvent.click(screen.getByTestId('track-menu-button'));
    fireEvent.click(screen.getByTestId('menu-track-add-audio'));

    const added = asked.mock.calls.find((call) => call[0] === 'mixer_add_track');
    expect(added?.[1], 'the menu named the new track by count').toEqual({
      kind: 'audio',
      name: 'Track 4',
    });
  });
});

describe('⛔⛔ an Edit command acts on the surface that was focused when the bar opened', () => {
  /** The bar, beside a piano-roll region with something focusable in it. */
  function drawWithRoll(): HTMLElement {
    render(
      <>
        <MenuBar />
        <div data-testid="region-editor">
          <button type="button" data-testid="roll-focus">
            roll
          </button>
        </div>
      </>,
    );
    const roll = screen.getByTestId('roll-focus');
    roll.focus();
    return roll;
  }

  it('⛔ hovering from File to Edit keeps the roll as the surface', () => {
    drawWithRoll();

    // A press opens File with the roll focused; focus then moves into the menu.
    fireEvent.click(screen.getByTestId('file-menu-button'));
    expect(screen.getByTestId('file-menu')).toContainElement(document.activeElement as HTMLElement);

    // ⛔ The hover that used to re-ask "where is focus?" — and find the File menu.
    fireEvent.pointerEnter(screen.getByTestId('edit-menu-button'));
    fireEvent.click(screen.getByTestId('menu-quantize'));

    expect(runRollCommand, 'Quantize never reached the piano roll').toHaveBeenCalledTimes(1);
    expect(runEditorCommand, 'Quantize went to the arrangement instead').not.toHaveBeenCalled();
  });

  it('⛔ a REAL press — pointerdown, focus moving to the title, click — keeps the roll', () => {
    // ▶ A pointer press focuses the button it lands on BEFORE `click` fires, so a
    // surface read at `click` always finds the menu title. The `click`-only case
    // above cannot see that; this one fires the sequence a browser does.
    drawWithRoll();
    const title = screen.getByTestId('edit-menu-button');

    fireEvent.pointerDown(title, { button: 0 });
    title.focus();
    fireEvent.click(title, { detail: 1 });
    fireEvent.click(screen.getByTestId('menu-quantize'));

    expect(runRollCommand, 'Quantize never reached the piano roll').toHaveBeenCalledTimes(1);
    expect(runEditorCommand, 'Quantize went to the arrangement instead').not.toHaveBeenCalled();
  });

  it('⚠ with the arrangement focused, Edit still reaches the arrangement', () => {
    render(
      <>
        <MenuBar />
        <button type="button" data-testid="arrangement-focus">
          arrangement
        </button>
      </>,
    );
    screen.getByTestId('arrangement-focus').focus();

    fireEvent.click(screen.getByTestId('edit-menu-button'));
    fireEvent.click(screen.getByTestId('menu-quantize'));

    expect(runRollCommand).not.toHaveBeenCalled();
    expect(runEditorCommand).toHaveBeenCalledTimes(1);
  });
});

describe('⛔ View ▸ Stage (TASK-372)', () => {
  it('shows the stage, which opens hidden, and hides it again', async () => {
    const { usePreferences, resetPreferencesForTest } = await import('../../state/preferences');
    resetPreferencesForTest();
    render(<MenuBar />);
    // ⛔ Hidden until asked for: three and its models load the first time it opens.
    expect(usePreferences.getState().panels.stage).toBe(false);
    const view = () => {
      fireEvent.click(screen.getByTestId('view-menu-button'));
      fireEvent.click(screen.getByTestId('menu-view-stage'));
    };
    view();
    expect(usePreferences.getState().panels.stage).toBe(true);
    view();
    expect(usePreferences.getState().panels.stage).toBe(false);
  });
});

describe('⛔ View ▸ Sheets (TASK-390) and View ▸ Pattern Rack (TASK-398B)', () => {
  /** Opens View and presses one of its items. */
  function view(item: string): void {
    fireEvent.click(screen.getByTestId('view-menu-button'));
    fireEvent.click(screen.getByTestId(item));
  }

  it('⛔ shows the Sheets, which open hidden, and hides them again', async () => {
    const { usePreferences, resetPreferencesForTest } = await import('../../state/preferences');
    resetPreferencesForTest();
    render(<MenuBar />);
    expect(usePreferences.getState().panels.sheets).toBe(false);
    view('menu-view-sheets');
    expect(usePreferences.getState().panels.sheets).toBe(true);
    view('menu-view-sheets');
    expect(usePreferences.getState().panels.sheets).toBe(false);
  });

  it('⛔ the rack is an item again — it hides and shows over the arrangement', async () => {
    // ▶ From 2026-09-16 it was filtered out of View: it swapped the centre with
    // the arrangement. It docks above the arrangement now (TASK-398B).
    const { usePreferences, resetPreferencesForTest } = await import('../../state/preferences');
    resetPreferencesForTest();
    render(<MenuBar />);
    view('menu-view-patterns');
    expect(usePreferences.getState().panels.patterns).toBe(false);
    view('menu-view-patterns');
    expect(usePreferences.getState().panels.patterns).toBe(true);
  });

  it('⚠ the items are labelled with the panels’ own names', () => {
    render(<MenuBar />);
    fireEvent.click(screen.getByTestId('view-menu-button'));
    expect(screen.getByTestId('menu-view-sheets').textContent).toBe('Sheets');
    expect(screen.getByTestId('menu-view-patterns').textContent).toBe('Pattern Rack');
  });
});

describe('⛔ View ▸ Lessons (TASK-401)', () => {
  /** Opens View and presses one of its items. */
  function view(item: string): void {
    fireEvent.click(screen.getByTestId('view-menu-button'));
    fireEvent.click(screen.getByTestId(item));
  }

  it('⛔ shows the Lessons, which open hidden, and hides them again', async () => {
    // ▶ TASK-400's answer (owner, 2026-11-04): *"a titlebar key, View ▸ Lessons,
    // a `Mod+` number, hidden by default"*.
    const { usePreferences, resetPreferencesForTest } = await import('../../state/preferences');
    resetPreferencesForTest();
    render(<MenuBar />);
    expect(usePreferences.getState().panels.lessons).toBe(false);
    view('menu-view-lessons');
    expect(usePreferences.getState().panels.lessons).toBe(true);
    view('menu-view-lessons');
    expect(usePreferences.getState().panels.lessons).toBe(false);
  });

  it('⚠ the item carries the panel’s own name, after the Sheets', () => {
    render(<MenuBar />);
    fireEvent.click(screen.getByTestId('view-menu-button'));
    const item = screen.getByTestId('menu-view-lessons');
    expect(item.textContent).toBe('Lessons');
    expect(screen.getByTestId('menu-view-sheets').compareDocumentPosition(item)).toBe(
      Node.DOCUMENT_POSITION_FOLLOWING,
    );
  });
});
