/**
 * The mixer rack.
 *
 * ⛔ **The claim worth testing here is that the strip draws the ENGINE's answer
 * and never its own.** `audible` is not `!mute` — a track inside a muted group,
 * a track that is not soloed while something else is, and a group whose child is
 * soloed are all decided by rules that are not on the strip. A component that
 * derived it would be a second implementation of the solo rule, and the failure
 * mode is "solo makes everything silent", which is the classic mixer bug.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ChannelStrip as Strip } from '../../bindings/ChannelStrip';
import { resetMetersForTest, useMeterState } from '../../state/meters';
import { useAudioStatus } from '../../state/audio';
import { MAX_TRACK_NAME_LEN, renameTrack, resetMixerForTest, useMixer } from '../../state/mixer';
import { resetPreferencesForTest, usePreferences } from '../../state/preferences';
import { REDUCTION_REACH_DB } from '../devices/liveReadings';

import { toDecibels } from './decibels';
import { MixerRack } from './MixerRack';
import {
  COMPRESSOR_SOURCES,
  HEAT_CHARACTERS,
  compressorSourceAt,
  heatCharacterAt,
} from './stripFx';

import { idleSnapshot } from '../../test/snapshot';

const { callBackend, hasBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  hasBackend: vi.fn(() => true),
}));

// ⚠ `callBackendResult` too: the strip's arm button reaches `state/transport`,
// which uses the result door for commands whose failure text is shown.
vi.mock('../../lib/backend', () => ({
  // ⚠ A window telling the other windows where the producer is looking —
  // TASK-063A. A mock must describe the whole module or every call is an
  callBackend,
  callBackendResult: (command: string, args?: Record<string, unknown>) =>
    callBackend(command, args).then((value) => ({ value })),
  hasBackend,
}));

/**
 * Two track ids, spelled out.
 *
 * ⚠ Real UUIDs rather than `'a'` and `'b'`: Rust parses these and refuses
 * anything that is not one, so a fixture with a fake id would pass here and
 * fail against the real seam — which is the shape of test that proves nothing.
 */
const TRACK_A = '11111111-1111-4111-8111-111111111111';
const TRACK_B = '22222222-2222-4222-8222-222222222222';

/**
 * Drags one strip onto another, the way a mouse does.
 *
 * ⛔ **`pointerdown` → `pointermove` → `pointerup`, and the move is dispatched
 * on the strip it lands on** — the gesture listens on the window, so what makes
 * a drop resolve is the event's own target, exactly as in the browser. ⚠ The
 * move must clear `THRESHOLD_PX`, or nothing has been dragged at all.
 */
function drag(from: HTMLElement, onto: HTMLElement): void {
  act(() => {
    fireEvent.pointerDown(from, { button: 0, clientX: 0, clientY: 0 });
    fireEvent.pointerMove(onto, { clientX: 100, clientY: 0 });
    fireEvent.pointerUp(onto, { clientX: 100, clientY: 0 });
  });
}

function strip(overrides: Partial<Strip> = {}): Strip {
  return {
    id: 1,
    // ⛔ **The strip's real identity is its project track** — TASK-045B. A
    // strip with no `trackId` is the master, and the master is the one that
    // cannot be deleted, dragged, muted or soloed.
    trackId: TRACK_A,
    parentId: null,
    name: 'Kick',
    kind: 'audio',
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
    ...overrides,
  };
}

/** Puts a rack in the store without going through the backend. */
function seed(strips: Strip[]): void {
  act(() => {
    useMixer.setState({ strips, loaded: true });
  });
}

beforeEach(() => {
  callBackend.mockClear();
  callBackend.mockImplementation(() => Promise.resolve(undefined as unknown));
});

afterEach(() => {
  act(() => {
    resetMixerForTest();
    resetMetersForTest();
  });
});

