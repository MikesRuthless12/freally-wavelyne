/**
 * The guitars' and the basses' necks (PRD FR-056, FR-068; roadmap TASK-073, TASK-088,
 * TASK-094, TASK-373), number for number as `art/blender/fretted/neck.py` builds them —
 * `scripts/models.test.mjs` holds every fret, crown, string and zone of each fretted model to this
 * file (frets and zones within 0.1 mm, crowns and string heights within 0.05 mm).
 *
 * Each neck has its own strings (`strings`, as many as its gauges: six on a guitar, four or five
 * on a bass); a fretless neck (the upright bass) has no wire (`wire` null), its `fret_NN` the
 * places a finger stops the string. The upright is strung the other way across (`side`).
 *
 * The numbers are millimetres in the neck's frame, which is the model's own (glTF) frame: the
 * origin at the nut's fretboard-side face, on the board's centreline top surface; +x along the
 * strings toward the saddle; +y out of the top; +z toward string 0, the lowest (the bass side) —
 * on the upright, string 0 is toward −z (`side`).
 * The model is in metres: `toModel` turns a point here into it. Nothing in the model is scaled.
 */

/** Millimetres to the model's metres. */
export const MM = 0.001;

/** A point (or a direction) in the neck's frame (mm): x toward the saddle, y up, z to the bass. */
export type NeckPoint = readonly [x: number, y: number, z: number];

/** Neck point `p` in the model's metres. */
export function toModel([x, y, z]: NeckPoint): [number, number, number] {
  return [x * MM, y * MM, z * MM];
}

/** `value`, and everything in it, frozen. */
function frozen<T>(value: T): T {
  if (value && typeof value === 'object') {
    for (const v of Object.values(value)) frozen(v);
    Object.freeze(value);
  }
  return value;
}

/** The fret-wire profiles (PRD FR-068), as `FretWire.profile` names them. */
export const PROFILE_IDS = ['vintage', 'narrowTall', 'mediumJumbo', 'jumbo'] as const;
export type FretProfile = (typeof PROFILE_IDS)[number];

/**
 * Each profile's crown, width × height (mm), from the published fret-size guide (PRD FR-068):
 * .078″ × .043″, .090″ × .055″, .106″ × .036″, .110″ × .055″. The crown is a half-ellipse that
 * wide and that tall, standing on the board.
 */
export const PROFILES: Readonly<Record<FretProfile, { widthMm: number; heightMm: number }>> =
  frozen({
    vintage: { widthMm: 1.98, heightMm: 1.09 },
    narrowTall: { widthMm: 2.29, heightMm: 1.4 },
    mediumJumbo: { widthMm: 2.69, heightMm: 0.91 },
    jumbo: { widthMm: 2.79, heightMm: 1.4 },
  });

/** The wire's metals (`FretWire.material`): each a material `wire_<id>` carried by a swatch. */
export const WIRE_MATERIALS = ['nickelSilver', 'stainlessSteel'] as const;
export type WireMaterial = (typeof WIRE_MATERIALS)[number];

/** A value at the bass string and at the treble string, read across the strings in between. */
export interface Across {
  readonly bass: number;
  readonly treble: number;
}

