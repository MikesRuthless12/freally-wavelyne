/**
 * EXP-04 — removal (§ 5), and the key the transport owns (§ 7).
 *
 * ⛔ **§ 9 gates 8, 9 and 10 live here.** Gate 8: a folder is listed by its name
 * and its path appears only as a title. Gate 9: removing a folder removes
 * exactly that row and touches no file. Gate 10: `Space` originating inside a
 * browser row reaches the transport handler.
 *
 * ⛔⛔ **GATE 10 IS THE ONE THIS FILE EXISTS FOR, AND IT WAS RED WHEN IT WAS
 * WRITTEN.** Wavelyne had **no `Space` binding at all** — not a broken one, none —
 * so the space bar did nothing anywhere in the product, and every browser row
 * was a `<button>` that swallowed it into its own activation. Both halves were
 * built in the same commit as this file: the binding in `SHORTCUTS`, and the
 * row standing down from a key that was never a row's to take.
 *
 * ⚠ **The bounds of § 6 are NOT gated here.** They are Rust —
 * `MAX_ROOTS_ADDED` and `MAX_ROOTS_CARRIED` in `crates/wavelyne-app/src/preview.rs`
 * — and `the_two_bounds_move_together` is the assertion § 9 gate 6 asks for.
 * Gating a constant twice in two languages is two numbers that can disagree.
 *
 * ⛔⛔ **`fireEvent`, NOT `userEvent`, AND THAT IS DELIBERATE.** `userEvent`'s
 * keyboard dispatches at the element **it** believes is focused, which it learns
 * from its own interactions — a plain `element.focus()` is invisible to it, so
 * every key in this file landed on `document.body` and every assertion below
 * passed or failed for a reason that had nothing to do with the browser. These
 * gates are about *which element a key arrives at*, so the target is named
 * rather than inferred.
 */

import { fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { Browser } from './Browser';
import type { Home } from '../../bindings/Home';
import { resetBrowserForTest, useBrowser } from '../../state/browser';
import { resetPreviewForTest } from '../../state/preview';

vi.mock('../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve(undefined)),
}));

const { callBackend } = await import('../../lib/backend');

const ORCHID = 'D:\\Packs\\Soundlab — Orchid';
const SPLICE = 'C:\\Users\\mike\\Splice';

const HOME: Home = {
  places: [
    { place: 'instruments', labelKey: 'places.instruments', count: 14, needsNotes: true },
    { place: 'drumPacks', labelKey: 'places.drumPacks', count: 11, needsNotes: false },
    { place: 'audioEffects', labelKey: 'places.audioEffects', count: 45, needsNotes: false },
    { place: 'midiEffects', labelKey: 'places.midiEffects', count: 16, needsNotes: true },
    { place: 'plugins', labelKey: 'places.plugins', count: 3, needsNotes: false },
  ],
  roots: [
    // ⚠ An unplugged external drive, and a folder that is there.
    { name: 'Orchid', path: ORCHID, available: false },
    { name: 'Splice', path: SPLICE, available: true },
  ],
  kits: [],
};

beforeEach(() => {
  resetBrowserForTest();
  resetPreviewForTest();
  vi.mocked(callBackend).mockClear();
  useBrowser.setState({ home: HOME });
});

const rootRows = (): HTMLElement[] =>
  within(screen.getByTestId('browser-roots')).getAllByRole('button');

/**
 * The nth folder row.
 *
 * ⚠ **It throws rather than answering `undefined`.** `noUncheckedIndexedAccess`
 * is on, and the alternative is a `!` on every line below — which silences the
 * compiler about the one thing worth knowing: that the row this gate is about
 * was not rendered at all.
 */
function rootRow(index: number): HTMLElement {
  const row = rootRows()[index];
  if (row === undefined) throw new Error(`no folder row at ${index}`);
  return row;
}

/** Every command the page asked the backend for, in order. */
const commands = (): string[] => vi.mocked(callBackend).mock.calls.map((call) => call[0]);

/** The first keyboard event a spy saw, or a failure that says it saw none. */
function only(seen: KeyboardEvent[]): KeyboardEvent {
  const [event] = seen;
  if (event === undefined) throw new Error('no keydown reached the window');
  return event;
}

