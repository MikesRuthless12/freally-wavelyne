/**
 * ⛔⛔ **THE CONVERSION HAS A CALLER** — TASK-099A.
 *
 * ▶ **This project's signature defect, fifteen instances deep**: a correct
 * mechanism with nothing calling it. `crates/wavelyne-midiex` had twenty-two gates
 * and no caller for two days; `wavelyne_project::convert` plans a gesture nothing
 * committed; `state/convert.ts` is a courier. Each has gates of its own, and a
 * producer would still right-click a clip and watch nothing happen if the
 * canvas never asked.
 *
 * ⛔ **A test is not a caller**, so this renders the real `Timeline`, sends a
 * real `contextmenu` at a real clip, presses the real menu entry, and asserts
 * what reached the seam.
 *
 * ⚠ **And it drives the progress the way the poller does** — through the real
 * snapshot, because the bar rides the meter snapshot rather than a Tauri event.
 * See `state/convert.ts` for why that is not a preference.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { MeterSnapshot } from '../../lib/meterBridge';
import { CONVERT_HEARING, CONVERT_NONE, CONVERT_READING } from '../../lib/meterBridge';
import { resetArrangementForTest, setCanvasWidth, useArrangement } from '../../state/arrangement';
import { absorb, resetConvertForTest, useConvert } from '../../state/convert';
import { resetIntakeForTest, useIntake } from '../../state/intake';

import { ConvertBar } from './ConvertBar';
import { Timeline } from './Timeline';

import type { ArrangementClip } from '../../bindings/ArrangementClip';
import type { ArrangementTrack } from '../../bindings/ArrangementTrack';
import type { ArrangementView } from '../../bindings/ArrangementView';

import { idleSignals } from '../../test/snapshot';

import { FIXTURE_BAR, emptyView } from '../../test/arrangement';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined),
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

const LEFT = 200;
const TOP = 100;

function track(id: string, kind: string): ArrangementTrack {
  return {
    id,
    kind,
    name: id,
    color: 0,
    height: 100,
    parentId: null,
    depth: 0,
    muted: false,
    soloed: false,
    armed: false,
    monitor: false,
    frozen: false,
    hasGenerator: false,
    clipCount: 1,
    drumKit: false,
    comp: [],
  };
}

function clip(id: string, trackId: string, content: string): ArrangementClip {
  return {
    id,
    trackId,
    startTick: 0,
    lengthTicks: FIXTURE_BAR,
    contentOffsetTicks: 0,
    name: id,
    color: null,
    muted: false,
    gainDb: 0,
    loopEnabled: false,
    fadeInTicks: 0,
    fadeOutTicks: 0,
    content,
    sourceId: `${id}-source`,
    transposeSemis: 0,
    placements: 1,
    takeLane: 0,
  };
}

function view(tracks: ArrangementTrack[]): ArrangementView {
  return emptyView({ tracks: tracks });
}

function snapshot(signals: Partial<MeterSnapshot['signals']>): MeterSnapshot {
  return {
    channels: [],
    overflowed: false,
    transport: { position: 0, state: 'stopped', xruns: 0, seconds: 0, countIn: 0 },
    signals: idleSignals({ ...signals }),
  };
}

/**
 * Renders the timeline and puts its canvas somewhere.
 *
 * ⚠ **Inside `act`**, because the surface starts its own frame loop and a
 * render that settles outside one is a test asserting about a component React
 * has not finished with.
 */
function surface(): void {
  act(() => {
    render(<Timeline />);
  });
  place();
}

/** Puts the canvas somewhere, since jsdom lays nothing out. */
function place(): void {
  const canvas = screen.getByTestId('arrangement-canvas');
  canvas.getBoundingClientRect = () =>
    ({
      left: LEFT,
      top: TOP,
      width: 800,
      height: 400,
      right: LEFT + 800,
      bottom: TOP + 400,
      x: LEFT,
      y: TOP,
    }) as DOMRect;
}

