/**
 * ⛔ The stage panel (TASK-372, PRD § 8.10): it lists the project's MIDI tracks to follow, asks
 * for one when there is none, and hands the stage what the bridge answers for the one it follows
 * — the kit for a drum kit.
 */

import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../i18n';
import GENERATIONS from '../score/test/ipc-generations.json';
import type { ArrangementView } from '../bindings/ArrangementView';
import type { Arrangement, HandPlan } from '../bindings/score';
import type { StageAnswer, StageStand } from '../score/lib/bridge-types';
import type * as TransportModule from '../score/state/transport';
import { resetPreferencesForTest, usePreferences } from '../state/preferences';
import { useArrangement, useMixer } from '../state/seam';
import { chooseParts, refreshStage, resetFollowForTest } from './follow';
import { resetViewsForTest, useStageShot } from './views';
import type { StageInput } from './input';
import { StagePanel } from './StagePanel';
import { kitDetails, kitOptions, kitPick, kitValue } from '../test/kit';

// ⚠ Unanswered, `stage_get` is the bridge's *nothing to follow*: since TASK-437J ticks every track
// by default, a panel rendered with nothing selected still asks for the first, and an `undefined`
// answer was an unhandled rejection in the next test.
const { invoke } = vi.hoisted(() => ({
  invoke: vi.fn((command: string, _args?: Record<string, unknown>): Promise<unknown> =>
    Promise.resolve(command === 'stage_get' ? { revision: null, song: null } : undefined),
  ),
}));
vi.mock('../score/lib/ipc', () => ({ invoke }));
// ⛔ Backing is the mixer's own solo (TASK-374): its operations, watched, in the order sent — a
// press (`pressSolo`), or a track soloed alone (`soloAlone`, S1-1).
const solos = vi.hoisted(() => [] as unknown[][]);
const mixer = vi.hoisted(() => ({
  pressSolo: vi.fn((track: string, additive: boolean) => {
    solos.push(['press', track, additive]);
    return Promise.resolve();
  }),
  soloAlone: vi.fn((track: string) => {
    solos.push(['alone', track]);
    return Promise.resolve();
  }),
}));
vi.mock('../state/mixer', () => mixer);
// ⚠ The transport's feed is `follow.test.ts`' to hold; here it starts nothing.
vi.mock('../score/state/transport', async (importOriginal) => ({
  ...(await importOriginal<typeof TransportModule>()),
  followTransport: () => () => undefined,
}));
// ⚠ The stage itself is `StageView.test.tsx`'s: here, what it is handed — and how often a stage
// was made (each mount is a WebGL2 context: R1-2), and every instrument it was handed (R1-3).
const view = vi.hoisted(() => ({
  mounts: 0,
  instruments: [] as string[],
  // ⚠ Every input handed, as the object it is: a new one is a new `play` (F2P-5).
  inputs: [] as unknown[],
}));
vi.mock('./StageView', async () => {
  const { useEffect } = await import('react');
  return {
    StageView: ({
      input,
      live,
      hidden,
    }: {
      input?: StageInput;
      live?: boolean;
      hidden?: boolean;
    }) => {
      useEffect(() => {
        view.mounts += 1;
      }, []);
      view.instruments.push(JSON.stringify(input?.instrument ?? null));
      if (view.inputs.at(-1) !== input) view.inputs.push(input);
      return (
        <div
          data-testid="stage-view"
          hidden={hidden}
          data-instrument={JSON.stringify(input?.instrument ?? null)}
          data-song={input?.song?.arrangement.id ?? ''}
          data-live={String(live === true)}
        />
      );
    },
  };
});

/** The arrangement's tracks, as its headers read them: `[id, kind, name, drumKit?, armed?]`. */
function project(tracks: [string, string, string, boolean?, boolean?][]): void {
  useArrangement.setState({
    view: {
      tracks: tracks.map(([id, kind, name, drumKit = false, armed = false]) => ({
        id,
        kind,
        name,
        drumKit,
        armed,
      })),
    } as unknown as ArrangementView,
  });
}

/** `stage_get`'s answer: a song of revision `revision`, standing `stand`. */
const answer = (revision: string, stand: StageStand): StageAnswer => ({
  revision,
  song: {
    arrangement: { id: revision, bpm: 120, loopTicks: 3840, parts: [] } as unknown as Arrangement,
    handPlan: { arrangementId: revision, events: [] } as unknown as HandPlan,
    stand,
  },
});

const asked = () =>
  invoke.mock.calls.filter(([command]) => command === 'stage_get').map(([, args]) => args);

/** ⛔ TASK-437J: the default project's two MIDI tracks, both ticked (*All*), asked with the lead. */
const BAND = ['k', 'd'];

