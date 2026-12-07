/**
 * The pad lights (PRD FR-137; roadmap TASK-251, owner instruction 40): every pad lit by every
 * hit, as a real pad's light is — each kit piece its own colour, the brightness from the
 * velocity, a quick rise and a slower fade — and, in a lesson, the next pads glowing faintly
 * before they are due and a wrong pad flashing red. Reduce motion keeps the colours and drops
 * the rise and the fade: a pad is lit at its brightness while its hit sounds.
 *
 * Pure functions of time: the stage and the Drums tab's pads read them every frame.
 */

import type { PadEvent } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';
import { lastAtOrBefore } from '../noteIndex';
import { PAD_COUNT } from './layout';

/** What a pad plays, for its colour: each its own `--pad-*` token. */
export type PadPiece =
  'kick' | 'snare' | 'clap' | 'closedHat' | 'openHat' | 'tom' | 'cymbal' | 'perc';

export const PAD_PIECES: readonly PadPiece[] = [
  'kick',
  'snare',
  'clap',
  'closedHat',
  'openHat',
  'tom',
  'cymbal',
  'perc',
];

/**
 * ⚠ Each piece's light until the theme's own are read (`PadsLayer.readColours`, the `--pad-*`
 * tokens): Handscore's, as its dark theme set them (`tokens.css`). ⛔ Wavelyne's tokens have no
 * `--pad-*` (TASK-376 brought the pads, not a palette for them), so these stand in — a lit pad in
 * its piece's colour, as Handscore's FR-137 has it, never white for every piece — which is why the
 * hard-coded-colour rule is waived here, as it is for the neck's dots (`frets/dots.ts`).
 */
export const PAD_COLOURS: Readonly<Record<PadPiece, string>> = {
  /* eslint-disable no-restricted-syntax -- the fallback above, until the theme names its own */
  kick: '#f472b6',
  snare: '#fb923c',
  clap: '#facc15',
  closedHat: '#22d3ee',
  openHat: '#60a5fa',
  tom: '#a78bfa',
  cymbal: '#e2e8f0',
  perc: '#4ade80',
  /* eslint-enable no-restricted-syntax */
};

/** The token each piece is lit in, and a wrong pad's. */
export const pieceToken = (piece: PadPiece) =>
  `--pad-${piece.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`;
export const WRONG_TOKEN = '--pad-wrong';

/** The piece a General MIDI drum note is struck on. */
export function pieceOf(note: number): PadPiece {
  if (note === 35 || note === 36) return 'kick';
  if (note === 38 || note === 40 || note === 34) return 'snare';
  if (note === 37 || note === 39) return 'clap';
  if (note === 42) return 'closedHat';
  if (note === 44 || note === 46) return 'openHat';
  if ([41, 43, 45, 47, 48, 50].includes(note)) return 'tom';
  if ([49, 51, 52, 53, 55, 57, 59].includes(note)) return 'cymbal';
  return 'perc';
}

/** The light's rise to full (ms). */
export const RISE_MS = 40;
/** Its fade to dark after the rise (ms). */
export const FADE_MS = 300;
/** How long a wrong pad flashes (ms). */
export const WRONG_MS = 250;
/** A due pad's faint glow, and how long before it is due it starts (in beats). */
export const GUIDE = 0.3;
export const GUIDE_BEATS = 1;
/** The softest hit's share of full brightness. */
export const SOFTEST = 0.25;

/** A hit's brightness at full: a quarter at the softest, full at 127. */
export function brightness(velocity: number): number {
  const v = Math.min(127, Math.max(1, velocity));
  return SOFTEST + ((1 - SOFTEST) * (v - 1)) / 126;
}

/** The light `since` ms after a hit: up over RISE_MS, then down over FADE_MS (0–1). */
export function glow(since: number): number {
  if (since < 0) return 0;
  if (since < RISE_MS) return since / RISE_MS;
  const fade = (since - RISE_MS) / FADE_MS;
  return fade >= 1 ? 0 : (1 - fade) * (1 - fade);
}

/** A hit as the light reads it: when it struck and how long it sounds (ms), how hard. */
export interface LitHit {
  at: number;
  lenMs: number;
  velocity: number;
}

/** A pad's light at `now` from its hits (the latest wins), with Reduce motion or not. */
export function level(hits: readonly LitHit[], now: number, reduced: boolean): number {
  let best = 0;
  for (const hit of hits) {
    const since = now - hit.at;
    const lit = reduced ? (since >= 0 && since < Math.max(hit.lenMs, 1) ? 1 : 0) : glow(since);
    best = Math.max(best, lit * brightness(hit.velocity));
  }
  return best;
}

