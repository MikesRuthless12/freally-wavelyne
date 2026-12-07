/**
 * ⛔⛔ **THE PERFORMANCE METER IN THE TITLEBAR** — TASK-638 (the owner,
 * 2026-11-12, at M11's close: *"put a ram usage/cpu usage/out of total … to the
 * left of the toggles … like a more detailed one than Ableton has"*).
 *
 * ⛔ **The layout is the owner's, approved as drawn** (2026-11-12):
 *
 * ```text
 * 48 kHz · 256 │ Audio 3 % ▮▯▯▯ │ CPU 6 % / 31 % ▮▮▯▯ │ RAM 1.4 / 9.8 of 16 GB ▮▮▮▯ │ ▾
 * ```
 *
 * Fixed: the order, the separators, a four-segment bar after each figure, CPU
 * as Wavelyne's share / the machine's, RAM as Wavelyne's / the machine's used
 * *of* its total, and the ▾ at the end — Ableton Live's control bar, made more
 * detailed. The ▾ opens the detail ([`PerfDetail`]).
 *
 * ⚠ **On the bar's ground**, in the kit's type: tabular mono digits, labels in
 * the second ink. **Only the ▾ is pressable**, so a press anywhere else on the
 * meter still moves the window (`Titlebar.tsx`'s drag-region rule); each figure
 * carries its hint for the status bar and the tooltip.
 *
 * ⛔ **The figures shorten before anything wraps** — at 1280 px in German the
 * full line does not fit beside the menus, the turning mark and the panel row,
 * so it steps down ([`LEVELS`]) until the bar has room to spare, and steps back
 * up when the window grows.
 */

import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from 'react';
import { useTranslation } from 'react-i18next';

import { usePreferences } from '../../state/preferences';
import {
  audioShares,
  audioTone,
  gigabytes,
  millis,
  percent,
  segments,
  setDetail,
  usePerf,
  watchPerf,
  type Tone,
} from '../../state/perf';

import { Chevron } from '../kit/Dropdown';
import { PerfDetail } from './PerfDetail';
import { SPARE_PX, figuresOf, shorter, type Level } from './perfLine';

import '../../styles/perf.css';

/** The four-segment bar after a figure — and the audio thread's peak, as a tick. */
function Bar({
  share,
  tone = 'calm',
  tick,
}: {
  share: number | null;
  tone?: Tone;
  tick?: number | null;
}) {
  const lit = share === null ? 0 : segments(share);
  return (
    <span className="wavelyne-perf-bar" data-tone={tone} data-lit={lit} aria-hidden="true">
      {[0, 1, 2, 3].map((at) => (
        <span key={at} className="wavelyne-perf-seg" data-state={at < lit ? 'lit' : undefined} />
      ))}
      {tick !== undefined && tick !== null && tick > 0 && (
        <span
          className="wavelyne-perf-tick"
          style={{ insetInlineStart: `${Math.min(100, tick * 100).toFixed(1)}%` }}
        />
      )}
    </span>
  );
}

/** One figure: its label, its value and its bar, with its hint. */
function Figure({
  label,
  value,
  hint,
  testId,
  children,
  tone,
}: {
  label: string;
  value: string;
  hint: string;
  testId: string;
  children: ReactNode;
  tone?: Tone;
}) {
  return (
    <span
      className="wavelyne-perf-figure"
      data-testid={testId}
      data-hint={hint}
      data-tip={hint}
      data-tone={tone}
    >
      <span className="wavelyne-perf-label">{label}</span>
      <span className="wavelyne-perf-value">{value}</span>
      {children}
    </span>
  );
}

/** The meter's separator: the drawing's │. */
function Rule() {
  return <span className="wavelyne-perf-rule" aria-hidden="true" />;
}

/**
 * ⛔ **Shortens the line until the bar has room to spare** — see the module
 * header. ⚠ Measured from the titlebar's two spacers: while either still has
 * width, nothing in the bar is squeezed. A bar with no layout (a test, jsdom)
 * keeps the whole line.
 *
 * ⚠ `shown` is whether the meter is on the bar at all, and `content` and
 * `settings` what it draws: a new reading can lengthen a figure, and a figure
 * switched on adds one, so either is measured again.
 */
function useFit(
  meter: RefObject<HTMLDivElement | null>,
  language: string,
  shown: boolean,
  content: unknown,
  settings: unknown,
): Level {
  // ⚠ A round with the level, so a resize while the line is already whole
  // still renders — and so still measures — rather than being a no-op.
  const [fit, setFit] = useState<{ level: Level; round: number }>({ level: 'full', round: 0 });
  // ⚠ Back to the whole line when the window or the language changes, or the
  // meter comes back: the effect below shortens it again, before the page is
  // painted.
  useEffect(() => {
    const header = meter.current?.closest('header');
    if (!shown || header === null || header === undefined) return undefined;
    const widen = () => {
      setFit((was) => ({ level: 'full', round: was.round + 1 }));
    };
    window.addEventListener('resize', widen);
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(widen);
    observer?.observe(header);
    return () => {
      window.removeEventListener('resize', widen);
      observer?.disconnect();
    };
  }, [meter, shown]);
  useEffect(() => {
    setFit((was) => ({ level: 'full', round: was.round + 1 }));
  }, [language]);
  useLayoutEffect(() => {
    const header = meter.current?.closest('header');
    if (header === null || header === undefined || header.clientWidth === 0) return;
    const spare = [...header.querySelectorAll<HTMLElement>('[data-titlebar-spacer]')].reduce(
      (sum, spacer) => sum + spacer.offsetWidth,
      0,
    );
    const overflowing = header.scrollWidth > header.clientWidth;
    if ((spare < SPARE_PX || overflowing) && fit.level !== 'tight') {
      setFit((was) => ({ level: shorter(was.level), round: was.round }));
    }
  }, [meter, fit, shown, content, settings]);
  return fit.level;
}

