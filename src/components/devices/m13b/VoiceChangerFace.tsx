/**
 * ⛔⛔ **WAVELYNE VOICE CHANGER'S FACE** — TASK-654 (the device, TASK-650): an original layout in
 * THE LAYOUT PASS's look (direction C, Hardware Modern).
 *
 * - **The head**: Shift, Snap to Scale or Monotone, and the two switches (the formants moved with
 *   the pitch; low latency).
 * - **Large**: Pitch and Formant, apart, then Drive and Mix.
 * - **Live, from the device's own readings**: the pitch heard and the pitch sung, as notes and
 *   as a trace over the last seconds, the shift and the formant move applied, whether the voice
 *   is voiced, the key MIDI holds, the latency it runs at.
 * - **The scale**: Root and Scale, and the twelve keys Snap to Scale keeps (the device's own
 *   table, `voice_changer_scale`) with the note being sung lit on them.
 *
 * ⛔ Every figure is the engine's: nothing is drawn before the device has played a block.
 */

import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { PanelParam } from '../../../bindings/PanelParam';
import { callBackend } from '../../../lib/backend';
import { pitchClassName, pitchName } from '../../../lib/notes';
import { useLiveFace } from '../../../state/faces';
import { useReducedMotion } from '../../../state/motion';
import { Display, Group, LedWord } from '../../kit/Panel';

import { Controls } from './Control';
import { byId, choiceOf, valueOf, type Found } from './controls';
import { sectionLabel } from './labels';
import { VOICE_CHANGER } from './layouts';
import {
  READINGS,
  msText,
  noteOfHz,
  noteText,
  readingAt,
  semitonesText,
  useReadings,
} from './readings';

/** ⛔ How often the voice is read for its trace, ms: fine enough for a syllable's glide. */
const TRACE_POLL_MS = 50;
/** How many readings the trace holds: six seconds. */
const TRACE_LENGTH = 120;
/** The trace's box, in its own units. */
const TRACE_WIDTH = 320;
const TRACE_HEIGHT = 96;
/** ⚠ The least the trace's note axis spans, semitones. */
const LEAST_SPAN = 12;
/** The Mode choice that snaps to the scale. */
const SNAP = 1;

const SLOT = READINGS.voice_changer;

interface Point {
  readonly heard: number | null;
  readonly sung: number | null;
}

/**
 * ⛔ **The last seconds of the voice, read**: the pitch heard and the pitch sung at each poll,
 * oldest first. ⚠ Under reduced motion nothing scrolls: the trace is not kept at all.
 */
function useTrace(readings: readonly number[] | null, keep: boolean): readonly Point[] {
  const latest = useRef(readings);
  const [points, setPoints] = useState<readonly Point[]>([]);
  // ⚠ In the commit, so a poll a moment later reads what was just drawn.
  useLayoutEffect(() => {
    latest.current = readings;
  }, [readings]);
  useEffect(() => {
    setPoints([]);
    if (!keep) return undefined;
    const timer = setInterval(() => {
      const now = latest.current;
      if (now === null) return;
      const voiced = readingAt(now, SLOT.voiced) === 1;
      const point = {
        heard: voiced ? noteOfHz(readingAt(now, SLOT.heardHz)) : null,
        sung: voiced ? noteOfHz(readingAt(now, SLOT.sungHz)) : null,
      };
      setPoints((before) => [...before, point].slice(-TRACE_LENGTH));
    }, TRACE_POLL_MS);
    return () => {
      clearInterval(timer);
    };
  }, [keep]);
  return points;
}

/** A trace's notes as a path, top `high`, `span` semitones tall; a gap breaks the line. */
function tracePath(notes: readonly (number | null)[], high: number, span: number): string {
  const step = TRACE_WIDTH / Math.max(1, TRACE_LENGTH - 1);
  const offset = TRACE_LENGTH - notes.length;
  let path = '';
  let pen = false;
  notes.forEach((note, at) => {
    if (note === null) {
      pen = false;
      return;
    }
    const x = (offset + at) * step;
    const y = ((high - note) / span) * TRACE_HEIGHT;
    path += `${pen ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)} `;
    pen = true;
  });
  return path.trim();
}

