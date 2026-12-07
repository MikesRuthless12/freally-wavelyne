/**
 * ⛔⛔ **THE PERFORMANCE METER'S DETAIL** — TASK-638: what the ▾ opens, as
 * Live's ▾ opens its choice of average or current, made more detailed.
 *
 * - **Its first row picks what the compact figures show**: the last second's
 *   mean, or its peak (the longest block of the second, and the highest CPU and
 *   memory of the last minute).
 * - **The audio thread**: mean, peak and budget per block in ms, the late
 *   blocks of the last second, the dropouts since cleared (the status bar's
 *   counter, one source), the buffer, the rate and the latency the plugins add.
 * - **The last 60 s** of each of the three, as a graph.
 * - **Every process by name** with its CPU and memory: the app, each plugin
 *   sandbox named by the plugin it hosts, MixSir's sidecar, the Room.
 * - ⛔ **The five heaviest tracks and devices on the audio thread**, timed by
 *   the engine itself — only while this is open (the owner's answer to
 *   TASK-620); opening it arms the timing and closing it disarms it.
 * - **The machine**: each thread's load; memory used, available and committed.
 *
 * ⚠ A popover, not a modal: it floats under the ▾ (portalled, so the titlebar
 * clips nothing), Escape or a press outside closes it, and focus goes in on
 * open and back to the ▾ on Escape.
 */

import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';

import type { PerfProcess } from '../../bindings/PerfProcess';
import type { PerfTimed } from '../../bindings/PerfTimed';
import { usePreferences, type PerfRead } from '../../state/preferences';
import { gigabytes, kilohertz, memory, millis, percent, usePerf } from '../../state/perf';

import { areaTo, type Point } from '../../plot-kit/core/plot';
import { Inks, Shape, inkUrl, usePlotInks } from '../../plot-kit/react/plot-react';

import { pageIsRtl, place } from '../kit/layer';
import { Segmented } from '../kit/Segmented';

/** The graph's drawing box: four units a second across, its height in px. */
const GRAPH_W = 240;
const GRAPH_H = 48;

/**
 * One 60-second graph: up to two series, each a share from 0 to 1.
 *
 * ⛔⛔ **In the fleet's pen** (TASK-679I; the owner, 2026-11-16: *"all my lines that crisp and
 * clean for my entire UI"*): the first series a lit line smooth through every second (never past
 * one) over a fill of light gone by the foot, the second dotted (told by its shape, never its tint
 * alone); a run broken where a second has no reading.
 */
