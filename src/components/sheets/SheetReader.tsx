/**
 * ⛔⛔ **THE READER** — Phase M4, TASK-394 (PRD FR-108; Handscore's `SheetReader/SheetReader.tsx`,
 * its TASK-378).
 *
 * A sheet opened from the tray, the desk or a key (1–9) lies **full width inside the Sheets
 * panel**, its pages one under another so its notes can be read; Esc, its back key, or its chip
 * again goes back to the desk. ⛔ **Read only**: a sheet is a view of its track (owner, 2026-11-02);
 * the notes are edited in the piano roll and the sheet follows.
 *
 * - ⛔ **The highlight is always the sounding note**: every frame, the ids sounding at the
 *   playhead's tick (`sounding.ts`, the stage's rule over the mixer's own `audible`) lit by the
 *   engraver's own highlighter (`SheetView.draw`), on Wavelyne's one clock (`scoreClock`, fed
 *   while the panel watches the sheets: `sheets/data.ts`' `watchSheets`). ⚠ **And only when
 *   something moved** (EFF#3): the same tick, the same ear and the same pages draw nothing; the
 *   mixer's ear is read by track once per change of its strips, never per line per frame.
 * - ⛔ **Pages turn by themselves while the song plays**: the reader scrolls to keep the line
 *   being played in view, the next one below it — onto the next page when the playhead gets
 *   there — gliding, or cut under reduced motion. *Page n of N* says where it is.
 * - ⛔ **The section navigator**: the sheet's rehearsal marks (`Engraved.columns`' `mark`), ONE
 *   icon that opens their menu (THE LAYOUT PASS, TASK-437I: never a row of keys); one chosen moves
 *   the playhead to its section, every sheet turning with it, and the section the playhead is in
 *   is said beside it, in the reader's readout.
 * - Each page is painted at the reader's own width in device pixels from the sheet's one
 *   engraving (`SheetView.pinned`, never engraved twice); only the pages near the playhead and
 *   those in view are painted (a page this wide is megabytes).
 * - ⚠ **What it shows is on the element** (`data-lit`, `data-page`, `data-tick`) — for the tests
 *   and the app leg, which read the window's DOM — written only when it changes, never a render.
 */

import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ChannelStrip } from '../../bindings/ChannelStrip';
import { lastAtOrBefore } from '../../lib/sorted';
import { PAGE_H, PAGE_W } from '../../sheets/page';
import type { SheetView } from '../../sheets/highlight';
import type { MeasureBox } from '../../sheets/engrave';
import { measureNear } from '../../sheets/measures';
import { scoreClock } from '../../score/state/transport';
import { locateTick } from '../../state/arrangement';
import { useReducedMotion } from '../../state/motion';
import { useMixer } from '../../state/seam';
import { IconButton } from '../kit/IconButton';
import { IconMenu } from '../kit/IconMenu';
import { VRule } from '../kit/Panel';
import type { Engraving } from './engraving';
import { pageEnds, playedOn, standAt, type TaggedNote } from './sounding';
import { readHeard, SILENT, startedSince, type Heard } from '../../lib/notesBridge';
import { cancelFrame, requestFrame } from '../../lib/frameClock';

/** The share of the reader's height above the line being played, once it has scrolled to it. */
const LINE_AT = 0.2;
/** Below this share of the reader's height, the line being played scrolls up (the next in view). */
const SCROLL_PAST = 0.75;
/**
 * The most of the reader's height one line (a system) may take: a full score's is narrowed to fit,
 * with room for the stems, beams and ledger lines past its staff lines.
 */
const LINE_FITS = 0.7;
/** How long the reader waits for a resize to settle before painting again (ms). */
const RESIZE_MS = 150;

/** The moment the pages were last lit at. */
interface Moment {
  tick: number;
  sounding: Set<number>;
  now: number;
}

/** A section the navigator goes to: its mark, its first bar (from 1) and its tick. */
interface Section {
  mark: string;
  bar: number;
  tick: number;
}

/** ⛔ The sheet's rehearsal marks, in order: the navigator's sections. */
function sectionsOfSheet(view: SheetView): Section[] {
  return view.engraved.columns.flatMap((column) =>
    column.mark === undefined
      ? []
      : [{ mark: column.mark, bar: column.bar + 1, tick: column.start }],
  );
}

/** Whether the mixer hears each track — Rust's own answer (`audible`) — by the track's id. */
type Ear = ReadonlyMap<string, boolean>;

/**
 * The mixer's ear from its `strips` (a track's first strip answers for it) — ⚠ `was` itself when
 * nothing it hears changed: a fader's move is a new strip list, and no news to the pages.
 */