describe('the mixer rack', () => {
  it('says so honestly when there is no engine', () => {
    // ⚠ `vite dev` and Playwright both run without a Rust side. Drawing a
    // master strip that is connected to nothing would be a lie about the state
    // of the application.
    render(<MixerRack />);
    expect(screen.getByTestId('mixer-empty')).toHaveTextContent(/no audio device/i);
  });

  it('draws a strip per channel', () => {
    render(<MixerRack />);
    seed([strip({ id: 1, name: 'Kick' }), strip({ id: 2, name: 'Bass' })]);
    expect(screen.getByTestId('strip-1')).toBeInTheDocument();
    expect(screen.getByTestId('strip-2')).toBeInTheDocument();
  });

  it('⛔ draws the rack in the order the PROJECT says, master last', () => {
    // ⛔ TASK-045D, owner's requirement. The order is the project's, so the
    // rack, the arrangement's track headers and the `.wavelyne` file all read one
    // answer. The seam already puts the master last — this proves the rack
    // does not re-sort it into some order of its own, which would be a second
    // answer to "what order are the tracks in".
    render(<MixerRack />);
    seed([
      strip({ id: 2, trackId: TRACK_B, name: 'Bass' }),
      strip({ id: 1, trackId: TRACK_A, name: 'Kick' }),
      strip({ id: 0, trackId: null, name: 'Master', kind: 'master' }),
    ]);
    const rack = screen.getByTestId('mixer-rack');
    const order = [...rack.querySelectorAll('[aria-label]')]
      .filter((node) => node.classList.contains('wavelyne-strip'))
      .map((node) => node.getAttribute('aria-label'));
    expect(order).toEqual(['Bass', 'Kick', 'Master']);
  });

  it('⛔ dims a strip the engine says is inaudible, even when it is not muted', () => {
    // ⛔ THE test. `audible: false` with `mute: false` is a track silenced
    // because something *else* is soloed. A strip that derived its own state
    // from `mute` would draw it lit, and the producer would be looking at a
    // channel that is on and hearing nothing.
    render(<MixerRack />);
    seed([strip({ id: 1, mute: false, audible: false })]);
    expect(screen.getByTestId('strip-1')).toHaveAttribute('data-audible', 'false');
  });

  it('keeps an inaudible strip operable rather than hiding it', () => {
    // ⚠ Dimmed, not hidden — that is how a producer un-solos it.
    render(<MixerRack />);
    seed([strip({ id: 1, audible: false })]);
    expect(screen.getByTestId('strip-mute-1')).toBeEnabled();
    expect(screen.getByTestId('strip-solo-1')).toBeEnabled();
  });

  it('⛔ posts a mute as a PROJECT operation, naming the track', () => {
    // ⛔ TASK-045B. It used to name a channel number and write straight into
    // `wavelyne_audio::mixer::Mixer` — so nothing in the interface ever committed
    // an operation, Undo stayed greyed out and the journal was always empty.
    render(<MixerRack />);
    seed([strip({ id: 3, trackId: TRACK_A, mute: false })]);
    fireEvent.click(screen.getByTestId('strip-mute-3'));
    expect(callBackend).toHaveBeenCalledWith('mixer_set_mute', {
      track: TRACK_A,
      mute: true,
    });
  });

  it('⛔ carries the modifier so solo can be additive', () => {
    // ⚠ Read off the event by the strip, not sniffed by the store — a store
    // that watched the keyboard would be a second place that knows what
    // `Ctrl`/`Cmd` means.
    render(<MixerRack />);
    seed([strip({ id: 4, trackId: TRACK_A })]);

    fireEvent.click(screen.getByTestId('strip-solo-4'));
    expect(callBackend).toHaveBeenCalledWith('mixer_press_solo', {
      track: TRACK_A,
      additive: false,
    });

    fireEvent.click(screen.getByTestId('strip-solo-4'), { ctrlKey: true });
    expect(callBackend).toHaveBeenCalledWith('mixer_press_solo', {
      track: TRACK_A,
      additive: true,
    });
  });

  it('⛔ gives the master no mute and no solo', () => {
    // ⚠ Muting the master is what its fader is for, and soloing the thing
    // everything already passes through means nothing. A lit button that does
    // nothing is § F-34's decorative control.
    render(<MixerRack />);
    seed([strip({ id: 0, trackId: null, name: 'Master', kind: 'master' })]);
    expect(screen.queryByTestId('strip-mute-0')).not.toBeInTheDocument();
    expect(screen.queryByTestId('strip-solo-0')).not.toBeInTheDocument();
  });

  it('names a new track after how many there already are, and says what kind', () => {
    render(<MixerRack />);
    seed([strip({ id: 0, trackId: null, kind: 'master' })]);
    fireEvent.click(screen.getByTestId('mixer-add-track'));
    // ⚠ The master is not a track, so the first one a producer adds is 1.
    expect(callBackend).toHaveBeenCalledWith('mixer_add_track', {
      kind: 'audio',
      name: 'Track 1',
    });
  });

  it('⛔ never names a new track after one that already exists', () => {
    // ⛔ Named by COUNT, a session holding "Track 1" and "Track 3" — Track 2
    // deleted — added a second "Track 3". Two strips a producer cannot tell
    // apart out loud is what naming them was for.
    render(<MixerRack />);
    seed([
      strip({ id: 1, trackId: TRACK_A, name: 'Track 1' }),
      strip({ id: 3, trackId: TRACK_B, name: 'Track 3' }),
      strip({ id: 0, trackId: null, kind: 'master', name: 'Master' }),
    ]);
    fireEvent.click(screen.getByTestId('mixer-add-track'));
    expect(callBackend).toHaveBeenCalledWith('mixer_add_track', {
      kind: 'audio',
      name: 'Track 4',
    });
  });

  // ── ⛔⛔ A typed pan is in the readout's units — CRB6 ────────────────────

  async function typePan(text: string): Promise<void> {
    render(<MixerRack />);
    seed([strip({ id: 4, name: 'Vocal' })]);
    fireEvent.contextMenu(screen.getByTestId('strip-pan-4'));
    const field = screen.getByRole('textbox');
    fireEvent.change(field, { target: { value: text } });
    fireEvent.keyDown(field, { key: 'Enter' });
    await Promise.resolve();
  }

  it('⛔ reads a typed 50 as R50, not as R100', async () => {
    // ⛔ The pan is −1…+1 and reads `R50`. Typing what the readout shows was
    // clamped to +1 — the far right, every time.
    await typePan('50');
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('mixer_set_pan', { track: TRACK_A, pan: 0.5 });
    });
    expect(callBackend).not.toHaveBeenCalledWith('mixer_set_pan', { track: TRACK_A, pan: 1 });
  });

  it('⛔ reads −50 as L50', async () => {
    await typePan('-50');
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('mixer_set_pan', { track: TRACK_A, pan: -0.5 });
    });
  });

  it('⚠ reads the readout’s own spelling, L25', async () => {
    await typePan('L25');
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('mixer_set_pan', { track: TRACK_A, pan: -0.25 });
    });
  });

  it('⚠ opens the pan editor showing the readout’s number', () => {
    render(<MixerRack />);
    seed([strip({ id: 4, name: 'Vocal', pan: 0.5 })]);
    fireEvent.contextMenu(screen.getByTestId('strip-pan-4'));
    expect(screen.getByRole('textbox')).toHaveValue('50');
  });

  // ── Owner's requirements, 2026-08-26 ───────────────────────────────────

  it('⛔ selects a strip when it is clicked, and Delete removes that track', async () => {
    // ⛔ TASK-045C. The neighbour is asked for BEFORE the delete, because
    // afterwards the deleted track is not in the order to have one.
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(command === 'mixer_next_selection' ? TRACK_B : undefined),
    );
    render(<MixerRack />);
    seed([
      strip({ id: 1, trackId: TRACK_A, name: 'Kick' }),
      strip({ id: 2, trackId: TRACK_B, name: 'Bass' }),
    ]);

    fireEvent.pointerDown(screen.getByTestId('strip-1'));
    expect(screen.getByTestId('strip-1')).toHaveAttribute('data-selected', 'true');

    fireEvent.keyDown(screen.getByTestId('mixer-rack'), { key: 'Delete' });
    // ⚠ Awaited: the neighbour is asked for FIRST and the delete follows it, so
    // the second command has not been issued in the same tick as the key press.
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('mixer_next_selection', { track: TRACK_A });
    });
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('mixer_remove_track', { track: TRACK_A });
    });
  });

  it('⛔ never deletes the master, because the master has no track to name', () => {
    // ⛔ Owner's requirement. It is not a check somebody remembers to write:
    // the master strip carries `trackId: null`, so there is no argument the
    // command could be given.
    render(<MixerRack />);
    seed([strip({ id: 0, trackId: null, name: 'Master', kind: 'master' })]);

    fireEvent.pointerDown(screen.getByTestId('strip-0'));
    fireEvent.keyDown(screen.getByTestId('mixer-rack'), { key: 'Delete' });
    expect(callBackend).not.toHaveBeenCalledWith('mixer_remove_track', expect.anything());
    // ⚠ And the button says so rather than vanishing — § F-34's disabled state.
    expect(screen.getByTestId('mixer-remove-track')).toBeDisabled();
  });

  it('⛔ reorders the project when a strip is dragged onto another', () => {
    // ⛔ TASK-045D, owner's requirement. One operation for the whole drag.
    render(<MixerRack />);
    seed([
      strip({ id: 1, trackId: TRACK_A, name: 'Kick' }),
      strip({ id: 2, trackId: TRACK_B, name: 'Bass' }),
    ]);

    // ⛔ **Pointer events, not `dragstart`.** The HTML5 version of this
    // gesture was wired, tested by this very assertion, green — and dead in the
    // shipped application, because WebView2 gives every in-page drag to Tauri's
    // file-drop handler before the page sees it. A test that fires `dragstart`
    // asserts about a code path no producer can reach. See `lib/pointerDrag.ts`.
    drag(screen.getByTestId('strip-1'), screen.getByTestId('strip-2'));

    expect(callBackend).toHaveBeenCalledWith('mixer_reorder_tracks', {
      order: [TRACK_B, TRACK_A],
    });
  });

  it('⚠ selects on a click and reorders only once the pointer has travelled', () => {
    // ⚠ The strip is a click target and a double-click target as well as a
    // drag source. A gesture that began on the first pixel would eat both.
    render(<MixerRack />);
    seed([
      strip({ id: 1, trackId: TRACK_A, name: 'Kick' }),
      strip({ id: 2, trackId: TRACK_B, name: 'Bass' }),
    ]);

    const from = screen.getByTestId('strip-1');
    act(() => {
      fireEvent.pointerDown(from, { button: 0, clientX: 0, clientY: 0 });
      fireEvent.pointerUp(from, { clientX: 0, clientY: 0 });
    });

    expect(callBackend).not.toHaveBeenCalledWith('mixer_reorder_tracks', expect.anything());
    expect(useMixer.getState().selected).toBe(TRACK_A);
  });

  it('⛔ draws which strip is being dragged and which one it would land on', () => {
    // ⛔ A drag with no visible target is a drag a producer cannot aim — and
    // is indistinguishable from one that does nothing, which is how the dead
    // HTML5 version survived a whole phase.
    render(<MixerRack />);
    seed([
      strip({ id: 1, trackId: TRACK_A, name: 'Kick' }),
      strip({ id: 2, trackId: TRACK_B, name: 'Bass' }),
    ]);

    const from = screen.getByTestId('strip-1');
    const onto = screen.getByTestId('strip-2');
    act(() => {
      fireEvent.pointerDown(from, { button: 0, clientX: 0, clientY: 0 });
      fireEvent.pointerMove(onto, { clientX: 100, clientY: 0 });
    });

    expect(from).toHaveAttribute('data-dragging', 'true');
    expect(onto).toHaveAttribute('data-drop-target', 'true');
    act(() => {
      fireEvent.pointerUp(onto, { clientX: 100, clientY: 0 });
    });
  });

  it('⛔ never lets the master be dragged out of last place', () => {
    render(<MixerRack />);
    seed([
      strip({ id: 1, trackId: TRACK_A, name: 'Kick' }),
      strip({ id: 0, trackId: null, name: 'Master', kind: 'master' }),
    ]);
    // ⛔ **Neither a source nor a target.** The master carries no drag
    // attributes at all, so there is no argument a reorder could be given for
    // it — the same structural refusal that stops it being deleted.
    expect(screen.getByTestId('strip-0')).not.toHaveAttribute('data-drag-id');
    expect(screen.getByTestId('strip-1')).toHaveAttribute('data-drag-id', TRACK_A);
  });

  it('⛔ caps how long a track may be named', () => {
    // ⛔ Owner's requirement. Past the cap a name is an ellipsis in every
    // header that draws it. ⚠ `wavelyne_project::op::MAX_NAME_LEN` is 512 *bytes*
    // and is a different limit for a different reason — see `state/mixer.ts`.
    render(<MixerRack />);
    seed([strip({ id: 1, trackId: TRACK_A, name: 'Kick' })]);

    fireEvent.doubleClick(screen.getByText('Kick'));
    expect(screen.getByTestId('strip-rename-1')).toHaveAttribute(
      'maxlength',
      String(MAX_TRACK_NAME_LEN),
    );

    // ⛔ And the door cuts too, so a field that forgot `maxLength` cannot get
    // a longer name past it.
    void renameTrack(TRACK_A, 'x'.repeat(MAX_TRACK_NAME_LEN + 40));
    expect(callBackend).toHaveBeenCalledWith('mixer_rename_track', {
      track: TRACK_A,
      name: 'x'.repeat(MAX_TRACK_NAME_LEN),
    });
  });

  it('draws the meter the engine reported, not one of its own', () => {
    render(<MixerRack />);
    seed([strip({ id: 1, meter: 0 })]);
    act(() => {
      useMeterState.setState({
        snapshot: idleSnapshot(
          {},
          { channels: [{ peak: 0.5, rms: 0.4, clipped: true, frames: 128 }] },
        ),
      });
    });
    // The latch comes from the engine, so the button is pressed.
    expect(screen.getByTestId('strip-meter-1')).toBeInTheDocument();
  });
});

