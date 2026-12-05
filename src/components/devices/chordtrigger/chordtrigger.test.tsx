/**
 * ⛔⛔ **WAVELYNE CHORD TRIGGER'S FACE** — TASK-448 (Freally Playmaker's FR-007, FR-040–FR-046):
 *
 * - the large targets, one per chord and per control key, each named — and each a press of its
 *   key through the on-screen keyboard's own door (`note_play` / `note_release`), never a second;
 * - the keys: the top row plays the chords, the arrows move between the targets, Enter plays the
 *   one focused, and the focused target is said;
 * - the scan: one switch (auto, by the dwell) or two (Next and Select), a key or a MIDI switch,
 *   learned with no time limit;
 * - the user's chords: built by notes, named, saved as the whole library on the library read (one
 *   write, once more if it moved), recalled, and played by turning the Shape to them.
 */
import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import type { ChordLibrary } from '../../../bindings/ChordLibrary';
import type { ChordTriggerView } from '../../../bindings/ChordTriggerView';
import { callBackend } from '../../../lib/backend';
import { useMixer } from '../../../state/seam';
import { setArmed } from '../../../state/transport';
import { kitPick } from '../../../test/kit';
import { violations } from '../../../test/axe';
import { panelParam } from '../../../test/devices';
import { ChordTriggerFace } from './ChordTriggerFace';
import { SCAN_DEFAULTS, useScan } from './scan';
import { POLL_MS } from './useSwitchScan';

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

vi.mock('../../../state/transport', async (original) => ({
  ...(await original<Record<string, unknown>>()),
  setArmed: vi.fn(() => Promise.resolve()),
}));

const CONTROLS = [
  'voiceLed',
  'rootPosition',
  'first',
  'second',
  'third',
  'latch',
  'letGo',
] as const;

function library(): ChordLibrary {
  return {
    slots: [null, { name: 'Wide', intervals: [0, 7, 16] }, null, null, null, null, null, null],
  };
}

function view(): ChordTriggerView {
  const pad = (root: number, key: number, quality: string, intervals: number[]) => ({
    root,
    key,
    quality,
    user: null,
    intervals,
  });
  return {
    library: library(),
    pads: [
      pad(0, 48, 'Major', [0, 4, 7]),
      pad(2, 50, 'Minor', [0, 3, 7]),
      pad(4, 52, 'Minor', [0, 3, 7]),
      pad(5, 53, 'Major', [0, 4, 7]),
      pad(7, 55, 'Major', [0, 4, 7]),
      pad(9, 57, 'Minor', [0, 3, 7]),
      pad(11, 59, 'Diminished', [0, 3, 6]),
    ],
    controls: CONTROLS.map((action, at) => ({ action, key: 96 + at })),
  };
}

const SHAPES = [
  ...Array.from({ length: 27 }, (_, at) => `Shape ${String(at)}`),
  ...Array.from({ length: 8 }, (_, at) => `User ${String(at + 1)}`),
];
const PARAMS = [
  panelParam('map', 1, ['Chromatic', 'Major Key', 'Minor Key']),
  panelParam('root', 0),
  panelParam('shape', 0, SHAPES),
];

let answers: Record<string, unknown> = {};

function arm(armed: boolean) {
  useMixer.setState({ strips: [{ trackId: 't1', armed }] as never });
}

beforeEach(() => {
  answers = {
    chord_trigger_view: view(),
    chord_trigger_library_set: { seam: undefined, panel: null },
    note_play: true,
    note_release: true,
  };
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(answers[command] as never),
  );
  arm(true);
});

afterEach(() => {
  vi.clearAllMocks();
  vi.useRealTimers();
  useScan.setState(SCAN_DEFAULTS);
  useMixer.setState({ strips: [] });
  delete document.documentElement.dataset.theme;
});

async function settle() {
  await act(async () => {
    for (let turn = 0; turn < 6; turn += 1) await Promise.resolve();
  });
}

async function shown(onParam = vi.fn()) {
  render(<ChordTriggerFace track="t1" device="d1" params={PARAMS} onParam={onParam} />);
  await settle();
  return onParam;
}

/** The notes sent through the keyboard's door, in order: `+48` down, `-48` up. */
function door(): number[] {
  return vi
    .mocked(callBackend)
    .mock.calls.filter(([command]) => command === 'note_play' || command === 'note_release')
    .map(([command, args]) => {
      const note = (args as { note: number }).note;
      return command === 'note_play' ? note : -note;
    });
}

