/**
 * ⛔⛔ **WHAT THE STAGE PLAYS: THE ONE DOOR TASK-372 FEEDS** — Phase M3, TASK-371.
 *
 * The stage draws two things it is given — **a song** (the notes, and the plan of the hands that
 * play them) and **an instrument** (what stands: a piano, a guitar or a bass, the pad controller
 * or the kit) — on a clock it reads every frame (`score/state/transport.ts`' `scoreClock`,
 * Wavelyne's transport). [`play`] hands both to a [`Stage`] in the order Handscore's page
 * did; [`StageView`] calls it whenever its `input` changes.
 *
 * ⛔ **TASK-372 feeds it** (`follow.ts`): the MIDI track the stage panel follows, answered by
 * the bridge's `stage_get` (`score/stage.rs`) — the track's notes as an `Arrangement`'s part (a
 * kit's as its drums), `wavelyne-score`'s plan of the hands for them, and what stands — becomes
 * a [`StageInput`] that `StagePanel` hands `StageView`.
 *
 * ⛔ **And the three things Handscore's clock could not do, it now does** (`time.ts`):
 *
 * - **A song plays unlooped too**: `Stage.songTime` no longer waits for `clock.loop > 0`.
 * - **Through the tempo map**: the stage's moment is the transport's tick on the song's own
 *   clock, the scale its notes are timed at — not `tick × msPerTick(tempo at the playhead)`, which
 *   put every note after a tempo change off its tick (`VisualClock.ms`, removed).
 * - **Round a brace anywhere**: the clock wraps at `loopStart … loopStart + loopTicks` as the
 *   transport does — and plays straight on from past the brace's end — and the song carries no
 *   loop of its own (`follow.ts`' `stageSongOf`), so the kit's `inLoop` and the hands' timelines,
 *   which wrap from 0, are never handed one.
 */

import type { Arrangement, HandPlan } from '../bindings/score';
import type { InstrumentInfo } from '../score/lib/bridge-types';
// ⚠ Types only — erased from the build — so this module never brings three with it.
import type { Stage } from './Stage';
import type { PianoId } from './pianos/ids';
import type { TouchModelId } from './touch/ids';

/** A song the hands can play: its arrangement, and the core's plan of the hands that play it. */
export interface StageSong {
  arrangement: Arrangement;
  handPlan: HandPlan;
  /** ⛔⛔ Its notes' tags, `[tick, pitch, tag]`: what the stand follows (step 4). */
  tags?: [number, number, number][];
}

/** A guitar's or a bass's card: what the stage reads of it to stand it (`Stage.setGuitar`). */
export type GuitarCard = Pick<InstrumentInfo, 'asset' | 'model' | 'fretted'>;

/** What stands on the stage. */
export type StageInstrument =
  /** One of the four pianos (TASK-373). */
  | { kind: 'piano'; piano: PianoId }
  /**
   * A guitar or a bass, by its card (TASK-374, TASK-375) — ⚠ held by a left-handed player when
   * `leftHanded` (Handscore's FR-066: the instrument and the hands mirrored, the plan the same).
   */
  | { kind: 'guitar'; card: GuitarCard; leftHanded?: boolean }
  /**
   * The drums, on the 16-pad controller or the kit (TASK-376) — ⛔ the pads coloured and played
   * by `notes`, the layout the bridge planned their fingers on (absent: the common default,
   * `pads/layout.ts`' `DEFAULT_PAD_NOTES`); the kit mirrored for a left-handed drummer.
   */
  | { kind: 'pads'; notes?: readonly number[] }
  | { kind: 'kit'; leftHanded: boolean }
  /** ⛔ A touched family's instrument, by its model (Phase M14.2, TASK-950): the mallets first. */
  | { kind: 'touch'; model: TouchModelId };

/** Everything the stage is told: what plays, on what. */
export interface StageInput {
  /** `null`: nothing plays; the hands rest on what stands. */
  song: StageSong | null;
  instrument: StageInstrument;
}

/** The grand, at rest: what the stage stands before it is told anything. */
export const AT_REST: StageInput = { song: null, instrument: { kind: 'piano', piano: 'grand' } };

/**
 * ⛔ **`input` as a left-handed player plays it, or as given** (TASK-374; Handscore's FR-066): the
 * hand belongs to the player, kept on this machine (`settings.ts`), so the bridge never hears of
 * it — a guitar or a bass is told here (`StageView`), and a piano or the drums are as they were.
 * ⚠ The same object when nothing changes, so the stage is not told again.
 */
export function handed(input: StageInput, leftHanded: boolean): StageInput {
  const { instrument } = input;
  if (instrument.kind !== 'guitar' || (instrument.leftHanded ?? false) === leftHanded) return input;
  return { ...input, instrument: { ...instrument, leftHanded } };
}

/** The stage's methods `play` drives — `Stage`'s own, named so a test can watch them. */
export type Playable = Pick<
  Stage,
  'setSong' | 'setPiano' | 'setGuitar' | 'setPads' | 'setKit' | 'setTouch'
>;

/**
 * ⛔ **Stand `input.instrument` and play `input.song` on it**, as Handscore's `StageView` told its
 * stage: the song first (every stand reads it), then what stands. Resolves once it stands;
 * rejects if its model could not load, and then the stage keeps what it had.
 *
 * ⚠ The drums stand over whatever else was asked for (`Stage.wantedStand`), so a piano or a guitar
 * takes them down first; a guitar's `null` is the piano again.
 */
export async function play(stage: Playable, { song, instrument }: StageInput): Promise<void> {
  stage.setSong(song);
  switch (instrument.kind) {
    case 'piano':
      await stage.setPads(false);
      await stage.setTouch(null);
      await stage.setGuitar(null);
      await stage.setPiano(instrument.piano);
      return;
    case 'guitar':
      await stage.setPads(false);
      await stage.setTouch(null);
      await stage.setGuitar(instrument.card, instrument.leftHanded ?? false);
      return;
    case 'touch':
      await stage.setPads(false);
      await stage.setGuitar(null);
      await stage.setTouch(instrument.model);
      return;
    case 'pads':
    case 'kit':
      await stage.setKit(
        instrument.kind === 'kit',
        instrument.kind === 'kit' && instrument.leftHanded,
      );
      await stage.setPads(true);
      return;
  }
}
