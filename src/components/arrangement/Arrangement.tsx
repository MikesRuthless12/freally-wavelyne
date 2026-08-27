/**
 * The arrangement view — the surface a producer lives in.
 *
 * ```
 * ┌────────────┬──────────────────────────────────────────────┐
 * │  toolbar   │  snap · zoom · tool · length                 │
 * ├────────────┼──────────────────────────────────────────────┤
 * │  (corner)  │  Ruler — bars, markers, loop, end, playhead   │
 * ├────────────┼──────────────────────────────────────────────┤
 * │  Track     │                                              │
 * │  headers   │  Timeline canvas — grid, clips, playhead      │
 * │  (DOM)     │                                              │
 * └────────────┴──────────────────────────────────────────────┘
 * ```
 *
 * ⛔ **The headers scroll with the canvas and the canvas scrolls with the
 * ruler.** One scroll position, held in the store, rather than three elements
 * kept in step by three listeners — which is how a ruler ends up a few pixels
 * out from the clips it is measuring.
 *
 * ⚠ **The empty state is honest.** Outside Tauri there is no project, so it says
 * so rather than drawing an arrangement of nothing.
 */

import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import { SNAP_MODES, formatSeconds, type SnapMode } from '../../lib/bars';
import {
  MAX_PIXELS_PER_TICK,
  MIN_PIXELS_PER_TICK,
  SUBTICKS_PER_TICK,
  addMarker,
  dismissArrangementProblem,
  importAudio,
  refreshArrangement,
  reloadClips,
  setSnap,
  setTempo,
  setTool,
  setTrackParent,
  zoomAt,
} from '../../state/arrangement';
import { playheadNow, watchMeters } from '../../state/meters';
import { TOOLS, useArrangement, useMixer } from '../../state/seam';

import { rowsIn, rowsOf, totalHeight } from './layout';
import { Ruler } from './Ruler';
import { Timeline } from './Timeline';
import { TrackHeader } from './TrackHeader';

