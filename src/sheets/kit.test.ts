/**
 * The drum sheet with the kit (PRD FR-154): while the kit plays, each mark comes from the kit's
 * plan — R or L under a hand's note and RF or LF under a foot's, a rimshot's slashed head, a
 * cross-stick's circled x, a ghost note in brackets, an accent its mark, a brush's sweep a line —
 * and the sheet's notes are still the part's.
 */
import type { Flow } from 'vexflow/bravura';
import { describe, expect, it } from 'vitest';

import GENERATIONS from '../score/test/ipc-generations.json';
import { mockKitPlan } from '../score/test/ipc-mock-kit';
import type { Arrangement, KitEvent, KitPlan, PlayedNote } from '../bindings/score';
import { drumVoices, kitMarks, kitSticking } from './drums';
import { staveNote } from './engrave';
import { engraveSvg } from './engraver';
import { keySignature } from './keysig';
import { COLOURS, drumSheet, mapsOf, WORDS } from './test/tracks';
import { timeFor, trackInput } from './track';

const generated = (i: number) =>
  (GENERATIONS.records[i] as unknown as { playable: { arrangement: Arrangement } }).playable
    .arrangement;

const note = (id: number, startTick: number, pitch: number, vel = 100): PlayedNote => ({
  id,
  startTick,
  lenTicks: 120,
  pitch,
  vel,
  slideTo: null,
  slideMs: null,
});

const MAPS = mapsOf({ title: 'Drums', tempos: [{ tick: 0, bpm: 100, curve: 'instant' }] });

/** A stroke as the planner sends it: its dynamic by its velocity (`kit::Level::of`). */
const stroke = (
  n: PlayedNote,
  piece: KitEvent['piece'],
  limb: KitEvent['limb'],
  technique: KitEvent['technique'],
  layered: number[] = [],
): KitEvent => ({
  noteId: n.id,
  startTick: n.startTick,
  pitch: n.pitch,
  vel: n.vel,
  piece,
  limb,
  stroke: 'full',
  technique,
  level: n.vel < 50 ? 'ghost' : n.vel < 110 ? 'normal' : 'accent',
  heightCm: 15,
  layered,
});

// A kick, a ghost snare, an accented rimshot with a clap layered on it, a cross-stick, a hat, the pedal hat.
const NOTES = [
  note(0, 0, 36),
  note(1, 480, 38, 35),
  note(2, 960, 40, 120),
  note(3, 960, 39, 90),
  note(4, 1920, 37),
  note(5, 2400, 42),
  note(6, 2880, 44),
];
const PLAN: KitPlan = {
  events: [
    stroke(NOTES[0]!, 'kick', 'rightFoot', 'heelDown'),
    stroke(NOTES[1]!, 'snare', 'leftHand', 'normal'),
    stroke(NOTES[2]!, 'rimshot', 'leftHand', 'rimshot', [3]),
    stroke(NOTES[4]!, 'crossStick', 'leftHand', 'crossStick'),
    stroke(NOTES[5]!, 'hatClosed', 'rightHand', 'bow'),
    stroke(NOTES[6]!, 'hatPedal', 'leftFoot', 'chick'),
  ],
  hats: [{ tick: 0, open: 0 }],
  implement: 'sticks',
  doublePedal: false,
  notOnKit: [],
  unplayable: [],
};

/** A drum track of `notes` engraved, its line given `look`'s sticking and the kit's marks. */
function engraveDrums(
  notes: PlayedNote[],
  look: { sticking?: Map<number, string>; kitMarks?: ReturnType<typeof kitMarks> },
) {
  const input = trackInput({ trackId: 'kit', sheet: drumSheet(notes) }, MAPS, WORDS, COLOURS);
  const [line] = input.music.lines;
  if (look.sticking) line!.sticking = look.sticking;
  if (look.kitMarks) line!.marks = look.kitMarks;
  const { pages, engraved } = engraveSvg(input);
  return { svg: pages.join('\n'), map: engraved };
}

/** The VexFlow note the sheet sets for the event holding note `id`. */
function setNote(notes: PlayedNote[], id: number, marks: ReturnType<typeof kitMarks>) {
  const { hands, feet } = drumVoices(notes, timeFor(MAPS, notes));
  for (const [voice, stem] of [
    [hands, 1],
    [feet, -1],
  ] as const)
    for (const m of voice)
      for (const e of m.events)
        if (e.keys.some((k) => k.ids.includes(id)))
          return staveNote(e, 'percussion', keySignature(0, 'major'), stem, marks);
  throw new Error(`no note ${id}`);
}