/**
 * ⛔⛔ **THE GRID FOLDS AWAY** (owner, 2026-10-10: *"do i really need all these
 * knobs here on the mixer panels … that's taking up a lot of room for my actual
 * app"*). Seven knobs on every strip made the mixer mostly knobs. They are
 * folded away until the producer asks for them with the rack's **Knobs** key —
 * one key for every strip, beside Loudness and Radar — and the choice is
 * remembered. The pan, the fader and the keys never fold.
 */
describe('the knob grid folds away', () => {
  const FX = {
    eqLowDb: 0,
    eqMidDb: 0,
    eqHighDb: 0,
    room: 0.25,
    echo: 0,
    heat: 0,
    pitchMod: 0,
    granular: 0,
    compressorOn: 0,
    compressorThresholdDb: -18,
    compressorRatio: 4,
    compressorAttackMs: 10,
    compressorReleaseMs: 150,
    compressorMakeupDb: 0,
    heatCharacter: 0,
    compressorSource: 0,
    tame: 0,
  };

  beforeEach(() => {
    resetPreferencesForTest();
  });
  afterEach(() => {
    resetPreferencesForTest();
  });

  it('is folded away by default, and the Knobs key says so', () => {
    render(<MixerRack />);
    seed([strip({ id: 4, fx: FX })]);
    expect(screen.queryByTestId('strip-fx-4')).not.toBeInTheDocument();
    // ⛔ TASK-423: the compressor's row folds with the grid.
    expect(screen.queryByTestId('strip-comp-4')).not.toBeInTheDocument();
    expect(screen.getByTestId('strip-pan-4')).toBeInTheDocument();
    expect(screen.getByTestId('mixer-knobs')).toHaveAttribute('aria-pressed', 'false');
  });

  it('shows every strip’s grid from one key, and remembers the choice', () => {
    render(<MixerRack />);
    seed([strip({ id: 4, fx: FX }), strip({ id: 5, trackId: TRACK_A, fx: FX })]);
    fireEvent.click(screen.getByTestId('mixer-knobs'));
    expect(screen.getByTestId('strip-fx-4')).toBeInTheDocument();
    expect(screen.getByTestId('strip-fx-5')).toBeInTheDocument();
    expect(screen.getByTestId('mixer-knobs')).toHaveAttribute('aria-pressed', 'true');
    expect(usePreferences.getState().mixerKnobs).toBe(true);

    fireEvent.click(screen.getByTestId('mixer-knobs'));
    expect(screen.queryByTestId('strip-fx-4')).not.toBeInTheDocument();
    expect(usePreferences.getState().mixerKnobs).toBe(false);
  });
});

/**
 * ⛔⛔ **Freally Flipcopy's channel strip** (owner, 2026-10-06: *"the same led
 * meters and thin tall fader caps with knob grids and s/m toggles"*): the knob
 * grid's seven are real effects in the engine (`strip.rs`), so each is drawn
 * from the strip's own values and each turn is a project operation.
 */
