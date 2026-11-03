/**
 * The drum sheet (PRD FR-140): the Drums part in standard five-line drum notation on the
 * percussion clef — each General MIDI drum note on its piece's line or space with its head
 * (`drumKey`), the hands' notes one voice stems up and the feet's (the kick, the pedal hat)
 * another stems down, each quantised on its own with its rests.
 *
 * A hit is held to the next in its voice but never past its beat, as drum parts are written:
 * a value per hit, never a tie.
 *
 * ⛔ **Wavelyne's metre map — Phase M4, TASK-391/392**: carried from Freally Handscore's
 * `src/sheets/drums.ts` at `7949472`, whose song had one metre; a hit's beat is now its own bar's
 * (`metre.ts`), counted from that bar's start — the same beats wherever one metre runs.
 */

import type { KitPlan, PadEvent, PlayedNote } from '../bindings/score';
import { ticksPerBeat } from '../lib/bars';
import { PPQ } from '../score/state/transport';
import { barIndexAt, type BarLine } from './metre';
import { quantize, type Measure } from './quantize';

/**
 * How the kit plays a note (PRD FR-154), as its sheet marks it: a rimshot's slashed head, a
 * cross-stick's circled x, a ghost note in brackets, an accent its mark, a brush's sweep a line.
 */
export interface KitMark {
  head?: 'slash' | 'circleX';
  ghost?: boolean;
  accent?: boolean;
  sweep?: boolean;
}

/** Each of the plan's strokes' marks, by its note's id (its layers' heads are their own). */
export function kitMarks(plan: KitPlan): Map<number, KitMark> {
  const marks = new Map<number, KitMark>();
  for (const e of plan.events) {
    const hand = e.limb === 'rightHand' || e.limb === 'leftHand';
    const mark: KitMark = {};
    if (e.piece === 'rimshot' || e.technique === 'rimshot') mark.head = 'slash';
    if (e.piece === 'crossStick' || e.technique === 'crossStick') mark.head = 'circleX';
    // A hand's ghost notes and accents, as the planner hears them.
    if (hand && e.level === 'ghost') mark.ghost = true;
    if (hand && e.level === 'accent') mark.accent = true;
    if (e.technique === 'brushSweep') mark.sweep = true;
    if (Object.keys(mark).length) marks.set(e.noteId, mark);
  }
  return marks;
}

/**
 * Each drum note's hand and finger (`R2`, `L1`) from the plan's pad events (FR-140): R and L,
 * as drummers write sticking in every language.
 */
export function sticking(pads: readonly PadEvent[]): Map<number, string> {
  return new Map(pads.map((e) => [e.noteId, `${e.hand === 'left' ? 'L' : 'R'}${e.finger}`]));
}

/** The letters each limb is written with: R and L for the hands, RF and LF for the feet. */
const LIMB: Record<KitPlan['events'][number]['limb'], string> = {
  rightHand: 'R',
  leftHand: 'L',
  rightFoot: 'RF',
  leftFoot: 'LF',
};

/** Each drum note's limb from the kit's plan (PRD FR-154): its stroke's, its layers' too. */
export function kitSticking(plan: KitPlan): Map<number, string> {
  const out = new Map<number, string>();
  for (const e of plan.events) for (const id of [e.noteId, ...e.layered]) out.set(id, LIMB[e.limb]);
  return out;
}

/** A drum key (`c/5`, `g/5/x`) given the head a mark asks for. */
export function markedKey(key: string, mark: KitMark | undefined): string {
  if (!mark?.head) return key;
  const [step, octave] = key.split('/');
  return `${step}/${octave}/${mark.head === 'slash' ? 'sf' : 'cx'}`;
}

/** A drum note's place on the staff: VexFlow's key (treble's lines), its foot, an open hat. */
export interface DrumKey {
  key: string;
  feet: boolean;
  /** The open hat's circle over its x. */
  open: boolean;
}

const hit = (key: string, feet = false, open = false): DrumKey => ({ key, feet, open });

/** Each piece's line or space and head (FR-140), by General MIDI drum note. */
const KEYS: Record<number, DrumKey> = {
  35: hit('f/4', true), // the kicks: the bottom space
  36: hit('f/4', true),
  37: hit('c/5/cx'), // the side stick: a circled x in the snare's space
  38: hit('c/5'), // the snares: the third space
  39: hit('c/5/x'), // the clap: an x in the snare's space
  40: hit('c/5'),
  41: hit('a/4'), // the floor toms: the second space
  43: hit('a/4'),
  45: hit('d/5'), // the toms above the snare
  47: hit('d/5'),
  48: hit('e/5'),
  50: hit('e/5'),
  42: hit('g/5/x'), // the closed hat: an x above the top line
  44: hit('d/4/x', true), // the pedal hat: an x below the staff
  46: hit('g/5/x', false, true), // the open hat: its x, a circle over it
  49: hit('a/5/x'), // the crashes, the china, the splash: the ledger line above
  52: hit('a/5/x'),
  55: hit('a/5/x'),
  57: hit('a/5/x'),
  51: hit('f/5/x'), // the rides and the bell: the top line
  53: hit('f/5/x'),
  59: hit('f/5/x'),
};

/** Hand percussion (a cowbell, a tambourine, the congas …): an x on the middle line. */
const PERC = hit('b/4/x');

export function drumKey(pitch: number): DrumKey {
  return KEYS[pitch] ?? PERC;
}

/** The bars a drum staff is set over: Wavelyne's (`metre.ts`), and the ticks they span. */
export interface DrumTime {
  bars: readonly BarLine[];
  loopTicks: number;
}

/** The drum staff's two voices: the hands' (stems up) and the feet's (stems down). */
export function drumVoices(
  notes: PlayedNote[],
  { bars, loopTicks }: DrumTime,
): { hands: Measure[]; feet: Measure[] } {
  // The end of the beat `tick` falls in, in its own bar's metre (the ruler's beat, `bars.ts`).
  const beatEnd = (tick: number) => {
    const bar = bars[barIndexAt(bars, tick)]!;
    const [numerator, denominator] = bar.sig;
    const beat = ticksPerBeat({ tick: bar.start, numerator, denominator }, PPQ);
    return bar.start + (Math.floor((tick - bar.start) / beat) + 1) * beat;
  };
  const voice = (feet: boolean): Measure[] => {
    const mine = notes
      .filter((n) => drumKey(n.pitch).feet === feet)
      .sort((x, y) => x.startTick - y.startTick || x.pitch - y.pitch);
    const held = mine.map((n, i) => {
      let next = i + 1;
      while (next < mine.length && mine[next]!.startTick === n.startTick) next++;
      const end = Math.min(beatEnd(n.startTick), mine[next]?.startTick ?? Infinity, loopTicks);
      return { ...n, lenTicks: Math.max(1, end - n.startTick) };
    });
    return quantize(held, bars, loopTicks).map((m) => ({
      ...m,
      events: m.events.map((e) => {
        // Two notes on one place (two snares, two toms) are one head; never a tie.
        const keys: typeof e.keys = [];
        for (const k of e.keys) {
          const same = keys.find((o) => drumKey(o.pitch).key === drumKey(k.pitch).key);
          if (same) same.ids = [...same.ids, ...k.ids];
          else keys.push({ ...k, ids: [...k.ids] });
        }
        return { ...e, keys, tie: false };
      }),
    }));
  };
  return { hands: voice(false), feet: voice(true) };
}
