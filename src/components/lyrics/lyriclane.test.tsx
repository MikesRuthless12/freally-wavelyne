/**
 * ⛔ **The Lyric Lane's own gestures, one defect each** — the code-review pass of
 * 2026-09-24 (CRB4, CRB9, CRB-other).
 *
 * ⚠ `lyricwiring.test.tsx` proves the lane has a caller and that each button
 * reaches the one door; this file proves the doors are knocked on only when they
 * should be — a line nobody changed, a sheet the producer is no longer looking
 * at — and that the blocks sit under the ticks they belong to in Arabic.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { LyricView } from '../../bindings/LyricView';
import { resetArrangementForTest, useArrangement } from '../../state/arrangement';
import { refreshLyrics, resetLyricsForTest } from '../../state/lyrics';
import { resetMetersForTest } from '../../state/meters';
import { useMixer } from '../../state/seam';
import { FIXTURE_BAR, FIXTURE_PPQ } from '../../test/arrangement';
import { tickToX } from '../arrangement/layout';

import { LyricLane } from './LyricLane';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve<unknown>(undefined),
  ),
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve<{ value?: unknown; error?: string }>({ value: undefined }),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: vi.fn(() => false),
}));

const TRACK_A = '11111111-2222-3333-4444-555555555555';
const TRACK_B = '11111111-2222-3333-4444-666666666666';

/** A sheet on `track`, two lines a bar apart, with `snapshots` takes cut against it. */
function sheet(track: string, snapshots = 0): LyricView {
  return {
    track,
    trackName: track === TRACK_A ? 'Lead vocal' : 'Harmony',
    ppq: FIXTURE_PPQ,
    punch: null,
    snapshots,
    lyrics: {
      id: `${track.slice(0, 8)}-8888-7777-6666-555555555555`,
      linkedTrackId: track,
      name: track === TRACK_A ? 'Verse A' : 'Verse B',
      lines: [
        {
          startTick: 0,
          endTick: FIXTURE_BAR,
          text: track === TRACK_A ? 'cold iron under doors' : 'salt on the window',
          // ⚠ Timed syllables: what a `setLine` would wipe.
          syllables: [
            { tick: 0, text: 'cold ' },
            { tick: FIXTURE_PPQ, text: 'iron ' },
          ],
        },
        {
          startTick: FIXTURE_BAR * 2,
          endTick: FIXTURE_BAR * 3,
          text: 'the second line',
          syllables: [],
        },
      ],
    },
  };
}

let views: Record<string, LyricView> = {};

/** Every `lyrics_edit` the lane sent. */
function edits(): { kind?: string; text?: string; line?: number }[] {
  return vi
    .mocked(callBackendResult)
    .mock.calls.filter(([name]) => name === 'lyrics_edit')
    .map(([, args]) => args?.edit as { kind?: string; text?: string; line?: number });
}

async function settle(): Promise<void> {
  await act(async () => {
    for (let flush = 0; flush < 4; flush += 1) await Promise.resolve();
  });
}

beforeEach(() => {
  resetArrangementForTest();
  resetLyricsForTest();
  resetMetersForTest();
  views = { [TRACK_A]: sheet(TRACK_A), [TRACK_B]: sheet(TRACK_B) };
  vi.mocked(callBackend).mockClear();
  vi.mocked(callBackendResult).mockClear();
  vi.mocked(callBackend).mockImplementation((command: string, args?: Record<string, unknown>) =>
    Promise.resolve(command === 'lyrics_view' ? views[String(args?.track)] : undefined),
  );
  act(() => {
    useMixer.setState({ selected: TRACK_A });
  });
});

afterEach(() => {
  document.documentElement.removeAttribute('dir');
  act(() => {
    resetLyricsForTest();
  });
});

describe('the line editor', () => {
  /**
   * ⛔⛔ **CRB4 — TABBING THROUGH A LINE WIPED ITS TIMING.**
   *
   * ▶ `onBlur` always sent `setLine`, and Rust's `SetLine` clears the line's
   * syllables — so clicking a block and tabbing past its words, changing
   * nothing, threw away every syllable a producer had placed, added an undo
   * step, and sent the edit to the room.
   */
  it('⛔ sends nothing when the words did not change', async () => {
    render(<LyricLane />);
    await settle();
    fireEvent.click(screen.getByTestId('lyric-block-0'));
    await settle();

    const field = screen.getByTestId('lyric-line-text');
    fireEvent.focus(field);
    fireEvent.blur(field);
    await settle();
    expect(edits(), 'a blur with nothing changed wiped the line').toEqual([]);
  });

  it('⚠ and still sends the words when they did', async () => {
    render(<LyricLane />);
    await settle();
    fireEvent.click(screen.getByTestId('lyric-block-0'));
    await settle();

    const field = screen.getByTestId('lyric-line-text');
    fireEvent.change(field, { target: { value: 'cold iron under floors' } });
    fireEvent.blur(field);
    await settle();
    expect(edits()).toEqual([{ kind: 'setLine', line: 0, text: 'cold iron under floors' }]);
  });
});