describe("the strip's knob grid", () => {
  // ⚠ Shown: the grid folds away by default since 2026-10-10 (the next block).
  beforeEach(() => {
    resetPreferencesForTest();
    usePreferences.getState().update({ mixerKnobs: true });
  });
  afterEach(() => {
    resetPreferencesForTest();
  });

  const FX = {
    eqLowDb: 3,
    eqMidDb: 0,
    eqHighDb: -6,
    room: 0.25,
    echo: 0,
    heat: 0,
    pitchMod: 0,
    granular: 0.5,
    compressorOn: 0,
    compressorThresholdDb: -18,
    compressorRatio: 4,
    compressorAttackMs: 10,
    compressorReleaseMs: 150,
    compressorMakeupDb: 0,
    heatCharacter: 0,
    compressorSource: 0,
    tame: 0,
  };

  it('draws the knobs, in order, each from the strip’s own value — Granular eighth (TASK-423)', () => {
    render(<MixerRack />);
    seed([strip({ id: 4, fx: FX })]);
    const grid = screen.getByTestId('strip-fx-4');
    const knobs = [...grid.querySelectorAll('[role="slider"]')];
    expect(knobs.map((knob) => knob.getAttribute('data-testid'))).toEqual([
      'strip-eqLowDb-4',
      'strip-eqMidDb-4',
      'strip-eqHighDb-4',
      'strip-room-4',
      'strip-echo-4',
      'strip-heat-4',
      'strip-pitchMod-4',
      'strip-granular-4',
    ]);
    expect(screen.getByTestId('strip-eqLowDb-4')).toHaveAttribute('aria-valuenow', '3');
    expect(screen.getByTestId('strip-eqHighDb-4')).toHaveAttribute('aria-valuetext', '-6.0 dB');
    expect(screen.getByTestId('strip-room-4')).toHaveAttribute('aria-valuetext', '25%');
    expect(screen.getByTestId('strip-granular-4')).toHaveAttribute('aria-valuetext', '50%');
    // its name at rest, under the cap, as Flipcopy's knob shows it
    expect(grid).toHaveTextContent(/Low.*Mid.*High.*Room.*Echo.*Heat.*Pitch Mod.*Granular/s);
    // ⛔ Nine knobs on the strip with its pan, the compressor's five under
    // them, and Tame under those (TASK-867).
    const strip4 = screen.getByTestId('strip-fx-4').closest('.wavelyne-strip');
    expect(strip4?.querySelectorAll('.wavelyne-strip-fx [role="slider"]')).toHaveLength(14);
    expect(screen.getByTestId('strip-pan-4')).toBeInTheDocument();
  });

  it('⛔ draws Handscore’s strip compressor: its switch, its light and its five knobs (TASK-423)', () => {
    render(<MixerRack />);
    seed([strip({ id: 4, meter: 0, fx: FX })]);
    const row = screen.getByTestId('strip-comp-4');
    const knobs = [...row.querySelectorAll('[role="slider"]')];
    expect(knobs.map((knob) => knob.getAttribute('data-testid'))).toEqual([
      'strip-compressorThresholdDb-4',
      'strip-compressorRatio-4',
      'strip-compressorAttackMs-4',
      'strip-compressorReleaseMs-4',
      'strip-compressorMakeupDb-4',
    ]);
    expect(row).toHaveTextContent(/Threshold.*Ratio.*Attack.*Release.*Makeup/s);
    expect(screen.getByTestId('strip-compressorRatio-4')).toHaveAttribute(
      'aria-valuetext',
      '4.0:1',
    );
    expect(screen.getByTestId('strip-compressorOn-4')).toHaveAttribute('aria-pressed', 'false');
    // Off, the light is dark whatever the engine says.
    const light = screen.getByTestId('strip-gr-4');
    expect(light).toHaveAttribute('role', 'meter');
    expect(light).toHaveAttribute('data-lit', 'false');
  });

  it('⛔ lights the reduction from the engine’s own reading, and only while it is on', () => {
    render(<MixerRack />);
    seed([strip({ id: 4, meter: 0, fx: { ...FX, compressorOn: 1 } })]);
    expect(screen.getByTestId('strip-compressorOn-4')).toHaveAttribute('aria-pressed', 'true');
    act(() => {
      useMeterState.setState({
        snapshot: idleSnapshot(
          {},
          { channels: [{ peak: 0.5, rms: 0.4, clipped: false, frames: 128, reduction: 6.2 }] },
        ),
      });
    });
    const light = screen.getByTestId('strip-gr-4');
    expect(light).toHaveAttribute('data-lit', 'true');
    expect(light).toHaveAttribute('aria-valuetext', '−6.2 dB');
    act(() => {
      useMeterState.setState({
        snapshot: idleSnapshot(
          {},
          { channels: [{ peak: 0.5, rms: 0.4, clipped: false, frames: 128, reduction: 0.2 }] },
        ),
      });
    });
    expect(light).toHaveAttribute('data-lit', 'false');
  });

  it('⛔ keeps the light’s value inside its range when the reading passes it (425.2, F2R1)', () => {
    // ⚠ Layout 11 carries up to 655.35 dB, and a meter whose `aria-valuenow`
    // is past its `aria-valuemax` is an invalid ARIA meter: a screen reader
    // reads it as more than full, or not at all. The value is held to the
    // reach; the TEXT still says what the engine read.
    render(<MixerRack />);
    seed([strip({ id: 4, meter: 0, fx: { ...FX, compressorOn: 1 } })]);
    act(() => {
      useMeterState.setState({
        snapshot: idleSnapshot(
          {},
          { channels: [{ peak: 0.5, rms: 0.4, clipped: false, frames: 128, reduction: 30 }] },
        ),
      });
    });
    const light = screen.getByTestId('strip-gr-4');
    const max = Number(light.getAttribute('aria-valuemax'));
    expect(max).toBe(REDUCTION_REACH_DB);
    expect(Number(light.getAttribute('aria-valuenow'))).toBeLessThanOrEqual(max);
    expect(light).toHaveAttribute('aria-valuenow', String(REDUCTION_REACH_DB));
    expect(light).toHaveAttribute('aria-valuetext', '−30.0 dB');
    expect(light).toHaveAttribute('data-lit', 'true');
  });

  it('⛔ posts the compressor’s switch and its knobs as PROJECT operations', async () => {
    render(<MixerRack />);
    seed([strip({ id: 4, fx: FX })]);
    fireEvent.click(screen.getByTestId('strip-compressorOn-4'));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith(
        'mixer_set_fx',
        expect.objectContaining({ track: TRACK_A, field: 'compressorOn', value: 1 }),
      );
    });
    const threshold = screen.getByTestId('strip-compressorThresholdDb-4');
    threshold.focus();
    fireEvent.keyDown(threshold, { key: 'ArrowUp' });
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith(
        'mixer_set_fx',
        expect.objectContaining({ track: TRACK_A, field: 'compressorThresholdDb' }),
      );
    });
  });

  it('⛔ shows what the strip’s Heat is made of, and posts a choice as a PROJECT operation (TASK-864)', async () => {
    render(<MixerRack />);
    seed([strip({ id: 4, fx: { ...FX, heatCharacter: 2 } })]);
    const picker = screen.getByTestId('strip-heatCharacter-4');
    // ⛔ The five, in the engine's order, and the strip's own one chosen.
    expect([...picker.querySelectorAll('option')].map((option) => option.textContent)).toEqual([
      'Heat',
      'Tape',
      'Tube',
      'Soft',
      'Clip',
    ]);
    expect(picker).toHaveValue('2');
    expect(picker).toHaveAccessibleName(/heat character/i);
    fireEvent.change(picker, { target: { value: '1' } });
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith(
        'mixer_set_fx',
        expect.objectContaining({ track: TRACK_A, field: 'heatCharacter', value: 1 }),
      );
    });
  });

  it('⛔ names a character that is there, whatever value a project or a lane holds (TASK-864)', () => {
    // ⚠ The engine's rule: rounded, and held to the list. A strip from before
    // the characters has none, and is on Heat.
    expect(heatCharacterAt(undefined)).toBe(0);
    expect(heatCharacterAt(Number.NaN)).toBe(0);
    expect(heatCharacterAt(-3)).toBe(0);
    expect(heatCharacterAt(1.4)).toBe(1);
    expect(heatCharacterAt(2.5)).toBe(3);
    expect(heatCharacterAt(99)).toBe(HEAT_CHARACTERS.length - 1);
    render(<MixerRack />);
    seed([strip({ id: 4, fx: { ...FX, heatCharacter: 99 } })]);
    expect(screen.getByTestId('strip-heatCharacter-4')).toHaveValue('4');
  });

  it('⛔ shows what the strip compressor is compressing, and posts a choice as a PROJECT operation (TASK-867)', async () => {
    render(<MixerRack />);
    seed([strip({ id: 4, fx: { ...FX, compressorSource: 3 } })]);
    const picker = screen.getByTestId('strip-compressorSource-4');
    // ⛔ The six, in the engine's order, and the strip's own one chosen.
    // ⛔⛔ Named by how the compressor behaves, never by an instrument (Landr US 9,304,988 B2
    // claim 3; the owner's choice of 2026-12-05 night). A project keeps its choice by its place.
    const names = [...picker.querySelectorAll('option')].map((option) => option.textContent);
    expect(names).toEqual(['General', 'Levelling', 'Optical', 'Slow optical', 'Clean', 'Fast']);
    for (const name of names) {
      expect(name, `${name} names an instrument`).not.toMatch(
        /vocal|voice|guitar|bass|synth|drum|piano|keys/i,
      );
    }
    expect(picker).toHaveValue('3');
    expect(picker).toHaveAccessibleName(/compressor style/i);
    // ⛔ It is the compressor's: in its block, under its switch, with a word
    // above it a producer can read.
    const block = screen.getByTestId('strip-comp-4');
    expect(block).toContainElement(picker);
    expect(block).toHaveTextContent(/Style/);
    fireEvent.change(picker, { target: { value: '5' } });
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith(
        'mixer_set_fx',
        expect.objectContaining({ track: TRACK_A, field: 'compressorSource', value: 5 }),
      );
    });
  });

  it('⛔ names a source that is there, whatever value a project or a lane holds (TASK-867)', () => {
    // ⚠ The engine's rule: rounded, and held to the list. A strip from before
    // the sources has none, and is on General.
    expect(COMPRESSOR_SOURCES).toHaveLength(6);
    expect(compressorSourceAt(undefined)).toBe(0);
    expect(compressorSourceAt(Number.NaN)).toBe(0);
    expect(compressorSourceAt(-3)).toBe(0);
    expect(compressorSourceAt(1.4)).toBe(1);
    expect(compressorSourceAt(99)).toBe(5);
    render(<MixerRack />);
    seed([strip({ id: 4, fx: { ...FX, compressorSource: 99 } })]);
    expect(screen.getByTestId('strip-compressorSource-4')).toHaveValue('5');
  });

  it('⛔ has a Tame knob of its own, off at rest, and posts a turn as a PROJECT operation (TASK-867)', async () => {
    render(<MixerRack />);
    seed([strip({ id: 4, name: 'Vox', fx: { ...FX, tame: 0.4 } })]);
    const tame = screen.getByTestId('strip-tame-4');
    expect(tame).toHaveAttribute('role', 'slider');
    expect(tame).toHaveAccessibleName('Tame on Vox');
    expect(tame).toHaveAttribute('aria-valuemin', '0');
    expect(tame).toHaveAttribute('aria-valuemax', '1');
    expect(tame).toHaveAttribute('aria-valuetext', '40%');
    // ⛔ Its own row: not one of the compressor's knobs, whose switch does not
    // govern it, and not in the effect grid, which it runs after.
    expect(screen.getByTestId('strip-comp-4')).not.toContainElement(tame);
    expect(screen.getByTestId('strip-fx-4')).not.toContainElement(tame);
    expect(screen.getByTestId('strip-tame-row-4')).toHaveTextContent('Tame');
    tame.focus();
    fireEvent.keyDown(tame, { key: 'ArrowUp' });
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith(
        'mixer_set_fx',
        expect.objectContaining({ track: TRACK_A, field: 'tame' }),
      );
    });
    const turn = callBackend.mock.calls.find(
      ([command, args]) =>
        command === 'mixer_set_fx' && (args as { field: string }).field === 'tame',
    );
    expect((turn?.[1] as { value: number }).value).toBeCloseTo(0.41, 5);
  });

  it('⛔ gives the master no source and no Tame: it has no compressor of its own (TASK-867)', () => {
    render(<MixerRack />);
    seed([strip({ id: 0, trackId: null, name: 'Master', kind: 'master', fx: FX })]);
    expect(screen.queryByTestId('strip-compressorSource-0')).toBeNull();
    expect(screen.queryByTestId('strip-tame-0')).toBeNull();
  });

  it('⛔ folds the source and Tame away with the knobs (TASK-867)', () => {
    usePreferences.getState().update({ mixerKnobs: false });
    render(<MixerRack />);
    seed([strip({ id: 4, fx: FX })]);
    expect(screen.queryByTestId('strip-compressorSource-4')).toBeNull();
    expect(screen.queryByTestId('strip-tame-4')).toBeNull();
  });

  it('⛔ folds the character picker away with the knobs (TASK-864)', () => {
    usePreferences.getState().update({ mixerKnobs: false });
    render(<MixerRack />);
    seed([strip({ id: 4, fx: FX })]);
    expect(screen.queryByTestId('strip-heatCharacter-4')).toBeNull();
  });

  it('⛔ shows a VU meter and the peak ladder on every strip by default (TASK-865)', () => {
    render(<MixerRack />);
    seed([strip({ id: 4, meter: 0, fx: FX })]);
    // ⚠ Both: the VU meters are built in, and the ladder stays beside the fader.
    expect(usePreferences.getState().mixerMeters).toBe('both');
    expect(screen.getByTestId('strip-vu-4')).toHaveAttribute('role', 'meter');
    expect(screen.getByTestId('strip-meter-4')).toBeInTheDocument();
    expect(screen.getByRole('radio', { name: 'Both' })).toHaveAttribute('aria-checked', 'true');
  });

  it('⛔ the Meters switch shows the ladder alone, the needle alone, or both, and is remembered (TASK-865)', () => {
    render(<MixerRack />);
    seed([strip({ id: 4, meter: 0, fx: FX })]);
    fireEvent.click(screen.getByRole('radio', { name: 'Peak' }));
    expect(usePreferences.getState().mixerMeters).toBe('peak');
    expect(screen.queryByTestId('strip-vu-4')).toBeNull();
    expect(screen.getByTestId('strip-meter-4')).toBeInTheDocument();
    // ⚠ With no needle shown there is no reference level to set.
    expect(screen.queryByTestId('mixer-vu-reference')).toBeNull();

    fireEvent.click(screen.getByRole('radio', { name: 'VU' }));
    expect(usePreferences.getState().mixerMeters).toBe('vu');
    expect(screen.getByTestId('strip-vu-4')).toBeInTheDocument();
    expect(screen.queryByTestId('strip-meter-4')).toBeNull();
    expect(screen.getByTestId('mixer-vu-reference')).toBeInTheDocument();
  });

  it('⛔ the level 0 VU stands for is set in the rack and reaches every needle (TASK-865)', () => {
    render(<MixerRack />);
    seed([strip({ id: 4, meter: 0, fx: FX })]);
    const field = screen.getByTestId('mixer-vu-reference');
    expect(field).toHaveValue('-18');
    fireEvent.change(field, { target: { value: '-14' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    expect(usePreferences.getState().vuReferenceDb).toBe(-14);
    // ⚠ Held to its range: a typed −40 is the range's lowest.
    fireEvent.change(field, { target: { value: '-40' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    expect(usePreferences.getState().vuReferenceDb).toBe(-24);
  });

  it('⛔ posts a turn as a PROJECT operation, naming the track and the knob', async () => {
    render(<MixerRack />);
    seed([strip({ id: 4, fx: FX })]);
    const room = screen.getByTestId('strip-room-4');
    room.focus();
    fireEvent.keyDown(room, { key: 'ArrowUp' });
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith(
        'mixer_set_fx',
        expect.objectContaining({ track: TRACK_A, field: 'room' }),
      );
    });
  });

  it('⛔ gives the master no knob grid when it carries no knobs', () => {
    render(<MixerRack />);
    seed([strip({ id: 0, trackId: null, name: 'Master', kind: 'master' })]);
    expect(screen.queryByTestId('strip-fx-0')).not.toBeInTheDocument();
  });

  it('⛔ gives the master ONE knob, Granular, and no compressor — Handscore’s master (TASK-423)', async () => {
    render(<MixerRack />);
    seed([strip({ id: 0, trackId: null, name: 'Master', kind: 'master', fx: FX })]);
    const grid = screen.getByTestId('strip-fx-0');
    const knobs = [...grid.querySelectorAll('[role="slider"]')];
    expect(knobs.map((knob) => knob.getAttribute('data-testid'))).toEqual(['strip-granular-0']);
    expect(screen.queryByTestId('strip-comp-0')).not.toBeInTheDocument();
    const granular = screen.getByTestId('strip-granular-0');
    granular.focus();
    fireEvent.keyDown(granular, { key: 'ArrowUp' });
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith(
        'mixer_set_fx',
        expect.objectContaining({ track: null, field: 'granular' }),
      );
    });
  });

  it('puts Solo before Mute, as Flipcopy’s strip does', () => {
    render(<MixerRack />);
    seed([strip({ id: 4, fx: FX })]);
    const roles = [...document.querySelectorAll('.wavelyne-strip-buttons [data-role]')].map((key) =>
      key.getAttribute('data-role'),
    );
    expect(roles.slice(0, 2)).toEqual(['solo', 'mute']);
  });
});