const pad = (name: string) => screen.getByRole('button', { name });
const play = () => screen.getByTestId('chord-trigger-play');

describe('Wavelyne Chord Trigger’s pads', () => {
  it('⛔ draws one large target per chord and per control key, each named', async () => {
    await shown();
    for (const name of [
      'C Major',
      'D Minor',
      'E Minor',
      'F Major',
      'G Major',
      'A Minor',
      'B Diminished',
    ]) {
      expect(pad(name)).toBeTruthy();
    }
    for (const name of [
      'Voice-led',
      'Root position',
      '1st inversion',
      '2nd inversion',
      '3rd inversion',
      'Latch on or off',
      'Let go of everything',
    ]) {
      expect(pad(name)).toBeTruthy();
    }
    expect(pad('D Minor').getAttribute('aria-keyshortcuts')).toBe('2');
    expect(
      screen
        .getAllByRole('button')
        .filter((one) => one.classList.contains('wavelyne-chordtrigger-pad')),
    ).toHaveLength(14);
  });

  it('⛔ a pad plays its key through the keyboard’s own door, on the press and the release', async () => {
    await shown();
    fireEvent.pointerDown(pad('D Minor'), { button: 0, pointerId: 1 });
    expect(callBackend).toHaveBeenCalledWith('note_play', { note: 50, velocity: 100 });
    expect(door()).toEqual([50]);
    expect(pad('D Minor').dataset.held, 'a sounding pad looks sounding').toBe('true');
    fireEvent.pointerUp(pad('D Minor'), { button: 0, pointerId: 1 });
    expect(door()).toEqual([50, -50]);
    expect(pad('D Minor').dataset.held, 'a released pad still looked held').toBeUndefined();
    // ⚠ The click a press makes is not a second chord.
    fireEvent.click(pad('D Minor'));
    expect(door()).toEqual([50, -50]);
    expect(screen.getByTestId('chord-trigger-playing').textContent).toBe('D Minor');
    // ⚠ A click no pointer made — a screen reader's — is a tap.
    fireEvent.click(pad('Let go of everything'));
    expect(door()).toEqual([50, -50, 102, -102]);
  });

  it('⛔ with the track not armed every pad is disabled, says why, and the arm is offered', async () => {
    arm(false);
    await shown();
    expect((pad('C Major') as HTMLButtonElement).disabled).toBe(true);
    expect(pad('C Major').dataset.tip).toContain('Arm this track');
    expect(screen.getByTestId('chord-trigger-not-armed')).toBeTruthy();
    fireEvent.pointerDown(pad('C Major'), { button: 0, pointerId: 1 });
    expect(door(), 'a disabled pad played').toEqual([]);
    fireEvent.click(screen.getByTestId('chord-trigger-arm'));
    expect(setArmed).toHaveBeenCalledWith('t1', true);
  });

  it('⛔ a pad no key of the zone plays is disabled and says so', async () => {
    const narrow = view();
    narrow.pads[0] = { ...narrow.pads[0]!, key: null };
    narrow.pads[3] = { ...narrow.pads[3]!, key: null };
    answers.chord_trigger_view = narrow;
    await shown();
    expect((pad('F Major') as HTMLButtonElement).disabled).toBe(true);
    expect(pad('F Major').dataset.tip).toContain('no key of the chord zone');
    // ⚠ The tab stop is never on a pad that cannot be pressed, so Tab still reaches the pads.
    expect(pad('C Major').tabIndex).toBe(-1);
    expect(pad('D Minor').tabIndex).toBe(0);
  });
});

