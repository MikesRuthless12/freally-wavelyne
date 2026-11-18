/**
 * ⛔ The track the stage follows (TASK-372): which one, what the bridge answers for it, and when
 * it is asked again — each time the project changes, and never a song twice.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { ArrangementTrack } from '../bindings/ArrangementTrack';
import type { Arrangement, HandPlan } from '../bindings/score';
import type { StageAnswer, StageSongAnswer, StageStand } from '../score/lib/bridge-types';
import GENERATIONS from '../score/test/ipc-generations.json';
import type * as TransportModule from '../score/state/transport';
import { useScoreTransport } from '../score/state/transport';
import { DEFAULT_PLAYING, useMidi } from '../state/midi';
import { resetPreferencesForTest } from '../state/preferences';
import { setKitLeftHanded } from './settings';
import {
  chooseInstrument,
  chooseParts,
  choosePlays,
  chooseStrings,
  followTrack,
  followedTrack,
  instrumentFor,
  midiTracks,
  playsOf,
  refreshStage,
  resetFollowForTest,
  stageSongOf,
  tickedTracks,
  useStageFollow,
  watchStage,
  type FollowParts,
} from './follow';

const { invoke, follows } = vi.hoisted(() => ({
  invoke: vi.fn(),
  follows: { started: 0, stopped: 0 },
}));
vi.mock('../score/lib/ipc', () => ({ invoke }));
vi.mock('../score/state/transport', async (importOriginal) => {
  const real = await importOriginal<typeof TransportModule>();
  return {
    ...real,
    followTransport: () => {
      follows.started += 1;
      return () => {
        follows.stopped += 1;
      };
    },
  };
});

const track = (id: string, kind: string, name = id, drumKit = false) =>
  ({ id, kind, name, drumKit }) as unknown as ArrangementTrack;

/** An answer for a song of revision `id`: `given`, or a grand with nothing to play. */
function answer(id: string, given: StageSongAnswer | null): StageAnswer {
  return {
    revision: id,
    song: given ?? {
      arrangement: { id, bpm: 120, loopTicks: 7680, parts: [] } as unknown as Arrangement,
      handPlan: { arrangementId: id, events: [] } as unknown as HandPlan,
      stand: { kind: 'piano', piano: 'grand' },
    },
  };
}

const song = (id: string) => answer(id, null);

const asks = () => invoke.mock.calls.filter(([command]) => command === 'stage_get');

beforeEach(() => {
  invoke.mockReset();
  resetFollowForTest();
  resetPreferencesForTest();
  follows.started = 0;
  follows.stopped = 0;
  useScoreTransport.setState({ state: null });
});

describe('which track the stage follows', () => {
  const tracks = midiTracks([
    track('a', 'audio', 'Vox'),
    track('k', 'midi', 'Keys'),
    track('g', 'group', 'Bus'),
    track('d', 'midi', 'Drums', true),
  ]);

  it('lists the MIDI tracks alone, in the arrangement’s order, by name', () => {
    expect(tracks).toEqual([
      { trackId: 'k', name: 'Keys' },
      { trackId: 'd', name: 'Drums' },
    ]);
  });

  it('⛔ ticks every MIDI track by default, and the ones ticked once chosen (TASK-437J)', () => {
    expect(tickedTracks('all', tracks)).toEqual(['k', 'd']);
    expect(tickedTracks(['d'], tracks)).toEqual(['d']);
    // ⚠ In the arrangement's order, and a tick for a track not there (deleted, another
    // project's) dropped.
    expect(tickedTracks(['d', 'gone', 'k'], tracks)).toEqual(['k', 'd']);
    expect(tickedTracks([], tracks)).toEqual([]);
    // ⚠ Every one ticked gone: All again, as a pick gone followed the selection again.
    expect(tickedTracks(['gone'], tracks)).toEqual(['k', 'd']);
  });

  it('⛔ is led by the selected track while it is ticked, else the first ticked, else none', () => {
    const lead = (parts: FollowParts, selected: string | null, from = tracks) =>
      followedTrack(tickedTracks(parts, from), selected);
    expect(lead('all', 'd')).toBe('d');
    expect(lead('all', 'k')).toBe('k');
    // The selection is not a MIDI track, or not ticked: the first ticked leads.
    expect(lead('all', 'a')).toBe('k');
    expect(lead('all', null)).toBe('k');
    expect(lead(['d'], 'k')).toBe('d');
    // Nothing ticked, or no MIDI track: nothing to follow, so the stage asks for one.
    expect(lead([], 'k')).toBeNull();
    expect(lead('all', 'k', [])).toBeNull();
  });

  it('keeps what is ticked for the session, All by default', () => {
    expect(useStageFollow.getState().parts).toBe('all');
    chooseParts(['d']);
    expect(useStageFollow.getState().parts).toEqual(['d']);
    chooseParts('all');
    expect(useStageFollow.getState().parts).toBe('all');
  });
});

