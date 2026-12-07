/**
 * ⛔⛔ **THE WAVEFORM FROM THE KEYBOARD** — TASK-1343 (1), *Accessibility, really good*.
 *
 * The audio editor's span (what *Silence* and *Move pitch* act on) was drawn only with the
 * pointer, so a producer without a mouse could not select anything, and a screen reader heard the
 * waveform's name and nothing of what was chosen. The span itself is the keyboard's cursor, so
 * what the keys choose is what the selection wash already shows:
 *
 * - **← →** select the previous or next beat (the first beat, when nothing is selected);
 * - **Shift ← →** stretch or shrink the span by a beat, never below one beat;
 * - **Home**, **End** the first and the last beat; **Escape** nothing.
 *
 * Selecting edits nothing. ⚠ A key with Ctrl, Alt or Meta held is left to the rest of the app.
 */

import type { TimeSigMark } from '../../../bindings/TimeSigMark';
import { barBeatAt } from '../../../lib/bars';
import { spanBetween, type Span } from '../ticks';

/**
 * What a key does to the span (`{ span }`, `undefined` for nothing selected), or `null` when the
 * key is not the waveform's (the event is then left alone).
 */
export function spanKey(
  key: string,
  modifiers: {
    readonly shift: boolean;
    readonly ctrl: boolean;
    readonly alt: boolean;
    readonly meta: boolean;
  },
  span: Span | undefined,
  beat: number,
  length: number,
): { readonly span: Span | undefined } | null {
  if (modifiers.ctrl || modifiers.alt || modifiers.meta) return null;
  if (beat <= 0 || length <= 0) return null;
  /** The beat that starts at `tick`, held inside the clip. */
  const beatAt = (tick: number): Span | undefined =>
    spanBetween(tick, Math.min(length, tick + beat), length);
  const lastStart = Math.max(0, Math.ceil(length / beat) - 1) * beat;
  switch (key) {
    case 'ArrowRight':
    case 'ArrowLeft': {
      const right = key === 'ArrowRight';
      if (span === undefined) return { span: beatAt(0) };
      if (modifiers.shift) {
        const to = right ? span.toTick + beat : Math.max(span.fromTick + beat, span.toTick - beat);
        return { span: spanBetween(span.fromTick, Math.min(length, to), length) };
      }
      const from = right
        ? Math.min(lastStart, span.fromTick + beat)
        : Math.max(0, span.fromTick - beat);
      return { span: beatAt(from) };
    }
    case 'Home':
      return { span: beatAt(0) };
    case 'End':
      return { span: beatAt(lastStart) };
    case 'Escape':
      return span === undefined ? null : { span: undefined };
    default:
      return null;
  }
}

/** What the said line says, as a key and its words. */
export type SpanSaid =
  | { readonly key: 'editor.spanSaid.none' }
  | {
      readonly key: 'editor.spanSaid.span';
      readonly params: {
        readonly fromBar: number;
        readonly fromBeat: number;
        readonly toBar: number;
        readonly toBeat: number;
      };
    };

/** The span in words, on the song: where it starts and where it ends. */
export function spanSaid(
  span: Span | undefined,
  clipStart: number,
  ppq: number,
  signatures: readonly TimeSigMark[],
): SpanSaid {
  if (span === undefined) return { key: 'editor.spanSaid.none' };
  const from = barBeatAt(clipStart + span.fromTick, ppq, signatures);
  const to = barBeatAt(clipStart + span.toTick, ppq, signatures);
  return {
    key: 'editor.spanSaid.span',
    params: { fromBar: from.bar, fromBeat: from.beat, toBar: to.bar, toBeat: to.beat },
  };
}
