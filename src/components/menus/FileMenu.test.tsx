/**
 * The File menu, and the four states it has to draw.
 *
 * ⛔ **The tests that matter here are the ones about a state nobody looks at on
 * the happy path**: a project a newer Wavelyne wrote, and a recovery offer after a
 * crash. Both are reachable only by doing something unusual, and both are the
 * moment a producer is most likely to lose work.
 *
 * ⚠ Watched failing: removing the `disabled` from *Save* turns
 * `a read-only project cannot be saved in place` red; removing the
 * `problem.path` branch turns `a newer project offers read-only` red; and
 * dropping `data-present` turns `a missing project greys out` red.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { resetSessionCardForTest, useSessionCard } from '../../state/sessionCard';

import type { ProjectSummary } from '../../bindings/ProjectSummary';
import { useProject } from '../../state/project';

import { FileMenu } from './FileMenu';
import { MenuBar } from './MenuBar';
import { resetMenusForTest } from './openMenu';

const { callBackend, callBackendResult, hasBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined),
  ),
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve({}),
  ),
  hasBackend: vi.fn(() => false),
}));

vi.mock('../../lib/backend', () => ({ callBackend, callBackendResult, hasBackend }));

/** A summary with everything false, so each test says only what it is about. */
function summary(overrides: Partial<ProjectSummary> = {}): ProjectSummary {
  return {
    name: 'Untitled',
    path: null,
    dirty: false,
    readOnly: false,
    trackCount: 4,
    clipCount: 0,
    patternCount: 0,
    canUndo: false,
    canRedo: false,
    undoLabelKey: null,
    redoLabelKey: null,
    operations: 0,
    // ⚠ **A `number`, and that is what actually arrives.** Tauri's IPC is
    // JSON: serde writes a Rust `u64` as a JSON number and `JSON.parse`
    // produces a `number`. The binding used to say `bigint`, which was a type
    // that was wrong at runtime and only failed at the first arithmetic — see
    // the `bigint` gate in `scripts/check-bindings.mjs`.
    flushIntervalMs: 3000,
    ...overrides,
  };
}

afterEach(() => {
  resetSessionCardForTest();
});

beforeEach(() => {
  // ⛔⛔ **Which menu is open is now the BAR's state, not each menu's.**
  // ⚠ It is module-level, so without this a test that left the Edit menu
  // open makes the next one's File menu closed — and the failure reads as a
  // missing item rather than as leaked state. See `openMenu.ts`.
  resetMenusForTest();
  callBackend.mockClear();
  callBackendResult.mockClear();
  useProject.setState({
    summary: undefined,
    recent: { entries: [] },
    recovery: undefined,
    problem: undefined,
  });
});