function Graph({
  label,
  first,
  second,
  firstName,
  secondName,
  testId,
}: {
  label: string;
  first: readonly (number | null)[];
  second: readonly (number | null)[];
  firstName: string;
  secondName: string;
  testId: string;
}) {
  const inks = usePlotInks();
  const runs = (series: readonly (number | null)[]) => {
    const start = 60 - series.length;
    const out: Point[][] = [[]];
    series.forEach((value, at) => {
      if (value === null) {
        out.push([]);
        return;
      }
      out[out.length - 1]?.push({
        x: (start + at) * (GRAPH_W / 60),
        y: GRAPH_H - Math.min(1, Math.max(0, value)) * GRAPH_H,
      });
    });
    // ⚠ A lone reading (a second between two with none) is drawn across its own second: it was
    // read, and a line needs two points.
    return out
      .filter((run) => run.length > 0)
      .map((run) => {
        const only = run[0];
        return run.length === 1 && only !== undefined
          ? [only, { x: only.x + GRAPH_W / 60, y: only.y }]
          : run;
      });
  };
  const key = (run: readonly Point[]) => `${String(run[0]?.x)}-${String(run.length)}`;
  return (
    <figure className="wavelyne-perf-graph" data-testid={testId}>
      <figcaption className="wavelyne-perf-graph-caption">
        <span>{label}</span>
        <span className="wavelyne-perf-legend" data-series="first">
          {firstName}
        </span>
        <span className="wavelyne-perf-legend" data-series="second">
          {secondName}
        </span>
      </figcaption>
      <svg
        viewBox={`0 0 ${String(GRAPH_W)} ${String(GRAPH_H)}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={label}
        className="wavelyne-perf-plot"
      >
        <Inks inks={inks} top={0} foot={GRAPH_H} />
        <g data-series="second">
          {runs(second).map((run) => (
            <Shape key={key(run)} points={run} weight="fine" kind="dotted" />
          ))}
        </g>
        <g data-series="first">
          {runs(first).map((run) => (
            <Shape
              key={key(run)}
              points={run}
              weight="fine"
              fills={[{ d: areaTo(run, GRAPH_H), ink: inkUrl(inks, 'body'), part: 'light' }]}
            />
          ))}
        </g>
      </svg>
    </figure>
  );
}

/** A row of the detail's tables: a name and its figure. */
function Row({ name, value, testId }: { name: string; value: string; testId?: string }) {
  return (
    <div className="wavelyne-perf-row" data-testid={testId}>
      <dt>{name}</dt>
      <dd>{value}</dd>
    </div>
  );
}

export function PerfDetail({
  anchor,
  onClose,
}: {
  anchor: RefObject<HTMLButtonElement | null>;
  /** ⚠ `true` when focus should go back to the ▾ — Escape, not a press elsewhere. */
  onClose: (returnFocus: boolean) => void;
}) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const reading = usePerf((state) => state.reading);
  const prefs = usePreferences((state) => state.perfMeter);
  const update = usePreferences((state) => state.update);
  const popover = useRef<HTMLDivElement | null>(null);
  const [at, setAt] = useState<{ left: number; top: number } | null>(null);

  // ⚠ Placed under the ▾ once its size is known, kept inside the window.
  useLayoutEffect(() => {
    const from = anchor.current?.getBoundingClientRect();
    const size = popover.current?.getBoundingClientRect();
    if (from === undefined || size === undefined) return;
    const { left, top } = place(
      from,
      { width: size.width, height: size.height },
      { width: window.innerWidth, height: window.innerHeight },
      // ⚠ Its END edge on the ▾'s, as a menu at the bar's end opens: the
      // opposite of the page's reading direction.
      { rtl: !pageIsRtl() },
    );
    setAt((was) => (was?.left === left && was.top === top ? was : { left, top }));
  }, [anchor, reading]);

  // ⛔ Focus goes in once, on opening, so Escape is heard — never again on a
  // reading, which would take it from the switch a producer is on.
  useEffect(() => {
    popover.current?.focus();
  }, []);
  // ⚠ A press outside closes it — the ▾ itself closes it by its own press.
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    const outside = (event: MouseEvent) => {
      const target = event.target;
      if (!(target instanceof Node)) return;
      if (popover.current?.contains(target) === true) return;
      if (anchor.current?.contains(target) === true) return;
      close.current(false);
    };
    document.addEventListener('mousedown', outside);
    return () => {
      document.removeEventListener('mousedown', outside);
    };
  }, [anchor]);

  const audio = reading?.audio ?? null;
  const load = audio?.load ?? null;
  const rate =
    audio === null ? null : t('status.sampleRate', { rate: kilohertz(locale, audio.sampleRate) });
  const samples = (frames: number) => t('perf.detail.samples', { frames });
  const history = reading?.history;
  const heaviest = reading?.heaviest ?? null;
  const total = reading?.memory.total ?? 0;
  const processName = (process: PerfProcess): string => {
    switch (process.kind) {
      case 'app':
        return t('app.name');
      case 'plugin':
        return process.name === ''
          ? t('perf.detail.pluginUnnamed')
          : t('perf.detail.plugin', { name: process.name });
      case 'interface':
        return t('perf.detail.interface');
      case 'mixsir':
        return t('perf.detail.mixsir');
      case 'room':
        return t('perf.detail.room');
      case 'other':
        return process.name;
    }
  };
  const timedList = (list: readonly PerfTimed[], testId: string) =>
    list.length === 0 ? (
      <p className="wavelyne-perf-note" data-testid={`${testId}-none`}>
        {t('perf.detail.measuring')}
      </p>
    ) : (
      <ol className="wavelyne-perf-list" data-testid={testId}>
        {list.map((item, index) => (
          <li key={`${item.name}-${item.track ?? ''}-${String(index)}`}>
            <span className="wavelyne-perf-name">
              {item.name}
              {item.track !== null && (
                <span className="wavelyne-perf-on">
                  {' '}
                  {t('perf.detail.on', { track: item.track })}
                </span>
              )}
            </span>
            <span className="wavelyne-perf-num">{millis(locale, item.meanUs)}</span>
            <span className="wavelyne-perf-num">{percent(locale, item.share)}</span>
          </li>
        ))}
      </ol>
    );

  const committed = reading?.memory.committed ?? null;
  const committedText =
    reading === null
      ? '—'
      : committed === null
        ? t('perf.detail.notKept')
        : reading.memory.committedExact
          ? gigabytes(locale, committed, true)
          : t('perf.detail.under', { total: gigabytes(locale, committed, true) });

  return createPortal(
    <div
      ref={popover}
      role="dialog"
      aria-label={t('perf.label')}
      tabIndex={-1}
      className="wavelyne-perf-detail"
      data-testid="perf-detail"
      style={at === null ? { visibility: 'hidden' } : { left: at.left, top: at.top }}
      // ⛔ **A press inside never moves the window.** The detail is portalled
      // out of the titlebar but React still bubbles its events through it, and
      // the bar's drag starts on any press that is not on a control.
      onMouseDown={(event) => {
        event.stopPropagation();
      }}
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          event.stopPropagation();
          onClose(true);
        }
      }}
    >
      <header className="wavelyne-perf-detail-head">
        <h2 className="wavelyne-perf-title">{t('perf.label')}</h2>
        <Segmented<PerfRead>
          label={t('perf.detail.reads')}
          showLabel
          value={prefs.reads}
          testId="perf-reads"
          hint={t('perf.detail.readsWhy')}
          options={[
            { value: 'mean', label: t('perf.detail.mean') },
            { value: 'peak', label: t('perf.detail.peak') },
          ]}
          onChange={(reads) => {
            update({ perfMeter: { ...prefs, reads } });
          }}
        />
      </header>

      <section className="wavelyne-perf-section" aria-label={t('perf.detail.audioThread')}>
        <h3 className="wavelyne-perf-heading">{t('perf.detail.audioThread')}</h3>
        {audio === null ? (
          <p className="wavelyne-perf-note" data-testid="perf-no-audio">
            {t('perf.detail.noAudio')}
          </p>
        ) : (
          <dl className="wavelyne-perf-table" data-testid="perf-audio-thread">
            <Row
              name={t('perf.detail.meanBlock')}
              value={load === null ? '—' : millis(locale, load.meanUs)}
              testId="perf-mean-block"
            />
            <Row
              name={t('perf.detail.peakBlock')}
              value={load === null ? '—' : millis(locale, load.peakUs)}
              testId="perf-peak-block"
            />
            <Row
              name={t('perf.detail.budget')}
              value={load === null ? '—' : millis(locale, load.budgetUs)}
              testId="perf-budget"
            />
            <Row
              name={t('perf.detail.late')}
              value={load === null ? '—' : String(load.late)}
              testId="perf-late"
            />
            <Row name={t('perf.detail.xruns')} value={String(audio.xruns)} testId="perf-xruns" />
            <Row
              name={t('perf.detail.buffer')}
              value={load === null ? '—' : samples(load.frames)}
              testId="perf-buffer"
            />
            <Row name={t('perf.detail.rate')} value={rate ?? '—'} testId="perf-sample-rate" />
            <Row
              name={t('perf.detail.latency')}
              value={`${millis(locale, (audio.latencyFrames / Math.max(1, audio.sampleRate)) * 1e6)} · ${samples(audio.latencyFrames)}`}
              testId="perf-latency"
            />
          </dl>
        )}
      </section>

      <section className="wavelyne-perf-section" aria-label={t('perf.detail.history')}>
        <h3 className="wavelyne-perf-heading">{t('perf.detail.history')}</h3>
        <div className="wavelyne-perf-graphs">
          <Graph
            label={t('settings.audio')}
            first={history?.audioMean ?? []}
            second={history?.audioPeak ?? []}
            firstName={t('perf.detail.mean')}
            secondName={t('perf.detail.peak')}
            testId="perf-graph-audio"
          />
          <Graph
            label={t('perf.cpu')}
            first={history?.cpuApp ?? []}
            second={history?.cpuMachine ?? []}
            firstName={t('app.name')}
            secondName={t('perf.detail.machine')}
            testId="perf-graph-cpu"
          />
          <Graph
            label={t('perf.ram')}
            first={history?.ramApp ?? []}
            second={history?.ramUsed ?? []}
            firstName={t('app.name')}
            secondName={t('perf.detail.machine')}
            testId="perf-graph-ram"
          />
        </div>
      </section>

      <section className="wavelyne-perf-section" aria-label={t('perf.detail.processes')}>
        <h3 className="wavelyne-perf-heading">{t('perf.detail.processes')}</h3>
        <table className="wavelyne-perf-processes" data-testid="perf-processes">
          <thead>
            <tr>
              <th scope="col">{t('perf.detail.process')}</th>
              <th scope="col">{t('perf.cpu')}</th>
              <th scope="col">{t('retro.ram')}</th>
            </tr>
          </thead>
          <tbody>
            {(reading?.processes ?? []).map((process) => (
              <tr key={process.pid} data-kind={process.kind}>
                <th scope="row">{processName(process)}</th>
                <td>{percent(locale, process.cpu)}</td>
                <td>{memory(locale, process.memory)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>

      <section className="wavelyne-perf-section" aria-label={t('perf.detail.heaviest')}>
        <h3 className="wavelyne-perf-heading">{t('perf.detail.heaviest')}</h3>
        <p className="wavelyne-perf-note">{t('perf.detail.timed')}</p>
        <div className="wavelyne-perf-heavy">
          <div>
            <h4 className="wavelyne-perf-subheading">{t('mixer.layout.tracks')}</h4>
            {timedList(heaviest?.tracks ?? [], 'perf-heavy-tracks')}
          </div>
          <div>
            <h4 className="wavelyne-perf-subheading">{t('patterns.devices')}</h4>
            {timedList(heaviest?.devices ?? [], 'perf-heavy-devices')}
          </div>
        </div>
      </section>

      <section className="wavelyne-perf-section" aria-label={t('perf.detail.machine')}>
        <h3 className="wavelyne-perf-heading">{t('perf.detail.machine')}</h3>
        <h4 className="wavelyne-perf-subheading">{t('perf.detail.threads')}</h4>
        <ul className="wavelyne-perf-threads" data-testid="perf-threads">
          {(reading?.threads ?? []).map((share, index) => (
            <li
              key={index}
              className="wavelyne-perf-thread"
              aria-label={t('perf.detail.thread', { n: index + 1, load: percent(locale, share) })}
            >
              <span
                className="wavelyne-perf-thread-fill"
                style={{ blockSize: `${Math.round(Math.min(1, Math.max(0, share)) * 100)}%` }}
              />
            </li>
          ))}
        </ul>
        <dl className="wavelyne-perf-table" data-testid="perf-memory">
          <Row
            name={t('perf.detail.memUsed')}
            value={reading === null ? '—' : gigabytes(locale, reading.memory.used, true)}
          />
          <Row
            name={t('perf.detail.memAvailable')}
            value={reading === null ? '—' : gigabytes(locale, reading.memory.available, true)}
          />
          <Row name={t('perf.detail.memCommitted')} value={committedText} testId="perf-committed" />
          <Row
            name={t('perf.detail.memInstalled')}
            value={total > 0 ? gigabytes(locale, total, true) : '—'}
          />
        </dl>
      </section>
    </div>,
    document.body,
  );
}
