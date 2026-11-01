/**
 * Where the music is, as Handscore's page draws it (Handscore's TASK-026,
 * TASK-041) — ⛔⛔ **on Wavelyne's one clock** (TASK-366, TASK-352).
 *
 * Handscore's plugin kept a clock of its own and the page asked it where it
 * was every 33 ms. ⛔ **That clock did not come in**: Wavelyne's transport is
 * the only one, and this reads it.
 *
 * # Where each fact comes from
 *
 * - ⛔ **The playhead and whether it moves: Wavelyne's meter snapshot**, pushed
 *   every frame (`state/meters.ts`' `onSnapshot`) — the same reading Wavelyne's
 *   own arrangement draws its playhead from. ⚠ That replaced Handscore's 33 ms
 *   `transport_get` poll: Wavelyne already pushes it, so asking for it too
 *   would be a second, later copy of the same number.
 * - ⚠ **The tempo at the playhead, the loop and the arrangement's id:
 *   `transport_get`**, which the snapshot does not carry. It is asked when the
 *   transport starts, stops or jumps state, when the project changes (the
 *   snapshot's seam serial moves — a tempo or a brace is an edit), and while
 *   the music moves at most every [[TEMPO_ASK_MS]], because the tempo at the
 *   playhead moves along the tempo map as it plays. That poll stays: it reads
 *   state nothing pushes.
 *
 * # Between reports
 *
 * ⛔ **A report is late by the time it arrives**, and late by a different
 * amount each time. The visual clock never jumps to it: it runs at the tempo
 * and leans a little toward each report ([`VisualClock`]), so the hands keep
 * time to well under a frame. It snaps only when the music really jumped — a
 * start, a stop, a seek, a new tempo.
 *
 * ⛔ **The visual latency** (0–200 ms, Settings): the sound leaves the computer
 * after the audio buffer and the device, so the stage is drawn that much
 * behind the clock to land each key on its sound.
 */

import { create } from 'zustand';

import { coalesced } from '../../lib/coalesced';
import { SUBTICKS_PER_TICK } from '../../state/arrangement';
import { onSnapshot } from '../../state/meters';
import type { MeterSnapshot } from '../../lib/meterBridge';
import type { TransportState } from '../lib/bridge-types';
import { invoke } from '../lib/ipc';

/** MIDI Master's resolution — Handscore's, and Wavelyne's. */
export const PPQ = 960;

/**
 * Milliseconds per tick at `bpm`.
 *
 * ⚠ Handscore's `tickAt`, `beatTicks` and `barTicks` did not come in with it
 * (M2's `/simplify`, 2026-10-30): [`VisualClock`] is the one interpolation
 * the page draws by, and the bar arithmetic comes with the stage that reads it
 * (Phase M3).
 */
export const msPerTick = (bpm: number) => 60_000 / (bpm * PPQ);

/** The visual latency's range (Handscore's PRD FR-041's setting). */
export const MAX_VISUAL_LATENCY_MS = 200;

/** How far the clock leans toward each report: a tenth of the difference. */
const LEAN = 0.1;
/** A report this far from the clock (ms) is a jump, not lateness: the clock snaps. */
const SNAP_MS = 120;

/** A clock report: Wavelyne's transport, in Handscore's ticks. */
export interface ClockReport {
  playing: boolean;
  tick: number;
  bpm: number;
  loopTicks: number;
  /**
   * ⛔ Where the loop starts, in ticks — Wavelyne's brace can begin anywhere,
   * where Handscore's loop always began at 0 (absent: 0).
   */
  loopStart?: number;
  /** How fast and which way the clock runs (1 when absent). */
  rate?: number;
}

export class VisualClock {
  /** At `anchorAt` (ms), the clock read `anchorTick`. */
  private anchorTick = 0;
  private anchorAt = 0;
  private bpm = 120;
  private loopTicks = 0;
  private loopStart = 0;
  /**
   * ⛔ **Whether the transport will go round the loop from where it was last put** — inside the
   * brace, or before it on its way in. A playhead past the brace's end plays straight on
   * (`Transport::loop_boundary`), and the stage drew it wrapped into the brace (TASK-372).
   */
  private wraps = false;
  private playing = false;
  private rate = 1;
  private latency = 0;
  /** When the page last moved the clock itself: a report asked before then is stale. */
  private movedAt = -Infinity;
  /** Told when what the clock shows changes (the stage redraws then, and only then). */
  private listener: (() => void) | null = null;
  /** When the music last started, and from where: before it (latency behind), the start is drawn. */
  private startedAt = 0;
  private startTick = 0;