/** Right-clicks the canvas at a point inside the first row. */
function rightClickAt(x: number, y: number): void {
  fireEvent.contextMenu(screen.getByTestId('arrangement-canvas'), {
    clientX: LEFT + x,
    clientY: TOP + y,
  });
}

/** What a command was asked for, if it was asked at all. */
function asked(command: string): Record<string, unknown> | undefined {
  const call = vi.mocked(callBackendResult).mock.calls.find(([name]) => name === command);
  return call?.[1];
}

beforeEach(() => {
  resetArrangementForTest();
  resetConvertForTest();
  vi.mocked(callBackend).mockClear();
  vi.mocked(callBackendResult).mockClear();
  vi.mocked(callBackendResult).mockImplementation(() => Promise.resolve({ value: undefined }));
  act(() => {
    useArrangement.setState({
      view: view([track('audio-a', 'audio'), track('midi-b', 'midi')]),
      clips: [clip('clip-audio', 'audio-a', 'audio'), clip('clip-midi', 'midi-b', 'midi')],
    });
  });
  setCanvasWidth(800);
});

afterEach(() => {
  resetArrangementForTest();
});

describe('right-clicking a clip', () => {
  it('⛔⛔ reaches the seam, with the clip that was clicked', async () => {
    surface();

    // ⚠ Row one is the audio track, and the clip covers the first bar.
    rightClickAt(10, 50);
    expect(screen.getByTestId('clip-menu')).toBeTruthy();

    await act(async () => {
      // ⚠ **By testid, not by role.** The menu was a ONE-ITEM menu when this
      // was written, so `getByRole('menuitem')` was unambiguous. It grew
      // three more entries in the wiring review — mute, make unique, clear
      // the comp — and an ambiguous query is a test that breaks on a
      // feature rather than on a defect.
      fireEvent.click(screen.getByTestId('clip-menu-convert'));
      // ⚠ **The microtask queue is flushed inside the act.** A click whose
      // promise settles afterwards is a test asserting about a command that has
      // not been called — the exact reason `tagfilter.test.tsx` passed while
      // asserting nothing.
      await Promise.resolve();
    });

    // ⛔ **`clip_to_midi`, because an audio clip becomes notes.**
    expect(asked('clip_to_midi')).toEqual({ clip: 'clip-audio', onto: null });
    // ⚠ And the menu closes on choosing.
    expect(screen.queryByTestId('clip-menu')).toBeNull();
  });

  /**
   * ⛔⛔ **A PRESS ON AN ENTRY STAYS THE MENU'S** — found in the release window
   * over CDP, 2026-10-28 (Phase M1, TASK-337), where no test had looked.
   *
   * ▶ The menu is drawn inside the canvas's own element, so a left press on an
   * entry bubbled up to the surface's `onPointerDown`, which captured the
   * pointer. The `click` then went to the surface, never to the button, and a
   * mouse click on *Convert to MIDI* did nothing at all; only Enter worked. ⚠
   * The test above fires a bare `click`, which no mouse ever sends alone, so it
   * passed over the defect. This one presses first, as a mouse does.
   */
  it('⛔⛔ keeps a press on an entry from the surface under it', () => {
    surface();
    rightClickAt(10, 50);
    const capture = vi.spyOn(Element.prototype, 'setPointerCapture');
    try {
      fireEvent.pointerDown(screen.getByTestId('clip-menu-convert'), {
        button: 0,
        pointerId: 1,
        clientX: LEFT + 12,
        clientY: TOP + 52,
      });
      expect(capture).not.toHaveBeenCalled();
      // ⚠ And the menu is still there to be clicked.
      expect(screen.getByTestId('clip-menu')).toBeTruthy();
    } finally {
      capture.mockRestore();
    }
  });

  /**
   * ⛔⛔ **A FINISHED CONVERSION DRAWS ITS CLIP** — found with the one above.
   *
   * ▶ The conversion absorbed the seam, so the new track's header appeared, but
   * it never fetched the clip window, which is a separate read
   * (`refreshArrangement`'s note), so the new clip stayed undrawn until
   * something else refetched. `edit()` has always done both.
   */
  it('⛔⛔ fetches the clip window once the conversion has answered', async () => {
    vi.mocked(callBackendResult).mockImplementation((command: string) =>
      Promise.resolve(
        command === 'clip_to_midi'
          ? {
              value: {
                name: 'Verse',
                notes: 4,
                unpitched: 0,
                voice: null,
                voiceIsDefault: false,
                effects: [],
                seam: undefined as never,
              },
            }
          : { value: undefined },
      ),
    );
    surface();
    rightClickAt(10, 50);
    vi.mocked(callBackend).mockClear();

    await act(async () => {
      fireEvent.click(screen.getByTestId('clip-menu-convert'));
      await Promise.resolve();
      await Promise.resolve();
    });

    const fetched = vi
      .mocked(callBackend)
      .mock.calls.some(([name]) => name === 'arrangement_clips');
    expect(fetched).toBe(true);
  });

  /**
   * ⛔⛔ **A RIGHT-CLICK ON THE OPEN MENU IS THE MENU'S TOO** — `/code-review`,
   * 2026-10-28.
   *
   * ▶ The menu moved out of the canvas's element for the press test above, and
   * the canvas's `onContextMenu` — the one that calls `preventDefault` — stopped
   * covering it. A right-click on an entry then reached WebView2's own menu,
   * *Reload* and *Inspect* on it, in the middle of a session.
   */
  it('⛔⛔ swallows the browser menu over its own entries', () => {
    surface();
    rightClickAt(10, 50);

    const event = new MouseEvent('contextmenu', {
      bubbles: true,
      cancelable: true,
      clientX: LEFT + 12,
      clientY: TOP + 52,
    });
    screen.getByTestId('clip-menu-convert').dispatchEvent(event);

    expect(event.defaultPrevented, 'the browser menu opened over the clip menu').toBe(true);
    // ⚠ And the menu is still the one on screen.
    expect(screen.getByTestId('clip-menu')).toBeTruthy();
  });

  it('⛔ offers the OTHER direction on a pattern', async () => {
    surface();

    // Row two is the MIDI track: 0…100 is row one, 100…200 is row two.
    rightClickAt(10, 150);
    await act(async () => {
      // ⚠ **By testid, not by role.** The menu was a ONE-ITEM menu when this
      // was written, so `getByRole('menuitem')` was unambiguous. It grew
      // three more entries in the wiring review — mute, make unique, clear
      // the comp — and an ambiguous query is a test that breaks on a
      // feature rather than on a defect.
      fireEvent.click(screen.getByTestId('clip-menu-convert'));
      // ⚠ **The microtask queue is flushed inside the act.** A click whose
      // promise settles afterwards is a test asserting about a command that has
      // not been called — the exact reason `tagfilter.test.tsx` passed while
      // asserting nothing.
      await Promise.resolve();
    });

    expect(asked('clip_to_audio')).toEqual({ clip: 'clip-midi', onto: null });
    expect(asked('clip_to_midi')).toBeUndefined();
  });

  it('⚠ opens nothing over empty ground, and swallows the browser menu anyway', () => {
    surface();

    // ⛔ **`preventDefault` even with no clip under the pointer.** A WebView2
    // context menu with *Reload* and *Inspect* on it is not something a
    // producer should be able to open in the middle of a session.
    const canvas = screen.getByTestId('arrangement-canvas');
    const event = new MouseEvent('contextmenu', {
      bubbles: true,
      cancelable: true,
      clientX: LEFT + 700,
      clientY: TOP + 350,
    });
    canvas.dispatchEvent(event);

    expect(event.defaultPrevented).toBe(true);
    expect(screen.queryByTestId('clip-menu')).toBeNull();
  });

  it('⛔⛔ does NOT clear the selection or move the playhead', async () => {
    // ▶ **Found by `/code-review`.** A right-click also fires `pointerdown`, so
    // opening this menu was capturing the pointer, clearing the selection and
    // starting a marquee — and on release, moving the playhead to wherever the
    // producer had right-clicked. On a clip it wiped a multi-clip selection too.
    surface();
    act(() => {
      useArrangement.setState({ selection: ['clip-midi'] });
    });

    await act(async () => {
      fireEvent.pointerDown(screen.getByTestId('arrangement-canvas'), {
        button: 2,
        clientX: LEFT + 10,
        clientY: TOP + 50,
        pointerId: 1,
      });
      rightClickAt(10, 50);
      fireEvent.pointerUp(screen.getByTestId('arrangement-canvas'), {
        button: 2,
        clientX: LEFT + 10,
        clientY: TOP + 50,
        pointerId: 1,
      });
      await Promise.resolve();
    });

    expect(useArrangement.getState().selection).toEqual(['clip-midi']);
    // ⚠ **And the playhead did not move.** `locateTick` is the only thing that
    // moves it from this surface, and it goes through the seam.
    expect(asked('transport_locate')).toBeUndefined();
    expect(screen.getByTestId('clip-menu')).toBeTruthy();
  });

  it('⛔ is positioned in PHYSICAL pixels, so it does not mirror in Arabic', () => {
    // ▶ **Found by `/code-review`.** `insetInlineStart` flips with the writing
    // direction, and Wavelyne sets `dir=\"rtl\"` for Arabic — so a client x of 640
    // resolved to `right: 640px` and drew the menu on the far side of the window
    // from the pointer. A client coordinate is physical.
    surface();
    rightClickAt(10, 50);

    const menu = screen.getByTestId('clip-menu');
    expect(menu.style.left).toBe(`${LEFT + 10}px`);
    expect(menu.style.top).toBe(`${TOP + 50}px`);
    expect(menu.style.insetInlineStart).toBe('');
  });

  it('⚠ closes on Escape rather than trapping the producer', () => {
    surface();

    rightClickAt(10, 50);
    expect(screen.getByTestId('clip-menu')).toBeTruthy();
    // ⚠ Pressed where a real key lands: on what holds focus (the menu's first
    // entry), bubbling up through the document. A key is never dispatched at
    // `window` itself, and the menu listens on the document (`useLayerEscape`).
    act(() => {
      fireEvent.keyDown(document.activeElement ?? document.body, { key: 'Escape' });
    });
    expect(screen.queryByTestId('clip-menu')).toBeNull();
  });
});

