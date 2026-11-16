/**
 * ⛔⛔ **THE KEYBOARD'S PERSISTED STATE, ITS LABELS, AND THE RACK'S GATE.**
 *
 * ▶ Three owner instructions, all of which fail silently if they regress:
 *
 * - TASK-195 § 2: the board is *"shown and hidden the same way — persisted,
 *   open by default"*, and its keys are labelled with *"a real piano's
 *   contrast"*.
 * - 2026-09-02: *"the sound-knob rack above the keyboard only needs to be
 *   visible when there are instruments that are being used that can be pitch
 *   modulated, and at no other time"*.
 * - 2026-09-01: the rack carries *"the same 'Drive', 'Reverb' pitch modulation
 *   type of knobs"* the plugin has — which means the plugin's **words**, not the
 *   DSP's parameter names.
 *
 * ⚠ **A default that flipped to closed is the worst of these**, because nothing
 * breaks: the board simply is not there, and a producer who never saw it does
 * not know to look. That is the failure `panels`' own note in `preferences.ts`
 * describes, and it is why the default is asserted rather than assumed.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { ArmedPanel } from '../../../bindings/ArmedPanel';
import type { ChannelStrip } from '../../../bindings/ChannelStrip';
import type { PanelParam } from '../../../bindings/PanelParam';
import '../../../i18n';
import { callBackend, callBackendResult } from '../../../lib/backend';
import { pitchName } from '../../../lib/notes';
import { actionFor } from '../../../lib/shortcuts';
import { useMixer } from '../../../state/mixer';
import { setDeviceParam } from '../../../state/plugins';
import { DEFAULTS, resetPreferencesForTest, usePreferences } from '../../../state/preferences';

vi.mock('../../../state/plugins', async (original) => ({
  ...(await original<Record<string, unknown>>()),
  // ⚠ Replaced so what is asserted is WHICH DOOR a knob went through; the door's
  // own coalescing and absorb are `setDeviceParam`'s tests.
  setDeviceParam: vi.fn(() => Promise.resolve()),
}));

import { Keyboard } from './Keyboard';
import { MacroRow } from './MacroRow';

/**
 * ⛔⛔ **WHAT THE BACKEND SAYS IS ON THE TRACK**, which every test below sets.
 *
 * ⚠ **Hoisted, because `vi.mock`'s factory runs before the file body.** A holder
 * rather than a value, so a test can change the answer without re-mocking.
 */
const onTrack = vi.hoisted((): { current: unknown } => ({ current: null }));

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  // ⚠ **`{}`, not `undefined`.** `callBackendResult` answers
  // `{ value?, error? }` and returns a bare `{}` when there is no backend at
  // all — which is exactly the shape a test runs under. A mock resolving to
  // `undefined` makes `answer.value` throw, and the first draft of this file
  // did that: eight green tests beside five unhandled `TypeError`s that were
  // the mock's fault and not the component's.
  callBackendResult: vi.fn((name: string) =>
    Promise.resolve(name === 'armed_instrument_panel' ? { value: onTrack.current } : {}),
  ),
  // ⛔⛔ **`hasBackend` TOO, AND LEAVING IT OUT FAILED CI WHILE EVERY TEST
  // PASSED.** Writing a preference schedules a **debounced** write, and that
  // timer fires after this file's environment is torn down. `write()` calls
  // `hasBackend()`, which on a mocked module with no such export throws — so
  // vitest reported *933 passed, 1 error* and exited **1**.
  //
  // ⚠ It was invisible locally because the error lands after the run's summary.
  // `ci:local` caught it, which is the difference the runner exists for.
  hasBackend: vi.fn(() => false),
}));

/** One of the instrument's own controls, with the fields the rack reads. */
function param(id: string, name: string): PanelParam {
  return {
    id,
    name,
    labelKey: name.toLowerCase(),
    unit: 'percent',
    min: 0,
    max: 100,
    default: 0,
    taper: 'linear',
    decimals: 0,
    choices: [],
    choiceKeys: [],
    value: 0,
    travel: 0,
    readout: '0 %',
    readoutFine: '0.0 %',
    detent: null,
  };
}