/**
 * ⛔⛔ **398.2 T1 — A CHANGE FROM ELSEWHERE THREW AWAY WHAT WAS BEING TYPED.**
 *
 * ▶ The editor was keyed by the line's words, so a peer's edit, an Undo from the menu or an
 * import remounted it mid-typing: the draft was gone, and never sent (an unmount is no blur).
 * ⚠ Watched failing: the field showed the other words, and no notice said so.
 */
describe('a line changed from elsewhere while it is typed', () => {
  /** The lane open on line 0, the producer's own words typed and not sent. */
  async function typing(): Promise<HTMLElement> {
    render(<LyricLane />);
    await settle();
    fireEvent.click(screen.getByTestId('lyric-block-0'));
    await settle();
    const field = screen.getByTestId('lyric-line-text');
    fireEvent.focus(field);
    fireEvent.change(field, { target: { value: 'cold iron under floors' } });
    return field;
  }

  /** Somebody else's edit to line 0 (a peer, an Undo from the menu, an import), read back. */
  async function changedElsewhere(text: string): Promise<void> {
    const was = views[TRACK_A]!;
    const lines = was.lyrics!.lines.map((line, index) => (index === 0 ? { ...line, text } : line));
    views = { ...views, [TRACK_A]: { ...was, lyrics: { ...was.lyrics!, lines } } };
    await act(async () => {
      await refreshLyrics(TRACK_A);
    });
    await settle();
  }

  it('⛔⛔ keeps the draft, says the line changed and to what, and sends it only when asked', async () => {
    const field = await typing();
    await changedElsewhere('cold iron over doors');

    expect(screen.getByTestId('lyric-line-text'), 'the editor was thrown away').toBe(field);
    expect(field).toHaveValue('cold iron under floors');
    expect(screen.getByTestId('lyric-changed').textContent).toContain('cold iron over doors');
    expect(edits(), 'the draft was sent without being asked').toEqual([]);

    fireEvent.keyDown(field, { key: 'Enter' });
    await settle();
    expect(edits()).toEqual([{ kind: 'setLine', line: 0, text: 'cold iron under floors' }]);
    expect(screen.queryByTestId('lyric-changed'), 'the notice outlived the answer').toBeNull();
  });

  it('⛔ takes the new words with one press, and sends nothing for them', async () => {
    const field = await typing();
    await changedElsewhere('cold iron over doors');

    fireEvent.click(screen.getByTestId('lyric-take-changed'));
    expect(field).toHaveValue('cold iron over doors');
    expect(screen.queryByTestId('lyric-changed')).toBeNull();
    fireEvent.blur(field);
    await settle();
    expect(edits(), 'the words already on the sheet were sent back to it').toEqual([]);
  });

  /**
   * ⛔ Kept over a change, the draft must still go to ITS line: a line a peer adds above moves
   * the typed one's index, and an editor left on the old index would keep the draft over
   * somebody else's words, and send it there. ⚠ Watched failing: with the editor keyed by the
   * line's words it was thrown away; keyed by the index alone, the draft was sent as line 1 —
   * the peer's new line.
   */
  it('⛔ follows its line to its new place in the list, the draft with it', async () => {
    render(<LyricLane />);
    await settle();
    fireEvent.click(screen.getByTestId('lyric-block-1'));
    await settle();
    const field = screen.getByTestId('lyric-line-text');
    fireEvent.focus(field);
    fireEvent.change(field, { target: { value: 'the second line, rewritten' } });

    const was = views[TRACK_A]!;
    const [first, second] = was.lyrics!.lines;
    const between = {
      startTick: FIXTURE_BAR,
      endTick: FIXTURE_BAR * 2,
      text: 'a peer’s bridge',
      syllables: [],
    };
    const lines = [first!, between, second!];
    views = { ...views, [TRACK_A]: { ...was, lyrics: { ...was.lyrics!, lines } } };
    await act(async () => {
      await refreshLyrics(TRACK_A);
    });
    await settle();

    expect(screen.getByTestId('lyric-line-text'), 'the editor was thrown away').toBe(field);
    expect(field).toHaveValue('the second line, rewritten');
    expect(screen.queryByTestId('lyric-changed'), 'its own line was said changed').toBeNull();
    fireEvent.keyDown(field, { key: 'Enter' });
    await settle();
    expect(edits(), 'the draft went over the peer’s line').toEqual([
      { kind: 'setLine', line: 2, text: 'the second line, rewritten' },
    ]);
  });

  /**
   * ⛔⛔ TASK-408B (owner, 2026-11-04: *"a moved line keeps its draft"*). A peer or an Undo
   * moving the typed line a bar on left nothing starting where the editor was following it, so
   * the editor closed and the unsent words went with it. ⚠ Watched failing: the field closed.
   */
  it('⛔ follows its line when it is moved elsewhere, the draft with it', async () => {
    const field = await typing();
    const was = views[TRACK_A]!;
    const [first, second] = was.lyrics!.lines;
    const moved = { ...first!, startTick: FIXTURE_BAR, endTick: FIXTURE_BAR * 2 };
    const lines = [moved, second!];
    views = { ...views, [TRACK_A]: { ...was, lyrics: { ...was.lyrics!, lines } } };
    await act(async () => {
      await refreshLyrics(TRACK_A);
    });
    await settle();

    expect(screen.queryByTestId('lyric-line-text'), 'the editor closed on a move').toBe(field);
    expect(field).toHaveValue('cold iron under floors');
    expect(edits(), 'the draft was sent without being asked').toEqual([]);
    fireEvent.keyDown(field, { key: 'Enter' });
    await settle();
    expect(edits()).toEqual([{ kind: 'setLine', line: 0, text: 'cold iron under floors' }]);
  });

  /**
   * ⛔⛔ TASK-408B (owner, 2026-11-04: *"a removed line's Undo brings it back with its draft"*).
   * Removed elsewhere, the editor still closes and sends nothing (it has no line to send to);
   * the unsent words are kept, and the line coming back reopens its editor with them.
   * ⚠ Watched failing: the line came back with an empty editor closed.
   */
  it('⛔ closes when its line is removed elsewhere, sending nothing, and an Undo brings the line back with its draft', async () => {
    await typing();
    const was = views[TRACK_A]!;
    views = {
      ...views,
      [TRACK_A]: { ...was, lyrics: { ...was.lyrics!, lines: was.lyrics!.lines.slice(1) } },
    };
    await act(async () => {
      await refreshLyrics(TRACK_A);
    });
    await settle();
    expect(screen.queryByTestId('lyric-line-text')).toBeNull();
    expect(edits()).toEqual([]);

    // The Undo: the line as it was.
    views = { ...views, [TRACK_A]: was };
    await act(async () => {
      await refreshLyrics(TRACK_A);
    });
    await settle();
    const field = screen.getByTestId('lyric-line-text');
    expect(field, 'the draft did not come back with its line').toHaveValue(
      'cold iron under floors',
    );
    expect(edits(), 'the draft was sent without being asked').toEqual([]);
    fireEvent.keyDown(field, { key: 'Enter' });
    await settle();
    expect(edits()).toEqual([{ kind: 'setLine', line: 0, text: 'cold iron under floors' }]);
  });

  it('with nothing typed, simply shows the new words', async () => {
    render(<LyricLane />);
    await settle();
    fireEvent.click(screen.getByTestId('lyric-block-0'));
    await settle();
    await changedElsewhere('cold iron over doors');

    expect(screen.getByTestId('lyric-line-text')).toHaveValue('cold iron over doors');
    expect(screen.queryByTestId('lyric-changed')).toBeNull();
    fireEvent.blur(screen.getByTestId('lyric-line-text'));
    await settle();
    expect(edits()).toEqual([]);
  });
});

