/**
 * ⛔⛔ **ONE ASK PER QUESTION, ON THE FACES' ONE LOOP** — TASK-679D (the owner,
 * 2026-11-14: *"fast and nimble, not slow and hogging the ram and cpu usage"*).
 *
 * ▶ **There were seven of these.** A face that draws its device's own figures
 * asks the backend for them while it is mounted (`device_readings`, a view
 * command, the Wavetable's glance), and each family of faces had written the
 * asking again: a `setInterval` of its own, ten to twenty asks a second for as
 * long as the face was up. They agreed on the idea and differed in what they
 * got right. Two kept asking in a hidden window. Three drew the face again on
 * every answer, changed or not. None slowed while the session was silent and
 * stopped, and two faces on one device asked twice.
 *
 * This is the one copy. A question is a command and its arguments; everyone
 * who asks the same question shares one ask ([[watchAnswer]]), which rides
 * `state/faces.ts`' loop ([[rideFaces]]):
 *
 * - at the fastest rate any of its watchers asked for, while its answer
 *   changes or anything in the session moves;
 * - once a second while its answer stays the same and the session is still
 *   (`RIDE_IDLE_MS`), back at once when the answer changes, the transport
 *   rolls, a level rises, or the producer presses or types;
 * - never in a hidden window, and never twice at once: an ask still on its way
 *   is not asked again.
 *
 * ⛔ **A watcher hears only a change.** Two answers that read the same are one
 * answer, so a face over a silent device is not drawn again ten times a second
 * to show the picture it already shows. A watcher that arrives late hears the
 * last answer at once. ⚠ A watcher that keeps a trace of its answers over time
 * (the Shaper's scope) asks to hear `each` one, the same or not, so its trace
 * knows time passed.
 *
 * ⚠ "The same" is the answer's own text (its JSON): the answers are small (a
 * handful of figures, a curve), and a comparison that cannot disagree with what
 * the face would draw is worth more than a faster one.
 */

import { useEffect, useState } from 'react';

import { callBackend } from '../lib/backend';
import { rideFaces } from './faces';

/** How one watcher listens. */
interface Watching {
  readonly everyMs: number;
  readonly each: boolean;
}

/** One question being asked, and everyone waiting on its answer. */
interface Ask {
  readonly command: string;
  readonly args: Record<string, unknown>;
  /** The fastest rate any watcher asked for, ms. */
  everyMs: number;
  /** Each watcher, with the rate it asked for and whether it hears every answer. */
  readonly watchers: Map<(answer: unknown) => void, Watching>;
  /** The last answer, and its text; `undefined` before the first. */
  answer: unknown;
  text: string | undefined;
  /** ⚠ Whether an ask is on its way. */
  asking: boolean;
  /** Takes it off the faces' loop. */
  release: () => void;
}

/** Every question being asked, by its command and arguments. */
const asks = new Map<string, Ask>();

/** A question's key: its command and its arguments' text. */
function keyOf(command: string, args: Record<string, unknown>): string {
  return `${command}\n${JSON.stringify(args)}`;
}

/** Puts `ask` on the faces' loop at its rate. */
function ride(key: string, ask: Ask): void {
  ask.release = rideFaces((landed) => {
    if (ask.asking) return;
    ask.asking = true;
    void callBackend<unknown>(ask.command, ask.args)
      .then((next) => {
        // ⚠ Asked by nobody any more, or `undefined`: no backend behind the page.
        if (asks.get(key) !== ask || next === undefined) return;
        const answer = next ?? null;
        const text = JSON.stringify(answer);
        const changed = text !== ask.text;
        // ⚠ The first answer is not a change in what sounds; every later one is.
        landed(changed && ask.text !== undefined);
        if (changed) {
          ask.answer = answer;
          ask.text = text;
        }
        for (const [hear, { each }] of [...ask.watchers]) {
          // ⚠ The answer kept, so two that read the same are one object too.
          if (changed || each) hear(ask.answer);
        }
      })
      .finally(() => {
        ask.asking = false;
      });
  }, ask.everyMs);
}

/**
 * ⛔ **Asks `command` with `args` on the faces' loop, for as long as the
 * returned function is not called**, and tells `hear` each answer that differs
 * from the one before (`null` where the backend answers nothing: a face not
 * shown). `everyMs` is the rate while the answer changes. With `each`, `hear`
 * is told every answer as it lands, the same as the last or not.
 */
export function watchAnswer<T>(
  command: string,
  args: Record<string, unknown>,
  everyMs: number,
  hear: (answer: T | null) => void,
  { each = false }: { readonly each?: boolean } = {},
): () => void {
  const key = keyOf(command, args);
  const listener = hear as (answer: unknown) => void;
  let ask = asks.get(key);
  if (ask === undefined) {
    ask = {
      command,
      args,
      everyMs,
      watchers: new Map([[listener, { everyMs, each }]]),
      answer: undefined,
      text: undefined,
      asking: false,
      release: () => undefined,
    };
    asks.set(key, ask);
    ride(key, ask);
  } else {
    ask.watchers.set(listener, { everyMs, each });
    // ⚠ A late watcher hears what the others already know, at once.
    if (ask.text !== undefined) listener(ask.answer);
    retime(key, ask);
  }
  const mine = ask;
  return () => {
    if (!mine.watchers.delete(listener) || asks.get(key) !== mine) return;
    if (mine.watchers.size === 0) {
      mine.release();
      asks.delete(key);
      return;
    }
    retime(key, mine);
  };
}

/** ⚠ The ask at its fastest watcher's rate: ridden again when that changed. */
function retime(key: string, ask: Ask): void {
  const fastest = Math.min(...[...ask.watchers.values()].map((watching) => watching.everyMs));
  if (fastest === ask.everyMs) return;
  ask.everyMs = fastest;
  ask.release();
  ride(key, ask);
}

/**
 * ⛔ **A question's answer, live while the component is mounted**: `null` until
 * the first answer, with no backend, and where the backend answers nothing.
 * `args` `null` asks nothing. ⚠ Asked afresh when `args` change (their JSON is
 * the key), and the component is drawn again only when the answer differs.
 */
export function useAnswer<T>(
  command: string,
  args: Record<string, unknown> | null,
  everyMs: number,
): T | null {
  const [answer, setAnswer] = useState<T | null>(null);
  const key = args === null ? null : JSON.stringify(args);
  useEffect(() => {
    setAnswer(null);
    if (key === null) return undefined;
    return watchAnswer<T>(command, JSON.parse(key) as Record<string, unknown>, everyMs, setAnswer);
  }, [command, key, everyMs]);
  return answer;
}

/** ⚠ For tests: how many questions are being asked. */
export function faceAsksForTest(): number {
  return asks.size;
}

/** ⚠ For tests: forget every ask. */
export function resetFaceAsks(): void {
  for (const ask of asks.values()) ask.release();
  asks.clear();
}