describe('the conversion bar', () => {
  it('⛔⛔ draws the figure the ENGINE published, from the snapshot', () => {
    render(<ConvertBar />);
    expect(screen.queryByTestId('convert-progress')).toBeNull();

    act(() => {
      absorb(snapshot({ convertState: CONVERT_READING, convertPermille: 250 }));
    });
    const bar = screen.getByRole('progressbar');
    expect(bar.getAttribute('aria-valuenow')).toBe('25');

    act(() => {
      absorb(snapshot({ convertState: CONVERT_HEARING, convertPermille: 617 }));
    });
    expect(screen.getByRole('progressbar').getAttribute('aria-valuenow')).toBe('62');
  });

  it('⛔⛔ does not blank between the press and the engine\u2019s first frame', () => {
    // ▶ **Found by `/code-review`.** `run` sets the opening step the instant the
    // menu item is pressed, and the poller keeps calling `absorb` at frame rate
    // — so until the command reached its first write, every snapshot still said
    // `NONE` and cleared it again. The bar appeared, blanked, and reappeared.
    act(() => {
      useConvert.setState({ step: 'reading', progress: 0, result: null, error: null });
    });
    render(<ConvertBar />);
    expect(screen.getByTestId('convert-progress')).toBeTruthy();

    // ⚠ A frame that PREDATES the engine's first write.
    act(() => {
      absorb(snapshot({ convertState: CONVERT_NONE, convertPermille: 0 }));
    });
    expect(screen.getByTestId('convert-progress')).toBeTruthy();

    // ⚠ The engine speaks, and only then may a `NONE` frame end it.
    act(() => {
      absorb(snapshot({ convertState: CONVERT_READING, convertPermille: 400 }));
    });
    act(() => {
      absorb(snapshot({ convertState: CONVERT_NONE, convertPermille: 0 }));
    });
    expect(screen.queryByTestId('convert-progress')).toBeNull();
  });

  it('⚠ goes away when the pass finishes rather than sitting full', () => {
    render(<ConvertBar />);
    act(() => {
      absorb(snapshot({ convertState: CONVERT_READING, convertPermille: 900 }));
    });
    expect(screen.getByTestId('convert-progress')).toBeTruthy();

    act(() => {
      absorb(snapshot({ convertState: CONVERT_NONE, convertPermille: 0 }));
    });
    expect(screen.queryByTestId('convert-progress')).toBeNull();
  });

  it('⛔⛔ says what it could NOT pitch — FR-054', () => {
    act(() => {
      useConvert.setState({
        step: null,
        progress: 0,
        error: null,
        result: {
          name: 'Verse',
          notes: 4,
          unpitched: 7,
          voice: null,
          voiceIsDefault: false,
          effects: [],
          seam: null as never,
        },
      });
    });
    render(<ConvertBar />);

    const said = screen.getByTestId('convert-unpitched').textContent ?? '';
    expect(said).toContain('7');
  });

  it('⛔⛔ says WHICH instrument made the sound, and when it was a substitute', () => {
    act(() => {
      useConvert.setState({
        step: null,
        progress: 0,
        error: null,
        result: {
          name: 'Keys',
          notes: 0,
          unpitched: 0,
          voice: 'factory.grandpiano',
          voiceIsDefault: true,
          effects: ['room'],
          seam: null as never,
        },
      });
    });
    render(<ConvertBar />);

    const voice = screen.getByTestId('convert-voice').textContent ?? '';
    expect(voice).toContain('factory.grandpiano');
    // ⚠ **The substitution is SAID**, not merely implied by the name: a render
    // that silently chose a different sound is a bug the producer cannot see.
    expect(voice).not.toBe('factory.grandpiano');
    expect(screen.getByTestId('convert-effects').textContent ?? '').toContain('room');
  });

  it('⚠ shows a refusal as its own sentence, and lets it be dismissed', () => {
    act(() => {
      useConvert.setState({
        step: null,
        progress: 0,
        result: null,
        error: 'sampler has no sample loaded, so there is nothing for it to play',
      });
    });
    render(<ConvertBar />);

    expect(screen.getByTestId('convert-error').textContent ?? '').toContain('sampler');
    act(() => {
      fireEvent.click(screen.getByRole('button'));
    });
    expect(screen.queryByTestId('convert-error')).toBeNull();
  });
});