describe('gate 8 — a folder is its NAME, and the path is only a title', () => {
  it('draws the name and puts the full path on the hover title', () => {
    render(<Browser />);

    const orchid = rootRow(0);
    // ⚠ The name, not the path — *"folder NAMES, never paths"*, § 3.
    expect(orchid.textContent).toContain('Orchid');
    expect(orchid.textContent).not.toContain('D:\\Packs');
    // ⛔ And the path stays reachable, for two folders that share a name — on the
    // kit's tooltip (TASK-437I).
    expect(orchid.getAttribute('data-tip')).toBe(ORCHID);
  });

  it('⛔ an unplugged drive keeps its place and is marked with a WORD', () => {
    render(<Browser />);

    // ⚠ Not removed, and not merely greyed: § 9 forbids colour-only meaning,
    // and the row's own name is the thing sitting right next to the mark.
    expect(rootRows()).toHaveLength(2);
    expect(screen.getAllByTestId('browser-root-gone')).toHaveLength(1);
  });
});

describe('gate 9 — removing a folder removes that row and touches no file', () => {
  it('right-click forgets the folder, and asks the backend to FORGET it', () => {
    render(<Browser />);

    fireEvent.contextMenu(rootRow(0));

    // ⛔ **`browser_forget`, and the name of the command is the assertion.** It
    // removes the *record*, not the folder — nothing on disk is touched, and a
    // command called `delete` would be describing a different product.
    expect(vi.mocked(callBackend)).toHaveBeenCalledWith('browser_forget', { path: ORCHID });
  });

  it('Delete on a row forgets it', () => {
    render(<Browser />);

    fireEvent.keyDown(rootRow(1), { key: 'Delete' });

    expect(vi.mocked(callBackend)).toHaveBeenCalledWith('browser_forget', { path: SPLICE });
  });

  it('⛔ Backspace does too, because a MacBook has no Delete key', () => {
    // ▶ § 5 says **both**, and this half is not a nicety: the key labelled
    // *delete* on an Apple laptop sends `Backspace`. Binding `Delete` alone
    // leaves every MacBook unable to remove a folder at all, and it cannot be
    // fixed by rebinding — the key does not exist to bind. ⚠ Same pair and same
    // reason as `Shortcut.also` on `editor.delete`.
    render(<Browser />);

    fireEvent.keyDown(rootRow(1), { key: 'Backspace' });

    expect(vi.mocked(callBackend)).toHaveBeenCalledWith('browser_forget', { path: SPLICE });
  });

  it('removes EXACTLY that row — one command, for one path', () => {
    render(<Browser />);

    fireEvent.keyDown(rootRow(0), { key: 'Delete' });

    // ⚠ **One `browser_forget`, not two.** A gesture wired from both the key
    // handler and a click handler is the shape of TASK-091's second recorded
    // bug, and it would remove a folder and then fail to remove the next one.
    expect(commands().filter((name) => name === 'browser_forget')).toHaveLength(1);
    expect(vi.mocked(callBackend)).not.toHaveBeenCalledWith('browser_forget', { path: SPLICE });
  });

  it('states the gesture on screen, because it is invisible until it happens', () => {
    render(<Browser />);

    // ⚠ **A library setting rather than an edit**, so it is not on the undo
    // stack — which is exactly why the gesture has to be written down. § 5.
    expect(screen.getByText(/right-click|delete/i)).toBeTruthy();
  });

  it('⛔ asks for NO confirmation — it removes a row from a list', () => {
    render(<Browser />);

    fireEvent.contextMenu(rootRow(0));

    // § 5: no dialog, because nothing on disk is touched. A confirmation here
    // would teach a producer to click through the confirmations that matter.
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(screen.queryByRole('alertdialog')).toBeNull();
  });
});

