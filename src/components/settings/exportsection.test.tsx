/**
 * TASK-097A — Settings ▸ Export, and the two progress numbers.
 *
 * ⛔⛔ **THE GATE THIS FILE EXISTS FOR IS THE ONE ABOUT THE LISTS.** TASK-097A
 * says the rates are *"the same list `wavelyne-audio::device::PREFERRED_RATES`
 * already names, **from that one place** rather than typed a second time
 * here."* A picker with its own copy will offer a rate the engine refuses —
 * and the failure arrives at the **end of a bounce** rather than in the menu.
 *
 * ⚠ **The Rust half owns the VALUES** — that `options()` really is
 * `PREFERRED_RATES`, that a stored rate the engine will not open is replaced.
 * This half owns what the screen does with them.
 */

import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { ExportSection } from './ExportSection';
import type { Bouncing } from '../../bindings/Bouncing';
import type { Options } from '../../bindings/Options';
import {
  overallFraction,
  fileFraction,
  resetExportForTest,
  useExportOptions,
} from '../../state/exporting';
import { DEFAULTS, usePreferences, type Preferences } from '../../state/preferences';
import { applySettings, draftOf, useSettingsDraft } from '../../state/settingsDraft';

/**
 * ⚠ What the panel would write: its staged export settings, else those in effect. A change is
 * staged and written by Apply (the owner, 2026-11-17: Settings saves nothing until Apply or OK).
 */
const exported = (): Preferences['export'] =>
  (draftOf('pref.export')?.value as Preferences['export'] | undefined) ??
  usePreferences.getState().export;

vi.mock('../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve(undefined)),
}));

const { callBackend, callBackendResult } = await import('../../lib/backend');

/** What Rust actually answers, so the screen is driven by the real shape. */
const OPTIONS: Options = {
  formats: [
    {
      format: 'wav',
      token: 'wav',
      available: true,
      lossless: true,
      maxRate: null,
      ditherDepths: [16, 24],
    },
    {
      format: 'aiff',
      token: 'aiff',
      available: true,
      lossless: true,
      maxRate: null,
      ditherDepths: [16, 24],
    },
    // ⚠ FLAC stores integers, so 32-bit float is written at 24 — and dithered.
    {
      format: 'flac',
      token: 'flac',
      available: true,
      lossless: true,
      maxRate: null,
      ditherDepths: [16, 24, 32],
    },
    {
      format: 'ogg',
      token: 'ogg',
      available: true,
      lossless: false,
      maxRate: null,
      ditherDepths: [],
    },
    // ⚠ MPEG-1 Layer III stops at 48 kHz.
    {
      format: 'mp3',
      token: 'mp3',
      available: true,
      lossless: false,
      maxRate: 48_000,
      ditherDepths: [],
    },
  ],
  rates: [44_100, 48_000, 88_200, 96_000, 176_400, 192_000],
  depths: [16, 24, 32],
};

beforeEach(() => {
  resetExportForTest();
  vi.mocked(callBackend).mockClear();
  vi.mocked(callBackend).mockResolvedValue(undefined);
  usePreferences.setState({ export: DEFAULTS.export });
  useSettingsDraft.setState({ staged: new Map(), restorers: new Map() });
  useExportOptions.setState({ options: OPTIONS });
});

describe('the lists come from Rust, and none is typed twice', () => {
  it('⛔⛔ offers exactly the rates the engine named', () => {
    render(<ExportSection />);

    const rates = within(screen.getByTestId('export-rate'))
      .getAllByRole('option')
      .map((option) => Number((option as HTMLOptionElement).value));
    expect(rates).toEqual(OPTIONS.rates);
  });

  it('offers exactly the depths and formats the encoder named', () => {
    render(<ExportSection />);

    const depths = within(screen.getByTestId('export-depth'))
      .getAllByRole('option')
      .map((option) => Number((option as HTMLOptionElement).value));
    expect(depths).toEqual(OPTIONS.depths);

    const formats = within(screen.getByTestId('export-format'))
      .getAllByRole('option')
      .map((option) => (option as HTMLOptionElement).value);
    expect(formats).toEqual(OPTIONS.formats.map((row) => row.token));
  });

  it('asks the backend for them rather than holding a copy', () => {
    render(<ExportSection />);
    expect(vi.mocked(callBackend)).toHaveBeenCalledWith('export_options', {});
  });

  it('⛔ a format this build cannot write is DISABLED, not missing', () => {
    // ⚠ TASK-097A's own rule. A producer who cannot find a format they know
    // exists concludes the product cannot do it, and stops looking.
    useExportOptions.setState({
      options: {
        ...OPTIONS,
        formats: [
          ...OPTIONS.formats,
          {
            format: 'wav',
            token: 'aac',
            available: false,
            lossless: false,
            maxRate: null,
            ditherDepths: [],
          },
        ],
      },
    });
    render(<ExportSection />);

    const aac = within(screen.getByTestId('export-format'))
      .getAllByRole('option')
      .find((option) => (option as HTMLOptionElement).value === 'aac');
    expect(aac).toBeTruthy();
    expect(aac).toBeDisabled();
    // ⚠ **And it says why**, rather than being greyed with no explanation.
    expect(aac?.textContent).toMatch(/build/i);
  });
});