/** A guitar's or a bass's neck and its setup (mm). */
export interface Neck {
  /** The scale length: the nut's face to the 12th fret, twice over. */
  readonly scaleMm: number;
  /** The frets, 1 … `frets` (a fretless neck's: the places a finger stops the string). */
  readonly frets: number;
  /** Its strings, 0 (the lowest) … `strings − 1`: as many as its gauges. */
  readonly strings: number;
  /**
   * The side of the board string 0 lies on: +z (1) on the guitars and the bass guitars (the bass
   * side up, as they are held); −z (−1) on the upright, strung as a double bass is — the frame
   * the same, its E string on the left of a player standing behind it, the top to the audience.
   */
  readonly side: 1 | -1;
  /** The board's width at the nut and at the 12th fret (it tapers straight between, and on). */
  readonly nutWidthMm: number;
  readonly width12Mm: number;
  /** The outer strings' centres apart at the nut and at the saddle (the strings evenly spaced). */
  readonly spreadMm: { readonly nut: number; readonly saddle: number };
  /** The board's radius across the strings (a cylinder along x); `null` is a flat board. */
  readonly radiusMm: number | null;
  /** Each string's bottom above the crown under it: at the nut's face and at the 12th fret. */
  readonly nutActionMm: Across;
  readonly actionMm: Across;
  /** The fret the body joins at. */
  readonly bodyFret: number;
  /** The strings' diameters, 0 (the lowest) to the highest, and which are wound. */
  readonly gaugesMm: readonly number[];
  readonly wound: readonly boolean[];
  /** How far each string's saddle point lies beyond the scale length (intonation). */
  readonly compensationMm: readonly number[];
  /** Where a pick or fingertip plucks: this far before the scale length, ± `pluckHalfMm`. */
  readonly pluckMm: number;
  readonly pluckHalfMm: number;
  /** Where a muting palm's edge rests on the strings: this far before the scale length. */
  readonly palmMuteMm: number;
  /**
   * The fret-wire sets the model carries (`frets_<profile>`), and the one it is built with; a
   * fretless neck carries none (`wire` null, and no metals' swatches either).
   */
  readonly wires: readonly FretProfile[];
  readonly wire: FretProfile | null;
  /**
   * A bass guitar's: where the thumb slaps and a finger pops (`zone_slap_<s>`), this far before
   * the scale length, ± `slapHalfMm`.
   */
  readonly slapMm?: number;
  readonly slapHalfMm?: number;
  /**
   * A bass guitar's thumb rest (`zone_thumb_rest`): its centre `beforeMm` before the scale
   * length, `outMm` outside string 0, its top level with that string's bottom.
   */
  readonly thumbRest?: { readonly beforeMm: number; readonly outMm: number };
  /**
   * The upright's: where the plucking thumb anchors on the board's bass edge
   * (`zone_thumb_anchor`), this far before the scale length.
   */
  readonly thumbAnchorMm?: number;
  /** A fretless neck's: where its fingerboard ends (no finger stops a string beyond it). */
  readonly boardEndMm?: number;
  /** A bass's neck (the bass guitars', the upright's): its strings and its player a bassist's. */
  readonly bass?: true;
}

/**
 * The necks, each a model `public/models/<id>.glb` (the muted guitar is the electric's; the
 * slap bass is the pluck bass's; the overdriven and the distortion guitars are the rock's).
 */
export const NECK_IDS = [
  'guitar',
  'nylon',
  'electric',
  'pluckBass',
  'pluckBass5',
  'uprightBass',
  'rock',
] as const;
export type NeckId = (typeof NECK_IDS)[number];

/** The most strings a neck has (a guitar's six): the fret wear's shader arrays are this long. */
export const MAX_STRINGS = 6;

/** A neck's row as written: its `strings` counted from its gauges, its `side` +z unless it says. */
type NeckRow = Omit<Neck, 'strings' | 'side'> & { readonly side?: 1 | -1 };

/** Each neck's row, its `strings` counted from its gauges. */
function withStrings<K extends string>(rows: Record<K, NeckRow>): Record<K, Neck> {
  const out = {} as Record<K, Neck>;
  for (const id of Object.keys(rows) as K[])
    out[id] = { ...rows[id], strings: rows[id].gaugesMm.length, side: rows[id].side ?? 1 };
  return out;
}

/**
 * The necks: a dreadnought steel-string (light gauge, phosphor-bronze wound), a classical
 * (normal-tension nylon, three silver-wound basses), a double-cut electric (10–46); the bass
 * guitar, four strings and five (roundwound, 45–105 and 45–130); a 3/4 upright bass, fretless
 * (steel-core); and the rock guitar (11–48, jumbo wire).
 */