/** A due pad's faint glow at `now`: from GUIDE_BEATS before `due` until it is hit or due. */
export function guide(now: number, due: number, beatMs: number, struck: boolean): number {
  if (struck) return 0;
  return now >= due - GUIDE_BEATS * beatMs && now <= due ? GUIDE : 0;
}

/** Beyond this a hit's light is out: the rise and the fade. */
export const LIT_MS = RISE_MS + FADE_MS;

/**
 * Each pad's hits as its light reads them: the song's on its own clock (ms), from the plan's
 * pad events, and the live ones — the mouse's, a controller's — on the page's; the stage's
 * pads and the Drums tab's alike.
 */
export class PadHits {
  /** Each pad's song hits, by time (the plan's events come sorted). */
  song: LitHit[][] = Array.from({ length: PAD_COUNT }, () => []);
  loopMs = 0;
  /** The pads held now, since when (the page's clock). */
  readonly held = new Map<number, number>();
  /** Each pad's last live hit, let go or not. */
  readonly live: (LitHit | null)[] = Array.from({ length: PAD_COUNT }, () => null);

  /** The song's hits: `pads` (the plan's) at `bpm` in a loop `loopTicks` long. */
  setSong(pads: readonly PadEvent[], bpm: number, loopTicks: number): void {
    const ms = msPerTick(bpm);
    this.song = Array.from({ length: PAD_COUNT }, () => []);
    this.loopMs = loopTicks * ms;
    for (const e of pads)
      this.song[e.pad]?.push({ at: e.startTick * ms, lenMs: e.lenTicks * ms, velocity: e.vel });
  }

  /** The pads held now, at `now`: the pads newly struck, or `null` when nothing changed. */
  setHeld(pads: readonly number[], now: number): number[] | null {
    const struck: number[] = [];
    let changed = false;
    for (const pad of pads) {
      if (this.held.has(pad)) continue;
      this.held.set(pad, now);
      this.live[pad] = { at: now, lenMs: Infinity, velocity: 100 };
      struck.push(pad);
    }
    for (const [pad, at] of this.held) {
      if (pads.includes(pad)) continue;
      this.held.delete(pad);
      this.live[pad] = { at, lenMs: now - at, velocity: 100 };
      changed = true;
    }
    return struck.length || changed ? struck : null;
  }

  /** The song's hits on `pad` near `t` (song ms): the latest and, at the loop's seam, the last. */
  songHits(pad: number, t: number): LitHit[] {
    const hits = this.song[pad]!;
    if (hits.length === 0) return [];
    const i = lastAtOrBefore(hits, t, (h) => h.at);
    const near: LitHit[] = [];
    if (i >= 0) near.push(hits[i]!);
    if (this.loopMs > 0 && (i < 0 || t - hits[i]!.at > LIT_MS)) {
      const last = hits[hits.length - 1]!;
      near.push({ ...last, at: last.at - this.loopMs });
    }
    return near;
  }

  /** `pad`'s light from its live hit at `now` (the page's clock). */
  liveLight(pad: number, now: number, reduced: boolean): number {
    const hit = this.live[pad];
    return hit ? level([hit], now, reduced) : 0;
  }

  /** `pad`'s light: its song hits at `songMs` (none while stopped), its live hit at `now`. */
  light(pad: number, songMs: number | null, now: number, reduced: boolean): number {
    const song = songMs === null ? 0 : level(this.songHits(pad, songMs), songMs, reduced);
    return Math.max(song, this.liveLight(pad, now, reduced));
  }
}

/**
 * When the song next strikes `pad` at or after `from` (song ms), the loop come round if need be;
 * none if the song never strikes it.
 */
export function nextDue(hits: PadHits, pad: number, from: number): number | null {
  const song = hits.song[pad]!;
  if (song.length === 0) return null;
  const i = lastAtOrBefore(song, from, (h) => h.at);
  if (i >= 0 && song[i]!.at === from) return from;
  if (i + 1 < song.length) return song[i + 1]!.at;
  return hits.loopMs > 0 ? song[0]!.at + hits.loopMs : null;
}

/** A wrong pad's flash at `now` after it was hit at `at` (0 or 1, no fade). */
export function wrong(now: number, at: number): number {
  const since = now - at;
  return since >= 0 && since < WRONG_MS ? 1 : 0;
}