describe('⛔ dither applies only where bits are thrown away', () => {
  it('is offered at 16 and 24 bit', () => {
    usePreferences.setState({ export: { ...DEFAULTS.export, depth: 16 } });
    render(<ExportSection />);
    expect(screen.getByTestId('export-dither')).not.toBeDisabled();
  });

  it('⛔⛔ is DISABLED for a 32-bit float export', () => {
    // ⚠ Going to float discards nothing, so dither there adds noise and
    // removes nothing. A checkbox that can be ticked and does nothing is worse
    // than one that says why it cannot.
    usePreferences.setState({ export: { ...DEFAULTS.export, depth: 32 } });
    render(<ExportSection />);
    expect(screen.getByTestId('export-dither')).toBeDisabled();
  });

  it('⛔ is disabled for a lossy format at any depth', () => {
    usePreferences.setState({
      export: { ...DEFAULTS.export, format: 'mp3', depth: 16 },
    });
    render(<ExportSection />);
    expect(screen.getByTestId('export-dither')).toBeDisabled();
  });

  it('⛔⛔ is OFFERED for a FLAC asked for as float, which is written at 24 bits', () => {
    // ▶ Review item 16, 2026-09-25: the switch said "not at 32" for every
    // format, and FLAC cannot store float — it throws bits away there, and the
    // encoder was written to dither it. Rust's `ditherDepths` is the rule.
    usePreferences.setState({ export: { ...DEFAULTS.export, format: 'flac', depth: 32 } });
    render(<ExportSection />);
    expect(screen.getByTestId('export-dither')).not.toBeDisabled();
  });

  it('carries the note that it applies only when reducing depth', () => {
    render(<ExportSection />);
    expect(screen.getByTestId('export-dither-note').textContent).toBeTruthy();
  });

  it('⛔ a lossy format also disables the DEPTH picker, and says why', () => {
    usePreferences.setState({ export: { ...DEFAULTS.export, format: 'ogg' } });
    render(<ExportSection />);

    expect(screen.getByTestId('export-depth')).toBeDisabled();
    expect(screen.getByTestId('export-depth-note')).toBeTruthy();
  });
});

describe('⛔⛔ a format that cannot hold the chosen rate says what it is written at', () => {
  // ▶ Review item 7, 2026-09-25: MP3 stops at 48 kHz, and a 96 kHz MP3 export
  // rendered the whole song and then failed at the encoder. It renders at
  // 48 kHz now — and the panel says so before the bounce, not the header after.
  it('⛔ an MP3 at 96 kHz names the rate it will be written at', () => {
    usePreferences.setState({
      export: { ...DEFAULTS.export, format: 'mp3', sampleRate: 96_000 },
    });
    render(<ExportSection />);
    const note = screen.getByTestId('export-rate-note');
    expect(note.textContent).toContain('MP3');
    expect(note.textContent).toContain((48_000).toLocaleString());
  });

  it('says nothing for an MP3 at a rate it can hold', () => {
    usePreferences.setState({
      export: { ...DEFAULTS.export, format: 'mp3', sampleRate: 44_100 },
    });
    render(<ExportSection />);
    expect(screen.queryByTestId('export-rate-note')).toBeNull();
  });

  it('says nothing for a WAV at 192 kHz', () => {
    usePreferences.setState({
      export: { ...DEFAULTS.export, format: 'wav', sampleRate: 192_000 },
    });
    render(<ExportSection />);
    expect(screen.queryByTestId('export-rate-note')).toBeNull();
  });
});

