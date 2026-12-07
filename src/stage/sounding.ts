/**
 * Which notes sound at a tick (PRD FR-027; owner instruction 91): the one
 * answer the part rolls, the sheets' highlights and the tests read, so a lit
 * note on a roll, a lit note head on a sheet and a note the audio plays can
 * never disagree.
 *
 * ⛔ **The plugin's schedule's own rule** (`plugin/src/schedule.rs`,
 * `hands::plan::notes_of`: `Arrangement::heard`, the mixer's `heard`): every
 * part heard — mute wins over solo, and while any is soloed (the drums too)
 * only the soloed ones are — each note from its start up to, not including,
 * its end. A drum hit is lit for a sixteenth at least: a hit is short, its
 * head on the drum sheet not.
 *
 * ⛔ **And Backing's** (PRD FR-063, Open Question 18; `core::hands::played`): with a
 * guitar playing one part and Backing off, the parts it does not play are silent —
 * muted, as the plugin mutes them — so they are never lit.
 *
 * ⛔⛔ **One rule over any lines of notes** (Phase M4's `/simplify`, ALT#11): [`soundingOf`] and
 * [`litTicks`] are the rule itself; the stage's arrangement ([`soundingAt`]) and the Sheets
 * reader's tracks (`components/sheets/sounding.ts`) each adapt into them, never a second copy.
 */

import type {
  Arrangement,
  ArrangementPart,
  PartAssignment,
  PartKind,
  PlayedNote,
} from '../bindings/score';
import { lastAtOrBefore } from '../lib/sorted';
import type { TaggedNote } from '../sheets/played';
import { heard } from '../score/lib/mix';
import { PPQ } from '../score/state/transport';

/** ⛔ How long a note is lit: its own length (a tick at least) — a drum hit's a sixteenth at least. */
export const litTicks = (note: Pick<PlayedNote, 'lenTicks'>, drums: boolean): number =>
  drums ? Math.max(PPQ / 4, note.lenTicks) : Math.max(1, note.lenTicks);

/** One line of notes asked what sounds: a part, a drum kit, a sheet's track. */
export interface SoundingLine {
  /** Its notes, by their start. */
  readonly notes: readonly PlayedNote[];
  /** Drum hits: each lit a sixteenth at least ([`litTicks`]). */
  readonly drums: boolean;
  /**
   * The longest any of its notes is lit, where it is known: a tick looks back from the last note
   * started only that far. Unknown, every note started is looked at.
   */
  readonly longest?: number;
}

/**
 * ⛔⛔ **The ids sounding at `tick`** on `lines` (each a heard one): every note from its start up
 * to, not including, its end ([`litTicks`]). A search, never a walk of what is still to come.
 */
export function soundingOf(lines: Iterable<SoundingLine>, tick: number): Set<number> {
  const ids = new Set<number>();
  for (const { notes, drums, longest } of lines) {
    for (let i = lastAtOrBefore(notes, tick, (n) => n.startTick); i >= 0; i--) {
      const note = notes[i]!;
      if (longest !== undefined && note.startTick <= tick - longest) break;
      if (tick < note.startTick + litTicks(note, drums)) ids.add(note.id);
    }
  }
  return ids;
}

/** A part's sounding state: muted (its own, or another's solo), on, or absent. */
export function partState(
  parts: ArrangementPart[],
  kind: PartKind,
  drumsSolo = false,
): 'absent' | 'muted' | 'on' {
  const part = parts.find((p) => p.kind === kind);
  if (!part) return 'absent';
  return heard(parts, part, drumsSolo) ? 'on' : 'muted';
}

/**
 * What the instrument plays: its parts, whether Backing sounds the others, and its neck when it
 * is a guitar (`null` a keyboard) — Backing is a guitar's: a keyboard sounds every part.
 */
export type Plays = Pick<PartAssignment, 'plays' | 'backing'> & { fretted?: unknown };

/** Whether `plays` leaves the parts it does not play silent: a guitar's, Backing off. */
export const silencesOthers = (plays?: Plays | null): plays is Plays =>
  !!plays && !plays.backing && plays.fretted != null;

/**
 * `arrangement` as the instrument on stage sounds it (the plugin's `mixer::silenced`): with a
 * guitar's Backing off, the parts it does not play are muted.
 */
export function played(arrangement: Arrangement, plays?: Plays | null): Arrangement {
  if (!silencesOthers(plays) || arrangement.parts.every((p) => plays.plays.includes(p.kind)))
    return arrangement;
  return {
    ...arrangement,
    parts: arrangement.parts.map((p) => (plays.plays.includes(p.kind) ? p : { ...p, muted: true })),
  };
}

/** The parts that sound: every one heard (Backing off: only those the instrument plays). */
export function soundingParts(arrangement: Arrangement, plays?: Plays | null): Set<PartKind> {
  const a = played(arrangement, plays);
  const drumsSolo = a.drums?.solo ?? false;
  return new Set(a.parts.filter((p) => heard(a.parts, p, drumsSolo)).map((p) => p.kind));
}

/** The ids of the notes sounding at `tick` (Backing off: of the parts the instrument plays). */
/**
 * ⛔⛔ **The stage's notes by the tag the engine plays them under** (step 4): each note of a part it
 * plays (and its drums) paired with its tag by its own tick and pitch — the stand underlines and
 * turns on these, never a tick from the clock.
 */
export function stageTagged(
  arrangement: Arrangement,
  tags: readonly (readonly [number, number, number])[],
  plays?: Plays | null,
): Map<number, TaggedNote> {
  const tagAt = new Map<string, number>();
  for (const [tick, pitch, tag] of tags) tagAt.set(`${tick}:${pitch}`, tag);
  const parts = soundingParts(arrangement, plays);
  const notes = arrangement.parts
    .filter((part) => parts.has(part.kind))
    .flatMap((part) => part.notes);
  const drums = arrangement.drums;
  if (drums && heard(arrangement.parts, drums, drums.solo)) notes.push(...drums.notes);
  const out = new Map<number, TaggedNote>();
  for (const note of notes) {
    const tag = tagAt.get(`${note.startTick}:${note.pitch}`);
    if (tag !== undefined) out.set(tag, { id: note.id, tick: note.startTick, trackId: '' });
  }
  return out;
}

export function soundingAt(
  arrangement: Arrangement,
  tick: number,
  plays?: Plays | null,
): Set<number> {
  const parts = soundingParts(arrangement, plays);
  const lines: SoundingLine[] = arrangement.parts
    .filter((part) => parts.has(part.kind))
    .map((part) => ({ notes: part.notes, drums: false }));
  const drums = arrangement.drums;
  if (drums && heard(arrangement.parts, drums, drums.solo))
    lines.push({ notes: drums.notes, drums: true });
  return soundingOf(lines, tick);
}