describe('what stands', () => {
  it('stands the kit for a drum kit, and the grand for any other MIDI track', () => {
    expect(instrumentFor({ kind: 'kit', leftHanded: false })).toEqual({
      kind: 'kit',
      leftHanded: false,
    });
    expect(instrumentFor({ kind: 'piano', piano: 'grand' })).toEqual({
      kind: 'piano',
      piano: 'grand',
    });
    // ⛔ A keyboard of the other families stands as itself (TASK-951, TASK-952) …
    expect(instrumentFor({ kind: 'piano', piano: 'harpsichord' })).toEqual({
      kind: 'piano',
      piano: 'harpsichord',
    });
    expect(instrumentFor({ kind: 'piano', piano: 'synth' })).toEqual({
      kind: 'piano',
      piano: 'synth',
    });
    // ⚠ … and a keyboard this stage has no model for stands the grand rather than nothing.
    expect(instrumentFor({ kind: 'piano', piano: 'spinet' })).toEqual({
      kind: 'piano',
      piano: 'grand',
    });
  });

  it('⛔ stands a guitar or a bass by the card the bridge sends (TASK-374, TASK-375)', () => {
    const card = GENERATIONS.instruments.find((c) => c.asset === 'slapBass')!;
    const stand: StageStand = {
      kind: 'guitar',
      card: { asset: 'slapBass', model: 'pluckBass5', fretted: card.fretted },
      plays: 'bass',
      strings: 5,
    } as StageStand;
    expect(instrumentFor(stand)).toEqual({
      kind: 'guitar',
      card: { asset: 'slapBass', model: 'pluckBass5', fretted: card.fretted },
    });
    expect(playsOf(stand)).toBe('bass');
    expect(playsOf({ kind: 'piano', piano: 'grand' })).toBeNull();
    expect(playsOf(null)).toBeNull();
  });

  it('plays the song with no loop of its own: the clock goes round the brace', () => {
    const played = stageSongOf(song('5').song!);
    expect(played.arrangement.loopTicks).toBe(0);
    expect(played.arrangement.id).toBe('5');
  });
});