beforeEach(() => {
  invoke.mockReset();
  solos.length = 0;
  view.mounts = 0;
  view.instruments.length = 0;
  view.inputs.length = 0;
  resetFollowForTest();
  resetViewsForTest();
  resetPreferencesForTest();
  useMixer.setState({ selected: null });
  project([
    ['a', 'audio', 'Vox'],
    ['k', 'midi', 'Keys'],
    ['g', 'group', 'Bus'],
    ['d', 'midi', 'Drums', true],
  ]);
});

describe('⛔ the stage panel (TASK-372)', () => {
  it('⛔ ticks the MIDI tracks alone, by name, in the arrangement’s order, All on top and ticked (TASK-437J)', () => {
    render(<StagePanel />);
    const picker = screen.getByTestId('stage-follow');
    expect(picker).toHaveAccessibleName(/^Follow/);
    expect(picker).toHaveAttribute(
      'aria-description',
      'The MIDI tracks the stage plays together — the selected one leads',
    );
    expect(picker).toHaveTextContent('All');
    fireEvent.click(picker);
    const rows = within(screen.getByTestId('stage-follow-list')).getAllByRole('option');
    expect(rows.map((row) => [row.textContent, row.getAttribute('aria-selected')])).toEqual([
      ['All', 'true'],
      ['Keys', 'true'],
      ['Drums', 'true'],
    ]);
  });

  it('⛔ plays every ticked track with the lead, and the lead alone when it is the only one (TASK-437J)', async () => {
    invoke.mockResolvedValue(answer('5', { kind: 'piano', piano: 'grand' }));
    useMixer.setState({ selected: 'k' });
    render(<StagePanel />);
    await waitFor(() => expect(asked().at(-1)).toEqual({ trackId: 'k', tracks: BAND }));
    kitPick('stage-follow', 'd');
    await waitFor(() => expect(asked().at(-1)).toEqual({ trackId: 'k', known: '5' }));
    expect(screen.getByTestId('stage-follow')).toHaveTextContent('Keys');
    // Both again is All again, so a track added joins.
    kitPick('stage-follow', 'd');
    await waitFor(() => expect(asked().at(-1)).toEqual({ trackId: 'k', known: '5', tracks: BAND }));
    expect(screen.getByTestId('stage-follow')).toHaveTextContent('All');
    act(() => {
      project([
        ['k', 'midi', 'Keys'],
        ['d', 'midi', 'Drums', true],
        ['n', 'midi', 'New'],
      ]);
    });
    await waitFor(() =>
      expect(asked().at(-1)).toEqual({ trackId: 'k', known: '5', tracks: ['k', 'd', 'n'] }),
    );
  });

  it('asks for a MIDI track when there is none to follow, and loads no stage', () => {
    // No MIDI track: nothing a stage can play.
    project([['a', 'audio', 'Vox']]);
    useMixer.setState({ selected: 'a' });
    render(<StagePanel />);
    const empty = screen.getByTestId('stage-empty');
    expect(empty).toHaveAttribute('role', 'status');
    expect(empty).toHaveTextContent('No MIDI track to follow');
    expect(screen.queryByTestId('stage-view')).toBeNull();
    expect(asked()).toEqual([]);
  });

  it('⛔ follows nothing while nothing is ticked (TASK-437J)', () => {
    chooseParts([]);
    useMixer.setState({ selected: 'k' });
    render(<StagePanel />);
    expect(screen.getByTestId('stage-empty')).toHaveTextContent('No MIDI track to follow');
    expect(screen.getByTestId('stage-follow')).toHaveTextContent('None');
    expect(asked()).toEqual([]);
  });

  it('⛔ an audio track selected leaves the first ticked track leading (TASK-437J)', async () => {
    invoke.mockResolvedValue(answer('5', { kind: 'piano', piano: 'grand' }));
    useMixer.setState({ selected: 'a' });
    render(<StagePanel />);
    await waitFor(() => expect(asked().at(-1)).toEqual({ trackId: 'k', tracks: BAND }));
    expect(screen.queryByTestId('stage-empty')).toBeNull();
  });

  it('⛔ keeps its stage while it follows nothing, so a track followed again makes no second one (R1-2)', async () => {
    invoke.mockResolvedValue(answer('5', { kind: 'piano', piano: 'grand' }));
    useMixer.setState({ selected: 'k' });
    render(<StagePanel />);
    await waitFor(() => expect(screen.getByTestId('stage-view')).toHaveAttribute('data-song', '5'));
    // Every track unticked: nothing to follow — said where the stage was, which stays.
    act(() => {
      chooseParts([]);
    });
    expect(screen.getByTestId('stage-empty')).toBeVisible();
    expect(screen.getByTestId('stage-view')).not.toBeVisible();
    act(() => {
      chooseParts('all');
    });
    await waitFor(() => expect(screen.getByTestId('stage-view')).toBeVisible());
    expect(screen.queryByTestId('stage-empty')).toBeNull();
    // ⛔ One stage — one WebGL2 context — all along.
    expect(view.mounts).toBe(1);
  });

  it('⛔ keeps what stands while it asks for the next track: never the grand in between (R1-3)', async () => {
    project([
      ['k', 'midi', 'Keys'],
      ['m', 'midi', 'Lead'],
    ]);
    const electric = neck('electric', 'electric', 'melody', 6);
    invoke.mockResolvedValueOnce(answer('5', electric));
    useMixer.setState({ selected: 'k' });
    render(<StagePanel />);
    await waitFor(() => expect(screen.getByTestId('stage-view')).toHaveAttribute('data-song', '5'));
    const guitar = screen.getByTestId('stage-view').dataset.instrument!;
    let release: (value: StageAnswer) => void = () => undefined;
    invoke.mockImplementationOnce(
      () =>
        new Promise<StageAnswer>((resolve) => {
          release = resolve;
        }),
    );
    view.instruments.length = 0;
    act(() => useMixer.setState({ selected: 'm' }));
    await waitFor(() => expect(asked().at(-1)).toEqual({ trackId: 'm', tracks: ['k', 'm'] }));
    // Until the bridge answers: the guitar stands on, and its song — the other track's — is gone.
    expect(screen.getByTestId('stage-view')).toHaveAttribute('data-instrument', guitar);
    expect(screen.getByTestId('stage-view')).toHaveAttribute('data-song', '');
    await act(async () => {
      release(answer('6', neck('guitar', 'guitar', 'chords', 6)));
      await Promise.resolve();
    });
    await waitFor(() => expect(screen.getByTestId('stage-view')).toHaveAttribute('data-song', '6'));
    // ⛔ A guitar all the way: never the grand — or nothing — between the two.
    const kinds = view.instruments.map(
      (seen) => (JSON.parse(seen) as { kind: string } | null)?.kind,
    );
    expect(kinds.filter((kind, i) => kind !== kinds[i - 1])).toEqual(['guitar']);
  });

  // ⛔ F2P-5, M3's closeout round two (2026-10-31). ▶ Each hide and each track followed again took
  // the song away by making a NEW songless input — even from one that had none — and every new
  // input is a `play`: the piano standing was stood again (cloned, crossfaded, Auto's probe).
  it('⛔ hands the stage nothing new while what stands has no song to lose (F2P-5)', async () => {
    invoke.mockResolvedValueOnce(answer('5', { kind: 'piano', piano: 'grand' }));
    useMixer.setState({ selected: 'k' });
    render(<StagePanel />);
    await waitFor(() => expect(screen.getByTestId('stage-view')).toHaveAttribute('data-song', '5'));
    // ⚠ From the input standing now.
    view.inputs.splice(0, view.inputs.length - 1);
    // Every track unticked: the song goes, the piano stays.
    act(() => {
      chooseParts([]);
    });
    expect(view.inputs, 'the song was not taken away').toHaveLength(2);
    // The piano's track again, its answer still out: nothing to tell the stage yet.
    invoke.mockImplementationOnce(() => new Promise<StageAnswer>(() => undefined));
    act(() => {
      chooseParts('all');
    });
    await waitFor(() => expect(asked().at(-1)).toEqual({ trackId: 'k', tracks: BAND }));
    expect(view.inputs, 'the songless piano was handed over again, and stood again').toHaveLength(
      2,
    );
  });

  it('⛔ hands the stage nothing new for a second refusal of the same track (F2P-5)', async () => {
    invoke.mockResolvedValueOnce(answer('5', { kind: 'piano', piano: 'grand' }));
    useMixer.setState({ selected: 'k' });
    render(<StagePanel />);
    await waitFor(() => expect(screen.getByTestId('stage-view')).toHaveAttribute('data-song', '5'));
    invoke.mockResolvedValue({ revision: '7', song: null, tooMany: { notes: 5000, most: 4096 } });
    await act(async () => {
      await refreshStage();
    });
    view.inputs.splice(0, view.inputs.length - 1);
    // ⚠ Every edit of a track past the bound is answered with the refusal again.
    invoke.mockResolvedValue({ revision: '8', song: null, tooMany: { notes: 5001, most: 4096 } });
    await act(async () => {
      await refreshStage();
    });
    expect(view.inputs, 'each refusal stood the piano again').toHaveLength(1);
  });

  it('⛔ says so when the track has more notes than the stage plays — and stands no stage for it (R1-5)', async () => {
    invoke.mockResolvedValue({ revision: '7', song: null, tooMany: { notes: 5000, most: 4096 } });
    useMixer.setState({ selected: 'k' });
    render(<StagePanel />);
    const notice = await screen.findByTestId('stage-too-many');
    expect(notice).toHaveAttribute('role', 'status');
    expect(notice).toHaveTextContent('5,000');
    expect(notice).toHaveTextContent('4,096');
    // ⚠ Nothing to draw: no stage shown for it, and nothing of the stage's offered.
    expect(screen.getByTestId('stage-view')).not.toBeVisible();
    expect(screen.queryByTestId('stage-view-shot')).toBeNull();
  });

  it('follows the selected track by default, and plays what the bridge answers', async () => {
    invoke.mockResolvedValue(answer('5', { kind: 'piano', piano: 'grand' }));
    useMixer.setState({ selected: 'k' });
    render(<StagePanel />);
    await waitFor(() => expect(screen.getByTestId('stage-view')).toHaveAttribute('data-song', '5'));
    expect(asked()).toEqual([{ trackId: 'k', tracks: BAND }]);
    expect(screen.getByTestId('stage-view')).toHaveAttribute(
      'data-instrument',
      JSON.stringify({ kind: 'piano', piano: 'grand' }),
    );
  });

  it('⛔ stands the kit for a drum-kit track picked in its header', async () => {
    invoke.mockResolvedValue(answer('8', { kind: 'kit', leftHanded: false }));
    useMixer.setState({ selected: null });
    render(<StagePanel />);
    // ⛔ TASK-437J: the drums alone ticked lead.
    kitPick('stage-follow', 'k');
    await waitFor(() =>
      expect(screen.getByTestId('stage-view')).toHaveAttribute(
        'data-instrument',
        JSON.stringify({ kind: 'kit', leftHanded: false }),
      ),
    );
    expect(asked().at(-1)).toEqual({ trackId: 'd' });
  });

  it('⛔ offers the stage’s own over the instrument’s own, by family, and asks the bridge for the one chosen (TASK-373 to TASK-375, TASK-951, TASK-952)', async () => {
    invoke.mockResolvedValue(answer('5', { kind: 'piano', piano: 'grand' }));
    useMixer.setState({ selected: 'k' });
    render(<StagePanel />);
    const picker = await screen.findByTestId('stage-instrument');
    expect(picker).toHaveAccessibleName(/^Instrument/);
    expect(picker).toHaveAttribute('aria-description', 'The instrument the stage shows');
    expect(kitOptions('stage-instrument')[0]).toEqual([
      "The track's instrument",
      'Grand Piano',
      'Acoustic Piano',
      'Upright Piano',
      'Honky-Tonk Piano',
      'Tine Electric Piano',
      'Reed Electric Piano',
      'Clav',
      'Harpsichord',
      'Celesta',
      'Toy Piano',
      'Organ',
      'Church Organ',
      'Harmonium',
      'Synth',
      'Marimba',
      'Xylophone',
      'Vibraphone',
      'Glockenspiel',
      'Tubular Bells',
      'Timpani',
      'Steelpan',
      'Gong',
      'Kalimba',
      'Trumpet',
      'Trombone',
      'French Horn',
      'Tuba',
      'Flute',
      'Piccolo',
      'Clarinet',
      'Oboe',
      'English Horn',
      'Bassoon',
      'Saxophone',
      'Recorder',
      'Pan Flute',
      'Ocarina',
      'Shakuhachi',
      'Whistle',
      'Accordion',
      'Bandoneon',
      'Melodica',
      'Harmonica',
      'Conga',
      'Bongo',
      'Djembe',
      'Tabla',
      'Cajon',
      'Darbuka',
      'Frame Drum',
      'Handpan',
      'Woodblock',
      'Claves',
      'Triangle',
      'Tambourine',
      'Acoustic Cowbell',
      'Agogo',
      'Guiro',
      'Acoustic Shaker',
      'Castanets',
      'Vibraslap',
      'Sleigh Bells',
      'Finger Cymbals',
      'Bell Tree',
      'Temple Blocks',
      'Timbale',
      'Guitar',
      'Nylon Guitar',
      'Electric Guitar',
      'Muted Guitar',
      'Overdriven Guitar',
      'Distortion Guitar',
      'Pluck Bass',
      'Slap Bass',
      'Upright Bass',
      'Ukulele',
      'Mandolin',
      'Banjo',
      'Dulcimer',
      'Sitar',
      'Koto',
      'Harp',
      'Violin',
      'Viola',
      'Cello',
      'Double Bass',
      'Erhu',
    ]);
    // ⛔ Each by its family, beside it (the native select's groups, TASK-437I).
    expect(kitDetails('stage-instrument')).toEqual([
      '',
      ...Array<string>(4).fill('Pianos'),
      ...Array<string>(6).fill('Keys'),
      ...Array<string>(3).fill('Organs'),
      'Synths',
      ...Array<string>(9).fill('Mallets'),
      ...Array<string>(4).fill('Brass'),
      ...Array<string>(12).fill('Woodwinds'),
      ...Array<string>(4).fill('Free reeds'),
      ...Array<string>(23).fill('Hand percussion'),
      ...Array<string>(6).fill('Guitars'),
      ...Array<string>(3).fill('Basses'),
      ...Array<string>(12).fill('Strings'),
    ]);
    expect(kitValue('stage-instrument')).toBe('');
    invoke.mockResolvedValue(answer('6', { kind: 'piano', piano: 'upright' }));
    kitPick('stage-instrument', 'upright');
    await waitFor(() =>
      expect(asked().at(-1)).toEqual({
        trackId: 'k',
        known: '5',
        instrument: 'upright',
        tracks: BAND,
      }),
    );
    await waitFor(() =>
      expect(screen.getByTestId('stage-view')).toHaveAttribute(
        'data-instrument',
        JSON.stringify({ kind: 'piano', piano: 'upright' }),
      ),
    );
    expect(kitValue('stage-instrument')).toBe('upright');
    // Back to the instrument's own.
    kitPick('stage-instrument', '');
    await waitFor(() => expect(asked().at(-1)).toEqual({ trackId: 'k', known: '6', tracks: BAND }));
  });

  it('⛔ sets the key labels and the finger numbers on this machine (TASK-373)', async () => {
    invoke.mockResolvedValue(answer('5', { kind: 'piano', piano: 'grand' }));
    useMixer.setState({ selected: 'k' });
    render(<StagePanel />);
    const labels = await screen.findByTestId('stage-labels');
    expect(labels).toHaveAccessibleName('Key labels');
    expect(kitOptions('stage-labels')[0]).toEqual(['All keys', 'White keys', 'Off']);
    expect(kitValue('stage-labels')).toBe('all');
    kitPick('stage-labels', 'white');
    expect(usePreferences.getState().stage.keyLabels).toBe('white');
    const numbers = screen.getByTestId('stage-finger-numbers');
    expect(numbers).toHaveAttribute('role', 'switch');
    expect(numbers).toHaveAccessibleName('Finger numbers');
    expect(numbers).toHaveAttribute('aria-checked', 'false');
    fireEvent.click(numbers);
    expect(usePreferences.getState().stage).toMatchObject({
      keyLabels: 'white',
      fingerNumbers: true,
    });
    expect(screen.getByTestId('stage-finger-numbers')).toHaveAttribute('aria-checked', 'true');
  });

  it('shows no piano’s or guitar’s controls while the kit stands', async () => {
    invoke.mockResolvedValue(answer('8', { kind: 'kit', leftHanded: false }));
    useMixer.setState({ selected: 'd' });
    render(<StagePanel />);
    await waitFor(() =>
      expect(screen.getByTestId('stage-view')).toHaveAttribute(
        'data-instrument',
        JSON.stringify({ kind: 'kit', leftHanded: false }),
      ),
    );
    // ⚠ The instrument picker stays: for drums it offers the pad controller and the kit (TASK-376).
    for (const id of [
      'stage-labels',
      'stage-finger-numbers',
      'stage-arm-hint',
      'stage-plays',
      'stage-backing',
      'stage-left-handed',
    ]) {
      expect(screen.queryByTestId(id), id).toBeNull();
    }
    expect(screen.getByTestId('stage-view')).toHaveAttribute('data-live', 'false');
  });

  it('⛔ plays live only while it follows the armed track, and says so otherwise (TASK-381)', async () => {
    invoke.mockResolvedValue(answer('5', { kind: 'piano', piano: 'grand' }));
    useMixer.setState({ selected: 'k' });
    render(<StagePanel />);
    await waitFor(() => expect(screen.getByTestId('stage-view')).toHaveAttribute('data-song', '5'));
    // Nothing armed: the keys are the song's, and the header says how to play them.
    expect(screen.getByTestId('stage-view')).toHaveAttribute('data-live', 'false');
    expect(screen.getByTestId('stage-arm-hint')).toHaveTextContent(
      'Arm this track to play its keys here',
    );
    // Another track armed: still not this one's keys.
    act(() => {
      project([
        ['k', 'midi', 'Keys'],
        ['p', 'midi', 'Pad', false, true],
      ]);
    });
    expect(screen.getByTestId('stage-view')).toHaveAttribute('data-live', 'false');
    // ⛔ The followed track armed: live.
    act(() => {
      project([
        ['k', 'midi', 'Keys', false, true],
        ['p', 'midi', 'Pad'],
      ]);
    });
    expect(screen.getByTestId('stage-view')).toHaveAttribute('data-live', 'true');
    expect(screen.queryByTestId('stage-arm-hint')).toBeNull();
  });

  it('⛔ follows them all again when every ticked track leaves the project (TASK-437J)', async () => {
    invoke.mockResolvedValue(answer('5', { kind: 'piano', piano: 'grand' }));
    useMixer.setState({ selected: 'k' });
    render(<StagePanel />);
    kitPick('stage-follow', 'k');
    await waitFor(() => expect(asked().at(-1)).toMatchObject({ trackId: 'd' }));
    act(() => {
      project([['k', 'midi', 'Keys']]);
    });
    await waitFor(() => expect(asked().at(-1)).toMatchObject({ trackId: 'k' }));
    expect(asked().at(-1)).not.toHaveProperty('tracks');
    expect(screen.getByTestId('stage-follow')).toHaveTextContent('Keys');
  });
});