/** ⛔ **The voice heard and the voice sung, over the last seconds**, the scale's rows shaded. */
function PitchTrace({
  points,
  scale,
  snapping,
}: {
  readonly points: readonly Point[];
  readonly scale: readonly boolean[] | null;
  readonly snapping: boolean;
}) {
  const { t } = useTranslation();
  const notes = points.flatMap((point) =>
    [point.heard, point.sung].filter((note): note is number => note !== null),
  );
  if (notes.length === 0) return null;
  const centre = (Math.min(...notes) + Math.max(...notes)) / 2;
  const span = Math.max(LEAST_SPAN, Math.max(...notes) - Math.min(...notes) + 4);
  const high = Math.ceil(centre + span / 2);
  const rows = Array.from({ length: Math.ceil(span) + 1 }, (_, at) => high - at);
  return (
    <svg
      className="wavelyne-m13b-trace"
      viewBox={`0 0 ${String(TRACE_WIDTH)} ${String(TRACE_HEIGHT)}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={t('m13bFaces.trace')}
      data-testid="voice-changer-trace"
    >
      {snapping &&
        scale !== null &&
        rows.map((note) =>
          scale[((note % 12) + 12) % 12] === true ? (
            <rect
              key={note}
              className="wavelyne-m13b-row"
              x={0}
              y={((high - note - 0.5) / span) * TRACE_HEIGHT}
              width={TRACE_WIDTH}
              height={TRACE_HEIGHT / span}
            />
          ) : null,
        )}
      <path
        className="wavelyne-m13b-line"
        data-kind="heard"
        d={tracePath(
          points.map((point) => point.heard),
          high,
          span,
        )}
        data-testid="voice-changer-trace-heard"
      />
      <path
        className="wavelyne-m13b-line"
        d={tracePath(
          points.map((point) => point.sung),
          high,
          span,
        )}
        data-testid="voice-changer-trace-sung"
      />
    </svg>
  );
}

/** ⛔ **The twelve keys Snap to Scale keeps**, C first, the note being sung lit. */
function ScaleKeys({
  scale,
  sung,
}: {
  readonly scale: readonly boolean[] | null;
  readonly sung: number | null;
}) {
  const { t } = useTranslation();
  if (scale === null || scale.length !== 12) return null;
  const lit = sung === null ? null : ((Math.round(sung) % 12) + 12) % 12;
  const kept = scale.flatMap((on, at) => (on ? [pitchClassName(at)] : []));
  return (
    <ol
      className="wavelyne-m13b-keys"
      aria-label={t('m13bFaces.scaleKeys', { notes: kept.join(' ') })}
      data-testid="voice-changer-scale"
    >
      {scale.map((on, at) => (
        <li
          key={at}
          className="wavelyne-m13b-key"
          data-kept={on}
          data-sung={lit === at}
          data-testid={`voice-changer-key-${String(at)}`}
          aria-hidden="true"
        >
          {pitchClassName(at)}
        </li>
      ))}
    </ol>
  );
}

/** ⛔ The scale's twelve classes, the device's own (`voice_changer_scale`), or `null`. */
function useScale(root: number, scale: number): readonly boolean[] | null {
  const [classes, setClasses] = useState<readonly boolean[] | null>(null);
  useEffect(() => {
    let current = true;
    void callBackend<boolean[]>('voice_changer_scale', { root, scale }).then((answer) => {
      if (current) setClasses(answer ?? null);
    });
    return () => {
      current = false;
    };
  }, [root, scale]);
  return classes;
}

interface Props {
  readonly track: string;
  readonly device: string;
  readonly params: readonly PanelParam[];
  readonly onParam: (index: number, value: number) => void;
}

export function VoiceChangerFace({ device, params, onParam }: Props) {
  const { t } = useTranslation();
  const found: ReadonlyMap<string, Found> = useMemo(() => byId(params), [params]);
  // ⛔ Shown to the engine while mounted, so it copies the device's readings.
  useLiveFace(device, 0);
  const reduced = useReducedMotion();
  const readings = useReadings(device, TRACE_POLL_MS);
  const points = useTrace(readings, !reduced);
  const scale = useScale(
    Math.round(valueOf(found, 'root', 0)),
    Math.round(valueOf(found, 'scale', 7)),
  );
  const mode = found.get('mode');
  const snapping = mode !== undefined && choiceOf(mode.param) === SNAP;
  const note = readings === null ? null : readingAt(readings, SLOT.note);
  // ⚠ −1 is the device's word for no note sung.
  const sung = note !== null && note >= 0 ? note : null;
  const key = readings === null ? null : readingAt(readings, SLOT.key);

  return (
    <div className="wavelyne-m13b-face" data-testid="face-voice_changer">
      <div className="wavelyne-m13b-head" data-testid="voice_changer-head">
        <Controls ids={VOICE_CHANGER.head} found={found} onParam={onParam} />
      </div>
      <div className="wavelyne-m13b-main" data-testid="voice_changer-main">
        <Controls ids={VOICE_CHANGER.main} found={found} onParam={onParam} main />
      </div>
      {readings !== null && (
        <div className="wavelyne-m13b-live" data-testid="voice_changer-live">
          <LedWord
            state={readingAt(readings, SLOT.voiced) === 1 ? 'on' : 'off'}
            testId="voice-changer-voiced"
          >
            {readingAt(readings, SLOT.voiced) === 1
              ? t('m13bFaces.voiced')
              : t('m13bFaces.unvoiced')}
          </LedWord>
          <Display
            label={t('m13bFaces.readings')}
            testId="voice-changer-readouts"
            readouts={[
              {
                label: t('m13bFaces.heard'),
                value: noteText(noteOfHz(readingAt(readings, SLOT.heardHz))) ?? '—',
                testId: 'voice-changer-heard',
              },
              {
                label: t('m13bFaces.sung'),
                value: noteText(sung) ?? '—',
                testId: 'voice-changer-sung',
              },
              {
                label: t('m13bFaces.shift'),
                value: semitonesText(readingAt(readings, SLOT.shift)) ?? '—',
                testId: 'voice-changer-shift',
              },
              {
                label: t('m13bFaces.formantMove'),
                value: semitonesText(readingAt(readings, SLOT.formant)) ?? '—',
                testId: 'voice-changer-formant',
              },
              {
                label: t('m13bFaces.key'),
                value: key === null || key < 0 ? '—' : pitchName(Math.round(key)),
                testId: 'voice-changer-key',
              },
              {
                label: t('m13bFaces.latency'),
                value: msText(readingAt(readings, SLOT.latencyMs)) ?? '—',
                testId: 'voice-changer-latency',
              },
            ]}
          />
          <PitchTrace points={points} scale={scale} snapping={snapping} />
        </div>
      )}
      <div className="wavelyne-m13b-groups">
        {VOICE_CHANGER.sections.map((section) => (
          <Group
            key={section.key}
            label={sectionLabel(t, section.key)}
            testId={`voice_changer-section-${section.key}`}
          >
            <div className="wavelyne-m13b-controls">
              <Controls ids={section.ids} found={found} onParam={onParam} />
            </div>
            {section.key === 'scale' && <ScaleKeys scale={scale} sung={sung} />}
          </Group>
        ))}
      </div>
    </div>
  );
}
