/**
 * ⛔⛔ **THE FINAL CHECK WINDOW** — Phase M6 (TASK-417–419), driven against a stand-in backend.
 *
 * - TASK-417: the destinations are the platform table's rows, each with its numbers, whether
 *   they are the service's own, its sources and the day; a tick is remembered at once; *Export
 *   the masters* asks the backend once and shows each master measured, a mark and a word.
 * - TASK-418: a speaker key asks the monitor for that speaker, *Flat (A)* for the A/B; the
 *   approximation is said beside the keys, always; every master's phone and car checks are drawn
 *   with their advice.
 * - TASK-419: the staircase asks with its settings and draws each section's step; the Spec Gate
 *   checks a master by its destination's id (never a path), shows every rule a mark and a word,
 *   the one gain, and saves the report as raw bytes with the kind in a header.
 */

import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import i18n from '../../i18n';

import { reportHtml, reportJson, reportSections } from '../../finalcheck/report';
import { useFinalCheck } from '../../state/finalcheck';
import { FinalCheckPanel } from './FinalCheckPanel';

import type { FinalCheckOpen } from '../../bindings/FinalCheckOpen';
import type { MasterRow } from '../../bindings/MasterRow';
import type { SpecReport } from '../../bindings/SpecReport';
import type { StaircaseView } from '../../bindings/StaircaseView';
import { violations } from '../../test/axe';