/** A guitar's or a bass's stand, as `stage_get` answers it. */
function neck(asset: string, model: string, plays: string, strings: number): StageStand {
  const card = GENERATIONS.instruments.find((c) => c.asset === asset)!;
  return {
    kind: 'guitar',
    card: { asset, model, fretted: card.fretted! },
    plays,
    strings,
  } as StageStand;
}

/** The project's tracks with `soloed` soloed, the guitar `k` among them. */
function soloing(...soloed: string[]): void {
  useArrangement.setState({
    view: {
      tracks: ['k', 'd', 'v'].map((id) => ({
        id,
        kind: 'midi',
        name: id,
        drumKit: false,
        armed: false,
        soloed: soloed.includes(id),
      })),
    } as unknown as ArrangementView,
  });
}

describe('⛔ a guitar’s and a bass’s controls (TASK-374, TASK-375)', () => {
  /** The panel following `k`, standing `stand`. */
  async function standing(stand: StageStand) {
    invoke.mockResolvedValue(answer('5', stand));
    useMixer.setState({ selected: 'k' });
    render(<StagePanel />);
    await waitFor(() => expect(screen.getByTestId('stage-view')).toHaveAttribute('data-song', '5'));
  }

  it('offers a guitar’s Plays, shows the bridge’s reading, and asks for the part chosen', async () => {
    await standing(neck('electric', 'electric', 'melody', 6));
    expect(JSON.parse(screen.getByTestId('stage-view').dataset.instrument!)).toMatchObject({
      kind: 'guitar',
      card: { asset: 'electric', model: 'electric' },
    });
    const plays = screen.getByTestId('stage-plays');
    expect(plays).toHaveAccessibleName('Plays');
    expect(kitOptions('stage-plays')[0]).toEqual(['Chords', 'Melody', 'Counter']);
    expect(kitValue('stage-plays')).toBe('melody');
    invoke.mockResolvedValue(answer('6', neck('electric', 'electric', 'counter', 6)));
    kitPick('stage-plays', 'counter');
    await waitFor(() =>
      expect(asked().at(-1)).toEqual({ trackId: 'k', known: '5', plays: 'counter', tracks: BAND }),
    );
    await waitFor(() => expect(kitValue('stage-plays')).toBe('counter'));
    // ⚠ No key labels on a neck; the finger numbers are its fretting hand's.
    expect(screen.queryByTestId('stage-labels')).toBeNull();
    expect(screen.getByTestId('stage-finger-numbers')).toBeInTheDocument();
    // ⚠ The strings are a bass guitar's alone.
    expect(screen.queryByTestId('stage-strings')).toBeNull();
  });

  it('offers a bass guitar four strings or five, and no Plays', async () => {
    await standing(neck('pluckBass', 'pluckBass', 'bass', 4));
    expect(screen.queryByTestId('stage-plays')).toBeNull();
    const strings = screen.getByTestId('stage-strings');
    expect(strings).toHaveAccessibleName('Strings');
    expect(kitValue('stage-strings')).toBe('4');
    invoke.mockResolvedValue(answer('7', neck('pluckBass', 'pluckBass5', 'bass', 5)));
    kitPick('stage-strings', '5');
    await waitFor(() =>
      expect(asked().at(-1)).toEqual({ trackId: 'k', known: '5', strings: 5, tracks: BAND }),
    );
    await waitFor(() => expect(kitValue('stage-strings')).toBe('5'));
    // ⚠ Four again is no choice at all: the bridge's default.
    kitPick('stage-strings', '4');
    await waitFor(() => expect(asked().at(-1)).toEqual({ trackId: 'k', known: '7', tracks: BAND }));
  });

  it('offers the upright neither Plays nor strings, nor fret wire: it is fretless', async () => {
    await standing(neck('uprightBass', 'uprightBass', 'bass', 4));
    for (const id of ['stage-plays', 'stage-strings', 'stage-fret-wire', 'stage-fret-metal'])
      expect(screen.queryByTestId(id), id).toBeNull();
    expect(screen.getByTestId('stage-backing')).toBeInTheDocument();
  });

  it('⛔ keeps the player’s hand on this machine, and asks the bridge nothing for it', async () => {
    await standing(neck('guitar', 'guitar', 'chords', 6));
    const before = asked().length;
    const hand = screen.getByTestId('stage-left-handed');
    expect(hand).toHaveAttribute('role', 'switch');
    expect(hand).toHaveAccessibleName('Left-handed');
    expect(hand).toHaveAttribute('aria-checked', 'false');
    fireEvent.click(hand);
    expect(usePreferences.getState().stage.leftHanded).toBe(true);
    expect(screen.getByTestId('stage-left-handed')).toHaveAttribute('aria-checked', 'true');
    expect(asked()).toHaveLength(before);
    // ⚠ The steel-string keeps the wire it is built with: nothing to choose.
    expect(screen.queryByTestId('stage-fret-wire')).toBeNull();
  });

  it('⛔ chooses the rock guitar’s fret wire and metal, its own built wire shown first', async () => {
    await standing(neck('distortion', 'rock', 'chords', 6));
    const profile = screen.getByTestId('stage-fret-wire');
    const metal = screen.getByTestId('stage-fret-metal');
    expect(profile).toHaveAccessibleName(/^Fret wire/);
    expect(metal).toHaveAccessibleName('Material');
    expect(kitValue('stage-fret-wire')).toBe('jumbo');
    expect(kitValue('stage-fret-metal')).toBe('nickelSilver');
    expect(kitOptions('stage-fret-wire')[0]).toEqual([
      'Vintage',
      'Narrow-tall',
      'Medium-jumbo',
      'Jumbo',
    ]);
    kitPick('stage-fret-wire', 'narrowTall');
    kitPick('stage-fret-metal', 'stainlessSteel');
    expect(usePreferences.getState().stage.fretWire).toEqual({
      rock: { profile: 'narrowTall', material: 'stainlessSteel' },
    });
    expect(kitValue('stage-fret-wire')).toBe('narrowTall');
  });

  it('⛔ is Backing as the mixer’s own solo: off solos the followed track alone, on lets it go', async () => {
    soloing();
    await standing(neck('electric', 'electric', 'chords', 6));
    const backing = screen.getByTestId('stage-backing');
    expect(backing).toHaveAccessibleName('Backing');
    // Nothing soloed: every other track plays along.
    expect(backing).toHaveAttribute('aria-checked', 'true');
    fireEvent.click(backing);
    // Off: the followed track soloed alone — one operation.
    await waitFor(() => expect(solos).toEqual([['alone', 'k']]));
    // The mixer answers: the followed track soloed alone — Backing off.
    act(() => soloing('k'));
    expect(screen.getByTestId('stage-backing')).toHaveAttribute('aria-checked', 'false');
    fireEvent.click(screen.getByTestId('stage-backing'));
    // On: its lone solo pressed away — one press.
    await waitFor(() =>
      expect(solos).toEqual([
        ['alone', 'k'],
        ['press', 'k', false],
      ]),
    );
  });

  it('⛔ turns Backing off in ONE operation where the track is soloed beside others — one undo, never every solo cleared first (S1-1)', async () => {
    soloing('k', 'v');
    await standing(neck('electric', 'electric', 'chords', 6));
    const backing = screen.getByTestId('stage-backing');
    // ⚠ Soloed beside another, it is heard with that one: Backing on.
    expect(backing).toHaveAttribute('aria-checked', 'true');
    fireEvent.click(backing);
    await waitFor(() => expect(solos).not.toEqual([]));
    // ⚠ Any second operation lands before the count.
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    expect(solos).toEqual([['alone', 'k']]);
  });
});

