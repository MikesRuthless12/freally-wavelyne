/**
 * ⛔⛔ **WHO IS TALKING, SEEN AS WELL AS HEARD** — TASK-1343 (4), the accessibility rule's *"every
 * sound has a visible counterpart"*: a deaf or hard-of-hearing producer in a room sees which
 * person's voice is sounding.
 *
 * ▶ Each remote voice is measured **on this machine, from the track it receives**, against the
 * room gate's own thresholds and hysteresis (`gate.ts`: open over −45 dBFS, close under −51) — a
 * voice-operated switch, a decades-old technique. The roster shows a *talking* word beside the
 * name while it is open.
 *
 * ⛔ **What it does not do, on purpose** (claims read 2026-12-06, `docs/legal/decisions-2026-12-05.md`
 * › *Still to read*): no area or layout is chosen by who speaks, nobody is reordered, nothing is
 * identified among people sharing one machine, and nothing is sent to anyone.
 *
 * ⚠ **Measured on a timer, ten times a second, only while a remote voice is connected** — a room
 * in use, never an idle window; the roster changes only when someone starts or stops.
 */

import { create } from 'zustand';

import { attachMeter, gateDecision } from './gate';

/** How often a voice is measured, in milliseconds. */
export const LISTEN_MS = 100;

/** Who is talking now, by peer id. */
export const useTalking = create<{ readonly talking: ReadonlySet<string> }>(() => ({
  talking: new Set(),
}));

/** Marks `peer` talking or not; the store changes only when the answer does. */
export function setTalking(peer: string, on: boolean): void {
  const now = useTalking.getState().talking;
  if (now.has(peer) === on) return;
  const next = new Set(now);
  if (on) next.add(peer);
  else next.delete(peer);
  useTalking.setState({ talking: next });
}

/**
 * Measures `level()` (dBFS) every [`LISTEN_MS`] and calls `said` each time the gate's answer
 * changes. The returned stop ends the watch, and says `false` if it was open, so no mark is left
 * behind a voice that went away.
 */
export function watchTalking(level: () => number, said: (on: boolean) => void): () => void {
  let on = false;
  const timer = setInterval(() => {
    const next = gateDecision(level(), on);
    if (next !== on) {
      on = next;
      said(on);
    }
  }, LISTEN_MS);
  return () => {
    clearInterval(timer);
    if (on) said(false);
  };
}

/** The one context every remote voice is measured in, made on first use. */
let context: AudioContext | null = null;

/**
 * Watches `track` (a remote person's received voice) and marks `peer` talking while it is open.
 * ⚠ A tap, never a stage: the meter is connected to nothing onward, so what is heard is untouched.
 * Where there is no Web Audio (a test, an old engine) it watches nothing.
 */
export function listenFor(peer: string, track: MediaStreamTrack): () => void {
  if (typeof AudioContext === 'undefined') return () => undefined;
  context ??= new AudioContext();
  // ⚠ The producer joined the room with a press, so the page may run audio; resumed in case.
  void context.resume().catch(() => undefined);
  const meter = attachMeter(context, new MediaStream([track]));
  const stop = watchTalking(meter.level, (on) => {
    setTalking(peer, on);
  });
  return () => {
    stop();
    meter.stop();
  };
}