describe('what to write', () => {
  it('offers master, stems and MIDI, and they are independent', () => {
    // ⚠ *"Master, stems, MIDI, or a COMBINATION"* — a producer delivering a mix
    // and its stems in one pass is the ordinary case.
    //
    // ⛔⛔ **Independence, stated without leaning on what the defaults are.**
    // ▶ This asserted that stems went from off to ON, which was true only
    // while `Writes::default()` was master-only — and that default changed on
    // 2026-09-17 to all three, because the companion folder is the only export
    // this product has and stems are its whole point. ⚠ A test that fails when
    // a default changes is testing the default, not the claim; the claim is that
    // one box does not move another.
    render(<ExportSection />);

    const before = exported().writes;
    fireEvent.click(screen.getByTestId('export-write-stems'));

    const writes = exported().writes;
    expect(writes.stems, 'the box did not answer the press').toBe(!before.stems);
    expect(writes.master, 'pressing Stems moved Master').toBe(before.master);
    expect(writes.midi, 'pressing Stems moved MIDI').toBe(before.midi);
  });

  it('⛔ says so when nothing at all is selected', () => {
    // ⚠ A button that runs and produces nothing is worse than a refusal, and
    // the refusal belongs before the bounce rather than after it.
    usePreferences.setState({
      export: {
        ...DEFAULTS.export,
        writes: { master: false, stems: false, midi: false },
      },
    });
    render(<ExportSection />);

    expect(screen.getByTestId('export-writes-nothing')).toBeTruthy();
    expect(screen.getByTestId('export-writes-nothing')).toHaveAttribute('role', 'alert');
  });

  it('says nothing when something is selected', () => {
    render(<ExportSection />);
    expect(screen.queryByTestId('export-writes-nothing')).toBeNull();
  });
});

describe('the settings persist', () => {
  it('a change is written to preferences, by Apply', async () => {
    render(<ExportSection />);

    fireEvent.change(screen.getByTestId('export-rate'), { target: { value: '96000' } });
    expect(exported().sampleRate).toBe(96_000);

    fireEvent.change(screen.getByTestId('export-format'), { target: { value: 'flac' } });
    expect(exported().format).toBe('flac');
    // ⛔ Staged, not yet written: Apply writes both.
    expect(usePreferences.getState().export.format).toBe(DEFAULTS.export.format);
    await act(() => applySettings());
    expect(usePreferences.getState().export).toMatchObject({ sampleRate: 96_000, format: 'flac' });
  });

  it('⛔ the tail is offered, because its absence truncates every bounce', () => {
    // ▶ TASK-097A names it exactly that way. A reverb over the last chord is
    // part of the music.
    render(<ExportSection />);

    const tail = screen.getByTestId('export-tail');
    expect(tail).toBeTruthy();
    fireEvent.change(tail, { target: { value: '4' } });
    fireEvent.blur(tail);
    expect(exported().tailSeconds).toBe(4);
  });
});

/**
 * ⛔⛔ **SB9 — THE TAIL COMMITTED `Number('')` ON EVERY KEYSTROKE.** Clearing
 * the field to type a new value saved a tail of **0** — a bounce that cuts the
 * reverb dead — and nothing clamped it, so `99` was stored for a field whose
 * own `max` says 30. ▶ It is a `NumberField` now: commit on blur or Enter,
 * clamp to the range, and an empty field goes back to what it was.
 */
