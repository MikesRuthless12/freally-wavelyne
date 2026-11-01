/**
 * ⛔⛔ **THE GUITARS AND THE BASSES BY NAME, AND WHAT THE HEADER OFFERS FOR THEM — WITHOUT THREE**
 * (Phase M3, TASK-374, TASK-375).
 *
 * ▶ The stage's header (`StagePanel.tsx`) names every instrument the stage can stand, and offers
 * a guitar's *Plays*, a bass guitar's strings and a neck's fret wire, before anything of the
 * stage's has loaded — so, as the pianos' names moved out of their loader (`pianos/ids.ts`), these
 * live here, apart from the necks' geometry (`frets/layout.ts`) and its wire (`frets/fretwire.ts`),
 * which are three's company. ⚠ `ids.test.ts` holds every list below to those two and to the
 * score crate's cards, so the header can never offer what the stage cannot stand.
 */

/**
 * The six guitars, in the picker's order (`wavelyne-score`'s `instruments::ALL`), by asset id:
 * the steel-string, the classical, the electric, the muted guitar (the electric's model), and the
 * two rock guitars — the electric through the Guitar Amp's Crunch and High Gain (TASK-379).
 */
export const GUITARS = [
  'guitar',
  'nylon',
  'electric',
  'muted',
  'overdriven',
  'distortion',
] as const;
export type GuitarId = (typeof GUITARS)[number];

/** The three basses, in the picker's order: the bass guitar plucked and slapped, the upright. */
export const BASSES = ['pluckBass', 'slapBass', 'uprightBass'] as const;
export type BassId = (typeof BASSES)[number];

/** A guitar or a bass: what stands on a neck. */
export type FrettedId = GuitarId | BassId;

/** Whether an asset is one of the basses (which play the Bass, whatever is asked of a guitar). */
export const isBassId = (asset: string): asset is BassId =>
  (BASSES as readonly string[]).includes(asset);

/** Whether an asset (`InstrumentInfo.asset`) is one of the stage's guitars or basses. */
export const isFretted = (asset: string): asset is FrettedId =>
  (GUITARS as readonly string[]).includes(asset) || isBassId(asset);

/**
 * ⛔ **Each by its instrument's own name** — MIDI Master's for the factory library's seven, and
 * Handscore's for its two rock guitars (`InstrumentId::display_name`: *"a readout that can lie
 * will"*). ⚠ Never translated, as every instrument's name in the browser: it is the instrument's
 * name, not a sentence about it.
 */
export const FRETTED_NAMES: Readonly<Record<FrettedId, string>> = {
  guitar: 'Guitar',
  nylon: 'Nylon Guitar',
  electric: 'Electric Guitar',
  muted: 'Muted Guitar',
  overdriven: 'Overdriven Guitar',
  distortion: 'Distortion Guitar',
  pluckBass: 'Pluck Bass',
  slapBass: 'Slap Bass',
  uprightBass: 'Upright Bass',
};

/**
 * ⛔ **What a guitar can be asked to play — *Plays*** (Handscore's FR-063): the Chords, strummed or
 * fingerpicked by its way of playing, or a line, picked — the Melody or the Counter. ⚠ A bass
 * plays the Bass and is asked nothing.
 */
export const GUITAR_PARTS = ['chords', 'melody', 'counter'] as const;
export type GuitarPart = (typeof GUITAR_PARTS)[number];

/** Whether a part is one a guitar can be asked to play. */
export const isGuitarPart = (part: string): part is GuitarPart =>
  (GUITAR_PARTS as readonly string[]).includes(part);

/**
 * ⛔ **The bass guitars, which may have five strings** (owner instruction 124: a low B under the
 * E): the plucked one and the slapped one. ⚠ The upright has its four.
 */
export const FIVE_STRINGERS: readonly BassId[] = ['pluckBass', 'slapBass'];

/** The strings a bass guitar may have: four (the default, Handscore's) or five. */
export const BASS_STRINGS = [4, 5] as const;
export type BassStrings = (typeof BASS_STRINGS)[number];

/**
 * ⛔ **The necks that offer the fret-wire choice** (Handscore's FR-068: the electric's — the muted
 * guitar's with it — the bass guitars' on four strings and on five, and the rock guitar's), by
 * their model (`InstrumentInfo.model`). ⚠ The steel-string and the classical keep the vintage wire
 * they are built with, and the upright is fretless.
 */
export const WIRE_NECKS = ['electric', 'pluckBass', 'pluckBass5', 'rock'] as const;
export type WireNeck = (typeof WIRE_NECKS)[number];

/** Whether neck `model` offers the fret-wire choice. */
export const choosesWireOn = (model: string): model is WireNeck =>
  (WIRE_NECKS as readonly string[]).includes(model);

/** Every crown profile, in the picker's order (`frets/layout.ts`' `PROFILE_IDS`). */
export const WIRE_PROFILES = ['vintage', 'narrowTall', 'mediumJumbo', 'jumbo'] as const;
export type WireProfile = (typeof WIRE_PROFILES)[number];

/**
 * The profile each neck that offers the choice is built with (`frets/fretwire.ts`' `builtWire`,
 * Handscore's FR-068 defaults): medium-jumbo on the electric and the bass guitars, jumbo on the
 * rock guitar — what the header shows before anything is chosen.
 */
export const BUILT_WIRE: Readonly<Record<WireNeck, WireProfile>> = {
  electric: 'mediumJumbo',
  pluckBass: 'mediumJumbo',
  pluckBass5: 'mediumJumbo',
  rock: 'jumbo',
};

/** Both metals (`frets/layout.ts`' `WIRE_MATERIALS`): nickel-silver, the default, and steel. */
export const WIRE_METALS = ['nickelSilver', 'stainlessSteel'] as const;
export type WireMetal = (typeof WIRE_METALS)[number];

/** A neck's fret wire as the producer chose it: its crown and its metal. */
export interface WireChosen {
  readonly profile: WireProfile;
  readonly material: WireMetal;
}