export const NECKS: Readonly<Record<NeckId, Neck>> = frozen(
  withStrings({
    guitar: {
      scaleMm: 645,
      frets: 20,
      nutWidthMm: 43,
      width12Mm: 54,
      spreadMm: { nut: 35.5, saddle: 54 },
      radiusMm: 406,
      nutActionMm: { bass: 0.55, treble: 0.4 },
      actionMm: { bass: 2.4, treble: 1.8 },
      bodyFret: 14,
      gaugesMm: [1.35, 1.07, 0.81, 0.61, 0.41, 0.3],
      wound: [true, true, true, true, false, false],
      compensationMm: [3.2, 2.8, 2.4, 2.0, 2.8, 1.8],
      pluckMm: 110,
      pluckHalfMm: 30,
      palmMuteMm: 12,
      wires: ['vintage'],
      wire: 'vintage',
    },
    nylon: {
      scaleMm: 650,
      frets: 19,
      nutWidthMm: 52,
      width12Mm: 62,
      spreadMm: { nut: 43, saddle: 58 },
      radiusMm: null,
      nutActionMm: { bass: 0.7, treble: 0.55 },
      actionMm: { bass: 3.8, treble: 3.0 },
      bodyFret: 12,
      gaugesMm: [1.09, 0.9, 0.74, 1.03, 0.82, 0.71],
      wound: [true, true, true, false, false, false],
      compensationMm: [2.4, 2.0, 1.6, 2.8, 2.2, 1.6],
      pluckMm: 140,
      pluckHalfMm: 30,
      palmMuteMm: 14,
      wires: ['vintage'],
      wire: 'vintage',
    },
    electric: {
      scaleMm: 648,
      frets: 22,
      nutWidthMm: 42,
      width12Mm: 52,
      spreadMm: { nut: 35, saddle: 52.5 },
      radiusMm: 305,
      nutActionMm: { bass: 0.45, treble: 0.35 },
      actionMm: { bass: 1.8, treble: 1.5 },
      bodyFret: 17,
      gaugesMm: [1.17, 0.91, 0.66, 0.43, 0.33, 0.25],
      wound: [true, true, true, false, false, false],
      compensationMm: [3.0, 2.4, 1.8, 2.6, 1.8, 1.0],
      pluckMm: 90,
      pluckHalfMm: 20,
      palmMuteMm: 12,
      wires: ['vintage', 'narrowTall', 'mediumJumbo', 'jumbo'],
      wire: 'mediumJumbo',
    },
    // The bass guitar: 34″ scale, 20 frets, the body joining at the 16th; the thumb slaps over
    // the board's end, a thumb rest beside the E string between the pickups.
    pluckBass: {
      bass: true,
      scaleMm: 864,
      frets: 20,
      nutWidthMm: 38,
      width12Mm: 56,
      spreadMm: { nut: 29.5, saddle: 57 },
      radiusMm: 254,
      nutActionMm: { bass: 0.6, treble: 0.5 },
      actionMm: { bass: 2.5, treble: 2.0 },
      bodyFret: 16,
      gaugesMm: [2.67, 2.16, 1.65, 1.14],
      wound: [true, true, true, true],
      compensationMm: [4.5, 3.5, 2.5, 1.5],
      pluckMm: 100,
      pluckHalfMm: 20,
      palmMuteMm: 12,
      wires: ['vintage', 'narrowTall', 'mediumJumbo', 'jumbo'],
      wire: 'mediumJumbo',
      slapMm: 264,
      slapHalfMm: 25,
      thumbRest: { beforeMm: 114, outMm: 13 },
    },
    // The five-string: a low B under the four, a wider nut and spread.
    pluckBass5: {
      bass: true,
      scaleMm: 864,
      frets: 20,
      nutWidthMm: 45,
      width12Mm: 65,
      spreadMm: { nut: 35, saddle: 72 },
      radiusMm: 305,
      nutActionMm: { bass: 0.65, treble: 0.5 },
      actionMm: { bass: 2.7, treble: 2.0 },
      bodyFret: 16,
      gaugesMm: [3.3, 2.67, 2.16, 1.65, 1.14],
      wound: [true, true, true, true, true],
      compensationMm: [5.5, 4.5, 3.5, 2.5, 1.5],
      pluckMm: 100,
      pluckHalfMm: 20,
      palmMuteMm: 12,
      wires: ['vintage', 'narrowTall', 'mediumJumbo', 'jumbo'],
      wire: 'mediumJumbo',
      slapMm: 264,
      slapHalfMm: 25,
      thumbRest: { beforeMm: 114, outMm: 13 },
    },
    // A 3/4 double bass, fretless: its board on a tight radius, its 19 stopping places the
    // frets' as if it had them; a straight bridge (no compensation), plucked over the board's end.
    uprightBass: {
      bass: true,
      scaleMm: 1060,
      frets: 19,
      nutWidthMm: 44,
      width12Mm: 81,
      spreadMm: { nut: 31, saddle: 85 },
      radiusMm: 115,
      nutActionMm: { bass: 1.0, treble: 0.8 },
      actionMm: { bass: 4.6, treble: 3.7 },
      bodyFret: 9,
      gaugesMm: [3.45, 2.85, 2.3, 1.85],
      wound: [true, true, true, true],
      compensationMm: [0, 0, 0, 0],
      pluckMm: 210,
      pluckHalfMm: 35,
      palmMuteMm: 180,
      wires: [],
      wire: null,
      thumbAnchorMm: 230,
      boardEndMm: 875,
      side: -1,
    },
    // The rock guitar: the electric's scale and nut on a flatter board, low action, jumbo wire,
    // a deeper cutaway (the body joins at the 18th) and a little heavier strings (11–48).
    rock: {
      scaleMm: 648,
      frets: 22,
      nutWidthMm: 42,
      width12Mm: 53,
      spreadMm: { nut: 35, saddle: 52.5 },
      radiusMm: 350,
      nutActionMm: { bass: 0.45, treble: 0.35 },
      actionMm: { bass: 1.6, treble: 1.3 },
      bodyFret: 18,
      gaugesMm: [1.22, 0.97, 0.71, 0.46, 0.36, 0.28],
      wound: [true, true, true, false, false, false],
      compensationMm: [3.2, 2.6, 2.0, 2.8, 2.0, 1.2],
      pluckMm: 85,
      pluckHalfMm: 20,
      palmMuteMm: 12,
      wires: ['vintage', 'narrowTall', 'mediumJumbo', 'jumbo'],
      wire: 'jumbo',
    },
  }),
);