  /** Settings → Visual latency, clamped to 0–200 ms. */
  set latencyMs(ms: number) {
    this.latency = Math.min(MAX_VISUAL_LATENCY_MS, Math.max(0, Number.isFinite(ms) ? ms : 0));
  }

  get latencyMs(): number {
    return this.latency;
  }

  /** Whether the music is playing (as last reported). */
  get running(): boolean {
    return this.playing;
  }

  /** The loop's length in ticks (0: no loop). */
  get loop(): number {
    return this.loopTicks;
  }

  get tempo(): number {
    return this.bpm;
  }

  /** Be told when what the clock shows changes — one listener (the stage). */
  onChange(listener: (() => void) | null): void {
    this.listener = listener;
  }

  /** A report of the transport, asked for at `asked` and arriving at `now` (ms). */
  report(report: ClockReport, now: number, asked = now): void {
    const { playing, tick, bpm, loopTicks } = report;
    const rate = report.rate ?? 1;
    const loopStart = report.loopStart ?? 0;
    // Asked before the page moved the clock: it cannot know of the move.
    if (asked < this.movedAt) return;
    // When the transport was read: halfway there and back.
    const at = (asked + now) / 2;
    const reshaped =
      playing !== this.playing ||
      bpm !== this.bpm ||
      loopTicks !== this.loopTicks ||
      loopStart !== this.loopStart ||
      rate !== this.rate;
    const jumped =
      !playing ||
      reshaped ||
      Math.abs(this.wrapDelta(tick - this.raw(at))) * msPerTick(bpm) > SNAP_MS;
    // What the stage shows changes on a new shape, a snap while playing, or a
    // new place while still — never on a still clock saying the same again.
    const shows = reshaped || (jumped && (playing || tick !== this.anchorTick));
    if (playing && !this.playing) {
      this.startedAt = at;
      this.startTick = tick;
    }
    this.bpm = bpm;
    this.loopTicks = loopTicks;
    this.loopStart = loopStart;
    this.wraps = this.wrapsFrom(tick);
    this.playing = playing;
    this.rate = rate;
    if (jumped) {
      this.anchorTick = tick;
    } else {
      const predicted = this.raw(at);
      this.anchorTick = predicted + this.wrapDelta(tick - predicted) * LEAN;
    }
    this.anchorAt = at;
    if (shows) this.listener?.();
  }

  /** The clock at `now`, unwrapped (ticks), before the visual latency. */
  private raw(now: number): number {
    if (!this.playing) return this.anchorTick;
    return this.anchorTick + (this.rate * (now - this.anchorAt)) / msPerTick(this.bpm);
  }

  /** Whether a transport put at `tick` goes round the loop: before its end, not past it. */
  private wrapsFrom(tick: number): boolean {
    return this.loopTicks > 0 && tick < this.loopStart + this.loopTicks;
  }

  /** A difference of ticks, the short way round the loop (none past its end). */
  private wrapDelta(delta: number): number {
    const loop = this.loopTicks;
    if (loop <= 0 || !this.wraps) return delta;
    const d = ((delta % loop) + loop) % loop;
    return d > loop / 2 ? d - loop : d;
  }

  /**
   * The page moved the clock itself (a scrub or a jump, Handscore's owner
   * instruction 57): draw `tick` at once, before the next report confirms it.
   */
  jumpTo(tick: number, now: number): void {
    this.anchorTick = tick;
    this.anchorAt = now;
    this.movedAt = now;
    this.wraps = this.wrapsFrom(tick);
    if (this.playing) {
      this.startedAt = now - this.latency;
      this.startTick = tick;
    }
    this.listener?.();
  }

  /** The tick to draw at `now`: the visual latency behind, within the loop. */
  tick(now: number): number {
    const seen = now - this.latency;
    const raw = !this.playing
      ? this.anchorTick
      : seen < this.startedAt
        ? this.startTick
        : this.raw(seen);
    return this.wrap(raw);
  }