describe('the File menu', () => {
  it('names the project, and marks unsaved work with a shape rather than a colour', () => {
    // ⛔ Part D: no colour-only meaning. A producer who cannot distinguish the
    // accent from the body colour still has to be able to see the project is
    // dirty.
    useProject.setState({ summary: summary({ name: 'Night session', dirty: true }) });
    // ⚠ The bar, not the File menu: the name moved out of it on 2026-09-09
    // so it could sit after all six menus rather than between File and Edit.
    render(<MenuBar />);

    expect(screen.getByTestId('project-name')).toHaveTextContent('Night session');
    expect(screen.getByTestId('project-dirty')).toBeInTheDocument();
  });

  it('shows no unsaved marker on a project with nothing to save', () => {
    useProject.setState({ summary: summary({ dirty: false }) });
    render(<MenuBar />);
    expect(screen.queryByTestId('project-dirty')).not.toBeInTheDocument();
  });

  /**
   * ⛔ **The menu must never show its own template.**
   *
   * ⚠ `project.undo` is `"Undo {{gesture}}"`, and with nothing to undo the
   * label used to be rendered with **no interpolation at all** — so a producer
   * who had just opened Wavelyne read a literal `Undo {{gesture}}` in the File
   * menu. Found by driving the shipped binary at Phase Gate 4.
   *
   * ⛔ `locales.test.ts` cannot catch this: it proves all eighteen catalogues
   * carry the same keys, which they did. An unfilled placeholder is a *use*
   * error, and this is the only test that looks at what is actually drawn.
   */
  it('⛔ never shows a raw {{placeholder}} when there is nothing to undo', () => {
    useProject.setState({
      summary: summary({ canUndo: false, undoLabelKey: null, canRedo: false, redoLabelKey: null }),
    });
    // ⛔ Undo and Redo live in **Edit** now, where they belong. The assertion
    // is unchanged — only the menu that carries them moved.
    render(<MenuBar />);
    fireEvent.click(screen.getByTestId('edit-menu-button'));

    for (const id of ['menu-undo', 'menu-redo']) {
      const item = screen.getByTestId(id);
      expect(item.textContent ?? '').not.toContain('{{');
      // ⚠ And not left with the gap the gesture used to fill: "Undo ", with a
      // trailing space, is the half-fix that reads as a rendering fault.
      expect(item.textContent).toBe((item.textContent ?? '').trim());
    }
    expect(screen.getByTestId('menu-undo')).toHaveTextContent(/^Undo$/u);
  });

  it('greys out undo until there is something to undo, and names the gesture', () => {
    useProject.setState({ summary: summary({ canUndo: true, undoLabelKey: 'op.addTrack' }) });
    render(<MenuBar />);
    fireEvent.click(screen.getByTestId('edit-menu-button'));

    const undo = screen.getByTestId('menu-undo');
    expect(undo).toBeEnabled();
    // ⚠ "Undo Add track", not "Undo" — the key came from Rust and this side
    // translated it.
    // ⛔ And no placeholder survives into what a producer reads — see the empty
    // case below, which is where that went wrong.
    expect(undo).toHaveTextContent('Add track');
    expect(screen.getByTestId('menu-redo')).toBeDisabled();
  });

  it('a read-only project cannot be saved in place', () => {
    // ⛔ A save from a project a newer Wavelyne wrote would write this build's
    // schema and drop everything it did not understand. *Save as* stays, because
    // writing a copy somewhere else is the producer's call.
    useProject.setState({ summary: summary({ readOnly: true, path: '/songs/newer.wavelyne' }) });
    render(<MenuBar />);

    expect(screen.getByTestId('project-read-only')).toBeInTheDocument();
    fireEvent.click(screen.getByTestId('file-menu-button'));
    expect(screen.getByTestId('menu-save')).toBeDisabled();
    expect(screen.getByTestId('menu-save-as')).toBeEnabled();
  });

  it('states how much a power cut could cost', () => {
    // ⚠ "Your work is always saved" is a promise, and this is the size of the
    // asterisk on it. The number comes from Rust so the two cannot drift.
    useProject.setState({ summary: summary({ flushIntervalMs: 3000 }) });
    render(<FileMenu />);
    fireEvent.click(screen.getByTestId('file-menu-button'));
    expect(screen.getByTestId('flush-window')).toHaveTextContent('3');
  });

  it('offers a recovery rather than applying one, and says the file is untouched', () => {
    // ⛔ Replaying a journal over somebody's saved file without asking is the
    // version of this feature that destroys work instead of saving it.
    useProject.setState({
      summary: summary(),
      recovery: {
        name: 'Night session',
        path: '/songs/night.wavelyne',
        replayed: 12,
        endedMidRecord: true,
        skipped: 0,
        fromUnsavedSession: false,
      },
    });
    render(<FileMenu />);

    const offer = screen.getByTestId('recovery-offer');
    expect(offer).toHaveTextContent('Night session');
    expect(offer).toHaveTextContent('12');
    // ⛔ The sentence that makes the choice safe to make.
    expect(offer).toHaveTextContent('has not been changed');
    expect(screen.getByTestId('recovery-accept')).toBeInTheDocument();
    expect(screen.getByTestId('recovery-discard')).toBeInTheDocument();
  });

  it('⛔⛔ an ORPHAN says it has no file, instead of a sentence that is false', () => {
    // ⛔⛔ **OWNER-C2.** ▶ An orphan is the work of a session that was NEVER
    // SAVED, so there is no saved project — and the ordinary note says *"Your
    // saved project has not been changed"*, which would be describing a file
    // that does not exist. ⚠ A reassurance that is not true is worse than none:
    // the producer is deciding whether to trust this dialog with an afternoon of
    // work.
    useProject.setState({
      summary: summary(),
      recovery: {
        name: 'Untitled',
        path: null,
        replayed: 12,
        endedMidRecord: true,
        skipped: 0,
        fromUnsavedSession: true,
      },
    });
    render(<FileMenu />);

    expect(screen.getByTestId('recovery-note')).not.toHaveTextContent('has not been changed');
    expect(screen.getByTestId('recovery-note')).toHaveTextContent('no file yet');
    expect(screen.getByTestId('recovery-body')).toHaveTextContent('never saved');
    // ⚠ Both gestures are still there: an offer nobody can act on is not an offer.
    expect(screen.getByTestId('recovery-accept')).toBeInTheDocument();
    expect(screen.getByTestId('recovery-discard')).toBeInTheDocument();
  });

  it('a newer project names both versions and offers read-only', () => {
    // ⛔ FR-010. A refusal with no way forward is a dead end rather than an
    // error, which is why the offer is attached to the message.
    useProject.setState({
      summary: summary(),
      problem: {
        message:
          'this project was saved by Wavelyne 9.9.9 using project format 2, and this Wavelyne reads format 1. It can be opened read-only.',
        path: '/songs/newer.wavelyne',
      },
    });
    render(<FileMenu />);

    const problem = screen.getByTestId('project-problem');
    expect(problem).toHaveTextContent('9.9.9');
    expect(problem).toHaveTextContent('format 2');
    expect(problem).toHaveTextContent('format 1');
    expect(screen.getByTestId('problem-read-only')).toBeInTheDocument();
  });

  it('a problem with no file behind it offers no read-only', () => {
    // ⚠ "The takes folder is not writable" has no path to reopen, and a button
    // that cannot work is worse than no button.
    useProject.setState({ summary: summary(), problem: { message: 'the disk is full' } });
    render(<FileMenu />);
    expect(screen.queryByTestId('problem-read-only')).not.toBeInTheDocument();
    expect(screen.getByTestId('problem-dismiss')).toBeInTheDocument();
  });

  it('the recent list has a designed empty state', () => {
    // ⛔ All four states are designed. A first run has no recent projects and a
    // blank rectangle reads as a bug.
    useProject.setState({ summary: summary(), recent: { entries: [] } });
    render(<FileMenu />);
    fireEvent.click(screen.getByTestId('file-menu-button'));
    expect(screen.getByTestId('recent-empty')).toBeInTheDocument();
  });

  it('a missing project greys out and keeps its row', () => {
    // ⛔ A row that vanished cannot come back when the drive is plugged in
    // again, which is why a missing file is marked rather than removed.
    useProject.setState({
      summary: summary(),
      recent: {
        entries: [
          { path: '/here/one.wavelyne', name: 'One', lastOpened: 1, present: true },
          { path: '/gone/two.wavelyne', name: 'Two', lastOpened: 1, present: false },
        ],
      },
    });
    render(<FileMenu />);
    fireEvent.click(screen.getByTestId('file-menu-button'));

    const rows = screen.getAllByTestId('recent-row');
    expect(rows).toHaveLength(2);
    expect(rows[1]).toHaveAttribute('data-present', 'false');
    // ⚠ Its *Open* is disabled and its *Show in folder* is not — revealing where
    // it was is how somebody works out which drive to plug in.
    expect(screen.getAllByTestId('recent-open')[1]).toBeDisabled();
    expect(screen.getAllByTestId('recent-reveal')[1]).toBeEnabled();
  });

  it('closes on Escape', () => {
    // ⚠ A popover a keyboard user cannot leave is worse than no popover.
    useProject.setState({ summary: summary() });
    render(<FileMenu />);
    fireEvent.click(screen.getByTestId('file-menu-button'));
    expect(screen.getByTestId('file-menu')).toBeInTheDocument();

    // ⚠ On the popover, not on `document`. The shared contract scopes the key
    // to the surface that owns it rather than hijacking `Escape` for the whole
    // window — which is what stops two open dialogs both closing on one press.
    fireEvent.keyDown(screen.getByTestId('file-menu'), { key: 'Escape' });
    expect(screen.queryByTestId('file-menu')).not.toBeInTheDocument();
  });

  it('asks Rust for the project, the recent list and any recovery when it mounts', () => {
    // ⛔ A producer whose machine died mid-take must be told before they touch
    // anything, which means the read happens on mount rather than on the first
    // press of the menu.
    render(<FileMenu />);
    const asked = callBackend.mock.calls.map((call) => String(call[0]));
    expect(asked).toContain('project_summary');
    expect(asked).toContain('project_recent');
    expect(asked).toContain('project_recovery_offer');
  });

  /**
   * ⛔⛔ **THE COMPANION EXPORT HAS A CALLER** — TASK-125, § F-29.
   *
   * ▶ The renderer, the SMF writer, the tempo map and the README are worth
   * nothing if no menu item reaches them. `bounce::render` sat in this tree with
   * only a test calling it; this is what stops the companion export joining it.
   *
   * ▶ **Watch it go red**: delete the `menu-export-companion` button from
   * `FileMenu.tsx`, or empty `exportCompanion()` in `state/project.ts`.
   */
  it('⛔⛔ File ▸ Export companion folder reaches export_companion', async () => {
    render(<FileMenu />);
    fireEvent.click(screen.getByTestId('file-menu-button'));

    const item = screen.getByTestId('menu-export-companion');
    expect(item).toBeEnabled();

    await act(async () => {
      fireEvent.click(item);
      await Promise.resolve();
    });

    const asked = callBackendResult.mock.calls.map((call) => String(call[0]));
    expect(asked, 'the menu item reached nothing').toContain('export_companion');
  });

  /**
   * ⛔⛔ **THE SESSION CARD HAS A CALLER.** § F-31 gives it two doors — a chord
   * and a menu item — and this project has shipped a whole phase whose only door
   * was never mounted. The chord is covered by `shortcuts.test.ts`'s registry
   * gates; this is the menu half.
   *
   * ▶ **Watch it go red**: delete the `menu-session-card` button, or point its
   * `onClick` at something else.
   */
  it('⛔⛔ File ▸ Session card opens the card', async () => {
    render(<FileMenu />);
    fireEvent.click(screen.getByTestId('file-menu-button'));

    expect(useSessionCard.getState().open).toBe(false);

    await act(async () => {
      fireEvent.click(screen.getByTestId('menu-session-card'));
      await Promise.resolve();
    });

    expect(useSessionCard.getState().open, 'the menu item did not open the card').toBe(true);
    const asked = callBackend.mock.calls.map((call) => String(call[0]));
    expect(asked, 'the card was opened but read no facts').toContain('session_card_facts');
  });
});

