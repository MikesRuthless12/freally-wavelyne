/**
 * ⛔ **The audio clip editor** — TASK-055A, FR-021.
 *
 * **Owner's requirement, 2026-08-25:** *"you should be able to edit each
 * audio/MIDI file in your arrangement view individually with a piano roll editor
 * or a waveform type of editor like Ableton's or FL Studio's."*
 *
 * ⛔ **Everything it does is NON-DESTRUCTIVE.** Reverse, normalise and the gain
 * envelope are fields on the placement — never a rewrite of the file on disk. A
 * producer's sample library is not ours to edit, and every one of these is one
 * press of undo rather than a lost original.
 *
 * ⛔ **The gain envelope is a THIRD control**, distinct from the clip's fixed
 * gain and from the track's automation. Every DAW conflates at least two of
 * them; keeping them apart is what lets a producer duck one word of a vocal
 * without touching the clip's level.
 */

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { EditorGainPoint } from '../../../bindings/EditorGainPoint';
import type { Peaks } from '../../../bindings/Peaks';
import { prepareCanvas, readPalette, type Palette } from '../../arrangement/draw';
import { audioEdit, dismissEditorProblem, useAudioEditor } from '../../../state/audioEditor';
import { peaksFor } from '../../../state/arrangement';

/** How far apart two drawn envelope points may be, in ticks. */
const RESOLUTION = 30;