describe('Wavelyne Chord Trigger’s keys', () => {
  it('⛔ the top row plays the chords: 2 down plays D minor, up lets it go', async () => {
    await shown();
    fireEvent.keyDown(play(), { key: '2', code: 'Digit2' });
    fireEvent.keyDown(play(), { key: '2', code: 'Digit2', repeat: true });
    fireEvent.keyUp(play(), { key: '2', code: 'Digit2' });
    expect(door()).toEqual([50, -50]);
    fireEvent.keyDown(play(), { key: '9', code: 'Digit9' });
    expect(door(), 'a key with no pad played').toEqual([50, -50]);
  });

  it('⛔ the arrows move between the targets, and the focused one is said', async () => {
    await shown();
    act(() => {
      pad('C Major').focus();
    });
    fireEvent.keyDown(pad('C Major'), { key: 'ArrowRight' });
    expect(document.activeElement).toBe(pad('D Minor'));
    expect(screen.getByTestId('chord-trigger-said').textContent).toBe('D Minor');
    expect(pad('D Minor').tabIndex, 'the roving tab stop').toBe(0);
    expect(pad('C Major').tabIndex).toBe(-1);
    fireEvent.keyDown(pad('D Minor'), { key: 'End' });
    expect(document.activeElement).toBe(pad('Let go of everything'));
    fireEvent.keyDown(pad('Let go of everything'), { key: 'ArrowRight' });
    expect(document.activeElement, 'the arrows wrap').toBe(pad('C Major'));
    expect(screen.getByRole('status', { name: '' }).textContent).toBe('C Major');
  });

  it('⛔ Enter plays the focused pad and lets go on its release', async () => {
    await shown();
    act(() => {
      pad('G Major').focus();
    });
    fireEvent.keyDown(pad('G Major'), { key: 'Enter' });
    fireEvent.keyUp(pad('G Major'), { key: 'Enter' });
    expect(door()).toEqual([55, -55]);
  });
});

