/**
 * ⛔⛔ **A ROW'S HEAD, ON ONE LINE** — TASK-398C (owner, 2026-10-31, over FL
 * Studio's Channel Rack: each row *"its on/off light, its pan and volume
 * knobs, the mixer track it plays into, and its name"*, with its mute/solo).
 *
 * # ⛔⛔ ONE TRUTH: THE ROW'S KNOBS ARE ITS TRACK'S STRIP
 *
 * ▶ Owner, 2026-11-02: *the row's pan and volume knobs ARE the track's own
 * mixer pan and fader — turning the row's knob moves the mixer strip, and the
 * mixer moves the knob*. A row IS a track (`wavelyne_project::pattern`), so a
 * second pan and level on the row would be two answers to how loud the Kick
 * is. ⚠ So every control here reads the mixer's strip (`useMixer`) and writes
 * through the mixer's own gestures (`setPan`, `setGain`, `setMute`,
 * `pressSolo`) — one door, one undo history, the same `sendLatest` for a drag.
 *
 * - **The light** is the track's mute, read the other way round: lit while it
 *   plays (the hardware set's power key, its LED its whole face).
 * - **Where it plays into** is the group (bus) the track feeds, or the master —
 *   Wavelyne's routing is the track's group, `setTrackParent`, the same move
 *   as dragging it into a group in the arrangement.
 * - **The name** selects the row: the graph under it shows its steps' values
 *   (a toggle in the fleet's look). ⚠ Not a field: renaming is the track
 *   header's and the mixer's, as before.
 * - **S** is the track's solo, the track header's key: a click solos it
 *   alone; Ctrl-click adds it to the solos, or takes it out, and leaves the
 *   others as they are (`mixer::solo_gesture`).
 *
 * ⛔ Similar, never the same (THE MERGE, rule 1): FL's channel controls, in
 * the Freally hardware set (`HardToggle`, the rendered `Knob`), never FL's art.
 */

import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { useShallow } from 'zustand/react/shallow';

import type { PatternRackPattern } from '../../bindings/PatternRackPattern';
import type { PatternRackRow } from '../../bindings/PatternRackRow';
import type { PatternRackSteps } from '../../bindings/PatternRackSteps';
import { setTrackParent } from '../../state/arrangement';
import {
  MAX_FADER_DB,
  MIN_FADER_DB,
  pressSolo,
  setGain,
  setMute,
  setPan,
  useMixer,
} from '../../state/mixer';
import { foldKey, showVelocities, usePatternRack } from '../../state/patternrack';
import { Knob } from '../controls/Knob';
import { rackVoices } from '../editors/drumgrid/layout';
import { HardToggle } from '../hardware/HardButton';
import { PAN_TYPED, formatGain, formatPan } from '../mixer/pan';

import { melodyOf, rowCells, type RouteGroup } from './rackLayout';

/** ⚠ The knob's size: the hardware set's floor (`controls.css`: 28 px). */
const KNOB_PX = 28;

/**
 * ⛔ The sound a row's graph opens on: a melodic row's note, a kit's top sound
 * — or none, when the row draws no steps to graph (an audio row, a melody, a
 * kit folded shut), so its name is not a toggle that would open nothing.
 */
function firstSound(
  steps: PatternRackSteps | null,
  stepTicks: number,
  count: number,
  ppq: number,
  folded: boolean,
): number | null {
  if (steps === null || (steps.drumKit && folded)) return null;
  if (!steps.drumKit) {
    return melodyOf(steps, stepTicks, rowCells(steps, stepTicks, count, ppq)) ? null : steps.note;
  }
  return rackVoices(steps.notes, steps.lanes, steps.machine, steps.plays)[0]?.pitch ?? null;
}

