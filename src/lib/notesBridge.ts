/**
 * ⛔⛔ **THE NOTES THE ENGINE IS PLAYING** — step 4 of the owner's choices of 2026-12-06
 * (*"Follow the played notes"*, *"Underline the note"*; Avid US 7,790,975 B2;
 * `docs/legal/decisions-2026-12-06.md` § 2).
 *
 * The Sheets reader follows what the engine actually plays, by identity: every note of the song
 * goes to the audio thread under a tag (`wavelyne_audio::notes::note_tag` of its clip and its note,
 * the same tag the sheet gives it), and each track's note stream keeps the tag of the note it has
 * down at each pitch and the last it started. `meter://localhost/notes` (`NoteBank::heard`) serves
 * that as bytes, the meters' door, never `invoke`. ⛔ Nothing here holds a tempo, a clock or a time:
 * the reader underlines what the engine says it is playing, and nothing else.
 *
 * Layout, little-endian: `u32` rings, `u32` notes playing, each ring's `f64` count started and
 * `f64` last tag started, then each note playing's tag as an `f64` (every tag is under 2^53).
 */
import { meterSchemeUrl } from './meterBridge';

/** One reading of what the engine is playing. */
export interface Heard {
  /** The tags of the notes of the song sounding now. */
  readonly playing: ReadonlySet<number>;
  /** Each track's notes started so far, and the last it started (0: none yet). */
  readonly rings: readonly { readonly started: number; readonly last: number }[];
}

/** Nothing playing. */
export const SILENT: Heard = { playing: new Set(), rings: [] };

/** `bytes` as a [`Heard`], or `null` if they are not one (a short or torn answer). */
export function decodeHeard(bytes: ArrayBuffer): Heard | null {
  if (bytes.byteLength < 8) return null;
  const view = new DataView(bytes);
  const rings = view.getUint32(0, true);
  const playing = view.getUint32(4, true);
  if (bytes.byteLength !== 8 + rings * 16 + playing * 8) return null;
  const out: { started: number; last: number }[] = [];
  for (let i = 0; i < rings; i++) {
    out.push({
      started: view.getFloat64(8 + i * 16, true),
      last: view.getFloat64(16 + i * 16, true),
    });
  }
  const tags = new Set<number>();
  const from = 8 + rings * 16;
  for (let i = 0; i < playing; i++) tags.add(view.getFloat64(from + i * 8, true));
  return { playing: tags, rings: out };
}

/**
 * ⛔ **The notes started between two readings, last first**: a ring whose count moved started its
 * `last` since `before`. The page turns on these, so a note too short to be seen sounding is still
 * seen started.
 */
export function startedSince(before: Heard, now: Heard): number[] {
  const started: number[] = [];
  now.rings.forEach((ring, i) => {
    const was = before.rings[i];
    if (ring.last !== 0 && (was === undefined || ring.started !== was.started)) started.push(ring.last);
  });
  return started;
}

/** One reading from the engine, or `null` when there is none (no backend, or a failed read). */
export async function readHeard(): Promise<Heard | null> {
  try {
    const response = await fetch(meterSchemeUrl('/notes'), { cache: 'no-store' });
    if (!response.ok) return null;
    return decodeHeard(await response.arrayBuffer());
  } catch {
    return null;
  }
}