/** Where a slap meets the strings and a pop hooks them: the slap zone's x (mm) — the pluck
 * zone's on a neck without one. */
export const slapX = (neck: Neck) => neck.scaleMm - (neck.slapMm ?? neck.pluckMm);

/** Where `neck`'s board ends (mm): its last wire, or a fretless board's own end. */
export const boardEnd = (neck: Neck) => neck.boardEndMm ?? fretX(neck.scaleMm, neck.frets);

/** Whether `neck` is a bass's. */
export const isBass = (neck: Neck) => neck.bass === true;

/** Fret `n`'s distance from the nut on scale length `L` (12-TET): `L − L / 2^(n/12)`. */
export function fretX(L: number, n: number): number {
  return L - L / 2 ** (n / 12);
}

/** Every fret's x on `neck`, frets 1 … `neck.frets` (index 0 is fret 1). */
export function fretsOf(neck: Neck): number[] {
  return Array.from({ length: neck.frets }, (_, i) => fretX(neck.scaleMm, i + 1));
}

/** `across`'s value at string `s` of `neck` (0 the bass, `strings − 1` the treble). */
export function acrossAt(neck: Neck, across: Across, s: number): number {
  return across.bass + ((across.treble - across.bass) * s) / (neck.strings - 1);
}

/**
 * The crown's height (mm) of `profile` on `neck`: where a fingertip presses a string onto it — 0
 * on a fretless neck, whose strings are stopped on the board itself (and on no profile).
 */
export function crownMm(neck: Neck, profile: FretProfile | null): number {
  return neck.wire === null || profile === null ? 0 : PROFILES[profile].heightMm;
}

/** The board's width at `x`. */
export function boardWidth(neck: Neck, x: number): number {
  return neck.nutWidthMm + ((neck.width12Mm - neck.nutWidthMm) * x) / fretX(neck.scaleMm, 12);
}

/** The board's top at `z` across it (0 on the centreline, below it off-centre on a radius). */
export function boardHeight(neck: Neck, z: number): number {
  const r = neck.radiusMm;
  return r === null ? 0 : Math.sqrt(r * r - z * z) - r;
}

/** String `s`'s x where it leaves the saddle: the scale length and its compensation. */
export function saddleX(neck: Neck, s: number): number {
  return neck.scaleMm + neck.compensationMm[s]!;
}

/** String `s`'s z at `x`: evenly spaced at the nut and at the saddle, straight between. */
export function stringZ(neck: Neck, s: number, x: number): number {
  const step = (spread: number) => neck.side * (spread / 2 - (spread * s) / (neck.strings - 1));
  const nut = step(neck.spreadMm.nut);
  return nut + ((step(neck.spreadMm.saddle) - nut) * x) / saddleX(neck, s);
}

/**
 * String `s`'s bottom's height at `x` as built, with the model's own wire (`neck.wire`): a
 * straight line through its action at the nut's face and at the 12th fret, each above the crown
 * under it (above the board, fretless). Another wire raises it by `stringLift`.
 */
export function stringBottom(neck: Neck, s: number, x: number): number {
  const h = crownMm(neck, neck.wire);
  const x12 = fretX(neck.scaleMm, 12);
  const nut = boardHeight(neck, stringZ(neck, s, 0)) + h + acrossAt(neck, neck.nutActionMm, s);
  const twelfth = boardHeight(neck, stringZ(neck, s, x12)) + h + acrossAt(neck, neck.actionMm, s);
  return nut + ((twelfth - nut) * x) / x12;
}