/** The pads' common default layout: notes 36–51 from the bottom-left pad. */
const PAD_NOTES = Array.from({ length: 16 }, (_, i) => 36 + i);

describe('⛔ the drums (TASK-376)', () => {
  it('⛔ offers the pad controller or the kit over the drums’ own, and asks the bridge for the one chosen', async () => {
    invoke.mockResolvedValue(answer('8', { kind: 'kit', leftHanded: false }));
    useMixer.setState({ selected: 'd' });
    render(<StagePanel />);
    const picker = await screen.findByTestId('stage-instrument');
    expect(picker).toHaveAttribute('aria-description', 'The instrument the stage shows');
    // ⚠ Drums are played by pads or by a drummer: never by the thirteen.
    expect(kitOptions('stage-instrument')[0]).toEqual([
      "The track's instrument",
      'Pad controller',
      'Drum kit',
    ]);
    expect(kitValue('stage-instrument')).toBe('');
    invoke.mockResolvedValue(answer('9', { kind: 'pads', notes: PAD_NOTES }));
    kitPick('stage-instrument', 'pads');
    await waitFor(() =>
      expect(asked().at(-1)).toEqual({
        trackId: 'd',
        known: '8',
        instrument: 'pads',
        tracks: BAND,
      }),
    );
    await waitFor(() =>
      expect(screen.getByTestId('stage-view')).toHaveAttribute(
        'data-instrument',
        JSON.stringify({ kind: 'pads', notes: PAD_NOTES }),
      ),
    );
    expect(kitValue('stage-instrument')).toBe('pads');
  });

  it('⛔ seats a left-handed drummer on this machine, and asks the bridge for the mirrored kit', async () => {
    invoke.mockResolvedValue(answer('8', { kind: 'kit', leftHanded: false }));
    useMixer.setState({ selected: 'd' });
    render(<StagePanel />);
    const hand = await screen.findByTestId('stage-kit-left-handed');
    expect(hand).toHaveAttribute('role', 'switch');
    expect(hand).toHaveAccessibleName('Left-handed');
    expect(hand).toHaveAttribute('aria-checked', 'false');
    invoke.mockResolvedValue(answer('10', { kind: 'kit', leftHanded: true }));
    fireEvent.click(hand);
    expect(usePreferences.getState().stage.kitLeftHanded).toBe(true);
    // ⛔ The kit's plan is the drummer's: asked again, mirrored.
    await waitFor(() => expect(asked().at(-1)).toMatchObject({ trackId: 'd', leftHanded: true }));
    await waitFor(() =>
      expect(screen.getByTestId('stage-view')).toHaveAttribute(
        'data-instrument',
        JSON.stringify({ kind: 'kit', leftHanded: true }),
      ),
    );
    // ⚠ Not the guitarist's hand: that one is its own.
    expect(usePreferences.getState().stage.leftHanded).toBe(false);
    expect(screen.queryByTestId('stage-left-handed')).toBeNull();
  });

  it('plays the pads live while it follows the armed track, and offers them no drummer’s hand', async () => {
    invoke.mockResolvedValue(answer('9', { kind: 'pads', notes: PAD_NOTES }));
    useMixer.setState({ selected: 'd' });
    render(<StagePanel />);
    await waitFor(() => expect(screen.getByTestId('stage-view')).toHaveAttribute('data-song', '9'));
    expect(screen.queryByTestId('stage-kit-left-handed')).toBeNull();
    expect(screen.getByTestId('stage-view')).toHaveAttribute('data-live', 'false');
    expect(screen.getByTestId('stage-arm-hint')).toBeInTheDocument();
    act(() => {
      project([['d', 'midi', 'Drums', true, true]]);
    });
    expect(screen.getByTestId('stage-view')).toHaveAttribute('data-live', 'true');
    expect(screen.queryByTestId('stage-arm-hint')).toBeNull();
  });
});

