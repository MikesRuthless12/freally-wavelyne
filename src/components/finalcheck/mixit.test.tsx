/**
 * ⛔⛔ ***MIX IT FOR ME*** IN THE FINAL CHECK WINDOW — Phase M6, TASK-420 (FR-128).
 *
 * ▶ The mix itself is Rust's, gated in
 * `crates/wavelyne-app/tests/mix_it_for_me_is_one_undo.rs` (one undo puts it
 * back, the master lands, the same song mixes the same way). What is gated here
 * is the window: Mix it for me sets the cards, Land the master lands on the first master, and names
 * the one the master lands on (the table's first ticked); it asks the backend
 * ONCE; what came back is drawn — the landing with a mark and a word, the
 * master's limiter, ⛔ and no part's level (each stays the producer's) — and
 * the mix is re-read.
 */

import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import i18n from '../../i18n';

import { useFinalCheck } from '../../state/finalcheck';
import { Destinations } from './Destinations';
import { FinalCheckFoot } from './FinalCheckFoot';

import type { FinalCheckOpen } from '../../bindings/FinalCheckOpen';
import type { MixReport } from '../../bindings/MixReport';

const { invoke } = vi.hoisted(() => ({
  invoke: vi.fn<(command: string, args?: unknown, options?: unknown) => Promise<unknown>>(),
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

function row(id: string, name: string, lufs: number, truePeak: number) {
  return {
    id,
    name,
    lufs,
    truePeak,
    note: 'A note.',
    tolerance: 0.5,
    published: true,
    master: { format: 'wav', sampleRate: 44_100, depth: 24, dither: false },
    sources: ['https://example.com/'],
    checked: '2026-11-04',
    panel: true,
  };
}

function opened(): FinalCheckOpen {
  return {
    state: {
      targets: [
        {
          name: 'Master',
          lufs: -14,
          ceilingDbtp: -1,
          toleranceLu: 1,
          format: { format: 'wav', sampleRate: 48_000, depth: 24, dither: false },
        },
      ],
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
      masters: null,
      specTarget: null,
    },
    destinations: [row('spotify', 'Spotify', -14, -1), row('cd', 'CD (Red Book)', -10, -0.3)],
    tableUpdated: '2026-11-04',
    targets: {
      table: { schema: 1, tableVersion: '2026-11-04', targets: [] },
      refused: null,
      unverified: [],
      edited: false,
    },
    hearAs: { speaker: 'flat', flat: false },
  };
}

/** *Mix it for me*: the cards only. */
const MIX: MixReport = { landing: null, cards: 1, leftAlone: ['Guitar'] };

/** *Land the master*: on the producer's first master. */
const LAND: MixReport = {
  landing: {
    name: 'Master',
    targetLufs: -14,
    toleranceLu: 1,
    ceilingDbtp: -1,
    limiterGainDb: 6.2,
    masterGainDb: 0,
    integratedLufs: -14.03,
    truePeakDbtp: -1.02,
    lands: true,
    granularOff: false,
  },
  cards: 0,
  leftAlone: [],
};

beforeEach(async () => {
  await i18n.changeLanguage('en');
  (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  useFinalCheck.setState({
    open: null,
    mix: null,
    mixRefused: null,
    job: null,
    error: null,
    done: null,
  });
  invoke.mockReset();
});

afterEach(() => {
  cleanup();
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
});

describe('⛔⛔ TASK-420: Mix it for me', () => {
  it('⛔⛔ Mix it for me and Land the master are two presses, the landing on your first master', () => {
    useFinalCheck.setState({ open: opened() });
    render(
      <>
        <Destinations />
        <FinalCheckFoot />
      </>,
    );
    expect(screen.getByTestId('finalcheck-mix-it')).not.toBeDisabled();
    expect(screen.getByTestId('finalcheck-land-master')).not.toBeDisabled();
    expect(screen.getByTestId('finalcheck-mix-note').textContent).toContain('Master');
    expect(screen.getByTestId('finalcheck-mix-note').textContent).not.toMatch(/Spotify|tick/i);
  });

  it('Mix it for me asks once, says the cards and who was left alone, never a landing, and re-reads the mix', async () => {
    invoke.mockImplementation((command: string) => {
      if (command === 'finalcheck_mix_it') return Promise.resolve(MIX);
      if (command === 'mixer_state') return Promise.resolve(null);
      return Promise.reject(new Error(`unexpected ${command}`));
    });
    useFinalCheck.setState({ open: opened() });
    render(
      <>
        <Destinations />
        <FinalCheckFoot />
      </>,
    );
    await userEvent.click(screen.getByTestId('finalcheck-mix-it'));
    const report = await screen.findByTestId('finalcheck-mix-report');
    expect(report.textContent).toContain('1');
    expect(report.textContent).toContain('Guitar');
    expect(screen.queryByTestId('finalcheck-mix-lands')).toBeNull();
    expect(screen.queryByTestId('finalcheck-mix-parts')).toBeNull();
    expect(invoke.mock.calls.filter(([command]) => command === 'finalcheck_mix_it')).toHaveLength(
      1,
    );
    expect(invoke.mock.calls.some(([command]) => command === 'finalcheck_land_master')).toBe(false);
    await waitFor(() =>
      expect(invoke.mock.calls.some(([command]) => command === 'mixer_state')).toBe(true),
    );
  });

  it('Land the master draws the landing and the master, and re-reads the mix', async () => {
    invoke.mockImplementation((command: string) => {
      if (command === 'finalcheck_land_master') return Promise.resolve(LAND);
      if (command === 'mixer_state') return Promise.resolve(null);
      return Promise.reject(new Error(`unexpected ${command}`));
    });
    useFinalCheck.setState({ open: opened() });
    render(
      <>
        <Destinations />
        <FinalCheckFoot />
      </>,
    );
    await userEvent.click(screen.getByTestId('finalcheck-land-master'));
    const lands = await screen.findByTestId('finalcheck-mix-lands');
    expect(lands.getAttribute('data-verdict')).toBe('pass');
    expect(lands.textContent).toContain('✓');
    expect(lands.textContent).toContain('-14.0');
    expect(screen.getByTestId('finalcheck-mix-report').textContent).toContain('6.2');
    expect(invoke.mock.calls.some(([command]) => command === 'finalcheck_mix_it')).toBe(false);
    await waitFor(() =>
      expect(invoke.mock.calls.some(([command]) => command === 'mixer_state')).toBe(true),
    );
  });

  it('⛔⛔ G-R7 (425.2): a project that changed while it listened is said where the report shows, in the producer’s language, and nothing is re-read', async () => {
    // ⚠ The backend's refusal as `suggest::commit_unmoved` answers it: the catalogue's key, as
    // Tauri rejects with it — a string.
    invoke.mockRejectedValue('{"key":"finalcheck.mixIt.moved","args":{}}');
    useFinalCheck.setState({ open: opened(), mix: MIX });
    render(
      <>
        <Destinations />
        <FinalCheckFoot />
      </>,
    );
    await userEvent.click(screen.getByTestId('finalcheck-mix-it'));
    const said = await screen.findByTestId('finalcheck-mix-refused');
    expect(said.textContent).toBe('The project changed while it was listening — press again.');
    expect(said.getAttribute('role')).toBe('alert');
    // ⚠ The report of an earlier mix is not shown beside a refusal of this one.
    expect(screen.queryByTestId('finalcheck-mix-report')).toBeNull();
    expect(useFinalCheck.getState().error).toBeNull();
    expect(invoke.mock.calls.some(([command]) => command === 'mixer_state')).toBe(false);
    // ⚠ And in another language, from its own catalogue.
    await i18n.changeLanguage('de');
    invoke.mockClear();
    await userEvent.click(screen.getByTestId('finalcheck-mix-it'));
    await waitFor(() =>
      expect(screen.getByTestId('finalcheck-mix-refused').textContent).toContain(
        'noch einmal drücken',
      ),
    );
    // ⚠ The next mix that lands takes the refusal away.
    invoke.mockImplementation((command: string) =>
      command === 'finalcheck_mix_it' ? Promise.resolve(MIX) : Promise.resolve(null),
    );
    await userEvent.click(screen.getByTestId('finalcheck-mix-it'));
    await screen.findByTestId('finalcheck-mix-report');
    expect(screen.queryByTestId('finalcheck-mix-refused')).toBeNull();
  });

  it('a landing that misses is said with a mark and a word', async () => {
    invoke.mockImplementation((command: string) =>
      command === 'finalcheck_land_master'
        ? Promise.resolve({
            ...LAND,
            landing: { ...LAND.landing!, lands: false, integratedLufs: -16.2 },
          })
        : Promise.resolve(null),
    );
    useFinalCheck.setState({ open: opened() });
    render(
      <>
        <Destinations />
        <FinalCheckFoot />
      </>,
    );
    await userEvent.click(screen.getByTestId('finalcheck-land-master'));
    const lands = await screen.findByTestId('finalcheck-mix-lands');
    expect(lands.getAttribute('data-verdict')).toBe('fail');
    expect(lands.textContent).toContain('✗');
  });
});