describe('the menu bar opens on hover once it is open', () => {
  /**
   * ⛔⛔ **THE WHOLE ASK, AND IT WAS IMPOSSIBLE BEFORE.**
   *
   * ▶ Owner, 2026-09-17: *"move the mouse to the left or right to the next menu
   * and it opens it up and the next one and the next one"*. Every menu held its
   * OWN open state, so none could see that another was open — and "open on hover,
   * but only if one already is" is a question about the bar.
   */
  it('⛔⛔ moving along the row opens the next menu, and the one after that', () => {
    render(<MenuBar />);

    // Nothing is open, so crossing the bar must do nothing at all.
    fireEvent.pointerEnter(screen.getByTestId('edit-menu-button'));
    expect(screen.queryByTestId('edit-menu')).toBeNull();

    // A press opens the first one.
    fireEvent.click(screen.getByTestId('file-menu-button'));
    expect(screen.getByTestId('file-menu')).toBeInTheDocument();

    // ⚠ And from here the pointer alone carries it along the row.
    fireEvent.pointerEnter(screen.getByTestId('edit-menu-button'));
    expect(screen.getByTestId('edit-menu')).toBeInTheDocument();
    expect(screen.queryByTestId('file-menu'), 'two menus were open at once').toBeNull();

    // ⚠ "and the next one and the next one" — it keeps following.
    fireEvent.pointerEnter(screen.getByTestId('file-menu-button'));
    expect(screen.getByTestId('file-menu')).toBeInTheDocument();
    expect(screen.queryByTestId('edit-menu')).toBeNull();
  });

  /**
   * ⛔ **The first of the two dismissals the owner named**: *"until i click off
   * the menus or click the menu's name at the top"*.
   */
  it('⛔ pressing the open menu’s own title closes the bar', () => {
    render(<MenuBar />);
    fireEvent.click(screen.getByTestId('file-menu-button'));
    expect(screen.getByTestId('file-menu')).toBeInTheDocument();

    fireEvent.click(screen.getByTestId('file-menu-button'));
    expect(screen.queryByTestId('file-menu')).toBeNull();

    // ⚠ And hovering afterwards does NOT reopen it — the bar is closed, so the
    // pointer is back to meaning nothing.
    fireEvent.pointerEnter(screen.getByTestId('edit-menu-button'));
    expect(screen.queryByTestId('edit-menu')).toBeNull();
  });

  /**
   * ⛔ **The same press, with the `pointerdown` a real one starts with.**
   *
   * ▶ `FileMenu` had its own copy of the popover, and its outside-press handler
   * did not exclude the trigger: the `pointerdown` closed the menu and the
   * `click` that followed toggled it open again. The case above fires `click`
   * alone, which is why it stayed green. ▶ **Watch it go red**: drop the
   * `button.current?.contains` line from `Menu.tsx`.
   */
  it('⛔ a real press on the open File title closes it rather than reopening it', () => {
    render(<MenuBar />);
    const title = screen.getByTestId('file-menu-button');
    fireEvent.click(title);
    expect(screen.getByTestId('file-menu')).toBeInTheDocument();

    fireEvent.pointerDown(title);
    fireEvent.click(title);
    expect(screen.queryByTestId('file-menu')).toBeNull();
  });
});