describe('⛔ asking the bridge', () => {
  it('asks for the followed track, and stands what it answers', async () => {
    invoke.mockResolvedValueOnce(
      answer('9', {
        arrangement: { id: '9', bpm: 100, loopTicks: 3840, parts: [] } as unknown as Arrangement,
        handPlan: { arrangementId: '9', events: [] } as unknown as HandPlan,
        stand: { kind: 'kit', leftHanded: false },
      }),
    );
    await followTrack('d');
    expect(asks()).toEqual([['stage_get', { trackId: 'd' }]]);
    const { input, revision } = useStageFollow.getState();
    expect(revision).toBe('9');
    expect(input?.instrument).toEqual({ kind: 'kit', leftHanded: false });
    expect(input?.song?.arrangement.loopTicks).toBe(0);
  });

  it('says what it holds, and keeps it when the bridge says it is the same song', async () => {
    invoke.mockResolvedValueOnce(song('4'));
    await followTrack('k');
    const held = useStageFollow.getState().input;
    invoke.mockResolvedValueOnce({ revision: '4', song: null } satisfies StageAnswer);
    await refreshStage();
    expect(asks()[1]).toEqual(['stage_get', { trackId: 'k', known: '4' }]);
    // ⛔ The same object: the stage is not told the song again.
    expect(useStageFollow.getState().input).toBe(held);
  });

  it('follows nothing when the track is no longer a MIDI track', async () => {
    invoke.mockResolvedValueOnce(song('4'));
    await followTrack('k');
    invoke.mockResolvedValueOnce({ revision: null, song: null } satisfies StageAnswer);
    await refreshStage();
    expect(useStageFollow.getState().input).toBeNull();
  });

  it('drops an answer for a track it no longer follows', async () => {
    let release: (value: StageAnswer) => void = () => undefined;
    invoke.mockImplementationOnce(
      () =>
        new Promise<StageAnswer>((resolve) => {
          release = resolve;
        }),
    );
    invoke.mockResolvedValueOnce(song('2'));
    const first = followTrack('k');
    const second = followTrack('d');
    release(song('1'));
    await Promise.all([first, second]);
    expect(useStageFollow.getState().trackId).toBe('d');
    expect(useStageFollow.getState().revision).toBe('2');
  });

  it('⛔ holds the bridge’s refusal of a track past the stage’s bound, by name, until a song comes (R1-5)', async () => {
    invoke.mockResolvedValueOnce(song('4'));
    await followTrack('k');
    const tooMany = { notes: 5000, most: 4096 };
    invoke.mockResolvedValueOnce({ revision: '5', song: null, tooMany } satisfies StageAnswer);
    await refreshStage();
    expect(useStageFollow.getState()).toMatchObject({ revision: '5', tooMany });
    // ⚠ What stood stands on, songless, behind the panel's word.
    expect(useStageFollow.getState().input).toEqual({
      song: null,
      instrument: { kind: 'piano', piano: 'grand' },
    });
    // Asked again unchanged: answered by name, and the refusal held.
    invoke.mockResolvedValueOnce({ revision: '5', song: null } satisfies StageAnswer);
    await refreshStage();
    expect(asks().at(-1)).toEqual(['stage_get', { trackId: 'k', known: '5' }]);
    expect(useStageFollow.getState().tooMany).toEqual(tooMany);
    // An edit brings it under: the song, and no refusal.
    invoke.mockResolvedValueOnce(song('6'));
    await refreshStage();
    expect(useStageFollow.getState()).toMatchObject({ revision: '6', tooMany: null });
    // …and another track starts with none.
    invoke.mockResolvedValueOnce({ revision: '7', song: null, tooMany } satisfies StageAnswer);
    await refreshStage();
    invoke.mockReturnValueOnce(new Promise(() => {}));
    void followTrack('d');
    expect(useStageFollow.getState().tooMany).toBeNull();
  });

  it('⛔ asks for the tracks ticked with the lead, and only when there are others (TASK-437J)', async () => {
    invoke.mockResolvedValueOnce(song('4'));
    await followTrack('k', ['k']);
    // One ticked: the one track's song, asked as it always was.
    expect(asks().at(-1)).toEqual(['stage_get', { trackId: 'k' }]);
    invoke.mockResolvedValueOnce(song('5'));
    await followTrack('k', ['k', 'd', 'm']);
    expect(asks().at(-1)).toEqual([
      'stage_get',
      { trackId: 'k', known: '4', tracks: ['k', 'd', 'm'] },
    ]);
    // ⚠ The same lead: its song stands on until the band's is answered, then the band's.
    expect(useStageFollow.getState().revision).toBe('5');
    // The same band again asks nothing.
    await followTrack('k', ['k', 'd', 'm']);
    expect(asks()).toHaveLength(2);
  });

  it('⛔ drops an answer for a band it no longer plays (TASK-437J)', async () => {
    invoke.mockResolvedValueOnce(song('4'));
    await followTrack('k', ['k']);
    let release: (value: StageAnswer) => void = () => undefined;
    invoke.mockImplementationOnce(
      () =>
        new Promise<StageAnswer>((resolve) => {
          release = resolve;
        }),
    );
    invoke.mockResolvedValueOnce(song('6'));
    // ⚠ Every revision the stage was given, so a stale band's song shown for a moment is seen.
    const given: (string | null)[] = [];
    const stop = useStageFollow.subscribe((state, before) => {
      if (state.revision !== before.revision) given.push(state.revision);
    });
    const first = followTrack('k', ['k', 'd']);
    const second = followTrack('k', ['k', 'm']);
    release(song('5'));
    await Promise.all([first, second]);
    stop();
    expect(given).toEqual(['6']);
    expect(useStageFollow.getState().ticked).toEqual(['k', 'm']);
    expect(asks().at(-1)?.[1]).toMatchObject({ tracks: ['k', 'm'] });
  });

  it('keeps what it has when the bridge cannot be reached', async () => {
    invoke.mockResolvedValueOnce(song('4'));
    await followTrack('k');
    invoke.mockRejectedValueOnce(new Error('bridge.unavailable'));
    await refreshStage();
    expect(useStageFollow.getState().revision).toBe('4');
  });
});