/** An armed instrument, pitch-modulatable unless a test says otherwise. */
function armed(pitchMod = true): ArmedPanel {
  return {
    track: 'track-1',
    device: 'device-1',
    pitchMod,
    gainDb: 0,
    pan: 0,
    panel: {
      id: 'device-1',
      typeId: 'modelled_synth',
      name: 'Wavelyne Modelled Synth',
      whatItIs: 'The panel for the modelled engines',
      latencySamples: 0,
      latencyMs: 0,
      params: [
        param('macro_reverb', 'Reverb'),
        param('macro_delay', 'Delay'),
        param('macro_drive', 'Drive'),
        param('macro_pitch', 'Pitch Mod'),
      ],
      // ⚠ A plain face — TASK-101. A fixture that declared a picture would be
      // asserting about a device that does not exist.
      face: { visual: 'none', width: 'normal', headline: 3 },
      curve: [],
      reductionDb: null,
      correlation: null,
      transfer: [],
      movedNotes: null,
      voiceOverflow: null,
    },
  };
}

beforeEach(() => {
  // ⚠ An instrument on the track unless a test says otherwise — which is the
  // state every one of these was implicitly assuming before the shell asked.
  onTrack.current = armed();
  usePreferences.setState({ ...DEFAULTS, loaded: true, update: usePreferences.getState().update });
});

afterEach(() => {
  // ⛔ **Cancels the debounced write**, which is the other half of the fix
  // above: a timer still pending when the environment goes away is a task this
  // file started and did not finish, and vitest is right to call that an error.
  resetPreferencesForTest();
});

/**
 * ⛔ **Renders the board and waits for the instrument read to settle.**
 *
 * ⚠ Every case below needs this now: the shell asks `armed_instrument_panel`
 * before it draws anything, so a synchronous `render` sees an empty document.
 */
async function board(): Promise<void> {
  const view = render(<Keyboard />);
  await waitFor(() => {
    expect(screen.getByTestId('keys-toggle')).toBeInTheDocument();
  });
  // ⛔ **And the board's own effects run, the typing bed's window listener among them.** The
  // instrument read lands outside `act`, so its commit's effects wait on React's scheduler, and
  // `waitFor` resolves on the commit itself. On a loaded machine (ci:linux, 2026-11-15) a key
  // fired next reached no bed, and the negative control heard nothing. A render in `act` flushes
  // the pending effects before it starts.
  view.rerender(<Keyboard />);
}

describe('the virtual keyboard', () => {
  it('is open by default', async () => {
    // ⛔ **The default that matters.** A board that defaults to hidden is a
    // feature most producers never find, and nothing about it looks broken.
    expect(DEFAULTS.keyboardOpen).toBe(true);
    render(<Keyboard />);
    // ⚠ **Awaited now**: the shell asks the backend what is on the track before
    // it draws anything at all — see its gate.
    await waitFor(() => {
      expect(screen.getByTestId('virtual-keyboard')).toBeInTheDocument();
    });
    expect(screen.getByTestId('keys-toggle')).toHaveAttribute('aria-expanded', 'true');
  });

  it('closes, and the toggle survives so it can be reopened', async () => {
    // ⛔ A control that disappeared with the thing it controls would leave a
    // closed keyboard with no way back — a persisted "off" that has become a
    // feature the producer lost rather than one they put away.
    const user = userEvent.setup();
    await board();
    await user.click(screen.getByTestId('keys-toggle'));

    expect(screen.queryByTestId('virtual-keyboard')).not.toBeInTheDocument();
    const toggle = screen.getByTestId('keys-toggle');
    expect(toggle).toHaveAttribute('aria-expanded', 'false');

    await user.click(toggle);
    expect(screen.getByTestId('virtual-keyboard')).toBeInTheDocument();
  });

  it('writes the choice to preferences, which is what makes it persist', async () => {
    // ⚠ **The store, not the component.** Component state would look identical
    // in this test and be gone on the next launch, which is the whole of what
    // "persisted" asks for.
    const user = userEvent.setup();
    await board();
    await user.click(screen.getByTestId('keys-toggle'));
    expect(usePreferences.getState().keyboardOpen).toBe(false);
  });

  it('labels every C, and names them the way a DAW does', async () => {
    // ⛔ Owner: *"they need to have labels on those keys as well"*. ⚠ The C is
    // the landmark a player navigates by — `C4` on its own says where you are on
    // a board of any width, which is why the CSS always draws it and only shows
    // the rest once a key is wide enough.
    expect(pitchName(60)).toBe('C4');
    expect(pitchName(61)).toBe('C#4');
    expect(pitchName(36)).toBe('C2');

    await board();
    // The board opens at C2 across five octaves, so every C from C2 to C6 is on
    // it — and each is marked as the landmark.
    for (const name of ['C2', 'C3', 'C4', 'C5', 'C6']) {
      const label = screen.getByText(name);
      expect(label).toHaveAttribute('data-landmark', 'true');
    }
  });
});

