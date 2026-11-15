/**
 * ⛔⛔ **MOTION: THE SYNTH'S MODULATION** — TASK-674 (TASK-669's sources and matrix, the face's
 * half). One kind of source at a time, by its tab: the four envelopes (each drawn as the engine
 * runs it, the newest voice's level on it), the ten LFOs (each cycle as the engine reads it, its
 * value now; a drawn one drawn here), the multi-segment envelopes (each its node editor, TASK-674),
 * the random sources, the math units, the trackers (each its curve drawn), **the matrix as a
 * table**, and the whole synth's scales and each voice's variation (with the voice table drawn).
 *
 * ⛔ Every control the matrix can move is also a drop target for the dock's sources, in every
 * section; the matrix table is the keyboard's way to the same routings.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { CurvesView } from '../../../bindings/CurvesView';
import type { PatchEdit } from '../../../bindings/PatchEdit';
import type { PatchView } from '../../../bindings/PatchView';
import type { ShapePointView } from '../../../bindings/ShapePointView';
import type { SourceEntry } from '../../../bindings/SourceEntry';
import { Tabs } from '../../kit/Tabs';
import { Cluster } from './controls';
import { useFace } from './face';
import {
  ENVELOPES,
  LFOS,
  UNITS,
  VARIATION_BLOCKS,
  envelopeBlocks,
  lfoBlocks,
  mathIds,
  msegIds,
  randomIds,
  trackerIds,
} from './layout';
import { EnvelopeView, LfoView } from './Lines';
import { useLive } from './live';
import { MatrixTable } from './MatrixTable';
import { MsegEditor } from './MsegEditor';
import { ShapePad } from './ShapePad';
import { line } from './shapes';
import { Blocks } from './Sources';
import { VoiceTable } from './VoiceTable';

type Page =
  'envelopes' | 'lfos' | 'msegs' | 'randoms' | 'maths' | 'trackers' | 'matrix' | 'variation';

/** ⚠ One empty drawing, so an LFO with none is not a new list each render. */
const UNDRAWN: readonly ShapePointView[] = [];
/** What an LFO's drawing starts from, and a tracker's (its straight line). */
const FLAT = line(0, 0);
const STRAIGHT = line(0, 1);

/** The LFO shape the face draws by hand (its place in `LFO_SHAPES`). */
const DRAWN_SHAPE = 'Drawn';

/** Numbered tabs `1 ..= count`. */
function numbered(count: number, panelId: string) {
  return Array.from({ length: count }, (_, at) => ({
    value: String(at + 1),
    label: String(at + 1),
    panelId,
    id: `${panelId}-${String(at + 1)}`,
  }));
}

/** ⛔ One envelope. */
function Envelope({ n, curves }: { readonly n: number; readonly curves: CurvesView | null }) {
  const { t } = useTranslation();
  const { device } = useFace();
  const level = useLive(device, (live) => live.envelopes[n - 1] ?? null);
  return (
    <div className="wavelyne-wt-unit" data-testid={`wt-env${String(n)}`}>
      <EnvelopeView
        line={curves?.envelopes[n - 1]}
        level={level}
        label={t('wavetable.motion.envelopeLine', { n })}
        testId={`wt-env${String(n)}-line`}
      />
      <Blocks blocks={envelopeBlocks(n)} testId={`wt-env${String(n)}-blocks`} />
    </div>
  );
}

/**
 * ⛔ **A drawn LFO's points, drawn here** (the shared pad, `ShapePad`): a press adds a point, a
 * drag moves it, Alt-press (or a double press) takes it off; each gesture is one edit of the
 * patch (`DrawLfo`). ⚠ The first point stays at the cycle's start, as the engine asks.
 */
export function LfoDraw({
  n,
  points,
  cycle,
  onDraw,
}: {
  readonly n: number;
  readonly points: readonly ShapePointView[];
  /** The engine's cycle through it. */
  readonly cycle?: readonly number[] | undefined;
  readonly onDraw: (points: readonly ShapePointView[]) => void;
}) {
  const { t } = useTranslation();
  return (
    <ShapePad
      points={points}
      base={FLAT}
      line={cycle}
      label={t('wavetable.motion.drawLfo', { n })}
      clearLabel={t('wavetable.motion.clearDrawing', { n })}
      testId={`wt-lfo${String(n)}`}
      onDraw={onDraw}
    />
  );
}

