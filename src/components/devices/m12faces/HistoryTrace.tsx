/**
 * ⛔⛔ **THE SCROLLING HISTORY** — TASK-635: the Compressor's and the Bus Compressor's level and
 * reduction history, and the Limiter's waveform. Every column is a measurement: the loudest
 * sample in and out of the engine's own instance and the gain it took off, block by block
 * (`state/faces`' history, the face bank's), never a picture drawn from the knobs.
 *
 * Two looks, one reading:
 * - **`levels`**: what went in as a quiet field, what came out as a line, and the reduction
 *   hanging from the top edge in green, against the threshold where there is one;
 * - **`wave`**: the input's peak envelope mirrored about the centre as a waveform, the output's
 *   inside it, and the reduction from the top — the Limiter's.
 *
 * ⚠ It scrolls, so under reduced motion it is not drawn: the readings beside it still update,
 * as every other face's do (FR-122).
 */

import type { LiveFace } from '../../../state/faces';
import { COLUMNS, LEVEL_FLOOR_DB, columnsOf, dbfs } from '../liveReadings';

import { areaPath, linePath, yAt } from './live';

const WIDTH = 480;
const HEIGHT = 140;
/** How far the reduction reaches down the box, dB. */
const REDUCTION_REACH = 24;

/** The trace's reach in seconds. */
export const HISTORY_SECONDS = 4;

export function HistoryTrace({
  live,
  look,
  label,
  threshold = null,
  testId,
}: {
  readonly live: LiveFace;
  readonly look: 'levels' | 'wave';
  readonly label: string;
  /** The threshold in force, dBFS — a line across the levels. */
  readonly threshold?: number | null;
  readonly testId: string;
}) {
  const columns = columnsOf(live.history, live.sampleRate, HISTORY_SECONDS, COLUMNS);
  const levelIn = columns.map((column) =>
    column === null ? LEVEL_FLOOR_DB : dbfs(column.levelIn),
  );
  const levelOut = columns.map((column) =>
    column === null ? LEVEL_FLOOR_DB : dbfs(column.levelOut),
  );
  const reduction = columns.map((column) =>
    column === null || !Number.isFinite(column.reductionDb) ? 0 : column.reductionDb,
  );
  const down = (db: number) => yAt(-db, 0, -REDUCTION_REACH, HEIGHT);
  const taken = areaPath(reduction, WIDTH, down, 0);

  if (look === 'wave') {
    const half = HEIGHT / 2;
    // ⚠ A level's height above the centre: the floor at the centre, 0 dBFS at the edge.
    const up = (db: number) => half - (half - yAt(db, 0, LEVEL_FLOOR_DB, half));
    const mirror = (values: readonly number[]) => {
      const top = linePath(values, WIDTH, up);
      const bottom = [...values]
        .reverse()
        .map(
          (db, at) =>
            `L${(WIDTH - (at / Math.max(1, values.length - 1)) * WIDTH).toFixed(1)} ${(HEIGHT - up(db)).toFixed(1)}`,
        )
        .join(' ');
      return `${top} ${bottom} Z`;
    };
    return (
      <svg
        className="wavelyne-flag-plot"
        viewBox={`0 0 ${String(WIDTH)} ${String(HEIGHT)}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={label}
        data-testid={testId}
      >
        <line className="wavelyne-flag-grid" x1={0} x2={WIDTH} y1={half} y2={half} />
        <path className="wavelyne-flag-wave-in" d={mirror(levelIn)} data-testid={`${testId}-in`} />
        <path
          className="wavelyne-flag-wave-out"
          d={mirror(levelOut)}
          data-testid={`${testId}-out`}
        />
        <path className="wavelyne-flag-taken" d={taken} data-testid={`${testId}-reduction`} />
      </svg>
    );
  }

  const level = (db: number) => yAt(db, 0, LEVEL_FLOOR_DB, HEIGHT);
  return (
    <svg
      className="wavelyne-flag-plot"
      viewBox={`0 0 ${String(WIDTH)} ${String(HEIGHT)}`}
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
      data-testid={testId}
    >
      {[-12, -24, -36, -48].map((db) => (
        <line
          key={db}
          className="wavelyne-flag-grid"
          x1={0}
          x2={WIDTH}
          y1={level(db)}
          y2={level(db)}
        />
      ))}
      <path
        className="wavelyne-flag-level-in"
        d={areaPath(levelIn, WIDTH, level, HEIGHT)}
        data-testid={`${testId}-in`}
      />
      <path
        className="wavelyne-flag-level-out"
        d={linePath(levelOut, WIDTH, level)}
        data-testid={`${testId}-out`}
      />
      {threshold !== null && Number.isFinite(threshold) && (
        <line
          className="wavelyne-flag-threshold"
          x1={0}
          x2={WIDTH}
          y1={level(threshold)}
          y2={level(threshold)}
          data-testid={`${testId}-threshold`}
        />
      )}
      <path className="wavelyne-flag-taken" d={taken} data-testid={`${testId}-reduction`} />
    </svg>
  );
}
