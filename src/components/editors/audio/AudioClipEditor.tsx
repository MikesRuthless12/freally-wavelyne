/**
 * ⛔ **The audio clip editor** — TASK-055A, FR-021.
 *
 * **Owner's requirement, 2026-08-25:** *"you should be able to edit each
 * audio/MIDI file in your arrangement view individually with a piano roll editor
 * or a waveform type of editor like Ableton's or FL Studio's, and it should be
 * detailed for each."*
 *
 * ⛔ **Everything it does is NON-DESTRUCTIVE.** Reverse, normalise, the gain
 * envelope, the silences and the DC removal are all fields on the placement —
 * never a rewrite of the file on disk. A producer's sample library is not ours
 * to edit, and every one of these is one press of undo rather than a lost
 * original.
 *
 * ⛔ **The gain envelope is a THIRD control**, distinct from the clip's fixed
 * gain and from the track's automation. Every DAW conflates at least two of
 * them; keeping them apart is what lets a producer duck one word of a vocal
 * without touching the clip's level.
 *
 * ⛔ **The fades and the trim are the ARRANGEMENT's operations**, sent through
 * its own store. The roadmap is explicit — *"the same handles the arrangement
 * uses"* — and a second fade edit would be a second answer to what a fade is.
 */

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { EditorGainPoint } from '../../../bindings/EditorGainPoint';
import type { Peaks } from '../../../bindings/Peaks';
import { prepareCanvas, readPalette, type Palette } from '../../arrangement/draw';
import { SUBTICKS_PER_TICK, edit as arrangementEdit, peaksFor } from '../../../state/arrangement';
import {
  audioEdit,
  clearTransients,
  dismissEditorProblem,
  findTransients,
  scrollTicksBy,
  select,
  setCanvasWidth,
  silenceSelection,
  useAudioEditor,
  waveLayout,
  zoomAt,
} from '../../../state/audioEditor';

import { playheadNow } from '../../../state/meters';

import { NumberField } from '../../controls/NumberField';
import { paintWave } from './draw';
import { clampFade, gripAt, spanBetween, xToTick, type WaveGrip } from './layout';

/** How far apart two drawn envelope points may be, in ticks. */
const RESOLUTION = 30;

/** How far a wheel notch zooms. ⚠ The arrangement's own factor. */
const ZOOM_STEP = 1.15;

