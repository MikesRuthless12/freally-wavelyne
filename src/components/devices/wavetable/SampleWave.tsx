/**
 * ⛔⛔ **A SAMPLE OSCILLATOR'S WAVEFORM, AND ITS SLICES** — TASK-674 (TASK-664/665's Sample and
 * Granular kinds, the face's half).
 *
 * - **The waveform** is the file as the oscillator plays it — its edits applied by the device's
 *   own code (`wavetable_sample`): each column's lowest and highest sample. Nothing is drawn
 *   while the slot holds no file.
 * - **Over it**: the region (outside it dimmed), the loop (a band, while a loop mode is on) and
 *   the slices, every one a share of what plays. **Dragged**: the region's and the loop's
 *   markers turn their controls through the face's one door (`onParam`), as their knobs do; a
 *   slice moved is one edit (`setSlices`) when the press lets go. A double press adds a slice
 *   there; an Alt-press takes one out.
 * - **Slicing**: at the transients (the device's own onset finder, `wavetable_detect_slices`, its
 *   sensitivity and shortest gap typed), on a grid of equal slices, or by hand (a slice chosen,
 *   its start typed, added, removed, all cleared) — each one edit.
 */

import { useEffect, useRef, useState, type MouseEvent, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';

import type { PatchEdit } from '../../../bindings/PatchEdit';
import type { PatchView } from '../../../bindings/PatchView';
import { callBackendResult } from '../../../lib/backend';
import { waveLayers } from '../../../plot-kit/core/plot';
import { Inks, inkUrl, usePlotInks } from '../../../plot-kit/react/plot-react';
import { IconButton } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { Group, LedWord } from '../../kit/Panel';
import { useFace, valueOf } from './face';
import { osc } from './layout';
import { useSampleView } from './reads';

/** The picture's own units. */
const WIDTH = 600;
const HEIGHT = 120;
/** How near a press must be to a marker to hold it, picture units. */
const REACH = 8;

/** What the hand holds. */
type Marker =
  | { readonly kind: 'start' | 'end' | 'loopStart' | 'loopEnd' }
  | { readonly kind: 'slice'; readonly index: number };

/** ⛔ Slices laid on a grid of `count` equal parts. */
function gridSlices(count: number): number[] {
  const parts = Math.max(1, Math.min(256, Math.round(count)));
  return Array.from({ length: parts }, (_, at) => at / parts);
}

interface Props {
  /** Which oscillator, `1 ..= 3`. */
  readonly n: number;
  /** The file on its sample slot (its name), so the picture is read again when it changes. */
  readonly file: string | null;
  readonly patch: PatchView | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
}

/** ⛔⛔ **The waveform.** */
export function SampleWave({ n, file, patch, edit }: Props) {
  const { t } = useTranslation();
  const { track, device, byId, onParam } = useFace();
  const oscillator = n - 1;
  const held = patch?.samples[oscillator];
  const revision = `${file ?? ''}|${JSON.stringify(held?.edits ?? null)}`;
  const view = useSampleView(track, device, oscillator, revision);
  const [slices, setSlices] = useState<readonly number[]>(held?.sliceStarts ?? []);
  const [chosen, setChosen] = useState(0);
  const [sensitivity, setSensitivity] = useState(50);
  const [gap, setGap] = useState(50);
  const [parts, setParts] = useState(8);
  const [refusal, setRefusal] = useState<string | null>(null);
  const hand = useRef<Marker | null>(null);
  const inks = usePlotInks();
  const dirty = useRef(false);
  const starts = held?.sliceStarts;
  useEffect(() => setSlices(starts ?? []), [starts]);

  const share = (id: string, fallback: number) => valueOf(byId, osc(n, id), fallback) / 100;
  const start = share('sample_start', 0);
  const end = share('sample_end', 1);
  const [lo, hi] = [Math.min(start, end), Math.max(start, end)];
  const loopMode = Math.round(valueOf(byId, osc(n, 'loop_mode')));
  const link = valueOf(byId, osc(n, 'loop_link')) >= 0.5;
  const span = hi - lo;
  const loopStart = Math.min(hi, share('loop_start', 0) * span + lo);
  const loopEnd = Math.max(
    loopStart,
    Math.min(hi, share('loop_end', 1) * span + (link ? loopStart : lo)),
  );
  const turn = (id: string, value: number) => {
    const control = byId.get(osc(n, id));
    if (control !== undefined) onParam(control.index, Math.max(0, Math.min(100, value)));
  };
  const setSlicesNow = (next: readonly number[]) => {
    setSlices(next);
    void edit({ op: 'setSlices', oscillator, slices: [...next] });
  };

  if (view === null) return null;
  const stem = `wt-osc${String(n)}-wave`;
  const playing = view.peaks.length > 0;
  const toX = (share: number) => share * WIDTH;
  const at = (event: MouseEvent<SVGSVGElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    return box.width > 0 ? Math.max(0, Math.min(1, (event.clientX - box.left) / box.width)) : 0;
  };
  const under = (x: number): Marker | null => {
    const candidates: [number, Marker][] = [
      [lo, { kind: 'start' }],
      [hi, { kind: 'end' }],
      ...(loopMode !== 0
        ? ([
            [loopStart, { kind: 'loopStart' }],
            [loopEnd, { kind: 'loopEnd' }],
          ] as [number, Marker][])
        : []),
      ...slices.map((place, index): [number, Marker] => [place, { kind: 'slice', index }]),
    ];
    let best: Marker | null = null;
    let distance = REACH;
    for (const [place, marker] of candidates) {
      const d = Math.abs(toX(place) - toX(x));
      if (d < distance) {
        distance = d;
        best = marker;
      }
    }
    return best;
  };
  const onDown = (event: PointerEvent<SVGSVGElement>) => {
    if (event.button !== 0 || !playing) return;
    const x = at(event);
    const found = under(x);
    if (event.altKey) {
      if (found?.kind === 'slice') setSlicesNow(slices.filter((_, i) => i !== found.index));
      return;
    }
    if (found === null) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    hand.current = found;
    dirty.current = false;
    if (found.kind === 'slice') setChosen(found.index);
  };
  const onMove = (event: PointerEvent<SVGSVGElement>) => {
    const holding = hand.current;
    if (holding === null) return;
    const x = at(event);
    dirty.current = true;
    switch (holding.kind) {
      case 'start':
        turn(start <= end ? 'sample_start' : 'sample_end', x * 100);
        break;
      case 'end':
        turn(start <= end ? 'sample_end' : 'sample_start', x * 100);
        break;
      case 'loopStart':
        if (span > 0) turn('loop_start', ((x - lo) / span) * 100);
        break;
      case 'loopEnd':
        if (span > 0) turn('loop_end', ((x - (link ? loopStart : lo)) / span) * 100);
        break;
      default:
        setSlices((list) => list.map((place, i) => (i === holding.index ? x : place)));
    }
  };
  const onUp = () => {
    const holding = hand.current;
    hand.current = null;
    if (holding?.kind === 'slice' && dirty.current) setSlicesNow(slices);
    dirty.current = false;
  };

  // ⛔ TASK-679I (the owner, 2026-11-16: *"the waveforms need to look ultra-realistic too
  // though not just filled in lines"*): the fleet pen's waveform in depth, each column at its
  // centre as the hairlines were: the band between its extremes soft, the engine's loudness lit
  // inside it from the centre line, a fine lit edge along its top and its foot.
  const columns = Math.floor(view.peaks.length / 2);
  const lows = Array.from({ length: columns }, (_, column) => view.peaks[column * 2] ?? 0);
  const highs = Array.from({ length: columns }, (_, column) => view.peaks[column * 2 + 1] ?? 0);
  const step = WIDTH / Math.max(1, columns);
  const wave = waveLayers(highs, lows, step / 2, WIDTH - step, HEIGHT / 2, HEIGHT / 2, {
    body: view.rms.length === columns ? view.rms : null,
  });
  const index = Math.min(chosen, Math.max(0, slices.length - 1));
  const slice = slices[index];
  const detect = async () => {
    const { value, error } = await callBackendResult<number[]>('wavetable_detect_slices', {
      track,
      device,
      oscillator,
      threshold: 1 - sensitivity / 100,
      gap: gap / 1_000,
    });
    setRefusal(error ?? null);
    if (value !== undefined) setSlicesNow(value);
  };

  return (
    <Group label={t('wavetable.wave.label')} testId={stem}>
      {!playing ? (
        <p className="wavelyne-wt-note" data-testid={`${stem}-empty`}>
          {t('wavetable.wave.empty')}
        </p>
      ) : (
        <>
          <LedWord state="on" testId={`${stem}-file`}>
            {t('wavetable.wave.file', { file: view.file, seconds: view.seconds.toFixed(2) })}
          </LedWord>
          <svg
            className="wavelyne-wt-wave"
            viewBox={`0 0 ${String(WIDTH)} ${String(HEIGHT)}`}
            preserveAspectRatio="none"
            role="img"
            aria-label={`${t('wavetable.wave.picture', { n })}. ${t('wavetable.wave.hint')}`}
            data-testid={`${stem}-picture`}
            onPointerDown={onDown}
            onPointerMove={onMove}
            onPointerUp={onUp}
            onPointerCancel={onUp}
            onDoubleClick={(event) => {
              const x = at(event);
              if (under(x)?.kind === 'slice' || slices.length >= 256) return;
              setSlicesNow([...slices, x].sort((a, b) => a - b));
            }}
          >
            {loopMode !== 0 && (
              <rect
                className="wavelyne-wt-loop-band"
                data-testid={`${stem}-loop`}
                x={toX(loopStart)}
                y={0}
                width={Math.max(1, toX(loopEnd) - toX(loopStart))}
                height={HEIGHT}
              />
            )}
            <Inks inks={inks} top={0} foot={HEIGHT} centre={HEIGHT / 2} />
            <g className="wavelyne-wt-wave-peaks" data-testid={`${stem}-layers`}>
              <path className="plot-wave-peak" d={wave.peak} />
              {wave.body !== '' && (
                <path className="plot-wave-body" d={wave.body} fill={inkUrl(inks, 'core')} />
              )}
              <path className="plot-wave-edge" d={wave.top} />
              <path className="plot-wave-edge" d={wave.foot} />
            </g>
            <rect
              className="wavelyne-wt-wave-outside"
              x={0}
              y={0}
              width={toX(lo)}
              height={HEIGHT}
            />
            <rect
              className="wavelyne-wt-wave-outside"
              x={toX(hi)}
              y={0}
              width={Math.max(0, WIDTH - toX(hi))}
              height={HEIGHT}
            />
            {(['start', 'end'] as const).map((edge) => (
              <line
                key={edge}
                className="wavelyne-wt-wave-marker"
                data-kind="region"
                data-testid={`${stem}-${edge}`}
                x1={toX(edge === 'start' ? lo : hi)}
                x2={toX(edge === 'start' ? lo : hi)}
                y1={0}
                y2={HEIGHT}
              />
            ))}
            {slices.map((place, i) => (
              <line
                key={i}
                className="wavelyne-wt-wave-marker"
                data-kind="slice"
                data-chosen={i === index ? 'true' : undefined}
                data-testid={`${stem}-slice-${String(i + 1)}`}
                x1={toX(place)}
                x2={toX(place)}
                y1={0}
                y2={HEIGHT}
              />
            ))}
          </svg>
          <div className="wavelyne-wt-controls wavelyne-wt-shape-fields">
            <NumberField
              label={t('wavetable.wave.sensitivity')}
              value={sensitivity}
              min={0}
              max={100}
              unit="%"
              width="6em"
              testId={`${stem}-sensitivity`}
              onCommit={setSensitivity}
            />
            <NumberField
              label={t('wavetable.wave.gap')}
              value={gap}
              min={0}
              max={2_000}
              unit="ms"
              width="7em"
              testId={`${stem}-gap`}
              onCommit={setGap}
            />
            <IconButton
              glyph="chop"
              size="sm"
              label={t('wavetable.wave.detect')}
              testId={`${stem}-detect`}
              onClick={() => void detect()}
            />
            <NumberField
              label={t('wavetable.wave.parts')}
              value={parts}
              min={1}
              max={64}
              width="5em"
              testId={`${stem}-parts`}
              onCommit={setParts}
            />
            <IconButton
              glyph="flowGrid"
              size="sm"
              label={t('wavetable.wave.grid')}
              testId={`${stem}-grid`}
              onClick={() => setSlicesNow(gridSlices(parts))}
            />
          </div>
          <div className="wavelyne-wt-controls wavelyne-wt-shape-fields">
            <NumberField
              label={t('wavetable.wave.slice')}
              value={slices.length === 0 ? null : index + 1}
              min={1}
              max={Math.max(1, slices.length)}
              mixed={t('wavetable.wave.none')}
              width="5em"
              disabled={slices.length === 0}
              testId={`${stem}-slice`}
              onCommit={(value) => setChosen(value - 1)}
            />
            <NumberField
              label={t('wavetable.wave.startsAt')}
              value={slice === undefined ? null : Math.round(slice * 1_000) / 10}
              min={0}
              max={100}
              step={0.1}
              unit="%"
              width="7em"
              disabled={slice === undefined}
              testId={`${stem}-slice-start`}
              onCommit={(value) =>
                setSlicesNow(
                  slices
                    .map((place, i) => (i === index ? value / 100 : place))
                    .sort((a, b) => a - b),
                )
              }
            />
            <IconButton
              glyph="add"
              size="sm"
              label={t('wavetable.wave.add')}
              testId={`${stem}-add`}
              disabled={slices.length >= 256}
              onClick={() => {
                // ⚠ Halfway along the chosen slice (or the whole region's middle, the first).
                const from = slice ?? lo;
                const to = slices[index + 1] ?? (slice === undefined ? hi : 1);
                setSlicesNow([...slices, (from + to) / 2].sort((a, b) => a - b));
                setChosen(slice === undefined ? 0 : index + 1);
              }}
            />
            <IconButton
              glyph="trash"
              size="sm"
              label={t('wavetable.wave.remove')}
              testId={`${stem}-remove`}
              disabled={slice === undefined}
              onClick={() => {
                setSlicesNow(slices.filter((_, i) => i !== index));
                setChosen(Math.max(0, index - 1));
              }}
            />
            <IconButton
              glyph="erase"
              size="sm"
              label={t('wavetable.wave.clear')}
              testId={`${stem}-clear`}
              disabled={slices.length === 0}
              onClick={() => setSlicesNow([])}
            />
          </div>
          {refusal !== null && (
            <p className="wavelyne-field-warning" role="alert">
              {refusal}
            </p>
          )}
        </>
      )}
    </Group>
  );
}
