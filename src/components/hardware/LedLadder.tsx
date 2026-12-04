/**
 * ⛔⛔ **A LEVEL AS A LADDER OF REAL LEDS** — TASK-679K. The set's tiles (`led.ts`) stamped from
 * the foot (or from the left, `across`), whole cells only: as many as the ladder's length holds,
 * the lit ones the level's share of them (at least one for anything at all, as the plot kit's
 * ladder lights). Unlit, each lens keeps its zone's tint; lit, it burns. ⚠ Drawn by the page in
 * a few elements whatever the count: a run of one zone is one element its tiles repeat in, and
 * the lit part is the same runs inside an element as long as the lit cells.
 *
 * ⚠ Its length is measured (a meter's bar is as wide as its row), so it lays out once before it
 * lights; under a test with no layout it is one cell. `data-share` is the level's exact share,
 * for a reader of the page that wants the number rather than the cells.
 */

import { useLayoutEffect, useRef, useState, type CSSProperties } from 'react';

import { METER, ledRuns, ledTile, type LedRun } from './led';

import './led.css';

export function LedLadder({
  db,
  floor = -60,
  top = 0,
  across = false,
  testId,
}: {
  /** The level, dBFS; `null` lights nothing. */
  readonly db: number | null;
  readonly floor?: number;
  readonly top?: number;
  /** Left to right, rather than up from the foot. */
  readonly across?: boolean;
  readonly testId?: string | undefined;
}) {
  const holder = useRef<HTMLSpanElement>(null);
  const [length, setLength] = useState(0);
  useLayoutEffect(() => {
    const element = holder.current;
    if (element === null) return undefined;
    const read = () => {
      const box = element.getBoundingClientRect();
      setLength(Math.max(0, Math.floor(across ? box.width : box.height)));
    };
    read();
    if (typeof ResizeObserver === 'undefined') return undefined;
    const watch = new ResizeObserver(read);
    watch.observe(element);
    return () => watch.disconnect();
  }, [across]);

  const { pitch, gap } = METER.cell;
  const count = Math.max(1, Math.floor((length + gap) / pitch));
  const share =
    db === null || !Number.isFinite(db) || top <= floor
      ? 0
      : Math.min(1, Math.max(0, (db - floor) / (top - floor)));
  const lit = share <= 0 ? 0 : Math.max(1, Math.round(share * count));
  const runs = ledRuns(count, floor, top);
  const place = (run: LedRun, on: boolean): CSSProperties =>
    across
      ? {
          insetInlineStart: `${String(run.from * pitch)}px`,
          inlineSize: `${String(run.cells * pitch)}px`,
          backgroundImage: ledTile(on, run.zone, true),
          backgroundSize: `${String(pitch)}px 100%`,
        }
      : {
          insetBlockEnd: `${String(run.from * pitch)}px`,
          blockSize: `${String(run.cells * pitch)}px`,
          backgroundImage: ledTile(on, run.zone),
          backgroundSize: `100% ${String(pitch)}px`,
        };
  return (
    <span
      ref={holder}
      className="wavelyne-led"
      aria-hidden="true"
      data-across={across}
      data-count={count}
      data-lit={lit}
      data-share={share.toFixed(3)}
      data-testid={testId}
    >
      {runs.map((run) => (
        <span
          key={`off-${String(run.from)}`}
          className="wavelyne-led-run"
          data-zone={run.zone}
          style={place(run, false)}
        />
      ))}
      <span
        className="wavelyne-led-lit"
        style={
          across
            ? { inlineSize: `${String(lit * pitch)}px` }
            : { blockSize: `${String(lit * pitch)}px` }
        }
      >
        {runs.map((run) => (
          <span
            key={`on-${String(run.from)}`}
            className="wavelyne-led-run"
            data-zone={run.zone}
            style={place(run, true)}
          />
        ))}
      </span>
    </span>
  );
}
