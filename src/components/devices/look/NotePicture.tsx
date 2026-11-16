/**
 * ⛔⛔ **AN INSTRUMENT'S PICTURE: THE NOTE IT PLAYS** — TASK-679C, the owner's note on the look's
 * samples (2026-11-15): *an instrument card with no picture (Grand Piano) leaves its body empty —
 * instruments need a picture too*.
 *
 * ▶ The look's rule: the picture is the device, from the engine's own answer. An effect answers
 * a hit; an instrument answers a note — so this draws `note_view`: the instrument built as the
 * rack builds it, played its own note, and measured (`wavelyne_app::noteview`). A piano is a
 * strike and a long fall, a pad a slow swell, a kick a thump; a filter closed is the top band
 * gone. ⛔ Never a shape drawn from the knobs.
 *
 * - **Small (a card):** the note's level as one filled shape, where the key comes up, and the
 *   time it covers in the corner.
 * - **Large (a face):** the three bands one over another as the reverb's are (the low a soft
 *   fill, the middle filled and lined, the high a dashed line), the level grid, the ruler, the
 *   release named, and the note played on the bar.
 *
 * ⚠ **Three states, each said:** not answered yet (the screen's waiting line, nothing drawn); an
 * instrument that sounds nothing — a sampler holding no file — (*No sound yet*, nothing drawn);
 * a note.
 */

import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import type { NoteView } from '../../../bindings/NoteView';
import { pitchName } from '../../../lib/notes';

import {
  type Band,
  bandArea,
  bandLine,
  BANDS,
  cornerY,
  linearAxis,
  timeText,
  yOf,
} from './geometry';
import {
  BandLegend,
  BandPaths,
  LevelGrid,
  PlotInks,
  Ruler,
  Screen,
  TimeGrid,
  Waiting,
} from './Pictures';
import { BOX, usePlotInks, type PictureSize } from './parts';

/** The level a note's picture is drawn against: its own loudest bin. */
const TOP_DB = 0;

export function NotePicture({
  view,
  size,
  testId,
}: {
  /** `null` until the engine answers. */
  readonly view: NoteView | null;
  readonly size: PictureSize;
  readonly testId?: string;
}) {
  const { t } = useTranslation();
  const inks = usePlotInks();
  const box = BOX[size];
  const plotW = box.w - box.gutter - box.meter;
  const sounded = view !== null && view.whole.length > 0 && view.spanS > 0;
  const screen = (children: ReactNode) => (
    <Screen
      family="instrument"
      size={size}
      title={t('look.noteTitle')}
      readouts={
        sounded ? [{ key: 'note', label: t('look.noteTitle'), value: pitchName(view.note) }] : []
      }
      legend={size === 'face' ? <BandLegend /> : undefined}
      label={t('look.notePicture')}
      {...(testId === undefined ? {} : { testId })}
    >
      {children}
    </Screen>
  );
  if (view === null) return screen(<Waiting size={size} />);
  // ⛔ An instrument that sounds nothing draws nothing, and says so.
  if (!sounded) return screen(<Waiting size={size} words={t('look.noteSilent')} />);

  const axis = linearAxis(view.spanS, plotW);
  const height = box.plot;
  const x = (seconds: number) => box.gutter + axis.x(seconds);
  // ⛔ The plot's top band holds the release's name on a face, so no word stands on a mark.
  const pad = size === 'face' ? 20 : 4;
  const bands: Readonly<Record<Band, readonly number[]>> = {
    low: view.low,
    mid: view.mid,
    high: view.high,
  };
  const shape = (values: readonly number[]) => ({
    area: bandArea(values, 0, view.spanS, x, TOP_DB, height, pad),
    line: bandLine(values, 0, view.spanS, x, TOP_DB, height, pad),
  });
  const whole = shape(view.whole);
  // ⚠ Where the key comes up — drawn only when the note is still sounding there: a pluck that
  // has died before its release has no release to show.
  const released = view.heldS > 0 && view.heldS < view.spanS ? x(view.heldS) : null;
  return screen(
    <svg
      className="wavelyne-look-plot"
      viewBox={`0 0 ${String(box.w)} ${String(box.plot + box.ruler)}`}
      aria-hidden="true"
      data-testid={testId === undefined ? undefined : `${testId}-plot`}
    >
      <PlotInks inks={inks} top={pad} foot={height} />
      {size === 'face' && (
        <LevelGrid height={height} x0={box.gutter} width={plotW} gutter={box.gutter} pad={pad} />
      )}
      {size === 'face' && <TimeGrid axis={axis} x0={box.gutter} height={height} />}
      {size === 'face' ? (
        BANDS.map((band) => {
          const drawn = shape(bands[band]);
          return (
            <BandPaths key={band} band={band} area={drawn.area} line={drawn.line} inks={inks} />
          );
        })
      ) : (
        // ⚠ A card draws the note whole, as one shape: at 236 px three bands are a smudge.
        <BandPaths
          band="mid"
          area={whole.area}
          line={whole.line}
          inks={inks}
          testId={`${testId ?? 'note'}-whole`}
        />
      )}
      {released !== null && (
        <g className="wavelyne-look-marker" data-testid={`${testId ?? 'note'}-release`}>
          <line x1={released} y1={pad} x2={released} y2={height} />
          {size === 'face' && (
            <text
              x={released + (released > box.gutter + plotW - 80 ? -6 : 6)}
              y={14}
              textAnchor={released > box.gutter + plotW - 80 ? 'end' : 'start'}
              className="wavelyne-look-marker-text"
            >
              {t('look.release')}
            </text>
          )}
        </g>
      )}
      {size === 'face' && <Ruler axis={axis} x0={box.gutter} y={height} width={plotW} />}
      {size === 'card' && (
        // ⚠ Clear of the note's own line: a pad still sounding at the end ends high, a pluck low.
        <text
          x={box.w - 4}
          y={cornerY(yOf(view.whole[view.whole.length - 1] ?? TOP_DB, TOP_DB, height, pad), height)}
          textAnchor="end"
          className="wavelyne-look-span-text"
        >
          {timeText(view.spanS)}
        </text>
      )}
    </svg>,
  );
}
