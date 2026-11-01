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
 */

import type { Arrangement, ArrangementPart, PartAssignment, PartKind } from '../bindings/score';
import { heard } from '../score/lib/mix';
import { PPQ } from '../score/state/transport';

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
export function soundingAt(
  arrangement: Arrangement,
  tick: number,
  plays?: Plays | null,
): Set<number> {
  const parts = soundingParts(arrangement, plays);
  const ids = new Set<number>();
  for (const part of arrangement.parts) {
    if (!parts.has(part.kind)) continue;
    for (const note of part.notes) {
      if (note.startTick > tick) break;
      if (tick < note.startTick + Math.max(1, note.lenTicks)) ids.add(note.id);
    }
  }
  const drums = arrangement.drums;
  if (drums && heard(arrangement.parts, drums, drums.solo)) {
    for (const note of drums.notes) {
      if (note.startTick > tick) break;
      if (tick < note.startTick + Math.max(PPQ / 4, note.lenTicks)) ids.add(note.id);
    }
  }
  return ids;
}