describe('⛔⛔ SB9 — the tail commits a real number, in range, when the producer is done', () => {
  beforeEach(() => {
    usePreferences.setState({ export: { ...DEFAULTS.export, tailSeconds: 2 } });
  });

  it('⛔⛔ clearing the field does not save a tail of zero', () => {
    render(<ExportSection />);
    const tail = screen.getByTestId<HTMLInputElement>('export-tail');

    fireEvent.change(tail, { target: { value: '' } });
    expect(
      exported().tailSeconds,
      'an empty field was saved as 0 — every bounce would now cut the reverb dead',
    ).toBe(2);

    fireEvent.blur(tail);
    expect(exported().tailSeconds).toBe(2);
    // ⚠ And the field shows the value that is actually kept.
    expect(tail.value).toBe('2');
  });

  it('⛔ a value past the range is clamped to it on blur', () => {
    render(<ExportSection />);
    const tail = screen.getByTestId<HTMLInputElement>('export-tail');

    fireEvent.change(tail, { target: { value: '99' } });
    fireEvent.blur(tail);

    expect(exported().tailSeconds).toBe(30);
    expect(tail.value).toBe('30');
  });

  it('⚠ nothing is committed while the number is still being typed', () => {
    // `1` is a valid value on the way to `15`; it must not be saved in passing.
    render(<ExportSection />);
    const tail = screen.getByTestId('export-tail');

    fireEvent.change(tail, { target: { value: '1' } });
    expect(exported().tailSeconds).toBe(2);
    fireEvent.change(tail, { target: { value: '15' } });
    fireEvent.keyDown(tail, { key: 'Enter' });
    expect(exported().tailSeconds).toBe(15);
  });
});

/**
 * ⛔ **SB9 — FOUR BARE CONTROLS.** Three `<select>`s without `wavelyne-select`
 * rendered as the platform's unstyled default beside every styled picker in
 * Settings, and two lone checkboxes stood where every other on/off setting is a
 * switch. ⚠ The test ids are the ones the controls always had.
 */
describe('⛔ SB9 — the export pickers are the product’s own controls', () => {
  it('draws every picker as the styled selector', () => {
    render(<ExportSection />);
    for (const id of ['export-format', 'export-rate', 'export-depth']) {
      expect(screen.getByTestId(id), id).toHaveClass('wavelyne-select');
    }
  });

  it('draws dither and normalise as switches, and they still answer', () => {
    usePreferences.setState({ export: { ...DEFAULTS.export, depth: 16, normalise: false } });
    render(<ExportSection />);
    for (const id of ['export-dither', 'export-normalise']) {
      expect(screen.getByTestId(id), id).toHaveAttribute('role', 'switch');
    }
    fireEvent.click(screen.getByTestId('export-normalise'));
    expect(exported().normalise).toBe(true);
  });

  it('the folder is empty by default, and says it will ask', () => {
    // ⚠ This product has no opinion about where somebody's bounces live.
    render(<ExportSection />);
    expect(screen.getByTestId('export-folder')).toHaveTextContent('Ask each time');
    expect(screen.getByTestId('export-folder-ask')).toBeDisabled();
  });
});

/**
 * ⛔⛔ **S-8 (Gemini's review, 2026-12-01): only the operating system's picker says where exports
 * go.** ▶ The folder was a text field any page could write, so a script could point every export
 * at a folder nobody chose, or at a network share whose asking hands over the producer's
 * NetNTLMv2 hash. Rust keeps a page's folder out (`window::merge_preferences`); here the field is
 * the picker's answer, shown, and *Ask each time* is the one thing the page may set.
 */