describe('⛔ the instrument the header chooses (TASK-373 to TASK-375)', () => {
  it('asks for the chosen instrument for that track alone, and stands what the bridge answers', async () => {
    invoke.mockResolvedValue(song('4'));
    await followTrack('k');
    expect(useStageFollow.getState().instruments).toEqual({});
    invoke.mockResolvedValueOnce(
      answer('5', {
        ...song('5').song!,
        stand: { kind: 'piano', piano: 'upright' },
      }),
    );
    await chooseInstrument('k', 'upright');
    // ⛔ Asked again at once, with the song held named: the bridge answers a new one.
    expect(asks().at(-1)).toEqual([
      'stage_get',
      { trackId: 'k', known: '4', instrument: 'upright' },
    ]);
    expect(useStageFollow.getState().input?.instrument).toEqual({
      kind: 'piano',
      piano: 'upright',
    });
    expect(useStageFollow.getState().instruments).toEqual({ k: 'upright' });
    // ⚠ Another track has the instrument's own until it is chosen for.
    await followTrack('d');
    expect(asks().at(-1)).toEqual(['stage_get', { trackId: 'd' }]);
    // …and back to the track it was chosen for, the choice still stands.
    await followTrack('k');
    expect(asks().at(-1)).toEqual(['stage_get', { trackId: 'k', instrument: 'upright' }]);
  });

  it('goes back to the instrument’s own', async () => {
    invoke.mockResolvedValue(song('4'));
    await followTrack('k');
    await chooseInstrument('k', 'slapBass');
    await chooseInstrument('k', null);
    expect(useStageFollow.getState().instruments).toEqual({});
    expect(asks().at(-1)?.[1]).not.toHaveProperty('instrument');
  });

  it('asks nothing when the choice is for a track the stage does not follow', async () => {
    invoke.mockResolvedValue(song('4'));
    await followTrack('k');
    const before = asks().length;
    await chooseInstrument('x', 'acoustic');
    await choosePlays('x', 'melody');
    await chooseStrings('x', 5);
    expect(asks()).toHaveLength(before);
    expect(useStageFollow.getState().instruments).toEqual({ x: 'acoustic' });
    expect(useStageFollow.getState().plays).toEqual({ x: 'melody' });
    expect(useStageFollow.getState().strings).toEqual({ x: 5 });
  });
});

describe('⛔ what a guitar plays the track as, and a bass guitar’s strings (TASK-374, TASK-375)', () => {
  it('asks for the part chosen, for that track alone, and goes back to the bridge’s reading', async () => {
    invoke.mockResolvedValue(song('4'));
    await followTrack('k');
    await choosePlays('k', 'counter');
    expect(asks().at(-1)).toEqual(['stage_get', { trackId: 'k', known: '4', plays: 'counter' }]);
    await followTrack('d');
    expect(asks().at(-1)).toEqual(['stage_get', { trackId: 'd' }]);
    await followTrack('k');
    expect(asks().at(-1)).toEqual(['stage_get', { trackId: 'k', plays: 'counter' }]);
    await choosePlays('k', null);
    expect(asks().at(-1)?.[1]).not.toHaveProperty('plays');
  });

  it('asks for five strings, and four again as no choice at all', async () => {
    invoke.mockResolvedValue(song('4'));
    await followTrack('k');
    await chooseStrings('k', 5);
    expect(asks().at(-1)).toEqual(['stage_get', { trackId: 'k', known: '4', strings: 5 }]);
    await chooseStrings('k', 4);
    expect(useStageFollow.getState().strings).toEqual({});
    expect(asks().at(-1)?.[1]).not.toHaveProperty('strings');
  });

  it('keeps what the bridge stood, for the header to show', async () => {
    const card = GENERATIONS.instruments.find((c) => c.asset === 'electric')!;
    const stand = {
      kind: 'guitar',
      card: { asset: 'electric', model: 'electric', fretted: card.fretted! },
      plays: 'melody',
      strings: 6,
    } as StageStand;
    invoke.mockResolvedValueOnce(answer('4', { ...song('4').song!, stand }));
    await followTrack('k');
    expect(useStageFollow.getState().stand).toEqual(stand);
    // ⚠ Nothing to follow: nothing stood.
    invoke.mockResolvedValueOnce({ revision: null, song: null } satisfies StageAnswer);
    await refreshStage();
    expect(useStageFollow.getState().stand).toBeNull();
  });
});