  /**
   * ⛔ **Where `raw` plays, as Wavelyne's transport wraps it**: inside the loop
   * once it reaches the loop, and straight on before it — the transport plays
   * up to a brace that starts at bar 5 and only then goes round.
   *
   * ⚠ Handscore wrapped every tick into `[0, loop)`, a negative one included
   * (held Rewind). Wavelyne's transport never runs backwards, so a tick before
   * the loop's start is never a wrap: it is the music before the brace.
   *
   * ⛔ **And a transport put past the brace's end plays straight on** (TASK-372):
   * it wraps only what it reaches from inside the brace or before it.
   */
  private wrap(raw: number): number {
    const loop = this.loopTicks;
    if (loop <= 0 || !this.wraps || raw < this.loopStart) return Math.max(0, raw);
    return this.loopStart + ((((raw - this.loopStart) % loop) + loop) % loop);
  }

  // ⛔ **No `ms()`** (TASK-372). Handscore's timed the song as `tick × msPerTick(tempo)` at the
  // tempo AT THE PLAYHEAD, and its notes at the song's own: one number, so they agreed. Under
  // Wavelyne's tempo map they part at the first change, and every note after it lands off its
  // tick. The stage times a tick on the song's own clock (`src/stage/time.ts`).
}

/**
 * ⛔ **The one visual clock Handscore's page draws by** — fed by
 * [`followTransport`] while the score page is mounted (`score/mount.ts`). The
 * stage reads it every frame from Phase M3.
 */
export const scoreClock = new VisualClock();

// ── The feed: Wavelyne's transport into the clock ─────────────────────────

/** ⚠ How often, at most, the tempo at the playhead is asked for while the music moves. */
export const TEMPO_ASK_MS = 250;

interface ScoreTransport {
  /**
   * ⛔ The last `transport_get` answer — the tempo, the loop, the arrangement's
   * id — or `null` before the first, and for ever outside Tauri.
   */
  readonly state: TransportState | null;
}

/** What Handscore's page knows of Wavelyne's transport, between frames. */
export const useScoreTransport = create<ScoreTransport>(() => ({ state: null }));

/**
 * ⛔ **Asks `transport_get` once**, and keeps the answer. ⚠ A refusal — no Rust
 * behind a browser render — leaves the last answer standing: there is nothing
 * truer to draw.
 */
export async function readTransport(): Promise<TransportState | null> {
  const state = await invoke<TransportState>('transport_get').catch(() => null);
  if (state !== null) useScoreTransport.setState({ state });
  return state;
}

/** The clock report one snapshot makes, with what `transport_get` last said. */
export function reportOf(snapshot: MeterSnapshot, state: TransportState | null): ClockReport {
  return {
    playing: snapshot.transport.state !== 'stopped',
    tick: snapshot.transport.position / SUBTICKS_PER_TICK,
    bpm: state?.bpm ?? 120,
    loopTicks: state?.loopTicks ?? 0,
    loopStart: state?.loopStart ?? 0,
  };
}

/**
 * ⛔⛔ **FEEDS `clock` FROM WAVELYNE'S TRANSPORT** until the returned function
 * is called — the playhead from every meter snapshot, the rest from
 * `transport_get` when it can have changed (see the module note).
 *
 * ⚠ `now` is injectable for the tests; the page's own is `performance.now()`.
 */
export function followTransport(
  clock: VisualClock,
  now: () => number = () => performance.now(),
): () => void {
  let phase: string | null = null;
  let seam: number | null = null;
  let askedAt = -Infinity;
  // ⚠ One question out at a time, and one owed if something changed while it
  // was out (`lib/coalesced.ts`): a press landing mid-question must still be
  // asked about, and sixty presses must not be sixty questions in flight.
  const question = coalesced(async () => {
    await readTransport();
  });

  const ask = (at: number) => {
    askedAt = at;
    void question.run();
  };

  ask(now());
  return onSnapshot((snapshot) => {
    const at = now();
    const moved = snapshot.transport.state !== phase || snapshot.signals.seam !== seam;
    const rolling = snapshot.transport.state !== 'stopped';
    phase = snapshot.transport.state;
    seam = snapshot.signals.seam;
    if (moved || (rolling && at - askedAt >= TEMPO_ASK_MS)) ask(at);
    clock.report(reportOf(snapshot, useScoreTransport.getState().state), at);
  });
}