describe('Wavelyne Chord Trigger’s scan', () => {
  it('⛔ one switch: the highlight moves on every dwell, and the switch plays what is lit', async () => {
    vi.useFakeTimers();
    await shown();
    kitPick('chord-trigger-scan-mode', 'one');
    const chords = screen.getByRole('group', { name: 'Chords' });
    expect(chords.dataset.scan).toBe('on');
    expect(screen.getByTestId('chord-trigger-said').textContent).toBe('Scanning: Chords');
    act(() => {
      vi.advanceTimersByTime(1500);
    });
    expect(screen.getByRole('group', { name: 'Control keys' }).dataset.scan).toBe('on');
    act(() => {
      vi.advanceTimersByTime(1500 * 5);
    });
    expect(chords.dataset.scan, 'the scan did not wrap to the chords').toBe('on');
    fireEvent.keyDown(play(), { key: ' ', code: 'Space' });
    fireEvent.keyUp(play(), { key: ' ', code: 'Space' });
    expect(pad('C Major').dataset.scan).toBe('on');
    fireEvent.keyDown(play(), { key: ' ', code: 'Space' });
    expect(door()).toEqual([48]);
    fireEvent.keyUp(play(), { key: ' ', code: 'Space' });
    expect(door()).toEqual([48, -48]);
    act(() => {
      vi.advanceTimersByTime(1500);
    });
    expect(pad('D Minor').dataset.scan).toBe('on');
  });

  it('⛔ two switches: Next moves on, Select selects, and nothing moves by itself', async () => {
    vi.useFakeTimers();
    await shown();
    kitPick('chord-trigger-scan-mode', 'two');
    fireEvent.keyDown(play(), { key: ' ', code: 'Space' });
    expect(screen.getByRole('group', { name: 'Control keys' }).dataset.scan).toBe('on');
    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    expect(screen.getByRole('group', { name: 'Control keys' }).dataset.scan).toBe('on');
    fireEvent.keyDown(play(), { key: 'Enter', code: 'Enter' });
    expect(pad('Voice-led').dataset.scan).toBe('on');
    fireEvent.keyDown(play(), { key: 'Enter', code: 'Enter' });
    fireEvent.keyUp(play(), { key: 'Enter', code: 'Enter' });
    expect(door()).toEqual([96, -96]);
  });

  it('⛔ reaches the library too: a slot, a note and an action are each in the scan', async () => {
    vi.useFakeTimers();
    await shown();
    kitPick('chord-trigger-scan-mode', 'two');
    const next = () => {
      fireEvent.keyDown(play(), { key: ' ', code: 'Space' });
    };
    const select = () => {
      fireEvent.keyDown(play(), { key: 'Enter', code: 'Enter' });
    };
    next();
    next();
    expect(screen.getByRole('group', { name: 'Slots' }).dataset.scan).toBe('on');
    select();
    next();
    select();
    expect(screen.getByTestId('chord-trigger-slot-2').getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByTestId<HTMLInputElement>('chord-trigger-name').value).toBe('Wide');
  });

  it('⛔ a MIDI switch is heard through the port’s own switches', async () => {
    vi.useFakeTimers();
    const readings = [
      { count: 0, last: null, switches: [{ presses: 0, down: false }] },
      { count: 1, last: { kind: 'cc', number: 85 }, switches: [{ presses: 1, down: false }] },
    ];
    vi.mocked(callBackend).mockImplementation((command: string) => {
      if (command === 'scan_switches')
        return Promise.resolve((readings.shift() ?? readings.at(-1)) as never);
      return Promise.resolve(answers[command] as never);
    });
    useScan.setState({ single: { kind: 'cc', number: 85 }, dwell: 5 });
    await shown();
    kitPick('chord-trigger-scan-mode', 'one');
    await act(async () => {
      vi.advanceTimersByTime(POLL_MS);
      await Promise.resolve();
      await Promise.resolve();
      vi.advanceTimersByTime(POLL_MS);
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(callBackend).toHaveBeenCalledWith('scan_switches', {
      switches: [{ kind: 'cc', number: 85 }],
    });
    expect(pad('C Major').dataset.scan, 'the controller did not select').toBe('on');
  });

  it('⛔ Learn takes the next key pressed, Escape gives up, and no clock runs out on it', async () => {
    vi.useFakeTimers();
    await shown();
    kitPick('chord-trigger-scan-mode', 'one');
    const learn = screen.getByTestId('chord-trigger-learn-single');
    fireEvent.click(learn);
    expect(learn.getAttribute('aria-pressed')).toBe('true');
    act(() => {
      vi.advanceTimersByTime(60_000);
    });
    expect(screen.getByTestId('chord-trigger-learning')).toBeTruthy();
    fireEvent.keyDown(learn, { key: 'Escape', code: 'Escape' });
    expect(learn.getAttribute('aria-pressed')).toBe('false');
    expect(useScan.getState().single).toEqual({ kind: 'key', code: 'Space' });
    fireEvent.click(learn);
    fireEvent.keyDown(learn, { key: 'j', code: 'KeyJ' });
    expect(useScan.getState().single).toEqual({ kind: 'key', code: 'KeyJ' });
    expect(screen.getByTestId('chord-trigger-switch-single').textContent).toBe('Key J');
  });

  it('⛔ Learn hears a MIDI switch', async () => {
    vi.useFakeTimers();
    const readings = [
      { count: 4, last: { kind: 'note', number: 60 }, switches: [] },
      { count: 5, last: { kind: 'note', number: 103 }, switches: [] },
    ];
    vi.mocked(callBackend).mockImplementation((command: string) => {
      if (command === 'scan_switches')
        return Promise.resolve((readings.shift() ?? readings.at(-1)) as never);
      return Promise.resolve(answers[command] as never);
    });
    await shown();
    kitPick('chord-trigger-scan-mode', 'one');
    fireEvent.click(screen.getByTestId('chord-trigger-learn-single'));
    await act(async () => {
      vi.advanceTimersByTime(POLL_MS);
      await Promise.resolve();
      await Promise.resolve();
      vi.advanceTimersByTime(POLL_MS);
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(useScan.getState().single).toEqual({ kind: 'note', number: 103 });
    expect(screen.getByTestId('chord-trigger-switch-single').textContent).toBe('MIDI note G7');
  });

  it('⛔ Larger targets: the face says so for its stylesheet', async () => {
    await shown();
    fireEvent.click(screen.getByTestId('chord-trigger-large'));
    expect(screen.getByTestId('chord-trigger-face-d1').dataset.large).toBe('true');
  });
});

/** The libraries `chord_trigger_library_set` was sent, in order. */
function sent(): { basedOn: ChordLibrary; library: ChordLibrary }[] {
  return vi
    .mocked(callBackend)
    .mock.calls.filter(([command]) => command === 'chord_trigger_library_set')
    .map(([, args]) => args as { basedOn: ChordLibrary; library: ChordLibrary });
}

describe('Wavelyne Chord Trigger’s user chords', () => {
  it('⛔ a chord built by notes, named and saved is the whole library, written on the one read', async () => {
    await shown();
    fireEvent.click(screen.getByTestId('chord-trigger-slot-3'));
    for (const note of [10, 0, 5])
      fireEvent.click(screen.getByTestId(`chord-trigger-note-${String(note)}`));
    expect(screen.getByTestId('chord-trigger-count').textContent).toBe('Notes: 3 of 6');
    fireEvent.change(screen.getByTestId('chord-trigger-name'), { target: { value: ' Quartal ' } });
    fireEvent.click(screen.getByTestId('chord-trigger-save'));
    await settle();
    const [write] = sent();
    expect(write?.basedOn).toEqual(library());
    expect(write?.library.slots[2]).toEqual({ name: 'Quartal', intervals: [0, 5, 10] });
    expect(write?.library.slots[1]).toEqual({ name: 'Wide', intervals: [0, 7, 16] });
    expect(sent()).toHaveLength(1);
    const reads = vi
      .mocked(callBackend)
      .mock.calls.filter(([command]) => command === 'chord_trigger_view');
    expect(reads.length, 'the library was not read back').toBeGreaterThanOrEqual(2);
  });

  it('⛔ six notes at most: a seventh cannot be pressed, and says why', async () => {
    await shown();
    for (const note of [0, 2, 4, 5, 7, 9])
      fireEvent.click(screen.getByTestId(`chord-trigger-note-${String(note)}`));
    const seventh = screen.getByTestId<HTMLButtonElement>('chord-trigger-note-11');
    expect(seventh.disabled).toBe(true);
    expect(seventh.dataset.tip).toContain('six notes');
    expect(screen.getByTestId<HTMLButtonElement>('chord-trigger-note-9').disabled).toBe(false);
  });

  it('⛔ recall: a slot chosen loads its chord, and Play turns the Shape to it', async () => {
    const onParam = await shown();
    expect(
      screen.getByTestId<HTMLButtonElement>('chord-trigger-use').disabled,
      'an empty slot',
    ).toBe(true);
    fireEvent.click(screen.getByTestId('chord-trigger-slot-2'));
    expect(screen.getByTestId<HTMLInputElement>('chord-trigger-name').value).toBe('Wide');
    for (const note of [0, 7, 16]) {
      expect(
        screen.getByTestId(`chord-trigger-note-${String(note)}`).getAttribute('aria-pressed'),
      ).toBe('true');
    }
    expect(screen.getByTestId('chord-trigger-note-4').getAttribute('aria-pressed')).toBe('false');
    expect(
      screen.getByTestId<HTMLButtonElement>('chord-trigger-save').disabled,
      'nothing changed',
    ).toBe(true);
    fireEvent.click(screen.getByTestId('chord-trigger-use'));
    expect(onParam).toHaveBeenCalledWith(2, 28);
    fireEvent.click(screen.getByTestId('chord-trigger-clear'));
    await settle();
    expect(sent()[0]?.library.slots[1]).toBeNull();
  });

  it('⛔ a save the device answers "moved" goes once more on the library it holds, quietly', async () => {
    await shown();
    const theirs = library();
    theirs.slots[5] = { name: 'Theirs', intervals: [0, 2] };
    let first = true;
    vi.mocked(callBackend).mockImplementation((command: string) => {
      if (command === 'chord_trigger_view') {
        return Promise.resolve({ ...view(), library: first ? library() : theirs } as never);
      }
      if (command === 'chord_trigger_library_set') {
        if (first) {
          first = false;
          return Promise.resolve({ moved: true } as never);
        }
        return Promise.resolve({ seam: undefined, panel: null } as never);
      }
      return Promise.resolve(answers[command] as never);
    });
    fireEvent.click(screen.getByTestId('chord-trigger-note-0'));
    fireEvent.click(screen.getByTestId('chord-trigger-save'));
    await settle();
    const writes = sent();
    expect(writes).toHaveLength(2);
    expect(writes[1]?.basedOn).toEqual(theirs);
    expect(writes[1]?.library.slots[5]).toEqual(theirs.slots[5]);
    expect(writes[1]?.library.slots[0]).toEqual({ name: '', intervals: [0] });
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('⛔ a save refused is said', async () => {
    answers.chord_trigger_library_set = undefined;
    await shown();
    fireEvent.click(screen.getByTestId('chord-trigger-note-0'));
    fireEvent.click(screen.getByTestId('chord-trigger-save'));
    await settle();
    expect(
      screen.getByText('That library was not saved: the device would not read it.'),
    ).toBeTruthy();
  });
});

describe.each(['dark', 'light'] as const)(
  '⛔ axe over Chord Trigger’s face — %s theme',
  (theme) => {
    it('finds nothing, armed and not, scanning and learning', async () => {
      document.documentElement.dataset.theme = theme;
      await shown();
      expect(await violations()).toEqual([]);
      kitPick('chord-trigger-scan-mode', 'two');
      fireEvent.click(screen.getByTestId('chord-trigger-learn-select'));
      expect(await violations()).toEqual([]);
      arm(false);
      await settle();
      expect(await violations()).toEqual([]);
      // ⚠ A heavy check (axe over a whole face, three times): its own time limit, as b5eecd4a
      // gave the M13 faces' second axe check (lost in the 2026-11-26 recovery), so a machine busy
      // with a CI run beside it does not fail it on the default 5 s.
    }, 30_000);
  },
);
