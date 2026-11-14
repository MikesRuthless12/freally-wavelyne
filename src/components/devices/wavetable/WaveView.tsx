/**
 * ⛔⛔ **AN OSCILLATOR'S TABLE, IN THREE DIMENSIONS AND IN TWO** — TASK-674 (*"the 3-D wavetable
 * view drawn our way"*). The geometry is `waveview.ts`'; this draws it in a recessed display
 * window, in the display's own inks.
 *
 * - **The stack**: every drawn frame a ridge stepped back up to the left; the frame the
 *   oscillator reads LIT (the newest voice's position, modulation included, while one sounds;
 *   else where its *Position* knob sits), and both marked on the depth rail — the knob's as a
 *   hollow ring, the voice's as a solid dot, so the two are told apart by shape.
 * - **The frame**: the table where it reads, between its two frames, on its zero line.
 *
 * ⛔ A table that has not arrived — or *From File* with no file — draws nothing but a line saying
 * so; never a resting shape. ⚠ Dragged up or down, the view moves the *Position* control
 * through the face's one door (`onPosition`), as its knob does; the knob is the keyboard's way.
 */

import { useCallback, useEffect, useMemo, useRef, useState, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';

import type { TableView } from '../../../bindings/TableView';
import { callBackend } from '../../../lib/backend';
import { whenOpenPanelFollows } from '../openPanel';
import {
  FRAME_HEIGHT,
  FRAME_WIDTH,
  STACK_HEIGHT,
  STACK_WIDTH,
  frameAt,
  frameLine,
  frameNumber,
  nearestShown,
  rail,
  railAt,
  ridges,
} from './waveview';

/** How many frames the stack draws at most, and the points each. */
const STACK_FRAMES = 48;
const STACK_POINTS = 128;
/** The 2-D view's points. */
const FRAME_POINTS = 512;

/**
 * ⛔ **An oscillator's table, read again whenever what it is drawn from moves** — its *Table*
 * selector, its file, an undo (`whenOpenPanelFollows`). ⚠ Only the newest answer lands.
 */
export function useTable(
  track: string,
  device: string,
  oscillator: number,
  revision: string,
): TableView | null {
  const [view, setView] = useState<TableView | null>(null);
  const ticket = useRef(0);
  const read = useCallback(async () => {
    ticket.current += 1;
    const asked = ticket.current;
    const answer = await callBackend<TableView>('wavetable_table', {
      track,
      device,
      oscillator,
      frames: STACK_FRAMES,
      points: STACK_POINTS,
    });
    if (asked === ticket.current && answer !== undefined) setView(answer);
  }, [track, device, oscillator]);
  useEffect(() => {
    void read();
    return whenOpenPanelFollows(read);
  }, [read, revision]);
  return view;
}

interface Props {
  readonly view: TableView | null;
  /** Which oscillator, for names and test ids (`0 ..= 2`). */
  readonly oscillator: number;
  /** Its *Position* knob, `0 ..= 1`. */
  readonly position: number;
  /** ⛔ The newest voice's position, measured — `undefined` while none sounds. */
  readonly playing: number | undefined;
  /** `3d` or `2d`. */
  readonly mode: '3d' | '2d';
  /** Moves the *Position* control, `0 ..= 1`. */
  readonly onPosition: (position: number) => void;
}

/** ⛔⛔ **The table's view.** */
export function WaveView({ view, oscillator, position, playing, mode, onPosition }: Props) {
  const { t } = useTranslation();
  const drag = useRef<{ readonly y: number; readonly from: number } | null>(null);
  const reads = playing ?? position;
  const ridgesNow = useMemo(() => (view === null ? [] : ridges(view)), [view]);
  const testId = `wt-view-${String(oscillator + 1)}`;

  if (view === null || view.frames === 0) {
    return (
      <div className="wavelyne-wt-view" data-mode={mode} data-testid={testId} data-empty="true">
        <p className="wavelyne-wt-view-empty" data-testid={`${testId}-empty`}>
          {view?.source === 'none' && view.name !== ''
            ? t('wavetable.view.reading', { name: view.name })
            : view?.source === 'none'
              ? t('wavetable.view.noFile')
              : t('wavetable.view.waiting')}
        </p>
      </div>
    );
  }

  const lit = nearestShown(view, reads);
  const label = t('wavetable.view.label', {
    name: view.name,
    frame: frameNumber(view, reads),
    frames: view.frames,
  });
  const onPointerDown = (event: PointerEvent<SVGSVGElement>) => {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { y: event.clientY, from: position };
  };
  const onPointerMove = (event: PointerEvent<SVGSVGElement>) => {
    const held = drag.current;
    if (held === null) return;
    const height = event.currentTarget.getBoundingClientRect().height || STACK_HEIGHT;
    const moved = (held.y - event.clientY) / height;
    onPosition(Math.max(0, Math.min(1, held.from + moved)));
  };
  const onPointerUp = () => {
    drag.current = null;
  };

  if (mode === '2d') {
    const samples = frameAt(view, reads);
    return (
      <div className="wavelyne-wt-view" data-mode="2d" data-testid={testId}>
        <svg
          className="wavelyne-wt-view-picture"
          viewBox={`0 0 ${String(FRAME_WIDTH)} ${String(FRAME_HEIGHT)}`}
          preserveAspectRatio="none"
          role="img"
          aria-label={label}
          data-testid={`${testId}-frame`}
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerUp}
          onPointerCancel={onPointerUp}
        >
          <line
            className="wavelyne-wt-view-zero"
            x1={0}
            x2={FRAME_WIDTH}
            y1={FRAME_HEIGHT / 2}
            y2={FRAME_HEIGHT / 2}
          />
          <path className="wavelyne-wt-view-line" data-lit="true" d={frameLine(samples)} />
        </svg>
      </div>
    );
  }

  const line = rail(view);
  const knobAt = railAt(view, position);
  const voiceAt = playing === undefined ? null : railAt(view, playing);
  return (
    <div className="wavelyne-wt-view" data-mode="3d" data-testid={testId}>
      <svg
        className="wavelyne-wt-view-picture"
        viewBox={`0 0 ${String(STACK_WIDTH)} ${String(STACK_HEIGHT)}`}
        role="img"
        aria-label={label}
        data-testid={`${testId}-stack`}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerUp}
      >
        {line !== null && (
          <line
            className="wavelyne-wt-view-rail"
            x1={line[0]}
            y1={line[1]}
            x2={line[2]}
            y2={line[3]}
          />
        )}
        {ridgesNow.map((ridge, at) => {
          const shownAt = ridgesNow.length - 1 - at;
          return (
            <g key={ridge.frame} data-frame={ridge.frame}>
              <path className="wavelyne-wt-view-body" d={ridge.body} />
              <path
                className="wavelyne-wt-view-line"
                data-lit={shownAt === lit ? 'true' : undefined}
                data-testid={shownAt === lit ? `${testId}-lit` : undefined}
                d={ridge.line}
              />
            </g>
          );
        })}
        {knobAt !== null && (
          <circle
            className="wavelyne-wt-view-mark"
            data-kind="knob"
            data-testid={`${testId}-knob`}
            cx={knobAt[0]}
            cy={knobAt[1]}
            r={4}
          />
        )}
        {voiceAt !== null && (
          <circle
            className="wavelyne-wt-view-mark"
            data-kind="voice"
            data-testid={`${testId}-voice`}
            cx={voiceAt[0]}
            cy={voiceAt[1]}
            r={3}
          />
        )}
      </svg>
    </div>
  );
}

/** The 2-D view asks for more points of fewer frames — exported for the face's own reader. */
export const VIEW_SIZES = { STACK_FRAMES, STACK_POINTS, FRAME_POINTS } as const;