export function Arrangement() {
  const { t } = useTranslation();
  const view = useArrangement((state) => state.view);
  const scrollY = useArrangement((state) => state.scrollY);
  const snap = useArrangement((state) => state.snap);
  const tool = useArrangement((state) => state.tool);
  const zoom = useArrangement((state) => state.pixelsPerTick);
  const problem = useArrangement((state) => state.problem);
  // ⚠ The same selection the mixer's strips use. Two selections would be two
  // answers to "which track am I working on".
  const selected = useMixer((state) => state.selected);
  /**
   * ⚠ A ref, not state: a grouping drag fires `dragover` many times a second
   * over the same id, and nothing draws the value.
   */
  const draggingHeader = useRef<string | null>(null);

  useEffect(() => {
    void refreshArrangement().then(() => reloadClips(true));
  }, []);

  // ⛔ **The playhead comes from the meter snapshot**, so the poller has to be
  // running for the arrangement even when the mixer panel is hidden. It is
  // reference-counted, so both surfaces asking for it is one loop.
  useEffect(() => watchMeters(), []);

  if (view === undefined) {
    return (
      <p className="ronin-region-empty" data-testid="arrangement-empty">
        {t('arrangement.noProject')}
      </p>
    );
  }

  const rows = rowsOf(view.tracks);
  const visible = rowsIn(rows, scrollY, 4096);
  /**
   * Where the playhead is, in ticks — where an import or a marker lands.
   *
   * ⛔ **Read, not subscribed.** This is used by two `onClick` handlers and
   * nothing else, and `usePlayhead()` here re-rendered the whole arrangement
   * subtree at frame rate: `rowsOf` rebuilding two hundred `Row` objects twelve
   * thousand times a second, every visible `TrackHeader` re-rendered with fresh
   * closures, and both canvases re-registering their `requestAnimationFrame`
   * loops — for a number nothing was drawing. See `playheadNow`.
   *
   * ⚠ A function rather than a value: it is called when a button is pressed,
   * which is the only moment it is needed and the only moment it is right.
   */
  const atTick = (): number => {
    const now = playheadNow();
    return now === null ? 0 : now.position / SUBTICKS_PER_TICK;
  };
  const selectedIsAudio = view.tracks.find((track) => track.id === selected)?.kind === 'audio';

  return (
    <div className="ronin-arrangement" data-testid="arrangement">
      <div data-fluid-row className="ronin-arr-toolbar">
        <label className="ronin-arr-field">
          <span className="ronin-strip-input-label">{t('arrangement.snap')}</span>
          <select
            value={snap}
            aria-label={t('arrangement.snap')}
            data-hint={t('hints.snap')}
            data-testid="arrangement-snap"
            onChange={(event) => {
              setSnap(event.target.value as SnapMode);
            }}
          >
            {SNAP_MODES.map((mode) => (
              <option key={mode} value={mode}>
                {t(`snap.${mode}`)}
              </option>
            ))}
          </select>
        </label>

        <div className="ronin-arr-tools" role="group" aria-label={t('arrangement.tool')}>
          {TOOLS.map((option) => (
            <button
              key={option}
              type="button"
              className="ronin-strip-button"
              data-role="tool"
              aria-pressed={tool === option}
              aria-label={t(`tool.${option}`)}
              title={t(`tool.${option}`)}
              data-hint={t('hints.tool')}
              data-testid={`arrangement-tool-${option}`}
              onClick={() => {
                setTool(option);
              }}
            >
              {option === 'pointer' ? '⌖' : option === 'blade' ? '⁄' : '✎'}
            </button>
          ))}
        </div>

        <div className="ronin-arr-zoom" role="group" aria-label={t('arrangement.zoom')}>
          <button
            type="button"
            className="ronin-strip-button"
            aria-label={t('arrangement.zoomOut')}
            data-hint={t('hints.zoom')}
            data-testid="arrangement-zoom-out"
            disabled={zoom <= MIN_PIXELS_PER_TICK}
            onClick={() => {
              zoomAt(1 / 1.4, 0);
            }}
          >
            −
          </button>
          <button
            type="button"
            className="ronin-strip-button"
            aria-label={t('arrangement.zoomIn')}
            data-hint={t('hints.zoom')}
            data-testid="arrangement-zoom-in"
            disabled={zoom >= MAX_PIXELS_PER_TICK}
            onClick={() => {
              zoomAt(1.4, 0);
            }}
          >
            +
          </button>
        </div>

        {/* ⛔ **Tempo and metre live on the timeline, not in a dialog.** § 6:
            everything is in ticks and seconds are derived, so this is the one
            number that decides what a bar is worth. */}
        <label className="ronin-arr-field">
          <span className="ronin-strip-input-label">{t('arrangement.tempo')}</span>
          <input
            type="number"
            className="ronin-arr-number"
            min={5}
            max={999}
            step={0.1}
            value={Math.round((view.tempoMap[0]?.bpm ?? 120) * 10) / 10}
            aria-label={t('arrangement.tempo')}
            data-hint={t('hints.tempo')}
            data-testid="arrangement-tempo"
            onChange={(event) => {
              const bpm = Number(event.target.value);
              // ⚠ Refused rather than clamped: the model owns the range, and a
              // clamp here would move a producer's number without saying so.
              if (Number.isFinite(bpm)) void setTempo(bpm);
            }}
          />
        </label>

        <button
          type="button"
          className="ronin-strip-button"
          aria-label={t('arrangement.addMarker')}
          title={t('arrangement.addMarker')}
          data-hint={t('hints.marker')}
          data-testid="arrangement-add-marker"
          onClick={() => {
            void addMarker(
              atTick(),
              t('arrangement.markerName', { number: view.markers.length + 1 }),
            );
          }}
        >
          ⚑
        </button>

        {/* ⛔ **TASK-049's other half is the File Explorer panel**, which does
            not exist yet. Until it does, this is what makes importing reachable
            rather than built-and-unusable — and a picker's result is
            trustworthy for exactly the reason a drop's is: a page can hand a
            command any string, but it cannot pick a file for somebody. */}
        <button
          type="button"
          className="ronin-strip-button"
          aria-label={t('arrangement.importAudio')}
          title={t('arrangement.importAudio')}
          data-hint={t('hints.import')}
          disabled={!selectedIsAudio}
          data-testid="arrangement-import"
          onClick={() => {
            if (selected !== null) void importAudio(selected, atTick());
          }}
        >
          ⇱
        </button>

        {/* ⛔ **How long the project is, and what the ceiling is.** TASK-045A
            wants the limit said out loud rather than discovered at a refused
            drop. */}
        <span className="ronin-arr-length" data-testid="arrangement-length">
          {t('arrangement.length', {
            length: formatSeconds(view.lengthSeconds),
            limit: view.maxLengthMinutes,
          })}
        </span>

        <span className="ronin-region-fill" aria-hidden="true" />
      </div>

      {problem !== undefined && (
        <p className="ronin-arr-problem" role="status" data-testid="arrangement-problem">
          {problem}
          <button
            type="button"
            className="ronin-strip-button"
            aria-label={t('project.dismiss')}
            onClick={dismissArrangementProblem}
          >
            ✕
          </button>
        </p>
      )}

      <div className="ronin-arr-grid">
        <div className="ronin-arr-corner" aria-hidden="true" />
        <Ruler />

        <div className="ronin-arr-headers" data-testid="arrangement-headers">
          {/* ⚠ Virtualised: only the rows on screen exist as elements, and they
              are offset by the scroll rather than scrolled natively — one
              scroll position for the whole surface. */}
          <div
            className="ronin-arr-headers-inner"
            style={{ height: `${totalHeight(rows)}px`, transform: `translateY(${-scrollY}px)` }}
          >
            {visible.map((row) => (
              <div
                key={row.track.id}
                style={{ position: 'absolute', top: `${row.top}px`, insetInline: 0 }}
              >
                <TrackHeader
                  track={row.track}
                  onDragStart={(id) => {
                    draggingHeader.current = id;
                  }}
                  onDropOn={(id) => {
                    const dragged = draggingHeader.current;
                    draggingHeader.current = null;
                    if (dragged === null || dragged === id) return;
                    const target = view.tracks.find((entry) => entry.id === id);
                    // ⛔ Onto a group folds it in; onto anything else takes it
                    // out. ⚠ A fold that would make a track its own ancestor is
                    // refused by the model with a sentence, not by a silent
                    // no-op here.
                    void setTrackParent(dragged, target?.kind === 'group' ? id : null);
                  }}
                />
              </div>
            ))}
          </div>
        </div>

        <Timeline />
      </div>
    </div>
  );
}