export function AudioClipEditor() {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const palette = useRef<Palette | null>(null);
  /** ⛔ What a drag has drawn so far, committed as ONE operation on release. */
  const pending = useRef(new Map<number, number>());
  /** What the current press has hold of, and where it began. */
  const grip = useRef<{ readonly kind: WaveGrip['kind']; readonly fromTick: number } | null>(null);
  const [, redraw] = useState(0);

  const view = useAudioEditor((state) => state.view);
  const problem = useAudioEditor((state) => state.problem);
  const selection = useAudioEditor((state) => state.selection);
  const read = useAudioEditor((state) => state.window);
  const scrollTicks = useAudioEditor((state) => state.scrollTicks);
  const shownTicks = useAudioEditor((state) => state.shownTicks);
  const width = useAudioEditor((state) => state.width);
  const transients = useAudioEditor((state) => state.transients);
  const scanning = useAudioEditor((state) => state.scanning);
  const [peaks, setPeaks] = useState<Peaks | null>(null);

  // ⚠ The same cache the arrangement draws from, keyed by source — one read per
  // file rather than one per surface. ⚠ It depends on the SOURCE, not the view:
  // an effect that re-ran on every view would re-fetch after every point drawn.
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

  // ⛔ Memoised, or the frame loop below re-registers on every render — the
  // exact defect Phase Gate 4 found in the arrangement.
  const layout = useMemo(
    () =>
      waveLayout({
        view,
        problem,
        scrollTicks,
        shownTicks,
        width,
        selection,
        window: read,
        transients,
        scanning,
      }),
    [view, problem, scrollTicks, shownTicks, width, selection, read, transients, scanning],
  );

  const frame = useCallback((): void => {
    const element = canvas.current;
    const holder = box.current;
    if (element === null || holder === null || view === undefined) return;
    const prepared = prepareCanvas(element, holder);
    if (prepared === null) return;
    const { ctx, width: drawn, height } = prepared;
    if (palette.current === null) palette.current = readPalette(holder);
    setCanvasWidth(drawn);

    // ⚠ The playhead is read HERE, in the frame, rather than subscribed to —
    // React must never re-render sixty times a second for a moving line. ⚠ And
    // never interpolated: this is where the engine actually reached (TASK-045A).
    const now = playheadNow();
    const playheadTick = now === null ? null : now.position / SUBTICKS_PER_TICK - view.startTick;

    paintWave({
      ctx,
      width: drawn,
      height,
      colours: palette.current,
      view,
      layout: { ...layout, width: drawn },
      transients,
      peaks: peaks ?? undefined,
      window: read,
      selection,
      playheadTick,
      pending: pending.current,
    });
    // ⚠ `transients` is in the list because the canvas draws them: without it
    // the markers arrive in the store and the waveform does not repaint until
    // something else moves. ESLint's exhaustive-deps caught it.
  }, [view, layout, peaks, read, selection, transients]);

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

  /** Where a pointer is, in ticks from the start of the clip. */
  const tickUnder = (event: React.PointerEvent<HTMLDivElement>): number => {
    const rect = event.currentTarget.getBoundingClientRect();
    return xToTick(event.clientX - rect.left, { ...layout, width: rect.width });
  };

  const paintPoint = (event: React.PointerEvent<HTMLDivElement>): void => {
    const rect = event.currentTarget.getBoundingClientRect();
    const tick = Math.max(0, Math.round(tickUnder(event) / RESOLUTION) * RESOLUTION);
    const gain = Math.min(1, Math.max(0, (rect.height - (event.clientY - rect.top)) / rect.height));
    pending.current.set(tick, gain);
    redraw((n) => n + 1);
  };

  const commitEnvelope = (): void => {
    const drawn = pending.current;
    pending.current = new Map();
    if (drawn.size === 0) return;
    const merged = new Map<number, number>();
    for (const point of view.gainPoints) merged.set(point.tick, point.gain);
    for (const [tick, gain] of drawn) merged.set(tick, gain);
    const points: EditorGainPoint[] = [...merged.entries()]
      .sort((a, b) => a[0] - b[0])
      .map(([tick, gain]) => ({ tick, gain }));
    void audioEdit({ do: 'drawEnvelope', clip: view.clip, points });
  };

  return (
    <div className="wavelyne-editor" data-testid="audio-editor">
      <div data-fluid-row className="wavelyne-roll-tools">
        <span className="wavelyne-roll-name" data-testid="audio-editor-name">
          {view.name}
        </span>

        <button
          type="button"
          className="wavelyne-roll-button"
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
          className="wavelyne-roll-button"
          aria-pressed={view.normalized}
          data-testid="audio-normalize"
          title={t('editor.normalize')}
          onClick={() => {
            void audioEdit({ do: 'normalize', clip: view.clip, on: !view.normalized });
          }}
        >
          {t('editor.normalize')}
        </button>

        {/* ⛔ **Where the hits are** — transient markers, carried from
            TASK-055A. ⚠ A gesture rather than something that happens when a
            clip opens: the scan reads the whole take, and a producer who opened
            a clip to move its fade has not asked for that. ⚠ The same button
            takes them off again. */}
        <button
          type="button"
          className="wavelyne-roll-button"
          aria-pressed={transients !== undefined}
          disabled={scanning}
          data-testid="audio-transients"
          title={t('editor.transients')}
          onClick={() => {
            if (transients === undefined) void findTransients();
            else clearTransients();
          }}
        >
          {t('editor.transients')}
        </button>

        {/* ⛔ **The repeat a producer could never ask for.** `loop_enabled` has
            existed since Phase 3, the arrangement has drawn the repeat marks
            since Phase 4, and nothing in the interface could turn it on —
            TASK-063A's neighbourhood, carried from TASK-055A. */}
        <button
          type="button"
          className="wavelyne-roll-button"
          aria-pressed={view.looping}
          data-testid="audio-loop"
          title={t('editor.repeat')}
          onClick={() => {
            void audioEdit({ do: 'repeat', clip: view.clip, on: !view.looping });
          }}
        >
          {t('editor.repeat')}
        </button>

        {/* ⛔⛔ **FIT TO TEMPO** -- `StretchMode`, and until 2026-09-17 it was a
            field NOTHING read: the playback piece had no rate and every read was
            1:1, so a control here would have changed the project file and not
            the sound. `playback::rate_of` is what reads it now.

            ⚠ **`Stretch` is offered and DISABLED, rather than hidden.** It is
            in the model and in the file format; a producer who opens a project
            that carries it should see what it is set to rather than have the
            panel pretend the mode does not exist. Pitch-preserving stretching
            needs a time-stretcher, which is not built.

            ⛔ **The whole control is disabled for a reversed or repeating
            clip**, with the reason in its tooltip -- § F-34. Both of those
            choose WHICH frames to read, and combining either with a fractional
            cursor is a second mapping that is not built; letting a producer set
            it and hear nothing change is the worse answer. */}
        <label className="wavelyne-roll-field">
          <span className="wavelyne-strip-input-label">{t('editor.fitTempo')}</span>
          <select
            className="wavelyne-roll-select"
            data-testid="audio-stretch"
            disabled={!view.canRepitch}
            title={view.canRepitch ? t('editor.fitTempo') : t('editor.noRepitch')}
            value={view.stretch}
            onChange={(event) => {
              void audioEdit({ do: 'stretch', clip: view.clip, mode: event.target.value });
            }}
          >
            <option value="off">{t('editor.fitOff')}</option>
            <option value="repitch">{t('editor.fitRepitch')}</option>
            {/* ⚠ Disabled, not absent. See above. */}
            <option value="stretch" disabled>
              {t('editor.fitStretch')}
            </option>
          </select>
        </label>

        {/* ⛔⛔ **HOW MANY BARS THE MATERIAL IS.**

            ▶ This is what makes "follow the tempo" a number: the source's own
            length tied to a span of grid. The marks themselves are worked out in
            RUST, where the tempo and time-signature maps are -- a page that
            computed a tick would be a second answer to "where in the file is
            this tick", which is what `clip_frames` already records.

            ⚠ Zero clears the warp, which is how a producer says "I guessed
            wrong" without deleting the clip. */}
        <label className="wavelyne-roll-field">
          <span className="wavelyne-strip-input-label">{t('editor.warpBars')}</span>
          <input
            className="wavelyne-strip-input"
            type="number"
            min={0}
            max={512}
            step={1}
            data-testid="audio-warp-bars"
            disabled={!view.canRepitch}
            title={view.canRepitch ? t('editor.warpBars') : t('editor.noRepitch')}
            value={view.warpBars}
            onChange={(event) => {
              const bars = Number.parseInt(event.target.value, 10);
              // ⚠ A field a producer is mid-way through typing is empty, which
              // parses as NaN. Sending that would clear the warp on the way to a
              // two-digit number.
              if (!Number.isFinite(bars) || bars < 0) return;
              void audioEdit({ do: 'warpBars', clip: view.clip, bars });
            }}
          />
        </label>

        {/* ⛔⛔ **CLIP GAIN, AND THE ENGINE HAS HONOURED IT ALL ALONG.**

            ▶ Wiring review, 2026-09-17. `ArrangementEdit::SetClipGain` is
            declared, validated, handled, bound into TypeScript, and
            `playback.rs` multiplies every piece by `db_to_linear(clip.gain_db)`
            — and **no control in the product could set it**. The only per-clip
            level a producer could reach was the envelope, which is a curve; the
            clip's own trim was unreachable.

            ⚠ **Here rather than in the clip menu**, which is a `role="menu"`
            and the wrong container for a number. This toolbar already holds
            every other clip-level number.

            ⚠ ±24 dB: the same range the fader's trim covers. Wider would be
            a number a producer reaches by accident and cannot undo by eye. */}
        <NumberField
          label={t('editor.clipGain')}
          value={view.gainDb}
          min={-24}
          max={24}
          step={0.1}
          unit="dB"
          testId="audio-clip-gain"
          onChange={(gainDb) => {
            void arrangementEdit({ do: 'setClipGain', clip: view.clip, gainDb });
          }}
        />

        {/* ⛔⛔ **THE SLIP EDIT — THE COMMONEST AUDIO EDIT THERE IS.**

            ▶ `AudioEditorEdit::MoveStart` is declared, handled, and reaches
            `ClipContent::Audio::source_start_frame`, which `playback.rs` reads
            as the clip's read head. ⛔ Nothing sent it. A producer could
            normalise, reverse, repeat, fit to tempo, warp, remove DC and draw an
            envelope — and could not slide the audio inside its own clip.

            ⚠ **A typed frame rather than a drag on the waveform.** The surface
            is already a drag: fades from the corners, the envelope, a selection.
            A fourth meaning for a press there would be a gesture a producer
            triggers by accident. ▶ A drag is the better answer later; a
            control that WORKS is the better answer now.

            ⚠ Bounded by the source's own length: a start past the end of the
            file is a clip that plays nothing. */}
        <NumberField
          label={t('editor.slip')}
          description={t('editor.slipHint')}
          value={view.sourceStartFrame}
          min={0}
          max={Math.max(0, view.sourceFrames - 1)}
          step={1}
          testId="audio-slip"
          onChange={(frame) => {
            void audioEdit({ do: 'moveStart', clip: view.clip, frame });
          }}
        />

        {/* ⛔ **A MEASURED number, not a flag.** Pressing this reads the file
            once and stores the mean it found, so the audio thread subtracts a
            constant it was handed — see `Clip::dc_offset`. */}
        <button
          type="button"
          className="wavelyne-roll-button"
          aria-pressed={view.dcOffset !== 0}
          data-testid="audio-remove-dc"
          title={t('editor.removeDc')}
          onClick={() => {
            void audioEdit({ do: 'removeDc', clip: view.clip, on: view.dcOffset === 0 });
          }}
        >
          {t('editor.removeDc')}
        </button>

        {/* ⛔ **Silence is the envelope at zero over a SPAN** — see
            `silence_gesture`. Disabled with nothing selected, because a silence
            of nothing is a press that changes no sound. */}
        <button
          type="button"
          className="wavelyne-roll-button"
          disabled={selection === undefined}
          data-testid="audio-silence"
          title={t('editor.silence')}
          onClick={() => {
            void silenceSelection();
          }}
        >
          {t('editor.silence')}
        </button>

        <button
          type="button"
          className="wavelyne-roll-button"
          data-testid="audio-clear-envelope"
          title={t('editor.clearEnvelope')}
          onClick={() => {
            void audioEdit({ do: 'drawEnvelope', clip: view.clip, points: [] });
          }}
        >
          {t('editor.clearEnvelope')}
        </button>

        <span className="wavelyne-region-fill" aria-hidden="true" />
      </div>

      {/* ⛔ **A rate change is SAID, not hidden.** It used to be a warning,
          because a 44.1 kHz file in a 48 kHz session played sharp; the
          conversion is built now — see `wavelyne_explorer::resample` — so this is
          a statement of fact rather than a problem. ⚠ It stays because a
          resampled file is not a native one, and a producer chasing the last
          half-decibel of a master is entitled to know which of their sources
          are being converted. */}
      {view.sourceRate !== view.sessionRate && view.sessionRate > 0 && (
        <p className="wavelyne-editor-problem" role="status" data-testid="audio-rate-warning">
          {t('editor.rateMismatch', {
            source: view.sourceRate,
            session: view.sessionRate,
          })}
        </p>
      )}

      {problem !== undefined && (
        <p className="wavelyne-editor-problem" role="status" data-testid="audio-editor-problem">
          {problem}
          <button type="button" onClick={dismissEditorProblem}>
            {t('project.dismiss')}
          </button>
        </p>
      )}

      <div
        ref={box}
        className="wavelyne-roll-canvas"
        data-testid="audio-editor-canvas"
        role="application"
        aria-label={t('editor.waveform', { name: view.name })}
        data-hint={t('hints.audioEditor')}
        onWheel={(event) => {
          // ⛔ The arrangement's rule: `Ctrl` zooms, a plain wheel scrolls. A
          // surface where the wheel did something else would be a second
          // convention in one product.
          const rect = event.currentTarget.getBoundingClientRect();
          if (event.ctrlKey || event.metaKey) {
            zoomAt(event.deltaY < 0 ? ZOOM_STEP : 1 / ZOOM_STEP, event.clientX - rect.left);
            return;
          }
          const across = event.deltaX !== 0 ? event.deltaX : event.deltaY;
          scrollTicksBy((across / Math.max(1, rect.width)) * layout.shownTicks);
        }}
        onPointerDown={(event) => {
          if (event.button !== 0) return;
          event.currentTarget.setPointerCapture(event.pointerId);
          const rect = event.currentTarget.getBoundingClientRect();
          const held = gripAt(event.clientX - rect.left, view, { ...layout, width: rect.width });
          grip.current = { kind: held.kind, fromTick: tickUnder(event) };

          if (held.kind !== 'surface') return;
          // ⛔ **Alt draws the envelope; a plain drag selects a range.** One
          // gesture cannot mean both, and the range is the one a producer
          // reaches for far more often.
          if (event.altKey) paintPoint(event);
          else select(undefined);
        }}
        onPointerMove={(event) => {
          const held = grip.current;
          if (held === null) return;
          if (held.kind === 'surface') {
            if (event.altKey || pending.current.size > 0) paintPoint(event);
            else select(spanBetween(held.fromTick, tickUnder(event), view.lengthTicks));
            return;
          }
          redraw((n) => n + 1);
        }}
        onPointerUp={(event) => {
          const held = grip.current;
          grip.current = null;
          if (held === null) return;

          if (held.kind === 'surface') {
            commitEnvelope();
            return;
          }

          const at = Math.round(tickUnder(event));
          if (held.kind === 'fadeIn') {
            void arrangementEdit({
              do: 'setClipFades',
              clip: view.clip,
              fadeInTicks: clampFade(at, view.fadeOutTicks, view.lengthTicks),
              fadeOutTicks: view.fadeOutTicks,
              curve: 'linear',
            });
            return;
          }
          if (held.kind === 'fadeOut') {
            void arrangementEdit({
              do: 'setClipFades',
              clip: view.clip,
              fadeInTicks: view.fadeInTicks,
              fadeOutTicks: clampFade(view.lengthTicks - at, view.fadeInTicks, view.lengthTicks),
              curve: 'linear',
            });
            return;
          }
          if (held.kind === 'start') {
            // ⚠ The sample start: how far into the source the clip begins. The
            // clip keeps its place on the timeline and loses its front.
            const moved = Math.max(0, Math.min(at, view.lengthTicks - 1));
            void arrangementEdit({
              do: 'trimClip',
              clip: view.clip,
              startTick: view.startTick + moved,
              lengthTicks: view.lengthTicks - moved,
              contentOffsetTicks: moved,
            });
            return;
          }
          void arrangementEdit({
            do: 'trimClip',
            clip: view.clip,
            startTick: view.startTick,
            lengthTicks: Math.max(1, at),
            contentOffsetTicks: 0,
          });
        }}
        onPointerCancel={() => {
          // ⛔ A cancelled gesture changes nothing.
          grip.current = null;
          pending.current = new Map();
        }}
      >
        <canvas ref={canvas} className="wavelyne-roll-surface" />
      </div>
    </div>
  );
}
