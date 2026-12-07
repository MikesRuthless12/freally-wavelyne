/**
 * ⛔⛔ **The credits, from the Ledger and nothing else** (TASK-396, PRD FR-110).
 *
 * - Writers: authors whose notes stand; Producers: whose clips or devices stand — each named
 *   exactly as the Split Sheet resolves them (this machine's own name from Settings ▸
 *   Collaboration, another's from the handle their channel announced);
 * - ⛔ **never an id for a name**: an author with no name is counted, not printed;
 * - ⛔ **vocalists, samples, a label: never** — the log cannot know them;
 * - the history unread is said as that, not as "nobody".
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import i18n from '../i18n';
import type { SplitSheet } from '../bindings/SplitSheet';
import { usePreferences } from '../state/preferences';
import { useRoom } from '../state/room';
import { creditsOf, creditsSection, nameFrom, readCredits } from './credits';

const { callBackendResult } = vi.hoisted(() => ({
  callBackendResult: vi.fn<(command: string) => Promise<{ value?: unknown; error?: string }>>(),
}));
vi.mock('../lib/backend', () => ({
  callBackendResult,
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  hasBackend: () => true,
}));

const t = i18n.t.bind(i18n);
const count = (n: number) => String(n);

const ME = '11111111-1111-4111-8111-111111111111';
const PEER = '22222222-2222-4222-8222-222222222222';
const STRANGER = '33333333-3333-4333-8333-333333333333';
const MIXER = '44444444-4444-4444-8444-444444444444';

/** A Split Sheet row. */
const row = (author: string, notes: number, clips: number, devices: number, operations = 10) => ({
  author,
  operations,
  notes,
  clips,
  devices,
  parts: [],
  firstAt: 0,
  lastAt: 0,
});

const SHEET: SplitSheet = {
  contributions: [
    row(PEER, 120, 0, 0, 50),
    row(ME, 40, 6, 3, 30),
    row(STRANGER, 12, 2, 0, 9),
    // ⚠ Faders only: on the split sheet, but neither a writer nor a producer.
    row(MIXER, 0, 0, 0, 4),
  ],
  totalOperations: 93,
};

const handle = usePreferences.getState().collaboration;
beforeEach(() => {
  usePreferences.setState((state) => ({
    ...state,
    collaboration: { ...state.collaboration, handle: '  Mika  ' },
  }));
  useRoom.setState({
    myAuthor: null,
    members: [{ id: 'peer-b', handle: 'Bo' } as never],
    authors: new Map(),
  });
  callBackendResult.mockReset();
});
afterEach(() => {
  usePreferences.setState((state) => ({ ...state, collaboration: handle }));
});

describe('⛔⛔ the credits from the Ledger', () => {
  it('writers are whose notes stand, producers whose clips or devices stand, most work first', () => {
    const names: Record<string, string> = { [PEER]: 'Bo', [ME]: 'Mika', [MIXER]: 'Sam' };
    expect(creditsOf(SHEET, (id) => names[id] ?? null)).toEqual({
      writers: ['Bo', 'Mika'],
      producers: ['Mika'],
      unnamed: 1,
    });
  });

  it('⛔ never prints an id for a name: the unnamed are counted', () => {
    const credits = creditsOf(SHEET, () => null);
    expect(credits).toEqual({ writers: [], producers: [], unnamed: 3 });
    const blank = creditsOf(SHEET, () => '   ');
    expect(blank.unnamed).toBe(3);
  });

  it('one person once in each list', () => {
    const twice: SplitSheet = {
      contributions: [row(ME, 1, 1, 0), row(PEER, 1, 0, 0)],
      totalOperations: 2,
    };
    expect(creditsOf(twice, () => 'Mika')).toEqual({
      writers: ['Mika'],
      producers: ['Mika'],
      unnamed: 0,
    });
  });

  it('names as the Split Sheet does: mine from Settings, another’s from their channel’s handle', () => {
    const channels = new Map([[PEER, 'peer-b']]);
    expect(nameFrom(ME, ME, channels)).toBe('Mika');
    expect(nameFrom(PEER, ME, channels)).toBe('Bo');
    // Introduced but not on the binding: the introduction names the channel.
    useRoom.setState({ authors: new Map([[STRANGER, 'peer-b']]) });
    expect(nameFrom(STRANGER, ME, new Map())).toBe('Bo');
    // ⛔ No channel, or no handle: nobody — never an id.
    expect(nameFrom(MIXER, ME, channels)).toBeNull();
    useRoom.setState({ members: [{ id: 'peer-b', handle: '' } as never] });
    expect(nameFrom(PEER, ME, channels)).toBeNull();
    usePreferences.setState((state) => ({
      ...state,
      collaboration: { ...state.collaboration, handle: '' },
    }));
    expect(nameFrom(ME, ME, channels)).toBeNull();
  });

  it('reads the Ledger through the Split Sheet’s own three commands', async () => {
    callBackendResult.mockImplementation((command) =>
      Promise.resolve(
        command === 'split_sheet'
          ? { value: SHEET }
          : command === 'split_sheet_channels'
            ? { value: [[PEER, 'peer-b']] }
            : { value: ME },
      ),
    );
    expect(await readCredits()).toEqual({
      writers: ['Bo', 'Mika'],
      producers: ['Mika'],
      unnamed: 1,
    });
    expect(callBackendResult.mock.calls.map(([command]) => command).sort()).toEqual([
      'session_author',
      'split_sheet',
      'split_sheet_channels',
    ]);
  });

  it('the history unread is null, not nobody', async () => {
    callBackendResult.mockResolvedValue({ error: 'the project is in an unknown state' });
    expect(await readCredits()).toBeNull();
    callBackendResult.mockResolvedValue({});
    expect(await readCredits()).toBeNull();
  });
});

describe('⛔⛔ the credits page says only what the Ledger knows', () => {
  const rows = (credits: Parameters<typeof creditsSection>[0]) =>
    creditsSection(credits, t, count).flatMap((section) => section.rows);

  it('Writers and Producers where named, the unnamed counted, then how they were read', () => {
    const said = rows({ writers: ['Bo', 'Mika'], producers: ['Mika'], unnamed: 1 });
    expect(said).toEqual([
      ['Writers', 'Bo, Mika'],
      ['Producers', 'Mika'],
      ['Not named', '1'],
      ['', expect.stringContaining('Writers wrote notes that are still in the song') as string],
    ]);
  });

  it('⛔ never a vocalist, a sample or a label, in any case', () => {
    for (const credits of [
      null,
      { writers: [], producers: [], unnamed: 0 },
      { writers: ['A'], producers: ['B'], unnamed: 2 },
    ]) {
      const labels = rows(credits).map(([label]) => label);
      for (const never of ['Vocalists', 'Samples', 'Record label'])
        expect(labels).not.toContain(never);
    }
  });

  it('with nobody named says why, and the history unread says that', () => {
    expect(rows({ writers: [], producers: [], unnamed: 2 })).toEqual([
      ['Not named', '2'],
      ['', expect.stringContaining('Nobody is named yet.') as string],
    ]);
    expect(rows(null)).toEqual([['', expect.stringContaining('could not be read') as string]]);
  });
});