/** String `s`'s centre at `x`, as built. */
export function stringPoint(neck: Neck, s: number, x: number): NeckPoint {
  return [x, stringBottom(neck, s, x) + neck.gaugesMm[s]! / 2, stringZ(neck, s, x)];
}

/** String `s`'s centre at the nut's face and at its saddle point (`string_<s>_nut`, `_saddle`). */
export const stringNut = (neck: Neck, s: number) => stringPoint(neck, s, 0);
export const stringSaddle = (neck: Neck, s: number) => stringPoint(neck, s, saddleX(neck, s));

/** String `s`'s bottom above the crown under it at `x` (the action), with the model's own wire. */
export function actionAt(neck: Neck, s: number, x: number): number {
  const crown = boardHeight(neck, stringZ(neck, s, x)) + crownMm(neck, neck.wire);
  return stringBottom(neck, s, x) - crown;
}

/**
 * How far every string rises when `neck` wears `profile` instead of its own wire: the crowns'
 * difference in height (the action above the crown stays). Up to 0.49 mm on the electric; none
 * on a fretless neck.
 */
export function stringLift(neck: Neck, profile: FretProfile | null): number {
  return crownMm(neck, profile) - crownMm(neck, neck.wire);
}

/** Where string `s` is plucked (`zone_pluck_<s>`): its centre `pluckMm` before the scale length. */
export function pluckZone(neck: Neck, s: number): NeckPoint {
  return stringPoint(neck, s, neck.scaleMm - neck.pluckMm);
}

/**
 * Where a muting palm's edge rests (`zone_palm_mute`): on the strings `palmMuteMm` before the
 * scale length, at the strings' mean top, on the centreline.
 */
export function palmMuteZone(neck: Neck): NeckPoint {
  const x = neck.scaleMm - neck.palmMuteMm;
  let top = 0;
  for (let s = 0; s < neck.strings; s++) top += stringBottom(neck, s, x) + neck.gaugesMm[s]!;
  return [x, top / neck.strings, 0];
}

/**
 * Where a bass guitar's string `s` is slapped or popped (`zone_slap_<s>`): its centre `slapMm`
 * before the scale length; none without.
 */
export function slapZone(neck: Neck, s: number): NeckPoint | null {
  return neck.slapMm === undefined ? null : stringPoint(neck, s, neck.scaleMm - neck.slapMm);
}

/**
 * Where a bass guitar's thumb rests (`zone_thumb_rest`): the rest's top centre, beside string 0
 * and level with its bottom; none without a rest.
 */
export function thumbRestZone(neck: Neck): NeckPoint | null {
  const rest = neck.thumbRest;
  if (!rest) return null;
  const x = neck.scaleMm - rest.beforeMm;
  return [x, stringBottom(neck, 0, x), stringZ(neck, 0, x) + neck.side * rest.outMm];
}

/**
 * Where the upright's plucking thumb anchors (`zone_thumb_anchor`): on the board's bass edge (its
 * E string's side) `thumbAnchorMm` before the scale length; none without.
 */
export function thumbAnchorZone(neck: Neck): NeckPoint | null {
  if (neck.thumbAnchorMm === undefined) return null;
  const x = neck.scaleMm - neck.thumbAnchorMm;
  const half = boardWidth(neck, x) / 2;
  return [x, boardHeight(neck, half), neck.side * half];
}

/** The model's node names. */
export const fretNode = (n: number) => `fret_${String(n).padStart(2, '0')}`;
export const wireNode = (profile: FretProfile) => `frets_${profile}`;
export const wireMaterial = (material: WireMaterial) => `wire_${material}`;
export const swatchNode = (material: WireMaterial) => `swatch_${material}`;
export const stringNode = (s: number) => `string_${s}`;
export const stringNutNode = (s: number) => `string_${s}_nut`;
export const stringSaddleNode = (s: number) => `string_${s}_saddle`;
export const pluckNode = (s: number) => `zone_pluck_${s}`;
export const PALM_MUTE_NODE = 'zone_palm_mute';
export const slapNode = (s: number) => `zone_slap_${s}`;
export const THUMB_REST_NODE = 'zone_thumb_rest';
export const THUMB_ANCHOR_NODE = 'zone_thumb_anchor';
/** The upright's endpin's tip: what it stands on (the floor). */
export const ENDPIN_TIP_NODE = 'endpin_tip';