const { invoke } = vi.hoisted(() => ({
  invoke: vi.fn<(command: string, args?: unknown, options?: unknown) => Promise<unknown>>(),
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

const MASTER: MasterRow = {
  id: 'spotify',
  name: 'Spotify',
  file: 'C:\\Music\\Song masters\\Song - Spotify.wav',
  format: { format: 'wav', sampleRate: 44_100, depth: 24, dither: false },
  targetLufs: -14,
  toleranceLu: 0.5,
  ceilingDbtp: -1,
  gainDb: 3.2,
  integratedLufs: -14.02,
  truePeakDbtp: -1.04,
  samplePeakDbfs: -1.3,
  rangeLu: 6.1,
  meets: true,
  phone: {
    passed: false,
    readings: [{ what: 'bassHarmonics', value: -18.2 }],
    notes: ['addBassHarmonics'],
  },
  car: { passed: true, readings: [{ what: 'boom', value: 1.2 }], notes: [] },
};

function opened(): FinalCheckOpen {
  return {
    state: {
      destinations: ['spotify'],
      staircase: {
        intro: -17,
        verse: -15,
        preChorus: -14.5,
        chorus: -13,
        bridge: -15,
        outro: -17,
        other: -15,
        tolerance: 2,
        margin: 1,
      },
      masters: { folder: 'C:\\Music\\Song masters', masters: [MASTER] },
      specTarget: null,
    },
    destinations: [
      {
        id: 'spotify',
        name: 'Spotify',
        lufs: -14,
        truePeak: -1,
        note: 'Spotify publishes its own figures.',
        tolerance: 0.5,
        published: true,
        master: { format: 'wav', sampleRate: 44_100, depth: 24, dither: false },
        sources: ['https://support.spotify.com/us/artists/article/loudness-normalization/'],
        checked: '2026-11-04',
        panel: true,
      },
      {
        id: 'cd',
        name: 'CD (Red Book)',
        lufs: -10,
        truePeak: -0.3,
        note: 'No loudness standard exists.',
        tolerance: 0.5,
        published: false,
        master: { format: 'wav', sampleRate: 44_100, depth: 16, dither: true },
        sources: ['https://webstore.iec.ch/en/publication/3885'],
        checked: '2026-11-04',
        panel: false,
      },
    ],
    tableUpdated: '2026-11-04',
    targets: {
      table: {
        schema: 1,
        tableVersion: '2026-11-04',
        targets: [
          {
            id: 'stream-loud',
            label: 'Streaming — loud',
            category: 'streaming',
            lastVerified: '2026-11-04',
            sourceNote: 'Spotify.',
            userEdited: false,
            rules: [
              { kind: 'integratedLufs', target: -14, tolerance: 1, severity: 'fail' },
              { kind: 'truePeakMax', max: -1, severity: 'fail' },
            ],
          },
        ],
      },
      refused: null,
      unverified: [],
      edited: false,
    },
    hearAs: { speaker: 'flat', flat: false },
  };
}

function report(): SpecReport {
  return {
    measurement: {
      facts: {
        name: 'Song - Spotify.wav',
        container: 'WAV',
        sampleRate: 44_100,
        bits: 24,
        float: false,
        channels: 2,
        seconds: 200,
      },
      integratedLufs: -9.8,
      shortTermMax: -7,
      momentaryMax: -5.5,
      rangeLu: 6,
      truePeakDbtp: 0.3,
      samplePeakDbfs: -0.1,
      leadingSilence: 0.2,
      trailingSilence: 1,
      clippingRun: 0,
    },
    target: opened().targets.table.targets[0]!,
    results: [
      {
        rule: { kind: 'integratedLufs', target: -14, tolerance: 1, severity: 'fail' },
        measured: -9.8,
        margin: -3.2,
        status: 'fail',
        fix: { do: 'gain', db: -4.2 },
      },
      {
        rule: { kind: 'truePeakMax', max: -1, severity: 'fail' },
        measured: 0.3,
        margin: -1.3,
        status: 'fail',
        fix: { do: 'gain', db: -1.3 },
      },
    ],
    gainFix: { is: 'gain', db: -3.3 },
    passed: false,
    unverified: false,
    measuredOn: '2026-11-04',
    tableVersion: '2026-11-04',
    tool: 'Freally Wavelyne 0.12.0',
    standards: 'ITU-R BS.1770-5',
    disclaimer: 'A pass means…',
  };
}

const STAIRCASE: StaircaseView = {
  settings: opened().state.staircase,
  sections: [
    {
      name: 'Verse',
      kind: 'verse',
      startSeconds: 0,
      endSeconds: 8,
      targetLufs: -15,
      toleranceLu: 2,
      measuredLufs: -15.2,
      deltaLu: -0.2,
      step: 'on',
      lift: null,
    },
    {
      name: 'Chorus',
      kind: 'chorus',
      startSeconds: 8,
      endSeconds: 16,
      targetLufs: -13,
      toleranceLu: 2,
      measuredLufs: -7,
      deltaLu: 6,
      step: 'over',
      lift: { verse: 'Verse', liftLu: 8.2, wantedLu: 1, flagged: false },
    },
  ],
  integratedLufs: -9.1,
  line: [-15, -15.1, null, -7],
  seconds: 16,
};

function backend(command: string): unknown {
  switch (command) {
    case 'finalcheck_open':
      return opened();
    case 'finalcheck_destinations':
      return opened().state;
    case 'finalcheck_masters':
      return opened().state.masters;
    case 'finalcheck_hear_as':
      return undefined;
    case 'finalcheck_staircase':
      return STAIRCASE;
    case 'finalcheck_spec_check':
      return report();
    case 'finalcheck_report_save':
      return 'C:\\Reports\\report.html';
    default:
      throw new Error(`unexpected ${command}`);
  }
}

beforeEach(async () => {
  await i18n.changeLanguage('en');
  (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  useFinalCheck.setState({
    open: null,
    tab: 'speakers',
    staircase: null,
    report: null,
    job: null,
    error: null,
    done: null,
  });
  invoke.mockReset();
  invoke.mockImplementation((command: string, args?: unknown) => {
    const answer = backend(command);
    if (command === 'finalcheck_hear_as') return Promise.resolve((args as { view: unknown }).view);
    // ⚠ The backend keeps the list it is given and answers with it (TASK-417).
    if (command === 'finalcheck_destinations')
      return Promise.resolve({ ...opened().state, destinations: (args as { ids: string[] }).ids });
    return Promise.resolve(answer);
  });
});

afterEach(() => {
  cleanup();
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
});

async function openPanel() {
  render(<FinalCheckPanel />);
  await screen.findByTestId('finalcheck-panel-body');
}

describe('⛔⛔ TASK-437C: Final check laid out — four tabs, Masters first', () => {
  it('opens on Masters, the first of four tabs', async () => {
    useFinalCheck.setState({ tab: 'masters' });
    await openPanel();
    const tabs = screen.getAllByRole('tab').map((tab) => tab.textContent);
    expect(tabs).toEqual(['Masters', 'Speakers', 'Loudness Staircase', 'Spec Gate']);
    expect(screen.getByRole('tab', { name: 'Masters' }).getAttribute('aria-selected')).toBe('true');
  });
});

describe('⛔⛔ TASK-417 / TASK-437C: a master for each destination, from a multi-select', () => {
  beforeEach(() => {
    useFinalCheck.setState({ tab: 'masters' });
  });

  it('the destinations are one multi-select, its box saying what is ticked', async () => {
    await openPanel();
    const field = screen.getByTestId('finalcheck-destinations-pick');
    expect(field.getAttribute('aria-haspopup')).toBe('listbox');
    expect(field.textContent).toContain('Spotify');
    expect(field.textContent).not.toContain('CD (Red Book)');
    fireEvent.click(field);
    const cd = screen.getByRole('option', { name: /CD \(Red Book\)/ });
    expect(cd.getAttribute('aria-selected')).toBe('false');
    expect(cd.textContent).toContain('-10');
  });

  it('⛔ the table holds only the ticked rows, and follows a tick at once', async () => {
    await openPanel();
    expect(screen.getByTestId('finalcheck-row-spotify')).toBeTruthy();
    expect(screen.queryByTestId('finalcheck-row-cd')).toBeNull();
    fireEvent.click(screen.getByTestId('finalcheck-destinations-pick'));
    fireEvent.click(screen.getByRole('option', { name: /CD \(Red Book\)/ }));
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('finalcheck_destinations', { ids: ['spotify', 'cd'] });
    });
    await screen.findByTestId('finalcheck-row-cd');
    expect(screen.getByTestId('finalcheck-published-cd').textContent).toBe("Wavelyne's default");
    expect(screen.getByTestId('finalcheck-published-spotify').textContent).toBe(
      "The service's own figure",
    );
    expect(screen.getByTestId('finalcheck-row-spotify').textContent).toContain(
      'Read on 2026-11-04 from support.spotify.com',
    );
  });

  it('⛔ All ticks every destination, in the table order', async () => {
    await openPanel();
    fireEvent.click(screen.getByTestId('finalcheck-destinations-pick'));
    fireEvent.click(screen.getByTestId('finalcheck-destinations-pick-all'));
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('finalcheck_destinations', { ids: ['spotify', 'cd'] });
    });
  });

  it('⛔ Export the masters is the one main key: its count follows the ticks, disabled at none', async () => {
    await openPanel();
    const key = screen.getByTestId('finalcheck-export-masters');
    expect(key.textContent).toContain('(1)');
    expect(key).not.toBeDisabled();
    act(() => {
      useFinalCheck.setState((state) =>
        state.open === null
          ? {}
          : { open: { ...state.open, state: { ...state.open.state, destinations: [] } } },
      );
    });
    expect(screen.getByTestId('finalcheck-export-masters')).toBeDisabled();
    expect(screen.getByTestId('finalcheck-export-why').textContent).toContain('Tick a destination');
    // ⛔ One rendered key in the window: Mix it for me is a lesser button.
    expect(document.querySelectorAll('.wavelyne-hard-button')).toHaveLength(1);
  });

  it('exports the masters once and shows each measured in its row, a mark and a word', async () => {
    await openPanel();
    fireEvent.click(screen.getByTestId('finalcheck-export-masters'));
    await waitFor(() => {
      expect(screen.getByTestId('finalcheck-done')).toBeTruthy();
    });
    expect(invoke.mock.calls.filter(([command]) => command === 'finalcheck_masters')).toHaveLength(
      1,
    );
    const row = screen.getByTestId('finalcheck-row-spotify');
    expect(row.textContent).toContain('✓ Meets its row');
    expect(row.textContent).toContain('-14.02 LUFS against a target of -14.0');
  });
});