// ── THE THREE OPERATIONS THE MENU COULD NOT REACH ────────────────────────────

/**
 * ⛔⛔ **MUTE ONE TAKE WITHOUT MUTING ITS TRACK.**
 *
 * ▶ Wiring review, 2026-09-17. `ArrangementEdit::SetClipMuted` is declared,
 * validated and handled; `playback.rs` honours `Clip::muted` in three places and
 * `a_muted_clip_plays_silence` gates it. ⛔ **No control in the product could set
 * it.** The only mute a producer could reach was the track's, which silences
 * every take on it.
 */
describe('the clip menu reaches the operations the backend already had', () => {
  it('⛔⛔ mutes one clip, and names the state it is going to', async () => {
    surface();
    rightClickAt(10, 50);
    expect(screen.getByTestId('clip-menu-mute').textContent ?? '').toMatch(/mute/i);

    await act(async () => {
      fireEvent.click(screen.getByTestId('clip-menu-mute'));
      await Promise.resolve();
    });

    expect(asked('arrangement_edit')).toEqual({
      edit: { do: 'setClipMuted', clip: 'clip-audio', muted: true },
    });
  });

  /**
   * ⚠ **And the other way round.** A toggle that could only mute would leave a
   * producer with a silent take and no way back, which is worse than no entry.
   */
  it('⚠ unmutes a clip that is already muted', async () => {
    act(() => {
      useArrangement.setState({
        clips: [
          { ...clip('clip-audio', 'audio-a', 'audio'), muted: true },
          clip('clip-midi', 'midi-b', 'midi'),
        ],
      });
    });
    surface();
    rightClickAt(10, 50);

    await act(async () => {
      fireEvent.click(screen.getByTestId('clip-menu-mute'));
      await Promise.resolve();
    });

    expect(asked('arrangement_edit')).toEqual({
      edit: { do: 'setClipMuted', clip: 'clip-audio', muted: false },
    });
  });

  /**
   * ⛔ **Make unique is offered only above one placement.**
   *
   * ⚠ A clip that is the only placement of its pattern has nothing to be made
   * unique FROM, and an entry that always did nothing is the decorative control
   * § F-34 forbids.
   */
  it('⛔ hides Make unique for a clip that is the only placement', () => {
    surface();
    rightClickAt(10, 50);
    expect(screen.queryByTestId('clip-menu-unique')).toBeNull();
  });

  it('⛔⛔ offers it, and sends it, above one placement', async () => {
    act(() => {
      useArrangement.setState({
        clips: [
          { ...clip('clip-audio', 'audio-a', 'audio'), placements: 4 },
          clip('clip-midi', 'midi-b', 'midi'),
        ],
      });
    });
    surface();
    rightClickAt(10, 50);

    // ⚠ The count is IN the label, because "make unique" on its own does not
    // say that thirty-two other placements are about to stop following this one.
    expect(screen.getByTestId('clip-menu-unique').textContent ?? '').toContain('4');

    await act(async () => {
      fireEvent.click(screen.getByTestId('clip-menu-unique'));
      await Promise.resolve();
    });

    expect(asked('arrangement_edit')).toEqual({
      edit: { do: 'makeClipUnique', clip: 'clip-audio' },
    });
  });

  /**
   * ⛔⛔ **CLEAR THE COMP UNDER THIS CLIP — A SPAN, NOT A TRACK.**
   *
   * ▶ `CompClear`'s own documentation: *"takes ONE SPAN back out of the comp,
   * leaving it unchosen."* ⚠ So the entry sends the clip's own bounds. An entry
   * that sent the whole track would clear comp decisions the producer made
   * somewhere else entirely, which is a far larger thing than the label promises.
   */
  it("⛔⛔ clears the comp over the clip's own span", async () => {
    surface();
    rightClickAt(10, 50);

    await act(async () => {
      fireEvent.click(screen.getByTestId('clip-menu-clear-comp'));
      await Promise.resolve();
    });

    expect(asked('arrangement_edit')).toEqual({
      edit: {
        do: 'compClear',
        track: 'audio-a',
        fromTick: 0,
        toTick: FIXTURE_BAR,
      },
    });
  });

  /**
   * ⛔⛔ **A BLANK CLIP GETS A MENU NOW, WITHOUT A CONVERT ENTRY.**
   *
   * ▶ It used to close the menu outright: the only entry was *convert*, and a
   * blank clip holds neither notes nor samples. ⛔ The menu has three more
   * entries and every one of them applies to a blank clip as much as to any
   * other — so a producer could not mute a recording span, and nothing said why.
   */
  it('⛔⛔ opens on a blank clip, minus the entry that would refuse', () => {
    act(() => {
      useArrangement.setState({
        clips: [clip('clip-blank', 'audio-a', 'blank'), clip('clip-midi', 'midi-b', 'midi')],
      });
    });
    surface();
    rightClickAt(10, 50);

    expect(screen.getByTestId('clip-menu')).toBeTruthy();
    expect(
      screen.queryByTestId('clip-menu-convert'),
      'a blank clip was offered a conversion it has nothing to convert',
    ).toBeNull();
    expect(screen.getByTestId('clip-menu-mute')).toBeTruthy();
    expect(screen.getByTestId('clip-menu-clear-comp')).toBeTruthy();
  });

  /** ⚠ And empty ground still closes it, rather than opening a menu about nothing. */
  it('⚠ opens nothing on empty ground', () => {
    surface();
    // ⚠ Far to the right of the one-bar clips, on the same row.
    rightClickAt(700, 50);
    expect(screen.queryByTestId('clip-menu')).toBeNull();
  });
});

