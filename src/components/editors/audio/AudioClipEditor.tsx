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

import type { ArrangementEdit } from '../../../bindings/ArrangementEdit';
import type { EditorGainPoint } from '../../../bindings/EditorGainPoint';
import type { Peaks } from '../../../bindings/Peaks';
import { usePaintGate, useFrameLoop } from '../../../lib/paintGate';
import { THRESHOLD_PX } from '../../../lib/pointerDrag';
import { useWheel } from '../../../lib/useWheel';
import { prepareCanvas, readPalette, type Palette } from '../../arrangement/draw';
import { SUBTICKS_PER_TICK, edit as arrangementEdit, peaksFor } from '../../../state/arrangement';
import {
  audioEdit,
  clearPitchMoves,
  clearTransients,
  dismissEditorProblem,
  findTransients,
  movePitch,
  refreshAudioEditor,
  scrollTicksBy,
  select,
  setCanvasWidth,
  setStretch,
  setWarpBars,
  silenceSelection,
  useAudioEditor,
  waveLayout,
  zoomAt,
} from '../../../state/audioEditor';
import { useConvert } from '../../../state/convert';

import { playheadNow } from '../../../state/meters';

import { percentOf } from '../../arrangement/layout';
import { ProgressBar } from '../../arrangement/ProgressBar';
import { Knob } from '../../controls/Knob';
import { NumberField } from '../../controls/NumberField';
import { Toggle } from '../../controls/Toggle';
import { signed } from '../../mixer/pan';
import { mergeByTick, spanBetween, tracedTick } from '../ticks';
import { paintWave } from './draw';
import { spanKey, spanSaid } from './spanKeys';
import { useArrangement } from '../../../state/seam';
import { IconButton } from '../../kit/IconButton';
import { gripAt, gripOutcome, xToTick, type WaveGrip } from './layout';

/** How far a wheel notch zooms. ⚠ The arrangement's own factor. */
const ZOOM_STEP = 1.15;

/**
 * A pitch knob's readout: whole steps, a plus sign above zero — and ⚠ a real
 * minus sign below it (`−3`), as every signed readout in the product reads
 * (`mixer/pan.ts`'s `signed`), never a hyphen (425.2).
 */
function formatStep(value: number): string {
  return signed(Math.round(value));
}

/**
 * ⛔ **The bar while a clip's rendition is made** — TASK-412's pitch move,
 * TASK-413's stretch. **Determinate, never a spinner** — the conversion bar's
 * rule: the figure is the engine's, carried on the meter snapshot, and only the
 * rendition's own steps of that courier show it here.
 *
 * ⚠ **A component of its own, subscribed to the courier itself** (the shape of
 * `ConvertBar`): the figure moves up to a thousand times a pass — any
 * conversion's, not only a rendition's — and read in the editor, every move
 * re-rendered all of it.
 */
function RenditionProgress() {
  const { t } = useTranslation();
  const step = useConvert((state) => state.step);
  const progress = useConvert((state) => state.progress);
  if (step !== 'shifting' && step !== 'stretching') return null;
  return (
    <ProgressBar
      percent={percentOf(progress)}
      label={t(`convert.${step}`)}
      testId="audio-rendition-progress"
    />
  );
}