/**
 * ⛔⛔ **A TRACK CHANGE IS A DIFFERENT SHEET, AND THE LANE FORGOT THAT.**
 *
 * ▶ `confirming` and `editing` were per-lane state that outlived the sheet they
 * were about. Arm *Remove* on vocal A, select vocal B, press once — and B's
 * sheet, with takes cut against it, was deleted with one press.
 */
describe('selecting another track', () => {
  it('⛔⛔ does not carry an armed Remove over to the other sheet', async () => {
    views = { [TRACK_A]: sheet(TRACK_A, 3), [TRACK_B]: sheet(TRACK_B, 3) };
    render(<LyricLane />);
    await settle();

    fireEvent.click(screen.getByTestId('lyric-unlink'));
    await settle();
    expect(edits()).toEqual([]);

    act(() => {
      useMixer.setState({ selected: TRACK_B });
    });
    await settle();
    expect(screen.getByTestId('lyric-block-0').textContent).toBe('salt on the window');

    fireEvent.click(screen.getByTestId('lyric-unlink'));
    await settle();
    expect(edits(), "one press deleted the other track's words").toEqual([]);
  });

  it('⛔ closes the line editor that was open on the other sheet', async () => {
    render(<LyricLane />);
    await settle();
    fireEvent.click(screen.getByTestId('lyric-block-1'));
    await settle();
    expect(screen.getByTestId('lyric-line-text')).toBeInTheDocument();

    act(() => {
      useMixer.setState({ selected: TRACK_B });
    });
    await settle();
    expect(
      screen.queryByTestId('lyric-line-text'),
      "the editor stayed open over the other track's line",
    ).toBeNull();
  });
});