describe('⛔ the feeds start with the stage, once, and stop with it', () => {
  it('starts the transport’s feed for the first watcher, and asks again when the project changes', async () => {
    invoke.mockResolvedValue(song('4'));
    const stopA = watchStage();
    const stopB = watchStage();
    expect(follows.started).toBe(1);
    await followTrack('k');
    const before = asks().length;
    useScoreTransport.setState({
      state: { playing: false, tick: 0, bpm: 120, loopStart: 0, loopTicks: 0, arrangementId: '77' },
    });
    await vi.waitFor(() => expect(asks().length).toBe(before + 1));
    expect(asks().at(-1)).toEqual(['stage_get', { trackId: 'k', known: '4' }]);
    stopA();
    expect(follows.stopped).toBe(0);
    stopB();
    expect(follows.stopped).toBe(1);
    // ⚠ Unwatched, a project change asks nothing.
    useScoreTransport.setState({
      state: { playing: false, tick: 0, bpm: 120, loopStart: 0, loopTicks: 0, arrangementId: '78' },
    });
    await Promise.resolve();
    expect(asks().length).toBe(before + 1);
  });
});

describe('a stage opened again', () => {
  it('asks once as its feeds start, so a change made while it was closed is seen', async () => {
    invoke.mockResolvedValue(song('4'));
    await followTrack('k');
    const before = asks().length;
    const stop = watchStage();
    await vi.waitFor(() => expect(asks().length).toBe(before + 1));
    expect(asks().at(-1)).toEqual(['stage_get', { trackId: 'k', known: '4' }]);
    stop();
  });
});

/** The pads' common default layout: notes 36–51 from the bottom-left pad. */
const DEFAULT_LAYOUT = Array.from({ length: 16 }, (_, i) => 36 + i);

describe('⛔ the drums (TASK-376)', () => {
  it('stands the pad controller by the layout the bridge planned its fingers on', () => {
    expect(instrumentFor({ kind: 'pads', notes: DEFAULT_LAYOUT })).toEqual({
      kind: 'pads',
      notes: DEFAULT_LAYOUT,
    });
    expect(instrumentFor({ kind: 'kit', leftHanded: true })).toEqual({
      kind: 'kit',
      leftHanded: true,
    });
  });

  it('asks for the pad controller or the kit for a drum track, for that track alone', async () => {
    invoke.mockResolvedValue(song('4'));
    await followTrack('d');
    invoke.mockResolvedValueOnce(
      answer('5', { ...song('5').song!, stand: { kind: 'pads', notes: DEFAULT_LAYOUT } }),
    );
    await chooseInstrument('d', 'pads');
    expect(asks().at(-1)).toEqual(['stage_get', { trackId: 'd', known: '4', instrument: 'pads' }]);
    expect(useStageFollow.getState().input?.instrument).toEqual({
      kind: 'pads',
      notes: DEFAULT_LAYOUT,
    });
    await chooseInstrument('d', 'kit');
    expect(asks().at(-1)?.[1]).toMatchObject({ instrument: 'kit' });
    expect(useStageFollow.getState().instruments).toEqual({ d: 'kit' });
  });

  it('⛔ asks for a left-handed drummer while this machine keeps one, and asks again as it changes', async () => {
    invoke.mockResolvedValue(song('4'));
    const stop = watchStage();
    await followTrack('d');
    expect(asks().at(-1)?.[1]).not.toHaveProperty('leftHanded');
    const before = asks().length;
    // ⛔ The kit's plan is made for the drummer's hand: the bridge is asked for it at once.
    setKitLeftHanded(true);
    await vi.waitFor(() => expect(asks().length).toBe(before + 1));
    expect(asks().at(-1)).toEqual(['stage_get', { trackId: 'd', known: '4', leftHanded: true }]);
    setKitLeftHanded(false);
    await vi.waitFor(() => expect(asks().length).toBe(before + 2));
    expect(asks().at(-1)?.[1]).not.toHaveProperty('leftHanded');
    stop();
  });
});

describe('⛔ the pad controller (TASK-380C)', () => {
  it('asks for the pads on the layout and fingers this machine keeps, and again as they change', async () => {
    invoke.mockResolvedValue(song('4'));
    useMidi.setState({ status: null });
    const stop = watchStage();
    await followTrack('d');
    expect(asks().at(-1)?.[1]).not.toHaveProperty('padLayout');
    const before = asks().length;
    const pads = { learned: null, layout: 'performance' as const, fingers: 'thumbs' as const };
    useMidi.setState({
      status: {
        chosen: null,
        link: 'off',
        reason: null,
        notes: 0,
        armed: true,
        unsaved: false,
        playing: DEFAULT_PLAYING,
        pads,
      },
    });
    await vi.waitFor(() => expect(asks().length).toBe(before + 1));
    expect(asks().at(-1)).toEqual([
      'stage_get',
      { trackId: 'd', known: '4', padLayout: 'performance', padFingers: 'thumbs' },
    ]);
    stop();
    useMidi.setState({ status: null });
  });
});