describe('⛔⛔ S-8 — the export folder is chosen in the system picker', () => {
  it('has no field a page or a paste can type a folder into', () => {
    render(<ExportSection />);
    const folder = screen.getByTestId('export-folder');
    expect(folder.tagName).not.toBe('INPUT');
    expect(folder.tagName).not.toBe('TEXTAREA');
    expect(folder).not.toHaveAttribute('contenteditable');
  });

  it('Choose asks Rust’s picker, and shows the folder it answers', async () => {
    vi.mocked(callBackendResult).mockResolvedValueOnce({ value: 'E:/Bounces' });
    render(<ExportSection />);
    fireEvent.click(screen.getByTestId('export-folder-choose'));
    expect(vi.mocked(callBackendResult)).toHaveBeenCalledWith('export_folder_choose');
    await waitFor(() => {
      expect(screen.getByTestId('export-folder')).toHaveTextContent('E:/Bounces');
    });
    expect(usePreferences.getState().export.folder).toBe('E:/Bounces');
    expect(screen.getByTestId('export-folder-ask')).toBeEnabled();
  });

  it('a cancelled picker changes nothing', async () => {
    usePreferences.setState({ export: { ...DEFAULTS.export, folder: 'D:/Mixes' } });
    vi.mocked(callBackendResult).mockResolvedValueOnce({ value: null });
    render(<ExportSection />);
    fireEvent.click(screen.getByTestId('export-folder-choose'));
    await waitFor(() => {
      expect(vi.mocked(callBackendResult)).toHaveBeenCalledWith('export_folder_choose');
    });
    expect(usePreferences.getState().export.folder).toBe('D:/Mixes');
    expect(screen.queryByTestId('export-folder-refused')).toBeNull();
  });

  it('a folder Rust refuses is said, and the stored one stands', async () => {
    usePreferences.setState({ export: { ...DEFAULTS.export, folder: 'D:/Mixes' } });
    vi.mocked(callBackendResult).mockResolvedValueOnce({ error: 'not on this computer' });
    render(<ExportSection />);
    fireEvent.click(screen.getByTestId('export-folder-choose'));
    expect(await screen.findByTestId('export-folder-refused')).toHaveTextContent(
      'not on this computer',
    );
    expect(usePreferences.getState().export.folder).toBe('D:/Mixes');
  });

  it('Ask each time clears the folder, the one thing a page may set', () => {
    usePreferences.setState({ export: { ...DEFAULTS.export, folder: 'D:/Mixes' } });
    render(<ExportSection />);
    fireEvent.click(screen.getByTestId('export-folder-ask'));
    // ⚠ Staged, as every Settings change is, and written by Apply.
    expect(exported().folder).toBe('');
    expect(screen.getByTestId('export-folder')).toHaveTextContent('Ask each time');
  });

  it('a folder chosen after a staged change is the one Apply writes, never the old one', async () => {
    usePreferences.setState({ export: { ...DEFAULTS.export, folder: 'D:/Mixes' } });
    vi.mocked(callBackendResult).mockResolvedValueOnce({ value: 'E:/Bounces' });
    render(<ExportSection />);
    fireEvent.click(screen.getByTestId('export-folder-ask'));
    expect(exported().folder).toBe('');
    fireEvent.click(screen.getByTestId('export-folder-choose'));
    await waitFor(() => {
      expect(exported().folder).toBe('E:/Bounces');
    });
    expect(usePreferences.getState().export.folder).toBe('E:/Bounces');
  });
});

describe('⛔⛔ the two progress numbers — per file AND overall', () => {
  // ⚠ **Permille, because that is what the meter courier carries.** This took
  // `done`/`total` frames and a track name until layout 7 — and nothing ever
  // produced one, because a name cannot ride a fixed-width snapshot. The type is
  // now exactly what travels; see `Bouncing` and `Signals::export_permille`.
  const at = (file: number, files: number, permille: number): Bouncing => ({
    file,
    files,
    permille,
  });

  it('⛔⛔ the overall bar counts FINISHED files plus this one', () => {
    // ▶ NOT `file / files`. That jumps in steps, reads as stuck for the whole
    // of a long stem, and shows 1/24 done the instant the first one STARTS —
    // a bar ahead of the truth from its first frame.
    expect(overallFraction(at(1, 4, 500))).toBeCloseTo(0.125, 6);
    expect(overallFraction(at(1, 4, 0))).toBeCloseTo(0, 6);
  });

  it('⛔ one number cannot say both, which is why there are two', () => {
    // ⚠ Halfway through the seventh of twenty-four is 50 % of a file and 27 %
    // of the job — twenty minutes apart, and a single bar is ambiguous.
    const seventh = at(7, 24, 500);
    expect(fileFraction(seventh)).toBeCloseTo(0.5, 6);
    expect(overallFraction(seventh)).toBeCloseTo(0.270_833, 5);
    expect(fileFraction(seventh)).toBeGreaterThan(overallFraction(seventh));
  });

  it('the last frame of the last file is the whole job done', () => {
    expect(overallFraction(at(4, 4, 1_000))).toBeCloseTo(1, 6);
    expect(fileFraction(at(4, 4, 1_000))).toBeCloseTo(1, 6);
  });

  it('an empty job is finished rather than stuck at zero', () => {
    expect(overallFraction(at(0, 0, 0))).toBe(1);
  });

  it('⛔ this side answers what Rust answers', () => {
    // ⚠ **Two implementations of one rule is the shape that drifts.** These are
    // the same cases `Bouncing`'s own gates drive in `exporting.rs`.
    expect(overallFraction(at(1, 4, 500))).toBeCloseTo(0.125, 6);
    expect(overallFraction(at(7, 24, 500))).toBeCloseTo(0.270_833, 5);
    expect(overallFraction(at(4, 4, 1_000))).toBeCloseTo(1, 6);
  });
});