/**
 * ⛔⛔ **THE BOARD ONLY EXISTS WHERE IT WOULD SOUND** — owner instruction,
 * 2026-09-15: *"you shouldn't be able to see the virtual keyboard unless you
 * have an instrument there for the clip, and you shouldn't be able to pitch bend
 * without having a pitch modulation enabled instrument there in the clip."*
 *
 * ⚠ **Two different absences, and they are separate tests** because they have
 * separate causes: no instrument removes the whole shell, and an instrument that
 * cannot be pitch-modulated removes only the rack.
 */
describe('⛔ the board is absent where it would sound nothing', () => {
  it('no instrument on the track — NOTHING, not even the toggle', async () => {
    // ⛔ **Not a disabled board and not an empty one.** ▶ The toggle exists so a
    // producer who closed the board can reopen it; on an audio track there is
    // nothing to open, and a control that reveals an empty thing is worse than
    // no control at all.
    onTrack.current = null;
    render(<Keyboard />);
    // ⚠ Waited on rather than asserted at once, or this passes on the instant
    // before the read has come back — which is every render, instrument or not.
    await waitFor(() => {
      expect(usePreferences.getState().loaded).toBe(true);
    });
    expect(screen.queryByTestId('keyboard-shell')).not.toBeInTheDocument();
    expect(screen.queryByTestId('keys-toggle')).not.toBeInTheDocument();
    expect(screen.queryByTestId('virtual-keyboard')).not.toBeInTheDocument();
  });

  it('⚠ the negative control — an instrument IS on the track, and it draws', async () => {
    // ⛔ Without this the case above passes on a keyboard that never draws for
    // anybody, which is trap 15: an absence that cannot tell the two apart looks
    // exactly like the rule being kept.
    onTrack.current = armed();
    await board();
    expect(screen.getByTestId('virtual-keyboard')).toBeInTheDocument();
  });

  it('⛔ no pitch bend without an instrument that can be pitch-modulated', async () => {
    // ⛔⛔ **The second half of the 2026-09-15 instruction.** `macro_pitch` is the
    // only path from a gesture to a bend in this product — there is no separate
    // wheel — so removing the rack removes the bend. ▶ The board itself stays,
    // because the instrument is real and its keys still sound.
    onTrack.current = armed(false);
    await board();
    expect(screen.getByTestId('virtual-keyboard')).toBeInTheDocument();
    expect(screen.queryByTestId('macro-row')).not.toBeInTheDocument();
  });

  it('⚠ the negative control — a pitch-modulatable instrument DOES get the bend', async () => {
    onTrack.current = armed(true);
    await board();
    expect(screen.getByTestId('macro-row')).toBeInTheDocument();
  });
});

/**
 * ⛔⛔ **THE TYPING BED YIELDS TO A SHORTCUT** — CRA7.
 *
 * ▶ `B`, `V`, `P`, `F`, `G` and `Shift`+`V`/`C`/`D` are notes on the typing bed
 * AND chords in the shortcut table, and both listen on the window. Which one
 * won depended on which registered first: with the dispatcher first, the key
 * did BOTH (the tool changed and a note sounded); with the board first, it
 * `preventDefault`ed and the dispatcher's own `defaultPrevented` guard stood
 * down, so the chord died whenever the keyboard was open.
 *
 * ⚠ **The stand-in dispatcher follows the real one's rule** — `actionFor`, then
 * stand down on `defaultPrevented` — so each order is asserted as it happens in
 * the app.
 */