/** ⛔ One LFO. */
function Lfo({
  n,
  curves,
  patch,
  edit,
}: {
  readonly n: number;
  readonly curves: CurvesView | null;
  readonly patch: PatchView | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
}) {
  const { t } = useTranslation();
  const { device, byId } = useFace();
  const value = useLive(device, (live) => live.lfos[n - 1] ?? null);
  const shape = byId.get(`lfo${String(n)}_shape`)?.param;
  const drawn = shape?.choices[Math.round(shape.value)] === DRAWN_SHAPE;
  return (
    <div className="wavelyne-wt-unit" data-testid={`wt-lfo${String(n)}`}>
      <LfoView
        cycle={curves?.lfos[n - 1]}
        value={value}
        label={t('wavetable.motion.lfoCycle', { n })}
        testId={`wt-lfo${String(n)}-cycle`}
      />
      {drawn && (
        <LfoDraw
          n={n}
          points={patch?.drawn[n - 1] ?? UNDRAWN}
          cycle={curves?.lfos[n - 1]}
          onDraw={(points) => void edit({ op: 'drawLfo', lfo: n - 1, points: [...points] })}
        />
      )}
      {value === undefined && (
        <p className="wavelyne-wt-note" data-testid={`wt-lfo${String(n)}-idle`}>
          {t('wavetable.motion.lfoIdle')}
        </p>
      )}
      <Blocks blocks={lfoBlocks(n)} testId={`wt-lfo${String(n)}-blocks`} />
    </div>
  );
}

/** ⛔ Multi-segment envelope `n`: its controls and its node editor. */
function Mseg({
  n,
  curves,
  patch,
  edit,
}: {
  readonly n: number;
  readonly curves: CurvesView | null;
  readonly patch: PatchView | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
}) {
  const { t } = useTranslation();
  return (
    <div className="wavelyne-wt-unit" data-testid={`wt-msegs-${String(n)}`}>
      <Cluster label={t('wavetable.motion.msegN', { n })} ids={msegIds(n)} />
      <MsegEditor
        n={n}
        view={patch?.msegs[n - 1]}
        line={curves?.msegs[n - 1]}
        onDraw={(drawing) =>
          void edit({
            op: 'drawMseg',
            mseg: n - 1,
            ...(drawing === null ? {} : { envelope: drawing }),
          })
        }
      />
    </div>
  );
}

/** ⛔ Tracker `n`: its controls and its curve, drawn (input along, output up). */
function Tracker({
  n,
  curves,
  patch,
  edit,
}: {
  readonly n: number;
  readonly curves: CurvesView | null;
  readonly patch: PatchView | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
}) {
  const { t } = useTranslation();
  return (
    <div className="wavelyne-wt-unit" data-testid={`wt-trackers-${String(n)}`}>
      <Cluster label={t('wavetable.motion.trackerN', { n })} ids={trackerIds(n)} />
      <ShapePad
        points={patch?.trackers[n - 1] ?? UNDRAWN}
        base={STRAIGHT}
        line={curves?.trackers[n - 1]}
        label={t('wavetable.trackers.pad', { n })}
        clearLabel={t('wavetable.trackers.clear', { n })}
        testId={`wt-tracker${String(n)}`}
        onDraw={(points) => void edit({ op: 'drawTracker', tracker: n - 1, points })}
      />
    </div>
  );
}

/** ⛔ Four units of one kind, each its own group. */
function Units({
  label,
  ids,
  testId,
}: {
  readonly label: (n: number) => string;
  readonly ids: (n: number) => readonly string[];
  readonly testId: string;
}) {
  return (
    <div className="wavelyne-wt-blocks" data-testid={testId}>
      {Array.from({ length: UNITS }, (_, at) => (
        <Cluster
          key={at}
          label={label(at + 1)}
          ids={ids(at + 1)}
          testId={`${testId}-${String(at + 1)}`}
        />
      ))}
    </div>
  );
}