export function AudioClipEditor() {
  const { t } = useTranslation();
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const palette = useRef<Palette | null>(null);
  /** ⛔ What a drag has drawn so far, committed as ONE operation on release. */
  const pending = useRef(new Map<number, EditorGainPoint>());
  // ⛔ TASK-679D: the waveform paints when its picture changed — see the key in `frame`.
  const gate = usePaintGate();
  /**
   * What the current press has hold of, where it began, and — for a handle —
   * where the pointer is now and whether it has travelled far enough to be a
   * drag.
   *
   * ⛔ `at` is read by the FRAME (IB5), so a dragged fade or edge is drawn where
   * it is rather than where it was; `dragging` is the threshold every other
   * surface uses (CRA13), so a press that never moved commits nothing.
   */
  const grip = useRef<{
    readonly kind: WaveGrip['kind'];
    readonly fromTick: number;
    readonly fromX: number;
    at: number;
    dragging: boolean;
  } | null>(null);

  const view = useAudioEditor((state) => state.view);
  const problem = useAudioEditor((state) => state.problem);
  const selection = useAudioEditor((state) => state.selection);
  // ⛔ TASK-1343 (1): the song's metre, so the span is said in bars and beats.
  const signatures = useArrangement((state) => state.view?.timeSigMap);
  const read = useAudioEditor((state) => state.window);
  const scrollTicks = useAudioEditor((state) => state.scrollTicks);
  const shownTicks = useAudioEditor((state) => state.shownTicks);
  const width = useAudioEditor((state) => state.width);
  const transients = useAudioEditor((state) => state.transients);
  const scanning = useAudioEditor((state) => state.scanning);
  const rendering = useAudioEditor((state) => state.rendering);
  // ⛔ ER8' (425.2): this clip's stretch waits for the rendition being made.
  const renditionWaits = useAudioEditor(
    (state) => state.view !== undefined && state.renditionsWaiting.includes(state.view.clip),
  );
  // ⛔ TASK-412: the move the two knobs are set to, until *Move pitch* sends it.
  const [semitones, setSemitones] = useState(0);
  const [cents, setCents] = useState(0);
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
  // exact defect Phase Gate 4 found in the arrangement. ⚠ On the four fields
  // `waveLayout` reads and no others.
  const layout = useMemo(
    () => waveLayout({ view, scrollTicks, shownTicks, width }),
    [view, scrollTicks, shownTicks, width],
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

    // ⛔⛔ **THE HANDLE IN FLIGHT, DRAWN WHERE IT IS** — IB5. ▶ The paint never
    // read the gesture, so a fade or an edge moved on screen only after the
    // release had committed it. ⚠ `gripOutcome` is the same function the
    // release commits through, so what is drawn is what lands.
    const held = grip.current;
    const outcome =
      held === null || held.kind === 'surface' || !held.dragging
        ? null
        : gripOutcome(held.kind, held.at, view);
    // ⛔⛔ **PAINTED ONLY WHEN THE PICTURE CHANGED** — TASK-679D: the waveform was painted
    // sixty times a second while open, nothing moving. ⚠ The grip and the drawn points are
    // moved by the pointer handlers alone, some in place, so the gate's input count covers
    // them; they are in the key as well.
    if (
      !gate.due([
        drawn,
        height,
        window.devicePixelRatio,
        palette.current,
        playheadTick,
        held,
        held?.at,
        held?.dragging,
        pending.current,
        pending.current.size,
      ])
    ) {
      return;
    }

    paintWave({
      ctx,
      width: drawn,
      height,
      colours: palette.current,
      view:
        outcome?.kind === 'fades'
          ? { ...view, fadeInTicks: outcome.fadeInTicks, fadeOutTicks: outcome.fadeOutTicks }
          : view,
      trim: outcome?.kind === 'trim' ? outcome.keep : undefined,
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
  }, [view, layout, peaks, read, selection, transients, gate]);

  useFrameLoop(frame, gate);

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

  // ⛔⛔ **A WHEEL OVER THE WAVEFORM IS THE WAVEFORM'S, AND ONLY ITS** — M3's
  // closeout (2026-10-31), the timeline's and the piano roll's lesson. ▶
  // `onWheel` is passive in React, so nothing stopped the native scroll: in an
  // editor taller than its region every notch also scrolled the region. A native
  // listener (`useWheel`), bound once the waveform is drawn — and above the
  // early return, so the hook is always called.
  useWheel(
    box,
    (event) => {
      event.preventDefault();
      // ⛔ The arrangement's rule: `Ctrl` zooms, a plain wheel scrolls. A
      // surface where the wheel did something else would be a second
      // convention in one product.
      const rect = box.current?.getBoundingClientRect();
      if (rect === undefined) return;
      if (event.ctrlKey || event.metaKey) {
        zoomAt(event.deltaY < 0 ? ZOOM_STEP : 1 / ZOOM_STEP, event.clientX - rect.left);
        return;
      }
      const across = event.deltaX !== 0 ? event.deltaX : event.deltaY;
      scrollTicksBy((across / Math.max(1, rect.width)) * layout.shownTicks);
    },
    view !== undefined,
  );

  if (view === undefined) return null;

  /** Where a pointer is, in ticks from the start of the clip. */
  const tickUnder = (event: React.PointerEvent<HTMLDivElement>): number => {
    const rect = event.currentTarget.getBoundingClientRect();
    return xToTick(event.clientX - rect.left, { ...layout, width: rect.width });
  };

  const paintPoint = (event: React.PointerEvent<HTMLDivElement>): void => {
    const rect = event.currentTarget.getBoundingClientRect();
    const tick = tracedTick(tickUnder(event));
    const gain = Math.min(1, Math.max(0, (rect.height - (event.clientY - rect.top)) / rect.height));
    pending.current.set(tick, { tick, gain });
  };

  const commitEnvelope = (): void => {
    const drawn = pending.current;
    pending.current = new Map();
    if (drawn.size === 0) return;
    const points = [...mergeByTick(view.gainPoints, drawn)];
    void audioEdit({ do: 'drawEnvelope', clip: view.clip, points });
  };

  /**
   * ⛔⛔ **AN EDIT ROUTED THROUGH THE ARRANGEMENT, AND THEN THIS VIEW RE-READ** —
   * CRA1.
   *
   * ▶ The fades, the trims and the clip gain are the arrangement's operations
   * (see the header), and `arrangementEdit` refreshes the ARRANGEMENT. Nothing
   * refreshed this panel: it kept drawing the clip as it was, and a second trim
   * was computed from that stale view and overwrote the first. ⚠ `audioEdit`
   * re-reads for itself; this is the same promise for the other door.
   */
  const routed = (change: ArrangementEdit): void => {
    void arrangementEdit(change).then((landed) => (landed ? refreshAudioEditor() : undefined));
  };

  /**
   * ⛔ **Where the clip's window over its source begins** — IB3.
   *
   * ▶ A trim here sent `contentOffsetTicks` as if the clip had never been
   * trimmed: the start sent only the distance it moved and the end sent zero,
   * so an earlier trim from the arrangement was thrown away and the audio
   * slid. ⛔ **Read off the view, which carries it now.** It was read off the
   * ARRANGEMENT's loaded clips, which a detached window — or an arrangement
   * scrolled far from this clip — does not have, and fell back to zero there.
   */
  const contentOffset = (): number => view.contentOffsetTicks;

  /** ⛔ A handle's release, through the one function the preview draws with. */
  const commitGrip = (kind: Exclude<WaveGrip['kind'], 'surface'>, at: number): void => {
    const outcome = gripOutcome(kind, at, view);
    if (outcome.kind === 'fades') {
      routed({
        do: 'setClipFades',
        clip: view.clip,
        fadeInTicks: outcome.fadeInTicks,
        fadeOutTicks: outcome.fadeOutTicks,
        curve: 'linear',
      });
      return;
    }
    const { fromTick, toTick } = outcome.keep;
    if (fromTick === 0 && toTick === view.lengthTicks) return;
    const offset = contentOffset();
    routed({
      do: 'trimClip',
      clip: view.clip,
      startTick: view.startTick + fromTick,
      lengthTicks: toTick - fromTick,
      // ⛔ IB3: the start adds to the offset already there; the end keeps it.
      contentOffsetTicks: offset + fromTick,
    });
  };

  return (
    <div className="wavelyne-editor" data-testid="audio-editor">
      <div data-fluid-row className="wavelyne-roll-tools">
        <span className="wavelyne-roll-name" data-testid="audio-editor-name">
          {view.name}
        </span>

        {/* ⛔ **Each clip setting that is on or off is the rendered switch**
            (owner, 2026-10-06: Freally Flipcopy's on/off toggles all across
            the app) — reverse, normalise, the transient marks, repeat and the
            DC removal. The one-press acts (silence, clear) are command keys. */}
        <Toggle
          label={t('editor.reverse')}
          checked={view.reversed}
          testId="audio-reverse"
          onChange={(on) => {
            void audioEdit({ do: 'reverse', clip: view.clip, on });
          }}
        />

        <Toggle
          label={t('editor.normalize')}
          checked={view.normalized}
          testId="audio-normalize"
          onChange={(on) => {
            void audioEdit({ do: 'normalize', clip: view.clip, on });
          }}
        />

        {/* ⛔ **Where the hits are** — transient markers, carried from
            TASK-055A. ⚠ A gesture rather than something that happens when a
            clip opens: the scan reads the whole take, and a producer who opened
            a clip to move its fade has not asked for that. ⚠ The same switch
            takes them off again. */}
        <Toggle
          label={t('editor.transients')}
          checked={transients !== undefined}
          disabled={scanning}
          testId="audio-transients"
          onChange={(on) => {
            if (on) void findTransients();
            else clearTransients();
          }}
        />

        {/* ⛔ **The repeat a producer could never ask for.** `loop_enabled` has
            existed since Phase 3, the arrangement has drawn the repeat marks
            since Phase 4, and nothing in the interface could turn it on —
            TASK-063A's neighbourhood, carried from TASK-055A. */}
        <Toggle
          label={t('editor.repeat')}
          checked={view.looping}
          testId="audio-loop"
          onChange={(on) => {
            void audioEdit({ do: 'repeat', clip: view.clip, on });
          }}
        />

        {/* ⛔⛔ **FIT TO TEMPO** -- `StretchMode`, and until 2026-09-17 it was a
            field NOTHING read: the playback piece had no rate and every read was
            1:1, so a control here would have changed the project file and not
            the sound. `playback::rate_of` is what reads it now.

            ⛔⛔ **`Stretch` follows the tempo and KEEPS THE PITCH** — TASK-413.
            It was offered disabled until a time-stretcher existed; it is
            WSOLA now (`wavelyne_studio::stretch`), made off the audio thread
            into the clip's rendition with the bar as soon as it is chosen
            (`setStretch`), the way a pitch move is.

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
              void setStretch(event.target.value);
            }}
          >
            <option value="off">{t('editor.fitOff')}</option>
            <option value="repitch">{t('editor.fitRepitch')}</option>
            <option value="stretch">{t('editor.fitStretch')}</option>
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
        {/* ⛔ **A NumberField, so a number is committed ONCE** — found by review.
            It was a bare input that committed on every keystroke: typing `16`
            sent `1` first (an undo step and an audible re-warp nobody meant),
            and it never clamped. ⚠ Committed on Enter or blur, clamped to
            0…512, and an emptied field puts the value back rather than clearing
            the warp. */}
        <NumberField
          label={t('editor.warpBars')}
          value={view.warpBars}
          min={0}
          max={512}
          step={1}
          testId="audio-warp-bars"
          disabled={!view.canRepitch}
          {...(view.canRepitch ? {} : { description: t('editor.noRepitch') })}
          onChange={(bars) => setWarpBars(bars)}
        />

        {/* ⛔⛔ **A SPAN MOVED IN PITCH, FORMANTS KEPT** — TASK-412, FR-120.

            ⚠ The span is the waveform's selection (a plain drag), the move
            the two knobs — the hardware set's, ±12 semitones and ±50 cents,
            each detented at zero — and *Move pitch* sends it as one operation
            once the moved audio is made. ⚠ Disabled with nothing selected, or
            a move of nothing, with the reason in its title (§ F-34): a press
            that changes no sound is a press a producer repeats. */}
        <Knob
          label={t('editor.pitchSemitones')}
          value={semitones}
          min={-12}
          max={12}
          defaultValue={0}
          step={1}
          detent={0}
          size={32}
          testId="audio-pitch-semitones"
          format={formatStep}
          onChange={(value) => {
            setSemitones(Math.round(value));
          }}
        />
        <Knob
          label={t('editor.pitchCents')}
          value={cents}
          min={-50}
          max={50}
          defaultValue={0}
          step={1}
          detent={0}
          size={32}
          testId="audio-pitch-cents"
          format={formatStep}
          onChange={(value) => {
            setCents(Math.round(value));
          }}
        />
        {/* ⛔ TASK-437G: every editor control a small icon (the owner: *"everything in the
            editor"*). */}
        <IconButton
          size="sm"
          glyph="pitchMove"
          label={t('editor.pitchMove')}
          disabled={selection === undefined || rendering || (semitones === 0 && cents === 0)}
          {...(selection === undefined ? { disabledReason: t('editor.pitchMoveHint') } : {})}
          testId="audio-pitch-move"
          onClick={() => {
            void movePitch(semitones, cents);
          }}
        />
        <IconButton
          size="sm"
          glyph="eraseCurve"
          label={t('editor.pitchClear')}
          disabled={view.pitchMoves.length === 0 || rendering}
          testId="audio-pitch-clear"
          onClick={() => {
            void clearPitchMoves();
          }}
        />
        {view.pitchMoves.length > 0 && (
          <span className="wavelyne-strip-input-label" data-testid="audio-pitch-count">
            {t('editor.pitchMoves', { moves: view.pitchMoves.length })}
          </span>
        )}
        <RenditionProgress />
        {/* ⛔ ER8' (425.2): Stretch chosen while another rendition is made is SAID, and made
            with its bar when that one lands — never left in silence for the worker. */}
        {renditionWaits && (
          <span
            className="wavelyne-strip-input-label"
            role="status"
            data-testid="audio-rendition-waits"
          >
            {t('editor.renditionWaits')}
          </span>
        )}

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
            // ⛔ CRA1: through `routed`, so the field reads back what landed.
            routed({ do: 'setClipGain', clip: view.clip, gainDb });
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
        <Toggle
          label={t('editor.removeDc')}
          checked={view.dcOffset !== 0}
          testId="audio-remove-dc"
          onChange={(on) => {
            void audioEdit({ do: 'removeDc', clip: view.clip, on });
          }}
        />

        {/* ⛔ **Silence is the envelope at zero over a SPAN** — see
            `silence_gesture`. Disabled with nothing selected, because a silence
            of nothing is a press that changes no sound. */}
        <IconButton
          size="sm"
          glyph="silence"
          label={t('editor.silence')}
          disabled={selection === undefined}
          testId="audio-silence"
          onClick={() => {
            void silenceSelection();
          }}
        />

        <IconButton
          size="sm"
          glyph="eraseCurve"
          label={t('editor.clearEnvelope')}
          testId="audio-clear-envelope"
          onClick={() => {
            void audioEdit({ do: 'drawEnvelope', clip: view.clip, points: [] });
          }}
        />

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
        tabIndex={0}
        onKeyDown={(event) => {
          // ⛔ TASK-1343 (1): the span from the keyboard — see `spanKeys.ts`.
          const result = spanKey(
            event.key,
            { shift: event.shiftKey, ctrl: event.ctrlKey, alt: event.altKey, meta: event.metaKey },
            selection,
            view.ppq,
            view.lengthTicks,
          );
          if (result === null) return;
          event.preventDefault();
          select(result.span);
        }}
        onPointerDown={(event) => {
          if (event.button !== 0) return;
          event.currentTarget.setPointerCapture(event.pointerId);
          const rect = event.currentTarget.getBoundingClientRect();
          const x = event.clientX - rect.left;
          const held = gripAt(x, event.clientY - rect.top, view, { ...layout, width: rect.width });
          const fromTick = tickUnder(event);
          grip.current = { kind: held.kind, fromTick, fromX: x, at: fromTick, dragging: false };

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
          // ⚠ Where the handle is now, for the frame to draw (IB5) — and
          // LATCHED once past the threshold, like every other drag here.
          const rect = event.currentTarget.getBoundingClientRect();
          held.at = tickUnder(event);
          if (Math.abs(event.clientX - rect.left - held.fromX) >= THRESHOLD_PX)
            held.dragging = true;
        }}
        onPointerUp={(event) => {
          const held = grip.current;
          grip.current = null;
          if (held === null) return;

          if (held.kind === 'surface') {
            commitEnvelope();
            return;
          }

          // ⛔⛔ **A PRESS THAT NEVER TRAVELLED IS NOT A TRIM** — CRA13. ▶ An
          // edge committed on release wherever the pointer was, so a click on
          // the edge took a few ticks off the clip. The same threshold every
          // other drag in the product uses.
          const rect = event.currentTarget.getBoundingClientRect();
          const travelled = Math.abs(event.clientX - rect.left - held.fromX) >= THRESHOLD_PX;
          if (!held.dragging && !travelled) return;
          commitGrip(held.kind, tickUnder(event));
        }}
        onPointerCancel={() => {
          // ⛔ A cancelled gesture changes nothing.
          grip.current = null;
          pending.current = new Map();
        }}
        onLostPointerCapture={() => {
          // ⛔ **Nor does one whose pointer was taken away** (425.2). ▶ Only a
          // cancel let go: a capture lost any other way left the grip held, so
          // the next hover — no button down — went on dragging the selection,
          // and a stray release committed a trim nobody was making. ⚠ The
          // ordinary release lets the capture go AFTER `pointerup`, by which
          // time the grip is already gone and this finds nothing to drop.
          grip.current = null;
          pending.current = new Map();
        }}
      >
        <canvas ref={canvas} className="wavelyne-roll-surface" />
      </div>
      {/* ⛔ TASK-1343 (1): the span, said — a polite live region by its role. */}
      <output className="wavelyne-visually-hidden" data-testid="audio-span-said">
        {(() => {
          const said = spanSaid(selection, view.startTick, view.ppq, signatures ?? []);
          return 'params' in said ? t(said.key, said.params) : t(said.key);
        })()}
      </output>
    </div>
  );
}