describe('⛔ the cameras, the quality and the skin (TASK-377)', () => {
  it('⛔ is the scope the stage’s own keys answer in', () => {
    render(<StagePanel />);
    expect(screen.getByTestId('stage-panel')).toHaveAttribute('data-shortcut-scope', 'stage');
  });

  it('⛔ offers what stands its Front, Top and Side and its hand shots, in V’s order', async () => {
    invoke.mockResolvedValue(answer('5', { kind: 'piano', piano: 'grand' }));
    useMixer.setState({ selected: 'k' });
    render(<StagePanel />);
    const view = await screen.findByTestId('stage-view-shot');
    expect(view).toHaveAccessibleName(/^View/);
    expect(kitOptions('stage-view-shot')[0]).toEqual([
      'Front',
      'Top',
      'Side',
      'Left hand',
      'Right hand',
    ]);
    expect(kitValue('stage-view-shot')).toBe('front');
    kitPick('stage-view-shot', 'rightHand');
    expect(useStageShot.getState().view).toBe('rightHand');
    expect(kitValue('stage-view-shot')).toBe('rightHand');
  });

  it('offers the kit its hands and feet, and shows a piano’s hand shot there as Front', async () => {
    invoke.mockResolvedValue(answer('8', { kind: 'kit', leftHanded: false }));
    useMixer.setState({ selected: 'd' });
    act(() => useStageShot.setState({ view: 'leftHand' }));
    render(<StagePanel />);
    await waitFor(() =>
      expect(kitOptions('stage-view-shot')[1]).toEqual(['front', 'top', 'side', 'hands', 'feet']),
    );
    expect(kitValue('stage-view-shot')).toBe('front');
  });

  it('⛔ sets the quality and the skin tone on this machine', async () => {
    invoke.mockResolvedValue(answer('5', { kind: 'piano', piano: 'grand' }));
    useMixer.setState({ selected: 'k' });
    render(<StagePanel />);
    const quality = await screen.findByTestId('stage-quality');
    expect(quality).toHaveAccessibleName('Quality');
    expect(kitOptions('stage-quality')).toEqual([
      ['Auto', 'High', 'Medium', 'Low'],
      ['auto', 'high', 'medium', 'low'],
    ]);
    expect(kitValue('stage-quality')).toBe('auto');
    kitPick('stage-quality', 'medium');
    const skin = screen.getByTestId('stage-skin-tone');
    expect(skin).toHaveAccessibleName('Skin tone');
    expect(kitOptions('stage-skin-tone')[1]).toEqual(['1', '2', '3', '4', '5', '6']);
    expect(kitValue('stage-skin-tone')).toBe('3');
    kitPick('stage-skin-tone', '5');
    expect(usePreferences.getState().stage).toMatchObject({ quality: 'medium', skinTone: 5 });
  });
});