describe('⛔ CRA7 — a letter that is a shortcut is the shortcut’s', () => {
  const ran: string[] = [];
  const stoodDown: string[] = [];
  const dispatcher = (event: KeyboardEvent): void => {
    const action = actionFor(event);
    if (action === undefined) return;
    if (event.defaultPrevented) {
      stoodDown.push(action);
      return;
    }
    event.preventDefault();
    ran.push(action);
  };

  beforeEach(() => {
    ran.length = 0;
    stoodDown.length = 0;
    vi.mocked(callBackend).mockClear();
  });

  afterEach(() => {
    window.removeEventListener('keydown', dispatcher);
  });

  /** Every note the board asked to sound. */
  const played = (): unknown[] =>
    vi.mocked(callBackend).mock.calls.filter(([command]) => command === 'note_play');

  it('⛔ with the dispatcher FIRST, the key does not also play a note', async () => {
    window.addEventListener('keydown', dispatcher);
    await board();
    fireEvent.keyDown(document.body, { key: 'f', code: 'KeyF' });
    expect(ran).toEqual(['editor.fold']);
    expect(played()).toEqual([]);
  });

  it('⛔ with the board FIRST, the shortcut still runs', async () => {
    await board();
    window.addEventListener('keydown', dispatcher);
    fireEvent.keyDown(document.body, { key: 'f', code: 'KeyF' });
    expect(stoodDown).toEqual([]);
    expect(ran).toEqual(['editor.fold']);
    expect(played()).toEqual([]);
  });

  it('⛔ and a Shift chord is the chord’s too', async () => {
    await board();
    window.addEventListener('keydown', dispatcher);
    fireEvent.keyDown(document.body, { key: 'V', code: 'KeyV', shiftKey: true });
    expect(ran).toEqual(['editor.velocityLane']);
    expect(played()).toEqual([]);
  });

  it('⚠ the negative control — a letter that is NOT a shortcut still plays', async () => {
    await board();
    window.addEventListener('keydown', dispatcher);
    fireEvent.keyDown(document.body, { key: 'a', code: 'KeyA' });
    expect(ran).toEqual([]);
    expect(played()).toHaveLength(1);
  });
});

/**
 * ⛔⛔ **THE RACK'S ROOM, ECHO, HEAT AND PITCH MOD ARE THE STRIP'S** (owner,
 * 2026-10-10: *"don't i have this below my piano rolls … for my different
 * tracks?"*).
 *
 * ▶ They were the instrument's four macro parameters, while the mixer strip
 * carried a Room, an Echo, a Heat and a Pitch Mod of its own: two reverbs under
 * one name on every instrument track. Like Gain and Pan (IB4 below), the four
 * are now a VIEW over the strip — one value, drawn in the rack and on the strip,
 * moved from either. ⚠ SA3's rule (a turn goes through the door that coalesces
 * and absorbs) still holds: the strip's door is `setStripFx`, which does both.
 */
describe('⛔ the rack’s four effect knobs are the mixer strip’s', () => {
  const FX = {
    eqLowDb: 0,
    eqMidDb: 0,
    eqHighDb: 0,
    room: 0.25,
    echo: 0.5,
    heat: 0,
    pitchMod: 0.1,
  };

  afterEach(() => {
    useMixer.setState({ strips: [] });
  });

  it('⛔ draws the strip’s own effect values', () => {
    useMixer.setState({
      strips: [{ trackId: 'track-1', gainDb: 0, pan: 0, fx: FX } as unknown as ChannelStrip],
    });
    render(<MacroRow armed={armed()} />);
    expect(screen.getByTestId('macro-room')).toHaveAttribute('aria-valuenow', '0.25');
    expect(screen.getByTestId('macro-echo')).toHaveAttribute('aria-valuetext', '50%');
    expect(screen.getByTestId('macro-pitchMod')).toHaveAttribute('aria-valuenow', '0.1');
  });

  it('⛔ a turn on the rack moves the strip — `mixer_set_fx`, never the instrument', async () => {
    const user = userEvent.setup();
    vi.mocked(setDeviceParam).mockClear();
    vi.mocked(callBackendResult).mockClear();
    useMixer.setState({
      strips: [{ trackId: 'track-1', gainDb: 0, pan: 0, fx: FX } as unknown as ChannelStrip],
    });
    render(<MacroRow armed={armed()} />);
    const knob = screen.getByTestId('macro-room');
    knob.focus();
    await user.keyboard('{ArrowUp}');
    // ⚠ `callBackendResult`: the strip's door is `commitSeam`, which asks for
    // the answer's error as well as its value.
    await waitFor(() => {
      expect(callBackendResult).toHaveBeenCalledWith(
        'mixer_set_fx',
        expect.objectContaining({ track: 'track-1', field: 'room' }),
      );
    });
    expect(setDeviceParam).not.toHaveBeenCalled();
  });
});

/**
 * ⛔⛔ **GAIN AND PAN ARE THE STRIP'S, READ LIVE** — IB4.
 *
 * ▶ The two knobs drew from the `armed` snapshot, which was read once when the
 * track was selected and never again. Moving the fader — or these knobs — left
 * them where they were; the header says they are a VIEW over the mixer strip,
 * and a view that does not follow what it views is a second opinion.
 */