/**
 * ⛔ **CRB9 — THE BLOCKS WERE MIRRORED IN ARABIC.**
 *
 * ▶ `tickToX` measures from the LEFT edge — the timeline runs left to right in
 * every language — and the block was placed with `inset-inline-start`, which is
 * the RIGHT edge under `dir="rtl"`. Every line sat at the mirror image of its
 * tick.
 */
describe('in a right-to-left language', () => {
  it('⛔ places a block by its physical left, where its tick is', async () => {
    document.documentElement.setAttribute('dir', 'rtl');
    act(() => {
      useArrangement.setState({ scrollTicks: 0, pixelsPerTick: 0.05 });
    });
    render(<LyricLane />);
    await settle();
    const block = screen.getByTestId('lyric-block-1');
    expect(block.style.left).toBe(`${tickToX(FIXTURE_BAR * 2, 0, 0.05)}px`);
    expect(block.style.getPropertyValue('inset-inline-start')).toBe('');
  });
});

/**
 * ⛔⛔ **THE LAYOUT PASS — THE LANE'S CONTROLS ARE SMALL ICONS** (TASK-437I; the owner,
 * 2026-11-04: *"not just a bunch of buttons"*). Every control of the lane is the kit's icon — its
 * name its accessible name and its tooltip, its test id kept — and the lane's one rendered key is
 * *Add lyrics*, while the vocal has none.
 */
describe('the lane’s layout', () => {
  /** A control, as the kit draws it. */
  const cap = (id: string, name: string): HTMLElement => {
    const control = screen.getByTestId(id);
    expect(control.className, id).toBe('wavelyne-kit-cap');
    expect(control.getAttribute('aria-label'), id).toBe(name);
    expect(control.getAttribute('data-tip'), id).toBeTruthy();
    expect(control.hasAttribute('title'), id).toBe(false);
    return control;
  };

  it('⛔ draws every control as a named icon, the line’s own while one is open', async () => {
    render(<LyricLane />);
    await settle();
    cap('lyric-add-line', 'Add a line');
    cap('lyric-unlink', 'Remove these lyrics');
    cap('lyric-import', 'Import a .txt or .lrc lyric file');
    cap('lyric-lead-sheet', 'Lead sheet');
    expect(cap('lyric-spelling', 'Spelling').getAttribute('aria-pressed')).toMatch(
      /^(true|false)$/,
    );
    expect(cap('lyric-stress', 'Stress marks').getAttribute('aria-pressed')).toMatch(
      /^(true|false)$/,
    );
    expect(cap('lyric-rhymes', 'Rhymes').getAttribute('aria-pressed')).toMatch(/^(true|false)$/);
    expect(cap('lyric-flow', 'Flow grid').getAttribute('aria-pressed')).toMatch(/^(true|false)$/);
    fireEvent.click(screen.getByTestId('lyric-block-0'));
    await settle();
    cap('lyric-nudge-back', 'Move this line a bar earlier');
    cap('lyric-nudge-on', 'Move this line a bar later');
    cap('lyric-remove-line', 'Remove this line');
    expect(screen.getByTestId('lyric-split').className).toBe('wavelyne-kit-cap');
    // ⛔ No rendered key while the vocal has words: the lane is the words.
    expect(screen.getByTestId('lyric-lane').querySelector('.wavelyne-hard-button')).toBeNull();
    expect(screen.getByTestId('lyric-lane').querySelector('.wavelyne-strip-button')).toBeNull();
  });

  it('⛔ asks before removing words takes point at, in words beside the bin', async () => {
    views = { [TRACK_A]: sheet(TRACK_A, 2), [TRACK_B]: sheet(TRACK_B) };
    render(<LyricLane />);
    await settle();
    fireEvent.click(screen.getByTestId('lyric-unlink'));
    await settle();
    const ask = screen.getByTestId('lyric-unlink');
    expect(ask.className).toBe('wavelyne-textbutton');
    expect(ask.textContent).toBe('Remove them?');
    expect(edits()).toEqual([]);
    fireEvent.click(ask);
    await settle();
    expect(edits()).toEqual([{ kind: 'unlink', confirmed: true }]);
  });

  it('⛔ keeps ONE rendered key, Add lyrics, while the vocal has no words', async () => {
    views = { [TRACK_A]: { ...sheet(TRACK_A), lyrics: null } };
    render(<LyricLane />);
    await settle();
    const keys = screen.getByTestId('lyric-lane').querySelectorAll('.wavelyne-hard-button');
    expect(keys).toHaveLength(1);
    expect(keys[0]?.getAttribute('data-testid')).toBe('lyric-link');
    expect(keys[0]?.getAttribute('data-primary')).toBe('true');
    expect(keys[0]?.textContent).toBe('Add lyrics');
  });
});
