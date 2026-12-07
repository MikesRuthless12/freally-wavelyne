import table from './motion.json';

/**
 * ⛔ **The Freally family's one timing table** — `motion.json`, copied byte
 * for byte from the playbook (`npm run art:ui-sfx`, held by
 * `scripts/sync-ui-sfx.mjs`). The playbook made each move's interface sound
 * from the same row, so a sound lasts exactly as long as its move (owner,
 * 2026-09-30, for every Freally app).
 *
 * ⚠ **Wavelyne's moves keep their own shape** — the cut (§ F-22) — and take
 * only the DURATION from here: `tokens.css`'s `--duration-modal-*` and
 * `--duration-panel-*` are this table's rows, and `ui_sfx.length.test.ts` holds
 * them to it. Never a duration typed for one of these moves anywhere else.
 */
export type MoveId = keyof typeof table.moves;

/** A move's sound, or the tick reduced motion plays instead (it has no move). */
export type SoundId = MoveId | 'still';

export interface Move {
  /** How long the move — and its sound — lasts. */
  readonly ms: number;
  /** Its curve, as CSS writes one. */
  readonly ease: string;
  /** The WAV the playbook made for it (`public/ui/sfx/ui/`). */
  readonly sound: string;
}

export const MOVES: Readonly<Record<MoveId, Move>> = table.moves;

/** The reduced-motion tick's row. */
export const STILL: Pick<Move, 'ms' | 'sound'> = table.still;

/** The table's sample rate: every WAV is exactly `ms × rate / 1000` frames. */
export const SAMPLE_RATE: number = table.sampleRate;

/** The row for a sound: a move's, or the tick's. */
export const rowOf = (id: SoundId): Pick<Move, 'ms' | 'sound'> =>
  id === 'still' ? STILL : MOVES[id];