function earOf(strips: readonly ChannelStrip[], was: Ear): Ear {
  const next = new Map<string, boolean>();
  for (const strip of strips)
    if (strip.trackId !== null && !next.has(strip.trackId)) next.set(strip.trackId, strip.audible);
  if (next.size !== was.size) return next;
  for (const [track, audible] of next) if (was.get(track) !== audible) return next;
  return was;
}

/** Whether `a` and `b` hold the same ids. */
function sameIds(a: ReadonlySet<number>, b: ReadonlySet<number>): boolean {
  if (a.size !== b.size) return false;
  for (const id of a) if (!b.has(id)) return false;
  return true;
}

/**
 * ⛔ **Back to every sheet** (Esc too): an icon (THE LAYOUT PASS), its name its tooltip. ⚠ Its
 * arrow turned round right to left, the way the reading came from (`data-mirror`).
 */
export function ReaderBack({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <IconButton
      glyph="back"
      label={t('reader.back')}
      data-mirror="rtl"
      testId="sheets-reader-back"
      onClick={onClose}
    />
  );
}

export function SheetReader({
  engraving,
  name,
  detail,
  onClose,
}: {
  engraving: Engraving;
  /** The sheet's name. */
  name: string;
  /** A line under it (a lead sheet's chords: whose). */
  detail?: string | undefined;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const reduceMotion = useReducedMotion();
  const desk = engraving.view;
  const pages = desk.engraved.pages;
  const sections = useMemo(() => sectionsOfSheet(desk), [desk]);
  const region = useRef<HTMLElement>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const slots = useRef<(HTMLDivElement | null)[]>([]);
  const views = useRef(new Map<number, SheetView>());
  /** A page's width in CSS pixels, and in device pixels: the pages are painted at it. */
  const [css, setCss] = useState(0);
  const [width, setWidth] = useState(0);
  /** The page the playhead is on, and the pages in view. */
  const [current, setCurrent] = useState(0);
  const [visible, setVisible] = useState<ReadonlySet<number>>(() => new Set([0]));
  const [section, setSection] = useState<number | null>(null);
  const moment = useRef<Moment | null>(null);
  /** ⚠ A page painted or let go since the last frame: what is lit is said again. */
  const repainted = useRef(true);
  /** The line being played: its page, and its top and bottom staff lines (page units). */
  const line = useRef<{ page: number; top: number; bottom: number } | null>(null);

  // ⛔ Opened, the reader has the focus: Esc answers there (`data-shortcut-scope`), and a screen
  // reader is told where it is.
  useEffect(() => {
    region.current?.focus({ preventScroll: true });
  }, [desk]);

  // A page's width: the panel's, unless its tallest line would then be taller than the reader
  // allows — then as wide as lets that line fit. Painted again once a resize settles.
  useEffect(() => {
    const element = scroller.current;
    if (element === null) return;
    const tallest = Math.max(1, ...desk.engraved.measures.map((m) => m.bottom - m.top));
    let timer = 0;
    const measure = () => {
      const style = getComputedStyle(element);
      const room =
        element.clientWidth -
        (parseFloat(style.paddingLeft) || 0) -
        (parseFloat(style.paddingRight) || 0);
      const fits = (element.clientHeight * LINE_FITS * PAGE_W) / tallest;
      const next = Math.max(0, Math.floor(Math.min(room, fits)));
      setCss(next);
      setWidth(Math.round(next * (window.devicePixelRatio || 1)));
    };
    measure();
    const observer = new ResizeObserver(() => {
      window.clearTimeout(timer);
      timer = window.setTimeout(measure, RESIZE_MS);
    });
    observer.observe(element);
    return () => {
      observer.disconnect();
      window.clearTimeout(timer);
    };
  }, [desk]);

  // Which pages are in view. ⚠ An engine with no observer paints them all as they are wanted.
  useEffect(() => {
    const root = scroller.current;
    if (root === null || pages === 0 || typeof IntersectionObserver === 'undefined') return;
    const observer = new IntersectionObserver(
      (entries) => {
        setVisible((was) => {
          const next = new Set(was);
          for (const entry of entries) {
            const page = Number((entry.target as HTMLElement).dataset.page);
            if (entry.isIntersecting) next.add(page);
            else next.delete(page);
          }
          return next;
        });
      },
      { root, rootMargin: '200px 0px' },
    );
    for (const slot of slots.current.slice(0, pages)) if (slot) observer.observe(slot);
    return () => {
      observer.disconnect();
    };
  }, [pages]);

  // The pages painted: the playhead's, the next — the first again after the last, where the song
  // loops — and those in view, each its own canvas.
  useEffect(() => {
    if (width <= 0) return;
    const wanted = new Set(
      [current, (current + 1) % Math.max(1, pages), ...visible].filter((p) => p >= 0 && p < pages),
    );
    for (const [page, view] of views.current) {
      if (!wanted.has(page)) {
        view.live.remove();
        views.current.delete(page);
        repainted.current = true;
      }
    }
    for (const page of wanted) {
      let view = views.current.get(page);
      if (view === undefined) {
        view = desk.pinned(page, width);
        // ⛔ Step 4: no playhead line — the reader follows the notes played, underlined.
        view.paintsPlayhead(false);
        view.live.classList.add('wavelyne-sheets-reader-canvas');
        views.current.set(page, view);
        repainted.current = true;
        // Painted at once with the last moment, the song playing or not.
        const at = moment.current;
        if (at !== null) view.draw(at.tick, at.sounding, at.now);
      }
      const slot = slots.current[page];
      if (slot && view.live.parentElement !== slot) slot.replaceChildren(view.live);
    }
  }, [desk, width, current, visible, pages]);

  // A new width, or a new engraving, paints every page again.
  useEffect(() => {
    const kept = views.current;
    return () => {
      for (const view of kept.values()) view.live.remove();
      kept.clear();
    };
  }, [desk, width]);

  // ⛔⛔ Lit from the one clock whenever something moved, and turned to the line being played.
  useEffect(() => {
    let frame = 0;
    /** What the element last said: written again only when it changes. */
    const said = { tick: '', lit: '', section: -2 };
    // ⛔ The mixer's ear, read by track once per change of its strips — never per line per frame.
    let ear = earOf(useMixer.getState().strips, new Map());
    const deaf = useMixer.subscribe((state, before) => {
      if (state.strips !== before.strips) ear = earOf(state.strips, ear);
    });
    const heard = (trackId: string) => ear.get(trackId) ?? true;
    // ⛔⛔ **STEP 4: WHAT THE ENGINE IS PLAYING, READ WHILE IT PLAYS** (the owner's "Follow the
    // played notes", 2026-12-06; Avid US 7,790,975 B2). The reader holds no tempo and no clock:
    // it asks the engine which notes of the song it is playing (`notesBridge.ts`), underlines
    // those, and stands at the score position of the last one — the next page once that note is
    // its page's last.
    let heardNow: Heard = SILENT;
    let heardBefore: Heard = SILENT;
    let reading = 0;
    let asking = false;
    const ask = () => {
      if (asking) return;
      asking = true;
      void readHeard().then((heard) => {
        asking = false;
        if (heard === null) return;
        // ⚠ The first reading of a run is where the counts stand: nothing in it is news.
        heardBefore = heardNow === SILENT ? heard : heardNow;
        heardNow = heard;
        reading += 1;
      });
    };
    const ends = pageEnds(engraving.tagged, desk.engraved);
    /** The last note of this sheet the engine started: what the reader stands at. */
    let last: TaggedNote | null = null;
    /** What the pages were last lit from: the same reading and the same ear draw nothing new. */
    let drawnAt = -1;
    let drawnFor: Ear | null = null;
    /** The measure being read, kept while the reader stands inside it. */
    let measure: MeasureBox | undefined;
    const step = () => {
      frame = requestFrame(step);
      const now = performance.now();
      if (scoreClock.running) ask();
      else if (heardNow !== SILENT) {
        // Stopped: nothing sounds; the reader stays where the last note left it.
        heardNow = SILENT;
        heardBefore = SILENT;
        reading += 1;
      }
      const pages = repainted.current;
      if (reading === drawnAt && ear === drawnFor && !pages) return;
      drawnAt = reading;
      drawnFor = ear;
      repainted.current = false;
      const played = playedOn(
        engraving.tagged,
        heardNow.playing,
        startedSince(heardBefore, heardNow),
        last,
        heard,
      );
      last = played.last;
      const tick = standAt(desk.engraved, ends, last);
      // ⚠ The same notes sounding keep the same set: nothing below reads them as news.
      const before = moment.current?.sounding;
      const found = played.sounding;
      const sounding = before !== undefined && sameIds(before, found) ? before : found;
      moment.current = { tick, sounding, now };
      for (const view of views.current.values()) view.draw(tick, sounding, now);
      const element = region.current;
      if (element !== null) {
        const at = String(Math.round(tick));
        if (at !== said.tick) {
          element.dataset.tick = at;
          said.tick = at;
        }
        // What is lit changes only with what sounds, or with the pages painted.
        if (sounding !== before || pages || element.dataset.lit === undefined) {
          const lit = [
            ...new Set([...views.current.values()].flatMap((view) => view.highlighted())),
          ]
            .sort((a, b) => a - b)
            .join(',');
          if (lit !== said.lit || element.dataset.lit === undefined) element.dataset.lit = lit;
          said.lit = lit;
        }
      }
      // The section the playhead is in: the navigator's mark, set only as it changes.
      const inside = lastAtOrBefore(sections, tick, (each) => each.tick);
      if (inside !== said.section) {
        said.section = inside;
        setSection(inside < 0 ? null : inside);
      }
      if (measure === undefined || tick < measure.start || tick >= measure.end)
        measure = measureNear(desk.engraved, tick);
      if (measure === undefined) return;
      const was = line.current;
      if (was && was.page === measure.page && was.top === measure.top) return;
      line.current = { page: measure.page, top: measure.top, bottom: measure.bottom };
      setCurrent(measure.page);
      const scrolled = scroller.current;
      const slot = slots.current[measure.page];
      if (!scrolled || !slot) return;
      // Scrolled only when the line has gone out of view, or so far down the next would not show:
      // so a page's first lines leave its title in view.
      const scale = slot.clientWidth / PAGE_W || 0;
      const top = slot.offsetTop + measure.top * scale;
      const bottom = slot.offsetTop + measure.bottom * scale;
      const h = scrolled.clientHeight;
      const from = scrolled.scrollTop;
      if (top >= from && bottom <= from + h * SCROLL_PAST) return;
      const above = Math.min(h * LINE_AT, Math.max(8, h - (bottom - top) - 8));
      scrolled.scrollTo({
        top: Math.max(0, top - above),
        behavior: reduceMotion ? 'instant' : 'smooth',
      });
    };
    frame = requestFrame(step);
    return () => {
      cancelFrame(frame);
      deaf();
    };
  }, [engraving, desk, sections, reduceMotion]);

  return (
    <section
      ref={region}
      className="wavelyne-sheets-reader"
      aria-label={name}
      tabIndex={-1}
      data-testid="sheets-reader"
      data-page={current}
    >
      <div className="wavelyne-sheets-reader-bar" data-fluid-row>
        <ReaderBack onClose={onClose} />
        <h3 className="wavelyne-sheets-reader-name">{name}</h3>
        {detail !== undefined && <span className="wavelyne-sheets-reader-detail">{detail}</span>}
        <span className="wavelyne-region-fill" aria-hidden="true" />
        {sections.length > 0 && (
          <>
            <nav className="wavelyne-sheets-sections" aria-label={t('reader.sections')}>
              <IconMenu
                glyph="marker"
                label={t('score:tray.section')}
                testId="sheets-section"
                items={sections.map((each, i) => ({
                  id: String(i),
                  label: each.mark,
                  // ⚠ Where it begins, beside its name: what the old key's tooltip said.
                  shortcut: t('score:transport.bar', { n: each.bar }),
                  onSelect: () => {
                    // ⛔ The playhead goes there — every sheet, the stage and the arrangement
                    // with it — and the reader draws it at once.
                    scoreClock.jumpTo(each.tick, performance.now());
                    setSection(i);
                    void locateTick(each.tick);
                  },
                }))}
              />
            </nav>
            <VRule />
          </>
        )}
        {/* ⛔ The reader's readout: the page it is on, and the section the playhead is in. */}
        <span className="wavelyne-sheets-reader-readout">
          <span role="status" data-testid="sheets-reader-page">
            {t('reader.page', { n: current + 1, total: pages })}
          </span>
          {section !== null && sections[section] !== undefined && (
            <span
              className="wavelyne-sheets-reader-section"
              aria-current="location"
              data-testid="sheets-section-now"
            >
              {sections[section].mark}
            </span>
          )}
        </span>
      </div>
      <div ref={scroller} className="wavelyne-sheets-reader-pages">
        {Array.from({ length: pages }, (_, page) => (
          <div
            key={page}
            ref={(element) => {
              slots.current[page] = element;
            }}
            className="wavelyne-sheets-reader-page"
            style={{ width: css > 0 ? `${css}px` : '100%', aspectRatio: `${PAGE_W} / ${PAGE_H}` }}
            data-page={page}
            data-testid={`sheets-reader-page-${page}`}
          />
        ))}
      </div>
    </section>
  );
}
