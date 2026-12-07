/**
 * ⛔⛔ **THE TRACK THE STAGE FOLLOWS** — Phase M3, TASK-372 (PRD FR-092, § 8.10).
 *
 * Handscore's stage held one song. Wavelyne's follows **the MIDI tracks the header's *Follow*
 * ticks** ([`chooseParts`], TASK-437J: *All* by default), led by the track selected in the
 * arrangement and the mixer while it is ticked, else the first ticked ([`followedTrack`]): what
 * stands is the lead's, and on a piano the other ticked tracks play with it. The bridge's
 * `stage_get` answers them as the song the stage plays (`crates/wavelyne-app/src/score/stage.rs`): its notes, the
 * hands' plan made for them, and what stands. This module asks it, keeps the answer as the
 * [`StageInput`] `StageView` plays, and asks again whenever the project changes.
 *
 * - ⛔ **Asked again on every change, sent again only on a new song.** `transport_get`'s
 *   `arrangementId` moves with every edit — a fader frame too — so the page asks each time and
 *   says which revision it holds (`known`); the bridge answers a song it already has by name
 *   alone, and nothing is planned twice. ⚠ One question out, one owed (`lib/coalesced.ts`).
 * - ⛔ **The feeds start with the stage, and stop with it** ([`watchStage`]), counted, so a
 *   stage that is not on screen asks nothing (`score/mount.ts` waited for exactly this): the
 *   transport into [`scoreClock`], which the stage reads every frame, and the follow above.
 * - ⚠ **What is ticked is session state**, as the editor's face and the arrangement's zoom are:
 *   which tracks the producer is watching is not part of the song, and a track's id means nothing
 *   in another project — a tick naming a track that is not there is dropped.
 * - ⛔ **So is what the header chose for each track** (TASK-373 to TASK-376): the instrument the
 *   stage shows for it — for a drum track, the pad controller or the kit — ([`chooseInstrument`]),
 *   what a guitar plays it as ([`choosePlays`]) and a bass guitar's strings ([`chooseStrings`]) —
 *   each a question `stage_get` answers, never an answer of the page's.
 * - ⛔ **A left-handed drummer is this machine's** (TASK-376, `Preferences.stage.kitLeftHanded`),
 *   and asked with every question: unlike a guitarist's hand, which the page mirrors, the kit's IS
 *   its plan (every limb its other side's), so the bridge plans it — and a change asks again.
 */

import { create } from 'zustand';
import { useShallow } from 'zustand/react/shallow';
import { useMemo } from 'react';

import type { ArrangementTrack } from '../bindings/ArrangementTrack';
import { sourcesOf, type TrackSource } from '../components/mixer/trackSources';
import { coalesced } from '../lib/coalesced';
import { readMidiStatus, useMidi } from '../state/midi';
import { usePreferences } from '../state/preferences';
import { useArrangement } from '../state/seam';
import type {
  StageAnswer,
  StageSongAnswer,
  StageStand,
  StageTooMany,
} from '../score/lib/bridge-types';
import { invoke } from '../score/lib/ipc';
import { shareScoreClock } from '../score/state/clockFeed';
import { useScoreTransport } from '../score/state/transport';
import type { PartKind } from '../bindings/score';
import type { BassStrings, FrettedId, GuitarPart } from './guitars/ids';
import type { StageInput, StageInstrument, StageSong } from './input';
import { isPiano, type PianoId } from './pianos/ids';
import { isTouchModel, type TouchModelId } from './touch/ids';

/** A MIDI track the stage can follow, as its picker lists it — the mixer's picker's own shape. */
export type FollowableTrack = TrackSource;

/** ⛔ The project's MIDI tracks, in the arrangement's order — and nothing else (no audio, no group). */
export function midiTracks(tracks: readonly ArrangementTrack[]): FollowableTrack[] {
  return tracks
    .filter((track) => track.kind === 'midi')
    .map((track) => ({ trackId: track.id, name: track.name }));
}

/**
 * The MIDI tracks, for the picker. ⚠ Flat strings through `useShallow`, so only a track added,
 * removed, renamed or re-kinded re-renders the stage's header — not every arrangement read
 * (`mixer/trackSources.ts`' rule).
 */