describe('⛔⛔ TASK-418 / TASK-437C: hear it as, a dropdown; and the car and phone checks', () => {
  it('⛔ Hear it as is a dropdown, Flat first; a speaker chosen asks the monitor for it', async () => {
    useFinalCheck.setState({ tab: 'speakers' });
    await openPanel();
    expect(screen.getByTestId('finalcheck-approximation').textContent).toContain(
      'never a measurement of any product',
    );
    const field = screen.getByTestId('finalcheck-hear-as');
    expect(field.getAttribute('aria-haspopup')).toBe('listbox');
    fireEvent.click(field);
    const names = screen.getAllByRole('option').map((option) => option.textContent);
    expect(names).toEqual(['Flat', 'Phone', 'Car', 'Laptop', 'Small speaker', 'Earbuds']);
    fireEvent.click(screen.getByRole('option', { name: 'Phone' }));
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('finalcheck_hear_as', {
        view: { speaker: 'phone', flat: false },
      });
    });
    await waitFor(() => {
      expect(screen.getByTestId('finalcheck-hear-as').textContent).toContain('Phone');
    });
    // ⛔ The A/B, against flat: an icon toggle beside it.
    fireEvent.click(screen.getByTestId('finalcheck-speaker-flat'));
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('finalcheck_hear_as', {
        view: { speaker: 'phone', flat: true },
      });
    });
    await waitFor(() => {
      expect(screen.getByTestId('finalcheck-hearing').textContent).toBe(
        'Hearing the monitor as it is.',
      );
    });
  });

  it('⛔ 488.2: the A/B toggle’s tooltip names no key — no shortcut flips it (A plays a note)', async () => {
    useFinalCheck.setState({ tab: 'speakers' });
    await openPanel();
    const ab = screen.getByTestId('finalcheck-speaker-flat');
    expect(ab).toHaveAccessibleName('Compare with flat (A)');
    expect(ab.getAttribute('data-tip-key')).toBeNull();
  });

  it("draws every master's phone and car checks, with what to change", async () => {
    useFinalCheck.setState({ tab: 'speakers' });
    await openPanel();
    const phone = screen.getByTestId('finalcheck-phone-spotify');
    expect(phone.textContent).toContain('✗ Phone');
    expect(phone.textContent).toContain('The bass lives where a phone cannot play it');
    expect(screen.getByTestId('finalcheck-car-spotify').textContent).toContain('✓ Car: holds up');
  });
});