describe('toDecibels', () => {
  it('⛔ uses the amplitude form and not the power form', () => {
    // `10·log₁₀` halves every reading — a mix that looks 6 dB quieter than it
    // is, which reads as a conservative meter rather than as a bug.
    expect(toDecibels(0.1)).toBeCloseTo(-20, 5);
    expect(toDecibels(1)).toBeCloseTo(0, 5);
  });

  it('floors silence rather than returning negative infinity', () => {
    expect(Number.isFinite(toDecibels(0))).toBe(true);
    expect(toDecibels(0)).toBeLessThanOrEqual(-60);
  });

  it('⛔ floors a NaN rather than passing it to the ballistics', () => {
    // A `NaN` reaching the ballistics makes every comparison false, so the
    // meter sits at silence for the rest of the session and never recovers.
    expect(Number.isFinite(toDecibels(Number.NaN))).toBe(true);
    expect(Number.isFinite(toDecibels(Number.POSITIVE_INFINITY))).toBe(true);
  });

  it('floors a negative rather than taking the log of one', () => {
    expect(Number.isFinite(toDecibels(-0.5))).toBe(true);
  });
});

describe('the recording controls on a strip', () => {
  // ⛔ **These exist because the engine shipped with nothing calling it.**
  // Arm, monitor and input were all implemented, tested and unreachable. The
  // claim under test is not that the button renders — it is that pressing it
  // reaches the command it claims to.

  it('arms a strip through the engine, naming the track', () => {
    render(<MixerRack />);
    seed([strip({ id: 4, name: 'Vocal' })]);
    fireEvent.click(screen.getByTestId('strip-arm-4'));
    // ⛔ A `trackId`, because arming is a project operation now — undoable,
    // saved and journalled like every other change (TASK-045B).
    expect(callBackend).toHaveBeenCalledWith('record_arm', { track: TRACK_A, armed: true });
  });

  it('disarms a strip that is already armed', () => {
    // ⚠ The button IS the state — it reads the engine's answer and writes the
    // opposite, rather than keeping a count of its own presses.
    render(<MixerRack />);
    seed([strip({ id: 4, name: 'Vocal', armed: true })]);
    expect(screen.getByTestId('strip-arm-4')).toHaveAttribute('aria-pressed', 'true');
    fireEvent.click(screen.getByTestId('strip-arm-4'));
    expect(callBackend).toHaveBeenCalledWith('record_arm', { track: TRACK_A, armed: false });
  });

  it('turns monitoring on separately from arming', () => {
    // ⛔ Two controls, deliberately. Collapsing them is how a producer tracking
    // a loud source in a small room gets feedback the instant they arm.
    render(<MixerRack />);
    seed([strip({ id: 4, name: 'Vocal' })]);
    fireEvent.click(screen.getByTestId('strip-monitor-4'));
    expect(callBackend).toHaveBeenCalledWith('mixer_set_monitor', {
      track: TRACK_A,
      monitor: true,
    });
    expect(callBackend).not.toHaveBeenCalledWith('record_arm', expect.anything());
  });

  it('offers exactly the inputs the open device has, and no more', () => {
    // ⛔ A picker offering channels the hardware lacks patches a strip to
    // silence and gives no reason for it.
    act(() => {
      useAudioStatus.setState({
        status: {
          running: true,
          failure: null,
          device: 'Scarlett 2i2',
          sampleRate: 48_000,
          position: 0,
          xruns: 0,
          stopped: false,
          inputChannels: 2,
          transport: 'stopped',
        },
      });
    });
    render(<MixerRack />);
    seed([strip({ id: 4, name: 'Vocal' })]);
    const picker = screen.getByTestId('strip-input-4');
    // ⚠ Two inputs plus the "none" that lets a strip be unpatched again.
    expect(picker.querySelectorAll('option')).toHaveLength(3);
  });

  it('⛔ names an input the device does not have, rather than reading "None"', () => {
    // ⛔ A strip patched to input 4 on a two-input interface drew "None" — the
    // select had no option for its value. The track records silence, and the
    // picker said it was not patched at all.
    act(() => {
      useAudioStatus.setState({
        status: {
          running: true,
          failure: null,
          device: 'Scarlett 2i2',
          sampleRate: 48_000,
          position: 0,
          xruns: 0,
          stopped: false,
          inputChannels: 2,
          transport: 'stopped',
        },
      });
    });
    render(<MixerRack />);
    seed([strip({ id: 4, name: 'Vocal', input: 3 })]);
    const picker = screen.getByTestId<HTMLSelectElement>('strip-input-4');
    expect(picker.value).toBe('3');
    expect(picker.selectedOptions[0]?.textContent).toMatch(/Input 4/);
    expect(picker.selectedOptions[0]?.textContent).toMatch(/not on this device/i);
    expect(picker).toHaveAttribute('aria-invalid', 'true');
    expect(picker.getAttribute('title')).toMatch(/input 4/i);
  });

  it('patches and unpatches an input', () => {
    render(<MixerRack />);
    seed([strip({ id: 4, name: 'Vocal', input: 0 })]);
    fireEvent.change(screen.getByTestId('strip-input-4'), { target: { value: '' } });
    // ⚠ `null`, not `0` — unpatched is a different fact from "input 1".
    expect(callBackend).toHaveBeenCalledWith('mixer_set_input', { track: TRACK_A, input: null });
  });

  // ── ⛔⛔ "MIDI From" — TASK-088C ──────────────────────────────────────────

  it('offers every other track as a note source, and never itself', () => {
    // ⛔ **A track taking its own notes is a CYCLE.** The engine refuses it,
    // but the refusal a producer would see is "the plan did not build", which
    // says nothing about what they just did — so the picker never offers it.
    render(<MixerRack />);
    seed([
      strip({ id: 1, trackId: TRACK_A, name: 'Arp' }),
      strip({ id: 2, trackId: TRACK_B, name: 'Piano' }),
    ]);

    const picker = screen.getByTestId<HTMLSelectElement>('strip-notes-from-2');
    const offered = Array.from(picker.options).map((option) => option.textContent);
    expect(offered).toContain('Arp');
    expect(offered).not.toContain('Piano');
  });

  it('routes a track to the plugin output of another track', async () => {
    render(<MixerRack />);
    seed([
      strip({ id: 1, trackId: TRACK_A, name: 'Arp' }),
      strip({ id: 2, trackId: TRACK_B, name: 'Piano' }),
    ]);

    fireEvent.change(screen.getByTestId('strip-notes-from-2'), {
      target: { value: TRACK_A },
    });
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('mixer_set_notes_from', {
        track: TRACK_B,
        source: TRACK_A,
      });
    });
  });

  it('lets a route be undone', async () => {
    // ⚠ A picker you cannot back out of is a trap.
    render(<MixerRack />);
    seed([
      strip({ id: 1, trackId: TRACK_A, name: 'Arp' }),
      strip({ id: 2, trackId: TRACK_B, name: 'Piano', notesFrom: TRACK_A }),
    ]);

    const picker = screen.getByTestId<HTMLSelectElement>('strip-notes-from-2');
    // ⛔ The presence half: it shows the route that exists before it clears it.
    expect(picker.value).toBe(TRACK_A);

    fireEvent.change(picker, { target: { value: '' } });
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('mixer_set_notes_from', {
        track: TRACK_B,
        source: null,
      });
    });
  });

  it('hides the picker when there is nowhere to route from', () => {
    // ⚠ A rack with one track has no other track to take notes from, and a
    // picker whose only entry is "None" is a control that does nothing.
    render(<MixerRack />);
    seed([strip({ id: 1, trackId: TRACK_A, name: 'Arp' })]);
    expect(screen.queryByTestId('strip-notes-from-1')).toBeNull();
  });

  it('gives the master no arm, no monitor and no input', () => {
    // ⛔ Everything reaches the master through the rack. Patching a device
    // input straight to it would bypass every strip and fader above it.
    render(<MixerRack />);
    seed([strip({ id: 9, name: 'Master', kind: 'master' })]);
    expect(screen.queryByTestId('strip-arm-9')).toBeNull();
    expect(screen.queryByTestId('strip-monitor-9')).toBeNull();
    expect(screen.queryByTestId('strip-input-9')).toBeNull();
    // ⛔ And no note routing: the master has no `Track` behind it and takes
    // nobody's notes.
    expect(screen.queryByTestId('strip-notes-from-9')).toBeNull();
  });
});