export function useMidiTracks(): readonly FollowableTrack[] {
  const flat = useArrangement(
    useShallow((state) =>
      midiTracks(state.view?.tracks ?? []).flatMap((track) => [track.trackId, track.name]),
    ),
  );
  return useMemo(() => sourcesOf(flat), [flat]);
}

/**
 * ⛔⛔ **WHAT *FOLLOW* TICKS — TASK-437J** (the owner: *"select all 4 at the same time,
 * melody/chords/bassline/counter to play altogether for the piano or any instrument"*; his answer:
 * *tick any parts, All by default*): every MIDI track (`'all'`, the default — so a track added
 * joins), or the ones ticked.
 */
export type FollowParts = 'all' | readonly string[];

/**
 * ⛔ The ticked tracks that are still MIDI tracks, in the arrangement's order. ⚠ Every one ticked
 * gone (deleted, or another project's) is *All* again, as a pick gone followed the selection
 * again; nothing ticked is nothing (the producer unticked them all).
 */
export function tickedTracks(parts: FollowParts, tracks: readonly FollowableTrack[]): string[] {
  const ids = tracks.map((track) => track.trackId);
  if (parts === 'all') return ids;
  const ticked = ids.filter((id) => parts.includes(id));
  return ticked.length === 0 && parts.length > 0 ? ids : ticked;
}

/**
 * ⛔ **The track the stage follows — the lead** of the `ticked` ([`tickedTracks`]): the selected
 * track while it is ticked, else the first track ticked, else none — and then the stage asks for
 * one (§ 8.10's *Empty*). ⚠ What stands is the lead's ([`chooseInstrument`] is for it), and on a
 * piano the other ticked tracks play with it (`stage.rs`' `band_of`).
 */
export function followedTrack(ticked: readonly string[], selected: string | null): string | null {
  if (selected !== null && ticked.includes(selected)) return selected;
  return ticked[0] ?? null;
}

/**
 * ⛔ **What stands, as the stage spells it.** The bridge decides (`stage.rs`' `stand_of`, the one
 * function TASK-373 to TASK-376 extend) and plans the hands for it; this only reads its answer.
 * ⚠ A piano this stage has no model for stands the grand, never nothing; a guitar's card is the
 * stage's to check (`Stage.setGuitar` stands the piano for a neck it has no model of).
 */
export function instrumentFor(stand: StageStand): StageInstrument {
  if (stand.kind === 'kit') return { kind: 'kit', leftHanded: stand.leftHanded };
  // ⛔ TASK-376: the layout the bridge planned the fingers on, which colours and plays each pad.
  if (stand.kind === 'pads') return { kind: 'pads', notes: stand.notes };
  if (stand.kind === 'guitar') return { kind: 'guitar', card: stand.card };
  // ⛔ Phase M14.2: a touched family's model this stage has, else the grand.
  if (stand.kind === 'touch') {
    return isTouchModel(stand.model)
      ? { kind: 'touch', model: stand.model }
      : { kind: 'piano', piano: 'grand' };
  }
  return { kind: 'piano', piano: isPiano(stand.piano) ? stand.piano : 'grand' };
}

/**
 * ⛔ **The answered song as the stage plays it: with no loop of its own.** The bridge's
 * arrangement carries Handscore's `loopTicks` (its whole length); the stage's layers would go
 * round it from 0. Wavelyne's loop is the transport's brace, and the clock goes round it
 * (`time.ts`), so the song is given none.
 */
export function stageSongOf(answer: StageSongAnswer): StageSong {
  return {
    arrangement: { ...answer.arrangement, loopTicks: 0 },
    handPlan: answer.handPlan,
    tags: answer.tags ?? [],
  };
}

/** An instrument the stage can stand, by its asset id: a piano, a guitar or a bass. */
export type StageModelId = PianoId | FrettedId | TouchModelId;

/**
 * ⛔ **What can play a drum track's drums** (TASK-376), as `stage_get`'s `instrument` names them:
 * the 16-pad controller, or the studio kit. ⚠ Stands, not instruments: offered only for drums,
 * and the bridge stands a melodic track's own instrument when one is asked of it.
 */
