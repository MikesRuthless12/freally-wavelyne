/**
 * ⛔ **Take lanes, and the swipe that comps them** — TASK-059, FR-021.
 *
 * ⛔ **CHOOSING, NOT EDITING.** A swipe writes *"these bars play lane 3"*. No
 * audio moves, nothing is trimmed, nothing is copied — and one press of undo
 * takes back the decision rather than un-deleting a file.
 *
 * ⛔ **It works while the transport is rolling**, which the roadmap asks for
 * explicitly. Nothing here waits for playback to stop: a swipe is an ordinary
 * operation, the plan republishes, and the next chunk the worker fills reads the
 * new comp.
 *
 * ⛔ **ITS TIMELINE IS THE ARRANGEMENT'S, NOT THE EDITOR'S**, and that is
 * deliberate even though the panel sits in the editor region. Comping is
 * choosing between TAKES ON A TRACK — timeline clips — while the roll above it
 * shows the notes inside one clip. Two different things are being drawn, so two
 * axes is right; what would be wrong is the take lanes drifting away from the
 * arrangement's own ruler, which is what reading the editor's scroll would do.
 *
 * ⚠ **The conversion is `arrangement/layout`'s**, not written out inline
 * here. It was four copies of `(tick - scroll) * pixelsPerTick` and its inverse,
 * beside an exported function with exactly that signature.
 *
 * ⚠ **The lanes are derived from the clips this panel is holding**, not sent —
 * see `lanesOf`. Counting them on the backend meant walking every clip on the
 * track, and `two_hundred_tracks` measured that at 119 ms against a 16 ms frame.
 */

import { useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { edit as arrangementEdit, useArrangement } from '../../../state/arrangement';
import { tickToX, xToTick } from '../../arrangement/layout';
import { useMixer } from '../../../state/mixer';

import { spanBetween } from '../ticks';
import { ShadowTakes } from './ShadowTakes';
import { LANE_HEIGHT, chosenAt, clipsOn, lanesOf } from './layout';

export function CompLanes() {
  const { t } = useTranslation();
  const anchor = useRef<{ tick: number; lane: number } | null>(null);
  const [dragging, setDragging] = useState<{ lane: number; from: number; to: number } | null>(null);

  const clips = useArrangement((state) => state.clips);
  const view = useArrangement((state) => state.view);
  const scrollTicks = useArrangement((state) => state.scrollTicks);
  const pixelsPerTick = useArrangement((state) => state.pixelsPerTick);
  const selected = useMixer((state) => state.selected);

  const track = useMemo(
    () => view?.tracks.find((each) => each.id === selected),
    [view?.tracks, selected],
  );
  const lanes = useMemo(() => (track === undefined ? 0 : lanesOf(clips, track.id)), [clips, track]);

  if (view === undefined || track === undefined) {
    return (
      <div className="wavelyne-comp" data-testid="comp-lanes">
        <p className="wavelyne-region-empty" data-testid="comp-empty">
          {t('editor.compNoTrack')}
        </p>
      </div>
    );
  }

  /** Where a pointer is, in ticks. ⚠ The arrangement's own mapping. */
  const tickUnder = (event: React.PointerEvent<HTMLDivElement>): number => {
    const rect = event.currentTarget.getBoundingClientRect();
    return xToTick(event.clientX - rect.left, scrollTicks, pixelsPerTick);
  };

  return (
    <div className="wavelyne-comp" data-testid="comp-lanes">
      <div data-fluid-row className="wavelyne-roll-tools">
        <span className="wavelyne-roll-name" data-testid="comp-track">
          {track.name}
        </span>
        <span className="wavelyne-comp-hint">{t('hints.comp')}</span>
        <span className="wavelyne-region-fill" aria-hidden="true" />
      </div>

      {Array.from({ length: lanes }, (_, lane) => {
        const onLane = clipsOn(clips, track.id, lane);
        return (
          <div
            key={lane}
            className="wavelyne-comp-lane"
            style={{ height: `${LANE_HEIGHT}px` }}
            data-testid={`comp-lane-${lane}`}
            role="application"
            aria-label={t('editor.takeLane', { lane: lane + 1 })}
            onPointerDown={(event) => {
              if (event.button !== 0) return;
              event.currentTarget.setPointerCapture(event.pointerId);
              const tick = tickUnder(event);
              anchor.current = { tick, lane };
              setDragging({ lane, from: tick, to: tick });
            }}
            onPointerMove={(event) => {
              const held = anchor.current;
              if (held === null) return;
              setDragging({ lane: held.lane, from: held.tick, to: tickUnder(event) });
            }}
            onPointerUp={(event) => {
              const held = anchor.current;
              anchor.current = null;
              setDragging(null);
              if (held === null) return;
              const span = spanBetween(held.tick, tickUnder(event));
              // ⛔ **A click is not a swipe.** A press that did not travel chose
              // nothing, and writing a zero-length region would be a row in the
              // comp that can never be heard.
              if (span === undefined) return;
              void arrangementEdit({
                do: 'compSwipe',
                track: track.id,
                fromTick: span.fromTick,
                toTick: span.toTick,
                lane: held.lane,
              });
            }}
            onPointerCancel={() => {
              // ⛔ A cancelled swipe chooses nothing.
              anchor.current = null;
              setDragging(null);
            }}
          >
            <span className="wavelyne-comp-name">{t('editor.takeLane', { lane: lane + 1 })}</span>

            {onLane.map((clip) => {
              // ⛔ **Drawn as chosen or not**, from the SAME comp the planner
              // reads. A picture that decided for itself would be a picture of a
              // mix nobody is hearing — § 5.
              const heard = chosenAt(track.comp, clip.startTick) === lane;
              return (
                <span
                  key={clip.id}
                  className="wavelyne-comp-clip"
                  data-testid={`comp-clip-${clip.id}`}
                  data-chosen={heard ? 'true' : 'false'}
                  style={{
                    left: `${tickToX(clip.startTick, scrollTicks, pixelsPerTick)}px`,
                    width: `${clip.lengthTicks * pixelsPerTick}px`,
                  }}
                >
                  {clip.name}
                </span>
              );
            })}

            {dragging?.lane === lane && (
              <span
                className="wavelyne-comp-swipe"
                data-testid="comp-swipe"
                style={{
                  left: `${tickToX(Math.min(dragging.from, dragging.to), scrollTicks, pixelsPerTick)}px`,
                  width: `${Math.abs(dragging.to - dragging.from) * pixelsPerTick}px`,
                }}
              />
            )}
          </div>
        );
      })}

      {/* ⛔ **The takes nobody chose, and what they cost** — TASK-060. Wavelyne
          never throws one away; the honest way to bound that is to say the
          number. */}
      <ShadowTakes />
    </div>
  );
}