export function AudioClipEditor() {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const palette = useRef<Palette | null>(null);
  /** ⛔ What a drag has drawn so far, committed as ONE operation on release. */
  const pending = useRef(new Map<number, number>());
  const dragging = useRef(false);
  const [, redraw] = useState(0);

  const view = useAudioEditor((state) => state.view);
  const problem = useAudioEditor((state) => state.problem);
  const [peaks, setPeaks] = useState<Peaks | null>(null);

  // ⚠ The same cache the arrangement draws from, keyed by source — one read per
  // file rather than one per surface. ⚠ It depends on the SOURCE, not the view:
  // an effect that re-ran on every view would re-fetch the peaks after every
  // envelope point a producer drew.
  const sourceId = view?.sourceId;
  useEffect(() => {
    let alive = true;
    if (sourceId === undefined) return;
    void peaksFor(sourceId).then((found) => {
      if (alive) setPeaks(found ?? null);
    });
    return () => {
      alive = false;
    };
  }, [sourceId]);

  const envelope = useMemo(() => view?.gainPoints ?? [], [view?.gainPoints]);

  const frame = useCallback((): void => {
    const element = canvas.current;
    const holder = box.current;
    if (element === null || holder === null || view === undefined) return;
    const prepared = prepareCanvas(element, holder);
    if (prepared === null) return;
    const { ctx, width, height } = prepared;
    if (palette.current === null) palette.current = readPalette(holder);
    const colours = palette.current;

    ctx.clearRect(0, 0, width, height);
    ctx.fillStyle = colours.surface;
    ctx.fillRect(0, 0, width, height);

    // ⛔ **The clip's own waveform at its own zoom** — the whole clip across the
    // whole width, which is what "individually" means. The arrangement draws it
    // at the timeline's zoom; this draws it at the clip's.
    if (peaks !== null && peaks.low.length > 0) {
      const middle = height / 2;
      ctx.fillStyle = colours.textMuted;
      const first = view.sourceStartFrame / Math.max(1, peaks.framesPerPeak);
      const span = Math.max(
        1,
        (view.sourceFrames - view.sourceStartFrame) / Math.max(1, peaks.framesPerPeak),
      );
      for (let x = 0; x < width; x += 1) {
        // ⚠ Reversed reads the buckets backwards, so what is drawn is what
        // plays — a waveform that disagreed with the sound would be worse than
        // none.
        const at = view.reversed ? width - 1 - x : x;
        const bucket = Math.floor(first + (at / width) * span);
        const low = peaks.low[bucket] ?? 128;
        const high = peaks.high[bucket] ?? 128;
        const top = middle - ((high - 128) / 127) * (middle - 2);
        const bottom = middle - ((low - 128) / 127) * (middle - 2);
        ctx.fillRect(x, Math.min(top, bottom), 1, Math.max(1, Math.abs(bottom - top)));
      }
    }

    // ⛔ The gain envelope, over the waveform.
    const merged = new Map<number, number>();
    for (const point of envelope) merged.set(point.tick, point.gain);
    for (const [tick, gain] of pending.current) merged.set(tick, gain);
    const drawn = [...merged.entries()].sort((a, b) => a[0] - b[0]);
    if (drawn.length > 0) {
      ctx.strokeStyle = colours.signal;
      ctx.lineWidth = 2;
      ctx.beginPath();
      drawn.forEach(([tick, gain], at) => {
        const x = (tick / Math.max(1, view.lengthTicks)) * width;
        const y = height - Math.min(1, Math.max(0, gain)) * (height - 4) - 2;
        if (at === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      });
      ctx.stroke();
    }
  }, [view, peaks, envelope]);

  useEffect(() => {
    let handle = 0;
    const tick = (): void => {
      frame();
      handle = requestAnimationFrame(tick);
    };
    handle = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(handle);
    };
  }, [frame]);

  useEffect(() => {
    const observer = new MutationObserver(() => {
      palette.current = null;
    });
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme'],
    });
    return () => {
      observer.disconnect();
    };
  }, []);

  if (view === undefined) return null;

  const paint = (event: React.PointerEvent<HTMLDivElement>): void => {
    const rect = event.currentTarget.getBoundingClientRect();
    const across = (event.clientX - rect.left) / Math.max(1, rect.width);
    const tick = Math.max(0, Math.round((across * view.lengthTicks) / RESOLUTION) * RESOLUTION);
    const gain = Math.min(1, Math.max(0, (rect.height - (event.clientY - rect.top)) / rect.height));
    pending.current.set(tick, gain);
    redraw((n) => n + 1);
  };

  const commit = (): void => {
    if (!dragging.current) return;
    dragging.current = false;
    const drawn = pending.current;
    pending.current = new Map();
    if (drawn.size === 0) return;

    const merged = new Map<number, number>();
    for (const point of envelope) merged.set(point.tick, point.gain);
    for (const [tick, gain] of drawn) merged.set(tick, gain);
    const points: EditorGainPoint[] = [...merged.entries()]
      .sort((a, b) => a[0] - b[0])
      .map(([tick, gain]) => ({ tick, gain }));

    void audioEdit({ do: 'drawEnvelope', clip: view.clip, points });
  };

  return (
    <div className="ronin-editor" data-testid="audio-editor">
      <div data-fluid-row className="ronin-roll-tools">
        <span className="ronin-roll-name" data-testid="audio-editor-name">
          {view.name}
        </span>

        <button
          type="button"
          className="ronin-roll-button"
          aria-pressed={view.reversed}
          data-testid="audio-reverse"
          title={t('editor.reverse')}
          onClick={() => {
            void audioEdit({ do: 'reverse', clip: view.clip, on: !view.reversed });
          }}
        >
          {t('editor.reverse')}
        </button>

        <button
          type="button"
          className="ronin-roll-button"
          aria-pressed={view.normalized}
          data-testid="audio-normalize"
          title={t('editor.normalize')}
          onClick={() => {
            void audioEdit({ do: 'normalize', clip: view.clip, on: !view.normalized });
          }}
        >
          {t('editor.normalize')}
        </button>

        {/* ⛔ **Silence a selection is the envelope at zero**, not a special
            case — see `GainPoint`. This flattens the whole clip, which is the
            one-press version; a range needs the selection TASK-054 gives a
            waveform, and that is carried. */}
        <button
          type="button"
          className="ronin-roll-button"
          data-testid="audio-clear-envelope"
          title={t('editor.clearEnvelope')}
          onClick={() => {
            void audioEdit({ do: 'drawEnvelope', clip: view.clip, points: [] });
          }}
        >
          {t('editor.clearEnvelope')}
        </button>

        <span className="ronin-region-fill" aria-hidden="true" />
      </div>

      {/* ⛔ **A rate mismatch is SAID, not discovered.** Sample-rate conversion
          is carried from TASK-053A: a 44.1 kHz file in a 48 kHz session plays
          at the wrong speed, and a producer wondering why their vocal is sharp
          deserves the sentence rather than the mystery. */}
      {view.sourceRate !== view.sessionRate && view.sessionRate > 0 && (
        <p className="ronin-editor-problem" role="status" data-testid="audio-rate-warning">
          {t('editor.rateMismatch', {
            source: view.sourceRate,
            session: view.sessionRate,
          })}
        </p>
      )}

      {problem !== undefined && (
        <p className="ronin-editor-problem" role="status" data-testid="audio-editor-problem">
          {problem}
          <button type="button" onClick={dismissEditorProblem}>
            {t('project.dismiss')}
          </button>
        </p>
      )}

      <div
        ref={box}
        className="ronin-roll-canvas"
        data-testid="audio-editor-canvas"
        role="application"
        aria-label={t('editor.waveform', { name: view.name })}
        data-hint={t('hints.audioEditor')}
        onPointerDown={(event) => {
          event.currentTarget.setPointerCapture(event.pointerId);
          dragging.current = true;
          paint(event);
        }}
        onPointerMove={(event) => {
          if (dragging.current) paint(event);
        }}
        onPointerUp={commit}
        onPointerCancel={() => {
          // ⛔ A cancelled sweep changes nothing.
          dragging.current = false;
          pending.current = new Map();
        }}
      >
        <canvas ref={canvas} className="ronin-roll-surface" />
      </div>
    </div>
  );
}