export const DRUM_STANDS = ['pads', 'kit'] as const;
export type DrumStandId = (typeof DRUM_STANDS)[number];
export const isDrumStand = (id: string): id is DrumStandId =>
  (DRUM_STANDS as readonly string[]).includes(id);

/** What the header can ask to stand for a track: one of the thirteen, or the pads or the kit. */
export type StageChoice = StageModelId | DrumStandId;

interface StageFollow {
  /** ⛔ What *Follow* ticks (TASK-437J), *All* by default. Session state (module note). */
  readonly parts: FollowParts;
  /**
   * ⛔ The instrument the header chose for each track (TASK-373 to TASK-376), by its asset id — or
   * the pads or the kit, for a drum track: absent, its instrument's own. ⚠ Session state, as the
   * pick is — a track's id means nothing in another project.
   */
  readonly instruments: Readonly<Record<string, StageChoice>>;
  /** ⛔ What a guitar plays each track as — *Plays* (TASK-374): absent, the bridge's reading. */
  readonly plays: Readonly<Record<string, GuitarPart>>;
  /** ⛔ A bass guitar's strings for each track (TASK-375): absent, four. */
  readonly strings: Readonly<Record<string, BassStrings>>;
  /** The track asked about. */
  readonly trackId: string | null;
  /** ⛔ The tracks ticked with it (TASK-437J), asked as `stage_get`'s `tracks` when more than it. */
  readonly ticked: readonly string[];
  /** What the stage plays for it, or `null` — not answered yet, or nothing to follow. */
  readonly input: StageInput | null;
  /**
   * ⛔ What the bridge stood for it, as it said it (`stage_get`'s `stand`): what a guitar plays
   * the track as and on how many strings, which the header shows — the bridge's reading where the
   * producer chose nothing.
   */
  readonly stand: StageStand | null;
  /** Which song `input` is (`stage_get`'s revision), sent back as `known`. */
  readonly revision: string | null;
  /**
   * ⛔ The bridge's refusal of the followed track (R1-5): more notes than the stage plays — so
   * nothing planned, and the panel says so in the stage's place. `null`: none.
   */
  readonly tooMany: StageTooMany | null;
}

/** What the header chose, per track: kept while the stage follows another. */
type Chosen = Pick<StageFollow, 'parts' | 'instruments' | 'plays' | 'strings'>;

const NOTHING: Omit<StageFollow, keyof Chosen> = {
  trackId: null,
  ticked: [],
  input: null,
  stand: null,
  revision: null,
  tooMany: null,
};

/**
 * ⛔ **What stood, with no song** (R1-3, the M3 review): the instrument kept and the song taken
 * away, until the bridge says what stands for what is followed now — never the grand in between.
 *
 * ⛔ **One with no song to lose is handed back AS IT IS** — F2P-5, round two of the same review.
 * ▶ A new object each time is a new `play` for the stage (`StageView`'s effect follows the
 * input), so every hide, every track followed again and every refusal (R1-5: each edit of a
 * track past the bound) stood the piano that already stood again.
 */
const songless = (input: StageInput | null): StageInput | null =>
  input === null || input.song === null ? input : { song: null, instrument: input.instrument };

const NONE_CHOSEN: Chosen = { parts: 'all', instruments: {}, plays: {}, strings: {} };

export const useStageFollow = create<StageFollow>(() => ({ ...NONE_CHOSEN, ...NOTHING }));

/** `record` with `trackId`'s entry `value`, or without one (`null`). */
function withChoice<T>(
  record: Readonly<Record<string, T>>,
  trackId: string,
  value: T | null,
): Record<string, T> {
  const out: Record<string, T> = { ...record };
  if (value === null) delete out[trackId];
  else out[trackId] = value;
  return out;
}

/** ⚠ A choice changes the song only for the track followed now: that one is asked for at once. */
function askedFor(trackId: string): Promise<void> {
  return useStageFollow.getState().trackId === trackId ? asking.run() : Promise.resolve();
}