/** ⚠ What a figure shows before the first reading — never a zero that reads as idle. */
const NONE = '—';

export function PerfMeter() {
  const { t, i18n } = useTranslation();
  const prefs = usePreferences((state) => state.perfMeter);
  const reading = usePerf((state) => state.reading);
  const open = usePerf((state) => state.detail);
  const meter = useRef<HTMLDivElement | null>(null);
  const toggle = useRef<HTMLButtonElement | null>(null);
  const locale = i18n.language;
  const level = useFit(meter, locale, prefs.show, reading, prefs);

  // ⛔ The asking is what keeps the backend reading: a hidden meter asks for
  // nothing.
  useEffect(() => (prefs.show ? watchPerf() : undefined), [prefs.show]);
  // ⛔ A meter taken off the bar with its detail open disarms the timing.
  useEffect(
    () => () => {
      if (usePerf.getState().detail) void setDetail(false);
    },
    [],
  );

  if (!prefs.show) return null;

  const shown = figuresOf(reading, prefs.reads, locale);
  const tone: Tone = shown.audio === null ? 'calm' : audioTone(shown.audio.share, shown.audio.late);
  const rateText = shown.rate === null ? NONE : t('status.sampleRate', { rate: shown.rate });
  const pct = (share: number | null) => (share === null ? NONE : percent(locale, share));
  const ms =
    reading?.audio?.load === null || reading?.audio?.load === undefined
      ? null
      : millis(locale, reading.audio.load.budgetUs);

  const rateHint =
    shown.rate === null
      ? t('perf.hints.idle')
      : shown.buffer === null || ms === null
        ? t('perf.hints.rateOnly', { rate: rateText })
        : t('perf.hints.rate', { rate: rateText, frames: shown.buffer, ms });
  const audioHint =
    shown.audio === null
      ? t('perf.hints.idle')
      : `${t('perf.hints.audio', {
          mean: percent(locale, audioShares(reading)?.mean ?? 0),
          peak: percent(locale, shown.audio.peak),
        })} ${t('perf.hints.late', { late: shown.audio.late })}`;
  const cpuHint = t('perf.hints.cpu', {
    app: pct(shown.cpuApp),
    machine: pct(shown.cpuMachine),
    threads: reading?.cpu.threads ?? NONE,
  });
  const gb = (bytes: number | null, unit = false) =>
    bytes === null ? NONE : gigabytes(locale, bytes, unit);
  const ramHint = t('perf.hints.ram', {
    app: gb(shown.ramApp, true),
    used: gb(shown.ramUsed),
    total: gb(shown.ramTotal, true),
  });

  const ramValue =
    shown.ramApp === null
      ? NONE
      : level === 'full'
        ? t('perf.ramOf', {
            app: gb(shown.ramApp),
            used: gb(shown.ramUsed),
            total: gb(shown.ramTotal, true),
          })
        : level === 'short'
          ? `${gb(shown.ramApp)} / ${gb(shown.ramUsed, true)}`
          : gb(shown.ramApp, true);
  const cpuValue =
    level === 'full' || level === 'short'
      ? `${pct(shown.cpuApp)} / ${pct(shown.cpuMachine)}`
      : pct(shown.cpuApp);

  return (
    <div
      ref={meter}
      className="wavelyne-perf"
      role="group"
      aria-label={t('perf.label')}
      data-testid="perf-meter"
      data-level={level}
    >
      {level !== 'tight' && (
        <>
          <span
            className="wavelyne-perf-figure"
            data-testid="perf-rate"
            data-hint={rateHint}
            data-tip={rateHint}
          >
            <span className="wavelyne-perf-value">
              {level === 'compact' || shown.buffer === null
                ? rateText
                : `${rateText} · ${shown.buffer}`}
            </span>
          </span>
          <Rule />
        </>
      )}
      {prefs.figures.audio && (
        <>
          <Figure
            label={t('settings.audio')}
            value={shown.audio === null ? NONE : percent(locale, shown.audio.share)}
            hint={audioHint}
            testId="perf-audio"
            tone={tone}
          >
            <Bar
              share={shown.audio?.share ?? null}
              tone={tone}
              tick={prefs.reads === 'mean' ? (shown.audio?.peak ?? null) : null}
            />
          </Figure>
          <Rule />
        </>
      )}
      {prefs.figures.cpu && (
        <>
          <Figure label={t('perf.cpu')} value={cpuValue} hint={cpuHint} testId="perf-cpu">
            <Bar share={shown.cpuMachine} />
          </Figure>
          <Rule />
        </>
      )}
      {prefs.figures.ram && (
        <>
          <Figure label={t('perf.ram')} value={ramValue} hint={ramHint} testId="perf-ram">
            <Bar share={shown.ramShare} />
          </Figure>
          <Rule />
        </>
      )}
      <button
        ref={toggle}
        type="button"
        className="wavelyne-perf-toggle"
        aria-label={t('perf.open')}
        aria-expanded={open}
        aria-haspopup="dialog"
        data-on={open ? 'true' : undefined}
        data-hint={t('perf.hints.open')}
        data-tip={t('perf.open')}
        data-testid="perf-open"
        onClick={() => {
          void setDetail(!open);
        }}
      >
        <Chevron />
      </button>
      {open && (
        <PerfDetail
          anchor={toggle}
          onClose={(returnFocus) => {
            void setDetail(false);
            if (returnFocus) toggle.current?.focus();
          }}
        />
      )}
    </div>
  );
}