export function RackRowHead({
  row,
  pattern,
  ppq,
  groups,
}: {
  readonly row: PatternRackRow;
  readonly pattern: PatternRackPattern;
  readonly ppq: number;
  /** ⛔ The groups this track may play into — worked out once for every row (`Rows`). */
  readonly groups: readonly RouteGroup[];
}) {
  const { t } = useTranslation();
  // ⛔⛔ **Its own strip's five values through `useShallow`, never the strips**
  // (M4's `/simplify`): the strips are a new array on every fader frame anywhere,
  // and every row head re-rendered with it — its own knobs' frames included.
  const strip = useMixer(
    useShallow((store) => {
      const one = store.strips.find((each) => each.trackId === row.track);
      return one === undefined
        ? undefined
        : {
            mute: one.mute,
            solo: one.solo,
            pan: one.pan,
            gainDb: one.gainDb,
            parentId: one.parentId,
          };
    }),
  );
  const graphed = usePatternRack((store) => store.velocityOf?.track === row.track);
  const folded = usePatternRack((store) => store.folded.includes(foldKey(pattern.id, row.track)));
  const sound = useMemo(
    () => firstSound(row.steps, pattern.stepTicks, pattern.steps, ppq, folded),
    [row.steps, pattern.stepTicks, pattern.steps, ppq, folded],
  );
  const name = row.name;
  const track = row.track;

  return (
    <div
      className="wavelyne-pattern-head"
      data-testid={`rack-head-${track}`}
      // ⛔ A double-click on a knob (back to its default), the light or S is
      // theirs — never the row's, which opens the editor. ⚠ The name's is the
      // row's: it opens the row, as a double-click on the row does.
      onDoubleClick={(event) => {
        const target = event.target;
        if (!(target instanceof Element && target.closest('.wavelyne-pattern-row-name')))
          event.stopPropagation();
      }}
    >
      {strip !== undefined && (
        <>
          <HardToggle
            on={!strip.mute}
            label={t('patterns.rowOn', { name })}
            title={t('patterns.rowOn', { name })}
            data-testid={`rack-on-${track}`}
            onClick={() => {
              void setMute(track, !strip.mute);
            }}
          />
          <span className="wavelyne-pattern-knob">
            <Knob
              label={t('mixer.pan', { channel: name })}
              value={strip.pan}
              min={-1}
              max={1}
              defaultValue={0}
              detent={0}
              step={0.01}
              format={formatPan}
              typed={PAN_TYPED}
              size={KNOB_PX}
              testId={`rack-pan-${track}`}
              onChange={(value) => {
                void setPan(track, value);
              }}
            />
          </span>
          <span className="wavelyne-pattern-knob">
            <Knob
              label={t('mixer.gain', { channel: name })}
              value={strip.gainDb}
              min={MIN_FADER_DB}
              max={MAX_FADER_DB}
              defaultValue={0}
              detent={0}
              step={0.1}
              format={formatGain}
              size={KNOB_PX}
              testId={`rack-volume-${track}`}
              onChange={(value) => {
                void setGain(track, value);
              }}
            />
          </span>
          <select
            className="wavelyne-drums-choke wavelyne-pattern-route"
            aria-label={t('patterns.route', { name })}
            title={t('patterns.route', { name })}
            data-testid={`rack-route-${track}`}
            value={strip.parentId ?? ''}
            onChange={(event) => {
              const to = event.target.value;
              void setTrackParent(track, to === '' ? null : to);
            }}
          >
            <option value="">{t('export.write.master')}</option>
            {groups.map((group) => (
              <option key={group.trackId} value={group.trackId}>
                {group.name}
              </option>
            ))}
          </select>
        </>
      )}

      {sound === null ? (
        <span className="wavelyne-pattern-row-name" data-testid={`rack-row-name-${track}`}>
          {name}
        </span>
      ) : (
        <button
          type="button"
          className="wavelyne-pattern-row-name"
          data-testid={`rack-row-name-${track}`}
          aria-pressed={graphed}
          aria-label={t('patterns.rowGraph', { name })}
          title={t('patterns.rowGraph', { name })}
          onClick={() => {
            showVelocities(graphed ? null : { track, pitch: sound });
          }}
        >
          {name}
        </button>
      )}

      {strip !== undefined && (
        <HardToggle
          on={strip.solo}
          label={t('mixer.solo', { channel: name })}
          title={t('mixer.solo', { channel: name })}
          data-testid={`rack-solo-${track}`}
          onClick={(event) => {
            void pressSolo(track, event.ctrlKey || event.metaKey);
          }}
        >
          S
        </HardToggle>
      )}
    </div>
  );
}