/**
 * ⛔⛔ **IMPORT AS PARTS, ON AN AUDIO CLIP** — TASK-362's door on the
 * arrangement.
 *
 * ▶ Freally Handscore's intake folds into Wavelyne's drop: a dropped clip's own
 * menu brings its file in as parts — melody, chords and bass as MIDI tracks,
 * from the clip's start. ⛔ **A test is not a caller**, so this goes the way the
 * producer does: the real `Timeline`, a real right-click on a real clip, the
 * real entry pressed, and what reached the seam.
 */
describe('⛔⛔ Import as parts on a clip', () => {
  beforeEach(() => {
    resetIntakeForTest();
  });

  afterEach(() => {
    resetIntakeForTest();
  });

  it('⛔ is offered on an audio clip, and not on a pattern, which is notes already', () => {
    surface();
    rightClickAt(10, 50);
    expect(screen.getByTestId('clip-menu-parts').textContent).toBe('Import as parts');
    act(() => {
      fireEvent.keyDown(window, { key: 'Escape' });
    });

    rightClickAt(10, 150);
    expect(screen.getByTestId('clip-menu')).toBeTruthy();
    expect(
      screen.queryByTestId('clip-menu-parts'),
      'a pattern was offered to be imported as the parts it already is',
    ).toBeNull();
  });

  it('⛔ is not offered on a blank clip, which holds no file', () => {
    act(() => {
      useArrangement.setState({
        clips: [clip('clip-blank', 'audio-a', 'blank'), clip('clip-midi', 'midi-b', 'midi')],
      });
    });
    surface();
    rightClickAt(10, 50);
    expect(screen.getByTestId('clip-menu')).toBeTruthy();
    expect(screen.queryByTestId('clip-menu-parts')).toBeNull();
  });

  it('⛔⛔ pressing it starts the intake on THAT clip — by its id, never a path — and closes', async () => {
    vi.mocked(callBackendResult).mockImplementation((command: string) =>
      Promise.resolve(
        command === 'intake_clip'
          ? { value: { state: 'running', job: 4, name: 'Verse.wav' } }
          : { value: undefined },
      ),
    );
    surface();
    rightClickAt(10, 50);

    await act(async () => {
      fireEvent.click(screen.getByTestId('clip-menu-parts'));
      await Promise.resolve();
      await Promise.resolve();
    });

    const sent = asked('intake_clip');
    expect(sent).toMatchObject({ clip: 'clip-audio' });
    // ⛔ The file is the project's to name, and the parts land at the clip's
    // start: neither a path nor the playhead crosses.
    expect(sent).not.toHaveProperty('path');
    expect(sent).not.toHaveProperty('atTick');
    // ⚠ It is not a conversion.
    expect(asked('clip_to_midi')).toBeUndefined();
    // ⛔ The explorer's own bar follows it.
    expect(useIntake.getState().running).toMatchObject({ name: 'Verse.wav' });
    expect(screen.queryByTestId('clip-menu')).toBeNull();
  });
});