describe('the Masking Radar', () => {
  /**
   * ⛔⛔ **THE RADAR HAS A CALLER.** § F-16 puts it at *"Mixer → Radar"*, and the
   * arithmetic, the audio-thread tap, the analysis thread and two registered
   * commands are all worth nothing if no button reaches them. ▶ This project's
   * most recorded defect, eighteen instances: the whole of Phase 9 shipped
   * unreachable because one switch case had no caller.
   *
   * ▶ **Watch it go red**: delete the `mixer-radar` button from `MixerRack.tsx`,
   * or the `<MaskingRadar …/>` mount beneath it.
   */
  it('⛔⛔ the toggle reaches masking_enable and mounts the panel', async () => {
    seed([strip()]);
    render(<MixerRack />);

    // ⚠ Off by default — § F-16, and the reason the tap costs one atomic load.
    expect(screen.queryByTestId('masking-radar')).toBeNull();
    expect(
      callBackend.mock.calls.some(([name]) => name === 'masking_enable'),
      'the radar was enabled before anybody pressed anything',
    ).toBe(false);

    callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'masking_enable' || command === 'masking_state'
          ? { on: true, behind: 0, dropped: 0, slots: 32, cells: [] }
          : (undefined as unknown),
      ),
    );

    await act(async () => {
      fireEvent.click(screen.getByTestId('mixer-radar'));
      await Promise.resolve();
    });

    const call = callBackend.mock.calls.find(([name]) => name === 'masking_enable');
    expect(call, 'the Radar button reached nothing').toBeDefined();
    expect(call?.[1]).toEqual({ on: true });
    // ⛔ And it is actually on screen, not merely in the store.
    await waitFor(() => {
      expect(screen.getByTestId('masking-radar')).toBeTruthy();
    });
    // ⛔ § F-16 forbids calling it intelligent, smart or AI. The note is drawn.
    expect(screen.getByTestId('masking-note').textContent).toBeTruthy();
  });

  it('⛔ an unheard pair is drawn as unheard, never as clean', async () => {
    // ⛔⛔ [[lesson-a-correction-only-subtracts]] at the pixel. Two tracks nobody
    // has listened to must not read the same as two that came back clear.
    seed([strip()]);
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'masking_enable' || command === 'masking_state'
          ? {
              on: true,
              behind: 0,
              dropped: 0,
              slots: 32,
              cells: [
                { a: 0, b: 1, band: null, centreHz: 0, score: 0, known: false, colliding: false },
              ],
            }
          : (undefined as unknown),
      ),
    );
    render(<MixerRack />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('mixer-radar'));
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(screen.getByTestId('masking-cell-0-1').getAttribute('data-state')).toBe('unheard');
    });
  });
});