describe('⛔⛔ TASK-419: the Loudness Staircase and the Spec Gate', () => {
  it('measures with its settings and draws each section on or off its step', async () => {
    await openPanel();
    fireEvent.click(screen.getByTestId('finalcheck-tab-staircase'));
    fireEvent.click(screen.getByTestId('finalcheck-measure'));
    await screen.findByTestId('finalcheck-sections');
    expect(invoke).toHaveBeenCalledWith('finalcheck_staircase', {
      settings: opened().state.staircase,
    });
    expect(screen.getByTestId('finalcheck-section-1').textContent).toContain('✗ Too loud');
    expect(screen.getByTestId('finalcheck-section-0').textContent).toContain('✓ On its step');
  });

  it('checks a master by its id — never a path — and shows every rule a mark and a word', async () => {
    await openPanel();
    fireEvent.click(screen.getByTestId('finalcheck-tab-specgate'));
    fireEvent.click(screen.getByTestId('finalcheck-check-master-spotify'));
    await screen.findByTestId('finalcheck-report');
    expect(invoke).toHaveBeenCalledWith('finalcheck_spec_check', {
      source: { from: 'master', id: 'spotify' },
      target: 'stream-loud',
    });
    expect(screen.getByTestId('finalcheck-verdict').textContent).toBe('✗ Failed');
    expect(screen.getByTestId('finalcheck-result-integratedLufs').textContent).toContain(
      'Change the gain by -4.2 dB',
    );
    expect(screen.getByTestId('finalcheck-gain-fix').textContent).toBe(
      'One gain change of -3.3 dB meets every level rule.',
    );
    expect(screen.getByTestId('finalcheck-disclaimer').textContent).toContain('does not guarantee');
  });

  it('saves the report as raw bytes, its kind and name in headers', async () => {
    await openPanel();
    act(() => {
      useFinalCheck.setState({ tab: 'specgate', report: report() });
    });
    fireEvent.click(screen.getByTestId('finalcheck-report-html'));
    await waitFor(() => {
      expect(invoke.mock.calls.some(([command]) => command === 'finalcheck_report_save')).toBe(
        true,
      );
    });
    const [, body, options] = invoke.mock.calls.find(
      ([command]) => command === 'finalcheck_report_save',
    )!;
    expect(ArrayBuffer.isView(body)).toBe(true);
    const html = new TextDecoder().decode(body as Uint8Array);
    expect(html.startsWith('<!DOCTYPE html>')).toBe(true);
    const headers = (options as { headers: Record<string, string> }).headers;
    expect(headers['x-report-kind']).toBe('html');
    expect(decodeURIComponent(headers['x-report-name']!)).toContain('Song - Spotify.wav');
  });
});

