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

import { fireEvent, render, screen, within } from '@testing-library/react';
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
import { DEFAULTS, usePreferences } from '../../state/preferences';

vi.mock('../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve(undefined)),
}));

const { callBackend } = await import('../../lib/backend');

/** What Rust actually answers, so the screen is driven by the real shape. */
const OPTIONS: Options = {
  formats: [
    { format: 'wav', token: 'wav', available: true, lossless: true },
    { format: 'aiff', token: 'aiff', available: true, lossless: true },
    { format: 'flac', token: 'flac', available: true, lossless: true },
    { format: 'ogg', token: 'ogg', available: true, lossless: false },
    { format: 'mp3', token: 'mp3', available: true, lossless: false },
  ],
  rates: [44_100, 48_000, 88_200, 96_000, 176_400, 192_000],
  depths: [16, 24, 32],
};

beforeEach(() => {
  resetExportForTest();
  vi.mocked(callBackend).mockClear();
  vi.mocked(callBackend).mockResolvedValue(undefined);
  usePreferences.setState({ export: DEFAULTS.export });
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
          { format: 'wav', token: 'aac', available: false, lossless: false },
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

    const before = usePreferences.getState().export.writes;
    fireEvent.click(screen.getByTestId('export-write-stems'));

    const writes = usePreferences.getState().export.writes;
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
  it('a change is written to preferences', () => {
    render(<ExportSection />);

    fireEvent.change(screen.getByTestId('export-rate'), { target: { value: '96000' } });
    expect(usePreferences.getState().export.sampleRate).toBe(96_000);

    fireEvent.change(screen.getByTestId('export-format'), { target: { value: 'flac' } });
    expect(usePreferences.getState().export.format).toBe('flac');
  });

  it('⛔ the tail is offered, because its absence truncates every bounce', () => {
    // ▶ TASK-097A names it exactly that way. A reverb over the last chord is
    // part of the music.
    render(<ExportSection />);

    const tail = screen.getByTestId('export-tail');
    expect(tail).toBeTruthy();
    fireEvent.change(tail, { target: { value: '4' } });
    expect(usePreferences.getState().export.tailSeconds).toBe(4);
  });

  it('the folder is empty by default, and says it will ask', () => {
    // ⚠ This product has no opinion about where somebody's bounces live.
    render(<ExportSection />);
    const folder = screen.getByTestId<HTMLInputElement>('export-folder');
    expect(folder.value).toBe('');
    expect(folder.placeholder).toBeTruthy();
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