describe('honest master metering', () => {
  /**
   * ⛔⛔ **THE LOUDNESS PANEL HAS A CALLER.** BS.1770-4, the true-peak
   * oversampler, the loudness range and the platform table are all worth nothing
   * if no button reaches them.
   *
   * ▶ **Watch it go red**: delete the `mixer-loudness` button, or the
   * `<LoudnessPanel />` mount beneath it, or make `masterSlot` always null.
   */
  it('⛔⛔ the toggle reaches loudness_enable with the MASTER slot', async () => {
    // ⚠ The master is the strip with no trackId — TASK-045B — and it is on meter
    // slot 9 here so that passing the wrong strip's slot cannot pass by accident.
    seed([strip({ meter: 3 }), strip({ id: 9, trackId: null, name: 'Master', meter: 9 })]);
    render(<MixerRack />);

    expect(screen.queryByTestId('loudness-panel')).toBeNull();

    callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'loudness_enable' || command === 'loudness_state'
          ? {
              on: true,
              integratedLufs: -9.16,
              shortTermLufs: -8.4,
              momentaryLufs: -8.1,
              lra: 4.5,
              truePeakDbtp: 0.4,
              targetsUpdated: '2026-09-09',
              platforms: [
                {
                  target: {
                    id: 'spotify',
                    name: 'Spotify',
                    lufs: -14,
                    truePeak: -1,
                    note: 'Normalises on playback.',
                  },
                  changeDb: -4.84,
                  overTruePeak: true,
                },
              ],
            }
          : (undefined as unknown),
      ),
    );

    await act(async () => {
      fireEvent.click(screen.getByTestId('mixer-loudness'));
      await Promise.resolve();
    });

    const call = callBackend.mock.calls.find(([name]) => name === 'loudness_enable');
    expect(call, 'the Loudness button reached nothing').toBeDefined();
    // ⛔ **The master's slot, not the first strip's.** Metering a track and
    // labelling it the master is exactly the confident-and-wrong number § F-17
    // exists to prevent.
    expect(call?.[1]).toEqual({ on: true, slot: 9 });

    await waitFor(() => {
      expect(screen.getByTestId('loudness-panel')).toBeTruthy();
    });
  });

  it('⛔ two decimals, always — a figure is never rounded in a way that flatters', async () => {
    seed([strip({ id: 9, trackId: null, name: 'Master', meter: 9 })]);
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'loudness_enable' || command === 'loudness_state'
          ? {
              on: true,
              integratedLufs: -9.16,
              shortTermLufs: null,
              momentaryLufs: null,
              lra: null,
              truePeakDbtp: 0.4,
              targetsUpdated: '2026-09-09',
              platforms: [],
            }
          : (undefined as unknown),
      ),
    );
    render(<MixerRack />);
    await act(async () => {
      fireEvent.click(screen.getByTestId('mixer-loudness'));
      await Promise.resolve();
    });

    await waitFor(() => {
      // ⛔ § F-17: "Never round in a way that flatters. Two decimals, always."
      expect(screen.getByTestId('loudness-integrated').textContent).toBe('-9.16 LUFS');
    });
    // ⛔ dBTP, not dBFS — the unit is the honest part.
    expect(screen.getByTestId('loudness-truepeak').textContent).toBe('0.40 dBTP');
    // ⛔⛔ A figure nobody measured is an em dash, NEVER a number. The meter's own
    // silence is -200 dB and a producer shown "-200.00 LUFS" would read it as a
    // measurement of their master.
    expect(screen.getByTestId('loudness-short').textContent).toBe('—');
    expect(screen.getByTestId('loudness-lra').textContent).toBe('—');
  });
});

