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
    return Promise.resolve(answer);
  });
});

afterEach(() => {
  cleanup();
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
});

async function openPanel() {
  render(<FinalCheckPanel />);
  await screen.findByTestId('finalcheck-destinations');
}

describe('⛔⛔ TASK-417: a master for each destination', () => {
  it('draws every destination with its numbers, its sources and the day they were read', async () => {
    await openPanel();
    const spotify = screen.getByTestId('finalcheck-destination-spotify');
    expect(spotify.getAttribute('aria-checked')).toBe('true');
    expect(screen.getByTestId('finalcheck-destination-cd').getAttribute('aria-checked')).toBe(
      'false',
    );
    expect(screen.getByTestId('finalcheck-published-spotify').textContent).toBe(
      "The service's own figure",
    );
    expect(screen.getByTestId('finalcheck-published-cd').textContent).toBe("Wavelyne's default");
    expect(screen.getByTestId('finalcheck-destinations').textContent).toContain(
      'Read on 2026-11-04 from support.spotify.com',
    );
  });

  it('a tick is remembered at once, in the table order', async () => {
    await openPanel();
    fireEvent.click(screen.getByTestId('finalcheck-destination-cd'));
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('finalcheck_destinations', { ids: ['spotify', 'cd'] });
    });
  });

  it('exports the masters once and shows each measured from its file, a mark and a word', async () => {
    await openPanel();
    fireEvent.click(screen.getByTestId('finalcheck-export-masters'));
    await waitFor(() => {
      expect(screen.getByTestId('finalcheck-done')).toBeTruthy();
    });
    expect(invoke.mock.calls.filter(([command]) => command === 'finalcheck_masters')).toHaveLength(
      1,
    );
    const row = screen.getByTestId('finalcheck-master-spotify');
    expect(row.textContent).toContain('✓ Meets its row');
    expect(row.textContent).toContain('-14.02 LUFS against a target of -14.0');
  });
});

describe('⛔⛔ TASK-418: hear it as, and the car and phone checks', () => {
  it('a speaker key asks the monitor for that speaker; Flat (A) is the A/B', async () => {
    await openPanel();
    expect(screen.getByTestId('finalcheck-approximation').textContent).toContain(
      'never a measurement of any product',
    );
    fireEvent.click(screen.getByTestId('finalcheck-speaker-phone'));
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('finalcheck_hear_as', {
        view: { speaker: 'phone', flat: false },
      });
    });
    await waitFor(() => {
      expect(screen.getByTestId('finalcheck-speaker-phone').getAttribute('aria-pressed')).toBe(
        'true',
      );
    });
    fireEvent.click(screen.getByTestId('finalcheck-speaker-flat'));
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith('finalcheck_hear_as', {
        view: { speaker: 'phone', flat: true },
      });
    });
    expect(screen.getByTestId('finalcheck-hearing').textContent).toBe(
      'Hearing the monitor as it is.',
    );
  });

  it("draws every master's phone and car checks, with what to change", async () => {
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