describe('⛔ the report', () => {
  const t = i18n.getFixedT('en');

  it('carries the tool, the standards, the verification, the source and the disclaimer', () => {
    const { head, sections } = reportSections(report(), t, 'en');
    expect(head.made).toBe('Made by Freally Wavelyne 0.12.0 on 2026-11-04');
    const about = sections[sections.length - 1]!.rows.map(([, value]) => value);
    expect(about).toContain('ITU-R BS.1770-5');
    expect(about).toContain('2026-11-04');
    expect(about.some((value) => value.includes('does not guarantee'))).toBe(true);
  });

  it('the HTML is one self-contained page, escaped, loading nothing', () => {
    const hostile = report();
    hostile.measurement.facts.name = '<script>alert(1)</script>.wav';
    const html = reportHtml(hostile, t, 'en', false);
    expect(html.startsWith('<!DOCTYPE html>')).toBe(true);
    expect(html).not.toContain('<script>');
    expect(html).toContain('&lt;script&gt;');
    expect(html).not.toMatch(/\b(?:src|href)=/);
    expect(reportHtml(report(), t, 'ar', true)).toContain('dir="rtl"');
  });

  it('the JSON is the backend’s answer, word for word', () => {
    expect(JSON.parse(reportJson(report()))).toEqual(report());
  });
});

describe.each(['dark', 'light'] as const)(
  '⛔ TASK-437C: axe over the Final check — %s theme',
  (theme) => {
    afterEach(() => {
      delete document.documentElement.dataset.theme;
    });

    it('finds nothing on Masters (the list open) and on Speakers', async () => {
      document.documentElement.dataset.theme = theme;
      useFinalCheck.setState({ tab: 'masters' });
      await openPanel();
      expect(await violations()).toEqual([]);
      fireEvent.click(screen.getByTestId('finalcheck-destinations-pick'));
      expect(await violations()).toEqual([]);
      fireEvent.pointerDown(document.body);
      fireEvent.click(screen.getByTestId('finalcheck-tab-speakers'));
      expect(await violations()).toEqual([]);
    });
  },
);
