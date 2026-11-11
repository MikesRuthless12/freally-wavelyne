/**
 * ⛔⛔ ***MIX IT FOR ME*** IN THE FINAL CHECK WINDOW — Phase M6, TASK-420 (FR-128).
 *
 * ▶ The mix itself is Rust's, gated in
 * `crates/wavelyne-app/tests/mix_it_for_me_is_one_undo.rs` (one undo puts it
 * back, the master lands, the same song mixes the same way). What is gated here
 * is the window: the key is offered only with a destination ticked and names
 * the one the master lands on (the table's first ticked); it asks the backend
 * ONCE; what came back is drawn — the landing with a mark and a word, the
 * master's limiter, each part's level by its role — and the mix is re-read.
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

function opened(ticked: string[]): FinalCheckOpen {
  return {
    state: {
      destinations: ticked,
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

const MIX: MixReport = {
  destination: 'spotify',
  name: 'Spotify',
  targetLufs: -14,
  toleranceLu: 0.5,
  ceilingDbtp: -1,
  limiterGainDb: 6.2,
  masterGainDb: 0,
  integratedLufs: -14.03,
  truePeakDbtp: -1.02,
  lands: true,
  parts: [
    { track: 'kick', name: 'Kick', role: 'kick', fromDb: -6, toDb: -2.5 },
    { track: 'vox', name: 'Lead Vox', role: 'vocal', fromDb: -10, toDb: -4.1 },
  ],
  cards: 1,
  leftAlone: ['Guitar'],
  granularOff: false,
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
  it('is offered only with a destination ticked, and says which one the master lands on', () => {
    useFinalCheck.setState({ open: opened([]) });
    const { unmount } = render(
      <>
        <Destinations />
        <FinalCheckFoot />
      </>,
    );
    expect(screen.getByTestId('finalcheck-mix-it')).toBeDisabled();
    expect(screen.getByTestId('finalcheck-mix-note').textContent).toContain('Tick a destination');
    unmount();
    // ⚠ The table's order decides, not the order of the ticks.
    useFinalCheck.setState({ open: opened(['cd', 'spotify']) });
    render(
      <>
        <Destinations />
        <FinalCheckFoot />
      </>,
    );
    expect(screen.getByTestId('finalcheck-mix-it')).not.toBeDisabled();
    expect(screen.getByTestId('finalcheck-mix-note').textContent).toContain('Spotify');
  });

  it('asks once, draws the landing, the master and each part, and re-reads the mix', async () => {
    invoke.mockImplementation((command: string) => {
      if (command === 'finalcheck_mix_it') return Promise.resolve(MIX);
      if (command === 'mixer_state') return Promise.resolve(null);
      return Promise.reject(new Error(`unexpected ${command}`));
    });
    useFinalCheck.setState({ open: opened(['spotify']) });
    render(
      <>
        <Destinations />
        <FinalCheckFoot />
      </>,
    );
    await userEvent.click(screen.getByTestId('finalcheck-mix-it'));
    const lands = await screen.findByTestId('finalcheck-mix-lands');
    expect(lands.getAttribute('data-verdict')).toBe('pass');
    expect(lands.textContent).toContain('✓');
    expect(lands.textContent).toContain('-14.0');
    expect(screen.getByTestId('finalcheck-mix-report').textContent).toContain('6.2');
    const vox = screen.getByTestId('finalcheck-mix-part-vox');
    expect(vox.textContent).toContain('Lead Vox');
    expect(vox.textContent).toContain('Lead vocal');
    expect(vox.textContent).toContain('-4.1');
    expect(screen.getByTestId('finalcheck-mix-report').textContent).toContain('Guitar');
    const asked = invoke.mock.calls.filter(([command]) => command === 'finalcheck_mix_it');
    expect(asked).toHaveLength(1);
    await waitFor(() =>
      expect(invoke.mock.calls.some(([command]) => command === 'mixer_state')).toBe(true),
    );
  });

  it('⛔⛔ G-R7 (425.2): a project that changed while it listened is said where the report shows, in the producer’s language, and nothing is re-read', async () => {
    // ⚠ The backend's refusal as `suggest::commit_unmoved` answers it: the catalogue's key, as
    // Tauri rejects with it — a string.
    invoke.mockRejectedValue('{"key":"finalcheck.mixIt.moved","args":{}}');
    useFinalCheck.setState({ open: opened(['spotify']), mix: MIX });
    render(
      <>
        <Destinations />
        <FinalCheckFoot />
      </>,
    );
    await userEvent.click(screen.getByTestId('finalcheck-mix-it'));
    const said = await screen.findByTestId('finalcheck-mix-refused');
    expect(said.textContent).toBe(
      'The project changed while it was listening — press Mix it for me again.',
    );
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
      expect(screen.getByTestId('finalcheck-mix-refused').textContent).toContain('Mix es für mich'),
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
      command === 'finalcheck_mix_it'
        ? Promise.resolve({ ...MIX, lands: false, integratedLufs: -16.2 })
        : Promise.resolve(null),
    );
    useFinalCheck.setState({ open: opened(['spotify']) });
    render(
      <>
        <Destinations />
        <FinalCheckFoot />
      </>,
    );
    await userEvent.click(screen.getByTestId('finalcheck-mix-it'));
    const lands = await screen.findByTestId('finalcheck-mix-lands');
    expect(lands.getAttribute('data-verdict')).toBe('fail');
    expect(lands.textContent).toContain('✗');
  });
});