/**
 * ⛔⛔ **THE MIXER'S TOOLBAR, IN THE LAYOUT PASS'S STYLE** — TASK-437I (owner,
 * 2026-11-04: *"not just a bunch of buttons and no comboboxes or anything like
 * that"*). Its five long keys are small icons now — Add and Remove a track, and
 * the Knobs, Loudness and Radar toggles with their LED pips — and the kind of
 * track a segmented switch. ⛔ The Mixer has no one main action, so it keeps no
 * rendered key; the strips' knobs, faders and M/S/R/I keys are untouched.
 */
describe('the mixer toolbar, laid out (TASK-437I)', () => {
  it('⛔ draws no rendered key at all, and every action as a small named icon', () => {
    const { container } = render(<MixerRack />);
    seed([
      strip({ id: 4 }),
      strip({ id: 0, trackId: null, kind: 'master', name: 'Master', meter: 0 }),
    ]);
    expect(container.querySelectorAll('.wavelyne-hard-button')).toHaveLength(0);
    for (const id of [
      'mixer-add-track',
      'mixer-remove-track',
      'mixer-knobs',
      'mixer-loudness',
      'mixer-radar',
    ]) {
      expect(screen.getByTestId(id), id).toHaveClass('wavelyne-kit-cap');
    }
    // ⚠ Each one's name is what its key used to say, and so is its tooltip.
    expect(screen.getByRole('button', { name: 'Add track' })).toHaveAttribute(
      'data-tip',
      'Add track',
    );
    expect(screen.getByRole('button', { name: 'Remove track' })).toBeInTheDocument();
    // ⛔ The status bar's line still comes from the control.
    expect(screen.getByTestId('mixer-add-track').getAttribute('data-hint')).not.toBe('');
  });

  it('⛔ draws Knobs, Loudness and Radar as icon toggles with an LED pip, and says what each costs', () => {
    render(<MixerRack />);
    seed([
      strip({ id: 4 }),
      strip({ id: 0, trackId: null, kind: 'master', name: 'Master', meter: 0 }),
    ]);
    for (const id of ['mixer-knobs', 'mixer-loudness', 'mixer-radar']) {
      const toggle = screen.getByTestId(id);
      // ⚠ Pressed or not as the stores say (the panels above leave theirs running).
      expect(toggle, id).toHaveAttribute('aria-pressed');
      expect(toggle.querySelector('.wavelyne-kit-pip'), id).not.toBeNull();
    }
    // ⛔ The sentence that was the key's `title` is its description and its status-bar line.
    expect(screen.getByRole('button', { name: 'Loudness' })).toHaveAccessibleDescription(
      /Costs CPU/,
    );
    expect(screen.getByTestId('mixer-radar').getAttribute('data-hint')).toMatch(/Costs CPU/);
    expect(screen.getByTestId('mixer-knobs').getAttribute('data-hint')).toMatch(
      /faders and meters/,
    );
  });

  it('⛔ picks the kind of a new track on a segmented switch, and Add makes that kind', () => {
    render(<MixerRack />);
    seed([strip({ id: 0, trackId: null, kind: 'master' })]);
    const kind = screen.getByRole('radiogroup', { name: 'Kind' });
    expect(screen.getByRole('radio', { name: 'Audio' })).toHaveAttribute('aria-checked', 'true');
    expect(kind.querySelectorAll('[role="radio"]')).toHaveLength(3);
    fireEvent.click(screen.getByRole('radio', { name: 'MIDI' }));
    expect(screen.getByRole('radio', { name: 'MIDI' })).toHaveAttribute('aria-checked', 'true');
    fireEvent.click(screen.getByTestId('mixer-add-track'));
    expect(callBackend).toHaveBeenCalledWith('mixer_add_track', { kind: 'midi', name: 'Track 1' });
  });

  it('⛔ keeps Remove disabled with nothing selected, and the problem’s dismiss an icon', () => {
    render(<MixerRack />);
    seed([strip({ id: 4 })]);
    expect(screen.getByTestId('mixer-remove-track')).toBeDisabled();
    act(() => {
      useMixer.setState({ problem: 'The master cannot be removed.' });
    });
    expect(screen.getByTestId('mixer-problem-dismiss')).toHaveClass('wavelyne-kit-cap');
    expect(screen.getByRole('button', { name: 'Dismiss' })).toBeInTheDocument();
  });
});