/**
 * ⛔ **The header's instrument for `trackId`** (TASK-373 to TASK-375), or `null` for its
 * instrument's own: kept for that track alone — another track keeps its own until it is chosen
 * for — and, for the track followed now, asked for at once. ⚠ The bridge decides what stands
 * (`stand_of`), so a choice is a question, never the answer: the stage stands it when `stage_get`
 * says so. ⚠ The look and the hands only: the track still sounds through its own instrument.
 */
export function chooseInstrument(trackId: string, instrument: StageChoice | null): Promise<void> {
  useStageFollow.setState({
    instruments: withChoice(useStageFollow.getState().instruments, trackId, instrument),
  });
  return askedFor(trackId);
}

/**
 * ⛔ **What a guitar plays `trackId` as — *Plays*** (TASK-374, Handscore's FR-063): the Chords
 * (strummed, or fingerpicked by its way of playing) or a line, picked — or `null`, the bridge's own
 * reading of the track (the Chords where it strikes chords, the Melody where it does not).
 */
export function choosePlays(trackId: string, part: GuitarPart | null): Promise<void> {
  useStageFollow.setState({ plays: withChoice(useStageFollow.getState().plays, trackId, part) });
  return askedFor(trackId);
}

/** ⛔ **A bass guitar's strings for `trackId`** (TASK-375, owner instruction 124): four or five. */
export function chooseStrings(trackId: string, strings: BassStrings): Promise<void> {
  useStageFollow.setState({
    // ⚠ Four is the default, kept as no choice at all.
    strings: withChoice(useStageFollow.getState().strings, trackId, strings === 4 ? null : strings),
  });
  return askedFor(trackId);
}

/** What the bridge said a guitar or a bass plays the track as (`null`: no neck stands). */
export function playsOf(stand: StageStand | null): PartKind | null {
  return stand?.kind === 'guitar' ? stand.plays : null;
}

/**
 * ⛔ **The header's *Follow*: the tracks ticked** (TASK-437J) — `'all'` for every MIDI track, so
 * one added joins. ⚠ The panel asks for them ([`followTrack`]), as it asks for the lead.
 */
export function chooseParts(parts: FollowParts): void {
  useStageFollow.setState({ parts });
}

/**
 * ⛔ **One `stage_get` out, and at most one owed.** An answer for a track the stage stopped
 * following is dropped — the owed question asks for the new one. ⚠ A refusal (no Rust behind a
 * browser render) keeps what is there: nothing truer is known.
 */
const asking = coalesced(async () => {
  const { trackId, ticked, revision, instruments, plays, strings } = useStageFollow.getState();
  if (trackId === null) return;
  const instrument = instruments[trackId];
  const part = plays[trackId];
  const strung = strings[trackId];
  const { kitLeftHanded } = usePreferences.getState().stage;
  const pads = useMidi.getState().status?.pads;
  const args = {
    trackId,
    ...(revision === null ? {} : { known: revision }),
    // ⚠ Each only when chosen: absent is the instrument's own, the bridge's reading, four strings.
    ...(instrument === undefined ? {} : { instrument }),
    ...(part === undefined ? {} : { plays: part }),
    ...(strung === undefined ? {} : { strings: strung }),
    // ⛔ TASK-376: the drummer's hand, which the kit's plan is made for (the bridge ignores it for
    // anything else, so the same song is answered by name).
    ...(kitLeftHanded ? { leftHanded: true } : {}),
    // ⛔ TASK-380C: the pad controller's layout and fingers, as the backend keeps them (the bridge
    // reads them only for the pads, so any other stand is answered by name).
    ...(pads === undefined ? {} : { padLayout: pads.layout, padFingers: pads.fingers }),
    // ⛔ TASK-437J: the tracks ticked with it — only when there are others, so one track's song
    // is asked as it always was (and answered by name).
    ...(ticked.some((id) => id !== trackId) ? { tracks: ticked } : {}),
  };
  const answer = await invoke<StageAnswer>('stage_get', args).catch(() => null);
  // ⚠ Dropped when the stage moved on: another lead, or other tracks ticked.
  const now = useStageFollow.getState();
  if (answer === null || now.trackId !== trackId || now.ticked !== ticked) return;
  if (answer.revision === null) {
    useStageFollow.setState({ input: null, stand: null, revision: null, tooMany: null });
    return;
  }
  // ⛔ R1-5: past the stage's bound — nothing planned. Held by name, as a song is; what stood
  // stands on, songless, behind the panel's word.
  if (answer.tooMany !== undefined) {
    useStageFollow.setState({
      revision: answer.revision,
      tooMany: answer.tooMany,
      input: songless(useStageFollow.getState().input),
    });
    return;
  }
  // ⚠ The song the page holds: nothing new to tell the stage.
  if (answer.song === null) return;
  useStageFollow.setState({
    revision: answer.revision,
    stand: answer.song.stand,
    input: { song: stageSongOf(answer.song), instrument: instrumentFor(answer.song.stand) },
    tooMany: null,
  });
});