/** ⛔⛔ **The motion section.** */
export function MotionSection({
  curves,
  patch,
  sources,
  edit,
  pending,
  onPendingDone,
}: {
  readonly curves: CurvesView | null;
  readonly patch: PatchView | null;
  readonly sources: readonly SourceEntry[];
  readonly edit: (edit: PatchEdit) => Promise<void>;
  /** ⛔ A source pressed in the dock — the matrix opens with it chosen. */
  readonly pending: number | null;
  readonly onPendingDone: () => void;
}) {
  const { t } = useTranslation();
  const [page, setPage] = useState<Page>('envelopes');
  const [envelope, setEnvelope] = useState('1');
  const [lfo, setLfo] = useState('1');
  const [mseg, setMseg] = useState('1');
  const [tracker, setTracker] = useState('1');
  useEffect(() => {
    if (pending !== null) setPage('matrix');
  }, [pending]);
  const panelId = 'wt-motion-page';
  const unitPanel = 'wt-motion-unit';
  return (
    <div className="wavelyne-wt-motion" data-testid="wt-motion">
      <Tabs
        label={t('wavetable.motion.label')}
        value={page}
        onChange={setPage}
        testId="wt-motion-pages"
        tabs={(
          [
            ['envelopes', t('wavetable.motion.envelopes')],
            ['lfos', t('wavetable.motion.lfos')],
            ['msegs', t('wavetable.motion.msegs')],
            ['randoms', t('wavetable.motion.randoms')],
            ['maths', t('wavetable.motion.maths')],
            ['trackers', t('wavetable.motion.trackers')],
            ['matrix', t('wavetable.motion.matrix')],
            ['variation', t('wavetable.motion.variation')],
          ] as const
        ).map(([value, label]) => ({ value, label, panelId, id: `${panelId}-${value}` }))}
      />
      <div
        id={panelId}
        role="tabpanel"
        className="wavelyne-wt-page"
        data-testid={`wt-motion-${page}`}
      >
        {page === 'envelopes' && (
          <>
            <Tabs
              label={t('wavetable.motion.whichEnvelope')}
              value={envelope}
              onChange={setEnvelope}
              testId="wt-motion-envelope"
              tabs={numbered(ENVELOPES, unitPanel)}
            />
            <div id={unitPanel} role="tabpanel">
              <Envelope n={Number(envelope)} curves={curves} />
            </div>
          </>
        )}
        {page === 'lfos' && (
          <>
            <Tabs
              label={t('wavetable.motion.whichLfo')}
              value={lfo}
              onChange={setLfo}
              testId="wt-motion-lfo"
              tabs={numbered(LFOS, unitPanel)}
            />
            <div id={unitPanel} role="tabpanel">
              <Lfo n={Number(lfo)} curves={curves} patch={patch} edit={edit} />
            </div>
          </>
        )}
        {page === 'msegs' && (
          <>
            <Tabs
              label={t('wavetable.mseg.which')}
              value={mseg}
              onChange={setMseg}
              testId="wt-motion-mseg"
              tabs={numbered(UNITS, unitPanel)}
            />
            <div id={unitPanel} role="tabpanel" data-testid="wt-msegs">
              <Mseg n={Number(mseg)} curves={curves} patch={patch} edit={edit} />
            </div>
          </>
        )}
        {page === 'randoms' && (
          <Units
            label={(n) => t('wavetable.motion.randomN', { n })}
            ids={randomIds}
            testId="wt-randoms"
          />
        )}
        {page === 'maths' && (
          <Units
            label={(n) => t('wavetable.motion.mathN', { n })}
            ids={mathIds}
            testId="wt-maths"
          />
        )}
        {page === 'trackers' && (
          <>
            <Tabs
              label={t('wavetable.trackers.which')}
              value={tracker}
              onChange={setTracker}
              testId="wt-motion-tracker"
              tabs={numbered(UNITS, unitPanel)}
            />
            <div id={unitPanel} role="tabpanel" data-testid="wt-trackers">
              <Tracker n={Number(tracker)} curves={curves} patch={patch} edit={edit} />
            </div>
          </>
        )}
        {page === 'matrix' && (
          <MatrixTable
            matrix={patch?.matrix ?? []}
            sources={sources}
            pending={pending}
            onEdit={(change) => void edit(change)}
            onPendingDone={onPendingDone}
          />
        )}
        {page === 'variation' && (
          <>
            <Blocks blocks={VARIATION_BLOCKS} testId="wt-variation" />
            <VoiceTable
              rows={patch?.voiceTable ?? []}
              onTable={(rows) => void edit({ op: 'voiceTable', rows })}
            />
          </>
        )}
      </div>
      <p className="wavelyne-wt-note">{t('wavetable.motion.dragHint')}</p>
    </div>
  );
}