describe('gate 10 — Space belongs to the transport, not to a row', () => {
  it('⛔⛔ a row does NOT activate on Space, and the key still reaches the window', () => {
    render(<Browser />);

    // ⚠ **Watched from the window**, which is where the transport's listener
    // lives. Asserting only that the row did not activate proves half of it,
    // and the half that matters is that the key ARRIVES somewhere useful.
    const seen: KeyboardEvent[] = [];
    const spy = (event: KeyboardEvent) => seen.push(event);
    window.addEventListener('keydown', spy);

    fireEvent.keyDown(rootRow(1), { key: ' ', code: 'Space' });

    window.removeEventListener('keydown', spy);

    expect(seen).toHaveLength(1);
    // ⛔⛔ **`defaultPrevented` is TRUE, and that is the correct answer** — the
    // row suppressed its own activation. It is precisely why the transport's
    // handler in `useShortcuts` must NOT carry a `defaultPrevented` guard the
    // way the arrangement's and the editor's do: here that guard would read the
    // row's own stand-down as somebody else's claim on the key, and stand down
    // from the one case the rule was written for.
    expect(only(seen).defaultPrevented).toBe(true);
    // ⛔ And the row did not navigate. A row that both stood down AND activated
    // would satisfy the assertion above and still be the bug.
    expect(commands()).not.toContain('preview_browse');
  });

  it('⛔ Space was the ONLY key taken — Enter is untouched', () => {
    render(<Browser />);

    const seen: KeyboardEvent[] = [];
    const spy = (event: KeyboardEvent) => seen.push(event);
    window.addEventListener('keydown', spy);

    fireEvent.keyDown(rootRow(1), { key: 'Enter' });

    window.removeEventListener('keydown', spy);

    // ▶ ARIA agrees rather than being worked around: an `option` and a
    // `treeitem` are chosen with `Enter` and the arrows, never with `Space`.
    // ⚠ Asserted as *not suppressed* rather than as a navigation, because
    // synthesising a click from Enter is the browser's job and jsdom does not
    // do it — a test that asserted the navigation would be testing jsdom.
    expect(only(seen).defaultPrevented).toBe(false);
  });

  it('clicking a row still opens it — nothing was lost making Space work', () => {
    render(<Browser />);

    fireEvent.click(rootRow(1));

    expect(vi.mocked(callBackend)).toHaveBeenCalledWith('preview_browse', { path: SPLICE });
  });

  it('⛔ a real button in the pane KEEPS the space bar', () => {
    // ⛔⛔ **The other half of § 7's last sentence.** *"A global handler that
    // stands down for 'any button' will swallow this fix — it must stand down
    // for buttons that are NOT rows of a composite widget."* Read from this
    // side: `+ Add Folder` is an ordinary button, every platform activates one
    // with the space bar, and taking that away would be fixing the browser by
    // breaking the button next to it.
    render(<Browser />);

    const seen: KeyboardEvent[] = [];
    const spy = (event: KeyboardEvent) => seen.push(event);
    window.addEventListener('keydown', spy);

    fireEvent.keyDown(screen.getByTestId('browser-add-folder'), { key: ' ', code: 'Space' });

    window.removeEventListener('keydown', spy);

    expect(only(seen).defaultPrevented).toBe(false);
  });
});

describe('§ 4 — the library controls belong to Categories, not to a folder', () => {
  // ⛔⛔ **ALREADY TRUE WHEN EXP-04 STARTED, AND GATED ANYWAY.** § 8 lists "the
  // removal of the tab strip, the toolbar button and the category pills" as
  // EXP-04's work; EXP-03's rewrite had already done it — there is no tab strip
  // anywhere in this component, and `+ Add Folder` and the roots list are
  // already inside the `categories` branch. ⚠ **Read the code before believing
  // a document about how much is left**, which is EXP-03's own lesson arriving
  // a second time.
  //
  // ▶ Written as a gate because *"already true"* is a claim with nothing
  // holding it: the next person to add a toolbar above the tree would be adding
  // exactly what § 4 removed, and nothing would say so.

  it('a folder view carries no Add Folder button and no roots list', () => {
    // ⚠ **Set BEFORE the render, not after.** A `setState` after mounting
    // needs an `act` to flush, and without one the assertion below reads the
    // Categories screen and passes or fails for the wrong reason.
    useBrowser.setState({
      history: { entries: [{ kind: 'categories' }, { kind: 'folder', path: SPLICE }], cursor: 1 },
    });
    render(<Browser />);

    // ⛔ *"A toolbar above the tree that adds folders is a control about the
    // LIBRARY sitting on top of a view about ONE folder."*
    expect(screen.queryByTestId('browser-add-folder')).toBeNull();
    expect(screen.queryByTestId('browser-roots')).toBeNull();
  });

  it('⛔ there is no tab strip on any destination', () => {
    render(<Browser />);

    // ▶ Owner's ruling, 2026-08-29: the destinations are places you navigate
    // to, not views of one thing. A `tablist` anywhere in this pane is that
    // decision being made a second time, by a control.
    expect(screen.queryByRole('tablist')).toBeNull();
    expect(screen.queryAllByRole('tab')).toHaveLength(0);
  });

  it('Categories keeps both, because that is where they moved TO', () => {
    render(<Browser />);

    expect(screen.getByTestId('browser-add-folder')).toBeTruthy();
    expect(screen.getByTestId('browser-roots')).toBeTruthy();
  });
});