/** Asks `stage_get` for the followed track again — see [`asking`]. */
export function refreshStage(): Promise<void> {
  return asking.run();
}

/**
 * ⛔ **Follows `trackId`** (or nothing): a new track is asked for at once, from no song — so the
 * stage never plays one track's song under another's name.
 *
 * ⛔ **But what stands stays until the bridge answers** (R1-3, the M3 review): the instrument and
 * how it was stood are kept, the song taken away ([`songless`]). Cleared to nothing, the stage
 * stood the grand in between — guitar A to guitar B crossfaded to the piano and back, Auto
 * measured twice, the view glided to the piano's Front and back, the header's controls blinked
 * out — for the few milliseconds the answer took.
 */
export function followTrack(trackId: string | null, ticked: readonly string[] = []): Promise<void> {
  const { trackId: was, ticked: before, input, stand } = useStageFollow.getState();
  const same = ticked.length === before.length && ticked.every((id, at) => before[at] === id);
  if (trackId === was && same) return Promise.resolve();
  useStageFollow.setState(
    trackId === was
      ? // ⛔ TASK-437J: the same lead with other tracks ticked — its song plays on until the
        // bridge answers the new band (nothing to clear: the instrument is the lead's).
        { ticked }
      : { ...NOTHING, trackId, ticked, input: songless(input), stand },
  );
  return trackId === null ? Promise.resolve() : asking.run();
}

let watchers = 0;
let stopFeeds: (() => void) | null = null;

/**
 * ⛔⛔ **STARTS THE STAGE'S FEEDS FOR AS LONG AS A STAGE IS ON SCREEN** — counted, so the first
 * watcher starts them and the last stops them: the transport into [`scoreClock`] (TASK-366's one
 * clock) and a new `stage_get` whenever `transport_get` names another arrangement — or the
 * drummer's hand changes (TASK-376), which the kit's plan is made for.
 *
 * ⚠ And one as they start: the project may have changed while no stage watched it, and a panel
 * opened again keeps the song it had (`followTrack` asks only for a new track).
 */
export function watchStage(): () => void {
  watchers += 1;
  if (watchers === 1) {
    // ⛔ A share of the one clock feed: the sheets' watches take theirs of the same (EFF#2).
    const stopClock = shareScoreClock();
    const stopFollow = useScoreTransport.subscribe((state, before) => {
      if (state.state?.arrangementId !== before.state?.arrangementId) void refreshStage();
    });
    const stopHand = usePreferences.subscribe((state, before) => {
      if (state.stage.kitLeftHanded !== before.stage.kitLeftHanded) void refreshStage();
    });
    // ⛔ TASK-380C: the controller's layout or fingers changed (Learn, Settings ▸ MIDI).
    const stopPads = useMidi.subscribe((state, before) => {
      const now = state.status?.pads;
      const was = before.status?.pads;
      if (now?.layout !== was?.layout || now?.fingers !== was?.fingers) void refreshStage();
    });
    void readMidiStatus();
    void refreshStage();
    stopFeeds = () => {
      stopClock();
      stopFollow();
      stopHand();
      stopPads();
    };
  }
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    watchers -= 1;
    if (watchers === 0) {
      stopFeeds?.();
      stopFeeds = null;
    }
  };
}

/** ⚠ For the tests, which share one module between cases. */
export function resetFollowForTest(): void {
  asking.reset();
  useStageFollow.setState({ ...NONE_CHOSEN, ...NOTHING });
}