const modifiers = (n: ReturnType<typeof setNote>, category: string) =>
  n.getModifiers().filter((m) => m.getCategory() === category);

describe('the drum sheet with the kit (PRD FR-154)', () => {
  it('marks each note from the plan: its head, its brackets, its accent, its sweep', () => {
    const marks = kitMarks(PLAN);
    expect(Object.fromEntries(marks)).toEqual({
      1: { ghost: true },
      2: { head: 'slash', accent: true },
      4: { head: 'circleX' },
    });
    const brushed: KitPlan = {
      ...PLAN,
      implement: 'brushes',
      events: [stroke(NOTES[1]!, 'snare', 'leftHand', 'brushSweep')],
    };
    expect(kitMarks(brushed).get(1)).toEqual({ ghost: true, sweep: true });
  });

  it('writes R or L under a hand’s note and RF or LF under a foot’s — a stroke’s layers too', () => {
    expect(Object.fromEntries(kitSticking(PLAN))).toEqual({
      0: 'RF',
      1: 'L',
      2: 'L',
      3: 'L',
      4: 'L',
      5: 'R',
      6: 'LF',
    });
    const { svg } = engraveDrums(NOTES, { sticking: kitSticking(PLAN) });
    for (const label of ['RF', 'LF', 'R', 'L']) expect(svg).toContain(`>${label}<`);
  });

  it('sets a rimshot’s head slashed, a cross-stick’s circled, a ghost note in brackets, an accent its mark', () => {
    const a = NOTES;
    const marks = kitMarks(PLAN);
    const heads = (id: number) =>
      setNote(a, id, marks)
        .getKeyProps()
        .map((k) => k.code);
    expect(heads(2)).toContain('noteheadSlashedBlack1');
    expect(heads(4)).toEqual(['noteheadCircleX']);
    expect(modifiers(setNote(a, 1, marks), 'Parenthesis')).toHaveLength(2);
    const accented = modifiers(setNote(a, 2, marks), 'Articulation') as InstanceType<
      typeof Flow.Articulation
    >[];
    expect(accented.map((m) => m.type)).toContain('a>');
    // Without the kit's marks: the drum sheet as the pads have it.
    expect(heads(2)).not.toEqual(
      setNote(a, 2, new Map())
        .getKeyProps()
        .map((k) => k.code),
    );
    expect(modifiers(setNote(a, 1, new Map()), 'Parenthesis')).toHaveLength(0);
  });

  it('draws a brush’s sweep as a line', () => {
    const a = [note(0, 0, 38), note(1, 960, 38), note(2, 1920, 36)];
    const plan: KitPlan = {
      ...PLAN,
      implement: 'brushes',
      events: [
        stroke(a[0]!, 'snare', 'leftHand', 'brushSweep'),
        stroke(a[1]!, 'snare', 'leftHand', 'brushSweep'),
        stroke(a[2]!, 'kick', 'rightFoot', 'heelDown'),
      ],
    };
    const { svg } = engraveDrums(a, { kitMarks: kitMarks(plan) });
    expect(svg.match(/class="vf-sweep"/g)).toHaveLength(2);
    expect(engraveDrums(a, {}).svg).not.toContain('vf-sweep');
  });

  it.each(GENERATIONS.records.map((_, i) => i))(
    'keeps the sheet’s notes the part’s, marked or not: loop %i',
    (i) => {
      const a = generated(i);
      const plan = mockKitPlan(a, { leftHanded: false, openHanded: false });
      // The kit's plan on the track's sheet: its sticking and its marks from it (`track.ts`).
      const input = trackInput(
        { trackId: 'kit', sheet: drumSheet(a.drums!.notes, { kit: plan }) },
        MAPS,
        WORDS,
        COLOURS,
      );
      expect(input.music.lines[0]!.sticking?.size).toBeGreaterThan(0);
      const map = engraveSvg(input).engraved;
      expect([...map.heads.keys()].sort((x, y) => x - y)).toEqual(
        a.drums!.notes.map((n) => n.id).sort((x, y) => x - y),
      );
    },
  );
});