describe('⛔ IB4 — the rack’s Gain and Pan follow the mixer strip', () => {
  afterEach(() => {
    useMixer.setState({ strips: [] });
  });

  it('⛔ draws the STRIP’s gain and pan, not the snapshot’s', () => {
    useMixer.setState({
      strips: [{ trackId: 'track-1', gainDb: -6, pan: 0.5 } as unknown as ChannelStrip],
    });
    render(<MacroRow armed={armed()} />);
    expect(screen.getByTestId('macro-gain')).toHaveAttribute('aria-valuenow', '-6');
    expect(screen.getByTestId('macro-pan')).toHaveAttribute('aria-valuenow', '0.5');
  });

  it('⛔ and moves when the strip moves', () => {
    useMixer.setState({
      strips: [{ trackId: 'track-1', gainDb: -6, pan: 0 } as unknown as ChannelStrip],
    });
    render(<MacroRow armed={armed()} />);
    act(() => {
      useMixer.setState({
        strips: [{ trackId: 'track-1', gainDb: -12, pan: 0 } as unknown as ChannelStrip],
      });
    });
    expect(screen.getByTestId('macro-gain')).toHaveAttribute('aria-valuenow', '-12');
  });

  /**
   * ⛔ **CRB6, on the rack's pan too.** It is the mixer strip's pan, so it types
   * the way the strip does: the editor opens on `50` for R50, not on `0.5`, and a
   * typed `50` is R50 rather than the far right.
   */
  it('⛔ types the pan in the percentage it reads in', () => {
    useMixer.setState({
      strips: [{ trackId: 'track-1', gainDb: 0, pan: 0.5 } as unknown as ChannelStrip],
    });
    render(<MacroRow armed={armed()} />);
    fireEvent.contextMenu(screen.getByTestId('macro-pan'));
    expect(screen.getByRole('textbox')).toHaveValue('50');
  });
});

describe('the sound rack', () => {
  it('is not drawn at all when the instrument cannot be pitch-modulated', () => {
    // ⛔⛔ **THE OWNER'S INSTRUCTION OF 2026-09-02**, and it supersedes
    // TASK-195 § 4's `noPitchMod` wording. Not disabled, not explained — absent.
    render(<MacroRow armed={armed(false)} />);
    expect(screen.queryByTestId('macro-row')).not.toBeInTheDocument();
  });

  it('is not drawn when the track has no instrument at all', () => {
    render(<MacroRow armed={null} />);
    expect(screen.queryByTestId('macro-row')).not.toBeInTheDocument();
  });

  it('draws six controls when the instrument has pitch modulation', () => {
    // ⛔ All six from the track's own strip since 2026-10-10: its Room, Echo,
    // Heat and Pitch Mod, then its Gain and Pan. TASK-195 § 4: *"the knob rack
    // above the keyboard carries the same six controls"*.
    render(<MacroRow armed={armed()} />);
    expect(screen.getByTestId('macro-row')).toBeInTheDocument();
    for (const id of [
      'macro-room',
      'macro-echo',
      'macro-heat',
      'macro-pitchMod',
      'macro-gain',
      'macro-pan',
    ]) {
      expect(screen.getByTestId(id)).toBeInTheDocument();
    }
  });

  it("uses the plugin's words rather than the DSP's parameter names", () => {
    // ⛔⛔ **THE WHOLE POINT OF TASK-195 § 4.** *"A DAW that calls it 'Drive'
    // while the plugin calls it 'Heat' is two names for one control."*
    //
    // ⚠ And the DSP's own names must NOT appear: `controlLabels.reverb` is still
    // "Reverb" because twenty-eight effect devices share it, and renaming that
    // to "Room" to satisfy this rack would have been wrong on every one of them.
    render(<MacroRow armed={armed()} />);
    // ⚠ **By accessible name.** `Knob` puts its label on the control's
    // `aria-label` rather than in a text node, so `getByText` would find nothing
    // and this test would fail for a reason that is not the one it is about.
    for (const word of ['Room', 'Echo', 'Heat', 'Pitch Mod', 'Gain', 'Pan']) {
      expect(screen.getByLabelText(word)).toBeInTheDocument();
    }
    expect(screen.queryByLabelText('Reverb')).not.toBeInTheDocument();
    expect(screen.queryByLabelText('Drive')).not.toBeInTheDocument();
    expect(screen.queryByLabelText('Delay')).not.toBeInTheDocument();
  });
});
