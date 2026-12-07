/**
 * ⛔⛔ **AN INSTRUMENT YOU HAVE JUST LOADED IS PLAYABLE.**
 *
 * ▶ Owner report, 2026-09-06: *"i cannot get the virtual keyboard to show with
 * the midi instruments and neither do the pitch modulation keys when i load
 * one."*
 *
 * ## ⛔ Two controls, one shape of mistake
 *
 * Both existed, both worked, and both were behind a state a producer who has
 * *just loaded an instrument* has not reached:
 *
 * | Control | Was gated on | Which means |
 * |---|---|---|
 * | the keyboard | being inside the **piano-roll branch** | a clip must be OPEN |
 * | the macro row | `armed_instrument_panel` answering | the track must be **record-armed** |
 *
 * ⚠ **Neither gate was wrong about what it wanted** — a keyboard belongs to the
 * editor and the macro row belongs to the instrument being played. They were
 * wrong about *when those things are true*. Playing an instrument is how a
 * producer decides whether they want a clip at all, and arming means *"record
 * onto this"*, not *"I am playing this"*.
 *
 * ⚠ **The 2026-08-29 instruction is intact**: *"it should be attached to the
 * piano roll, so if the piano roll leaves, or gets detached, then so should the
 * midi keyboard."* The keyboard is still inside the editor region and still
 * unmounts with it — it is in **both** of the region's faces now rather than
 * one.
 */

import { render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { callBackendResult } from '../../lib/backend';
import { useMixer } from '../../state/mixer';
import { Editor } from './Editor';

vi.mock('../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: null })),
}));

vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}));

const backend = vi.mocked(callBackendResult);

/** One control, in the shape `PanelParam` really has. */
const param = (id: string, name: string) => ({
  id,
  name,
  labelKey: `controls.${id}`,
  unit: 'percent',
  min: 0,
  max: 1,
  default: 0,
  taper: 'linear',
  decimals: 0,
  choices: [],
  value: 0.5,
  readout: '50%',
});

/**
 * An instrument whose pitch can be modulated, as the backend answers it.
 *
 * ⚠ **`panel.params`, which is what `MacroRow` actually reads** — the first
 * version of this fixture invented a `controls` array and the row drew nothing
 * from it. A fixture that does not match the wire proves nothing about the wire.
 */
const PITCHABLE = {
  track: 'track-1',
  device: 'dev-1',
  pitchMod: true,
  gainDb: 0,
  pan: 0,
  panel: {
    id: 'dev-1',
    typeId: 'modelled_synth',
    name: 'Cello',
    params: [param('macro_reverb', 'Reverb'), param('macro_pitch', 'Pitch Mod')],
  },
} as never;

describe('⛔ an instrument you have just loaded', () => {
  beforeEach(() => {
    backend.mockReset();
    backend.mockResolvedValue({ value: null });
    useMixer.setState({ selected: 'track-1' });
  });

  it('⛔⛔ shows the virtual keyboard with NO clip open', async () => {
    // ⛔ **The owner's gesture**: put an instrument on a track, and play it.
    // There is no clip — playing it is how you decide whether you want one.
    //
    // ⚠ **THE FIXTURE USED TO CONTRADICT THE TITLE.** This file is called *"an
    // instrument you have just loaded"* and its `beforeEach` answered
    // `armed_instrument_panel` with `null` — **no instrument loaded at all**. It
    // passed because the keyboard did not ask. ▶ The owner's 2026-09-15 rule —
    // *"you shouldn't be able to see the virtual keyboard unless you have an
    // instrument there for the clip"* — made it fail, which is the gate doing
    // exactly what it is for: the premise is now set up.
    backend.mockImplementation((command: string) =>
      Promise.resolve({ value: command === 'armed_instrument_panel' ? PITCHABLE : null }),
    );
    render(<Editor />);

    expect(await screen.findByTestId('editor-empty')).toBeTruthy();
    await waitFor(() => {
      expect(screen.getByTestId('virtual-keyboard')).toBeTruthy();
    });
  });

  it('⛔⛔ and shows NO keyboard on a track with no instrument', async () => {
    // ⛔ **Owner, 2026-09-15**, and the other half of the rule above. ▶ On an
    // audio track a key press reaches nothing, and a keyboard that sounds
    // nothing is a control that answers every gesture with silence.
    //
    // ⚠ **This is the negative control the case above needs.** Without it, that
    // one passes on a keyboard that is always drawn — which is precisely the
    // state this file was in before today.
    backend.mockResolvedValue({ value: null });
    render(<Editor />);

    expect(await screen.findByTestId('editor-empty')).toBeTruthy();
    await waitFor(() => {
      const ask = backend.mock.calls.find(([command]) => command === 'armed_instrument_panel');
      expect(ask, 'the shell never asked what was on the track').toBeDefined();
    });
    expect(screen.queryByTestId('virtual-keyboard')).toBeNull();
    expect(screen.queryByTestId('keys-toggle')).toBeNull();
  });

  it('⛔ asks for the SELECTED track, not only the armed one', async () => {
    // ⛔ **Arming means "record onto this".** A producer auditioning an
    // instrument has selected a track and armed nothing, and that was the whole
    // of *"neither do the pitch modulation keys when i load one"*.
    render(<Editor />);

    await waitFor(() => {
      const ask = backend.mock.calls.find(([command]) => command === 'armed_instrument_panel');
      expect(ask).toBeDefined();
      expect((ask?.[1] as { selected: string | null }).selected).toBe('track-1');
    });
  });

  it('draws the pitch-modulation knobs once the backend answers', async () => {
    backend.mockImplementation((command: string) =>
      Promise.resolve({ value: command === 'armed_instrument_panel' ? PITCHABLE : null }),
    );

    render(<Editor />);

    await waitFor(() => {
      expect(screen.getByTestId('macro-row')).toBeTruthy();
    });
  });

  it('⚠ still draws no knobs for an instrument whose pitch cannot be modulated', async () => {
    // ⛔ The owner's 2026-09-02 rule, unchanged: a control that can only ever do
    // nothing is worse than no control. 157 of the factory 248 have no pitch
    // modulation.
    backend.mockImplementation((command: string) =>
      Promise.resolve({
        value:
          command === 'armed_instrument_panel'
            ? { ...(PITCHABLE as object), pitchMod: false }
            : null,
      }),
    );

    render(<Editor />);

    await waitFor(() => {
      expect(screen.getByTestId('editor-empty')).toBeTruthy();
    });
    expect(screen.queryByTestId('macro-row')).toBeNull();
  });
});
