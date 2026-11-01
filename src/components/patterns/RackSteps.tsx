/**
 * ⛔⛔ **A ROW'S STEPS, RIGHT IN THE RACK** — TASK-387B (owner, 2026-10-31:
 * *"can you ensure that the "New Patterns" are added and switched to more like
 * FL Studio's"*; his answer for drums: **one step row per sound**, *"clicked
 * right there"*).
 *
 * ▶ FL's Channel Rack: a melodic row is one line of steps at its note; a
 * drum-kit row opens out into a line of steps for each of its sounds — the
 * drum machine's pads, named as the drum grid names them. A double-click on the
 * row still opens the full grid (or the roll); a double-click on a STEP does not.
 *
 * ⛔ **The drum grid's model, not a second one.** The steps are laid out by the
 * grid's own `layout.ts` (`hitsByCell`, `rackVoices`, `voiceName`) and written by
 * its `paintOf` — the same rule for which step a hit is in, where the swing puts
 * an off-beat step and which note sounds on a row through the Drum Map. ⚠ And the
 * grid's cells' look (`.wavelyne-drums-cell`): gray off, white under the
 * pointer, Freally green on, with its own `:hover` (TASK-340).
 *
 * ⛔ **A click, a drag, a right-drag, a velocity sweep: each ONE edit**, sent
 * when the button comes up (`editSteps`) — FL's paint, one press of undo. ⚠ Trap
 * 27: pointer events only, never an HTML5 drag, which WebView2 hands to the OS;
 * and no pointer capture (CRA5), so the sweep follows the pointer by where it is.
 *
 * ⛔⛔ **M3's closeout round five (2026-10-31)**:
 * - **R5C-5** — a paint let go stays drawn until its edit is read back, the next
 *   press decides from what is DRAWN, and the edits go one after another, each
 *   worked out on the steps as last read: a double-click is on, then off.
 * - **R5C-6** — the keyboard plays it: Enter or Space paints a step, and the
 *   velocity lane's columns are sliders.
 * - **R5C-8** — a gesture the browser cancels (a touch it took for a scroll)
 *   changes nothing.
 * - **R5C-9** — a right-drag let go anywhere opens no menu of the browser's own.
 */

import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { PatternRackPattern } from '../../bindings/PatternRackPattern';
import type { PatternRackRow } from '../../bindings/PatternRackRow';
import type { PatternRackSteps } from '../../bindings/PatternRackSteps';
import {
  cellKey,
  hitsByCell,
  padOf,
  paintOf,
  rackVoices,
  velocityAt,
  velocityKey,
  voiceName,
  type CellHit,
  type Swept,
} from '../editors/drumgrid/layout';
import { holdMenu, type HeldMenu } from '../../lib/heldMenu';
import { pitchName } from '../../lib/notes';
import {
  editPatternRack,
  editSteps,
  foldKey,
  showVelocities,
  toggleFold,
  usePatternRack,
} from '../../state/patternrack';

/** ⚠ The velocity a step is switched on at — the drum grid's. */
const DEFAULT_VELOCITY = 100;

/** Every MIDI note, for a melodic row's step note. */
const NOTES = Array.from({ length: 128 }, (_, pitch) => pitch);

/** ⛔ A gesture drawn while held and sent, as one edit, when let go. */
type Held =
  /** The left button fills or clears, as its first step decided; the right clears. */
  | { readonly kind: 'paint'; readonly adding: boolean; readonly swept: readonly Swept[] }
  /** The velocity lane: each step's new velocity, for one sound. */
  | {
      readonly kind: 'vel';
      readonly pitch: number;
      readonly vels: Readonly<Record<number, number>>;
    };

/** One line of steps: the pitch it writes and what it is called. */
interface Voice {
  readonly pitch: number;
  readonly name: string;
}

/** The step under a point — read off the step's own marks, as the grid does. */
function stepUnder(event: React.PointerEvent, within: Element): Swept | null {
  const found =
    typeof document.elementFromPoint === 'function'
      ? document.elementFromPoint(event.clientX, event.clientY)
      : event.target;
  const cell = found instanceof Element ? found.closest<HTMLElement>('[data-rack-step]') : null;
  if (cell === null || !within.contains(cell)) return null;
  const pitch = Number(cell.dataset.rackPitch);
  const step = Number(cell.dataset.rackStep);
  return Number.isInteger(pitch) && Number.isInteger(step) ? { pitch, step } : null;
}

/**
 * ⛔ **Each step's hit, from the rack as last READ** — what a queued edit is
 * worked out on when its turn comes (R5C-5), never the steps this render drew.
 * `null` when the pattern or the row is gone.
 */
function stepsNow(pattern: string, track: string) {
  const view = usePatternRack.getState().view;
  const shown = view?.patterns.find((one) => one.id === pattern);
  const steps = shown?.rows.find((one) => one.track === track)?.steps ?? null;
  if (view === null || shown === undefined || steps === null) return null;
  return {
    steps,
    grid: { step: shown.stepTicks, swing: steps.swing, ppq: view.ppq, plays: steps.plays },
    cells: hitsByCell(
      steps.notes,
      shown.stepTicks,
      shown.steps,
      steps.swing,
      view.ppq,
      steps.plays,
    ),
  };
}

export function RackSteps({
  pattern,
  row,
  steps,
  ppq,
}: {
  readonly pattern: PatternRackPattern;
  readonly row: PatternRackRow;
  readonly steps: PatternRackSteps;
  readonly ppq: number;
}) {
  const { t } = useTranslation();
  const folded = usePatternRack((state) => state.folded.includes(foldKey(pattern.id, row.track)));
  const velocityOf = usePatternRack((state) => state.velocityOf);
  const [held, setHeld] = useState<Held | null>(null);
  const live = useRef<Held | null>(null);
  const put = (next: Held | null): void => {
    live.current = next;
    setHeld(next);
  };
  const finishRef = useRef<(done: Held) => void>(() => undefined);
  /**
   * ⛔⛔ **Gestures let go and not yet read back, oldest first** — R5C-5, M3's
   * closeout round five (2026-10-31). ▶ On release the paint was forgotten
   * and the step drawn from the last read, so until its edit was read back the
   * step went dark again — and the next press, deciding "fill" from that,
   * added the same note twice. ⚠ Each is drawn until its edit has landed —
   * on the pattern it was made on (`on`): this row's steps stay mounted when
   * another pattern with the same track is opened.
   */
  const [pending, setPending] = useState<readonly { readonly on: string; readonly held: Held }[]>(
    [],
  );
  /** ⛔ The edits, one after another (R5C-5). */
  const chain = useRef<Promise<void>>(Promise.resolve());
  /** ⛔ The browser's own menu, refused while a right-paint is held (R5C-9). */
  const menu = useRef<HeldMenu | null>(null);
  /**
   * ⚠ Whether the velocity gesture in the hand was made by the KEYS — only
   * that one ends when a key comes up or focus leaves; a drag started on a
   * column (which takes the focus) ends when the button does.
   */
  const byKeys = useRef(false);

  const voices: Voice[] = useMemo(
    () =>
      steps.drumKit
        ? rackVoices(steps.notes, steps.lanes, steps.machine, steps.plays).map((voice) => ({
            pitch: voice.pitch,
            name: voiceName(voice.pitch, voice.lane, padOf(steps.machine, voice.pitch), t),
          }))
        : [{ pitch: steps.note, name: pitchName(steps.note) }],
    [steps, t],
  );
  // ⚠ One pass over the notes — the grid's `hitsByCell`, at the pattern's step.
  const cells = useMemo(
    () => hitsByCell(steps.notes, pattern.stepTicks, pattern.steps, steps.swing, ppq, steps.plays),
    [steps, pattern.stepTicks, pattern.steps, ppq],
  );

  // ⛔ Every gesture ends on ANY release, wherever it happens (CRA5) — and a
  // gesture the browser CANCELS changes nothing (R5C-8): a touch it took for a
  // scroll, an alert stealing the pointer. ⚠ The steps' `touch-action: none`
  // (`arrangement.css`) keeps a touch on them the rack's to begin with.
  useEffect(() => {
    const end = (keep: boolean): void => {
      const done = live.current;
      live.current = null;
      setHeld(null);
      menu.current?.release();
      menu.current = null;
      if (done !== null && keep) finishRef.current(done);
    };
    const up = (): void => end(true);
    const cancel = (): void => end(false);
    window.addEventListener('pointerup', up);
    window.addEventListener('pointercancel', cancel);
    return () => {
      window.removeEventListener('pointerup', up);
      window.removeEventListener('pointercancel', cancel);
      menu.current?.stop();
    };
  }, []);

  /**
   * ⛔ **`work`, after every edit before it has landed** — and `shown` drawn
   * until it has (R5C-5).
   */
  const queue = (held: Held, work: () => Promise<unknown>): void => {
    const shown = { on: pattern.id, held };
    setPending((now) => [...now, shown]);
    const run = chain.current.then(work).then(
      () => undefined,
      () => undefined,
    );
    chain.current = run.then(() => {
      setPending((now) => now.filter((each) => each !== shown));
    });
  };

  /**
   * ⛔ The gesture let go: ONE edit — worked out when its turn comes, on the
   * steps as last read (R5C-5), so a second press on a step whose first edit
   * was still out takes THAT note away rather than adding another.
   */
  const finish = (done: Held): void => {
    const track = row.track;
    const id = pattern.id;
    if (done.kind === 'paint') {
      queue(done, async () => {
        const now = stepsNow(id, track);
        if (now === null) return;
        const { add, remove } = paintOf(done.swept, done.adding, now.cells, {
          ...now.grid,
          velocity: DEFAULT_VELOCITY,
        });
        if (add.length > 0 || remove.length > 0) await editSteps(id, track, { add, remove });
      });
      return;
    }
    queue(done, async () => {
      const now = stepsNow(id, track);
      if (now === null) return;
      const velocities = Object.entries(done.vels).flatMap(([at, velocity]) => {
        const hit = now.cells.get(cellKey(done.pitch, Number(at)));
        return hit === undefined || hit.note.velocity === velocity
          ? []
          : [{ note: hit.note.id, velocity }];
      });
      if (velocities.length > 0) await editSteps(id, track, { velocities });
    });
  };
  useEffect(() => {
    finishRef.current = finish;
  });

  /** ⛔ A gesture the KEYS made, let go — a lane's key coming up, or focus leaving. */
  const letGo = (): void => {
    const done = live.current;
    if (done === null || !byKeys.current) return;
    byKeys.current = false;
    live.current = null;
    setHeld(null);
    finish(done);
  };

  /** ⛔ The sweep follows the pointer by where it is (CRA5), each step once. */
  const onSweep = (event: React.PointerEvent<HTMLDivElement>): void => {
    const now = live.current;
    if (now?.kind !== 'paint') return;
    const cell = stepUnder(event, event.currentTarget);
    if (cell === null) return;
    if (now.swept.some((each) => each.pitch === cell.pitch && each.step === cell.step)) return;
    put({ ...now, swept: [...now.swept, cell] });
  };

  /** ⛔ A velocity bar dragged: the column under the pointer, and its height there. */
  const onLane = (event: React.PointerEvent<HTMLDivElement>, pitch: number, starting: boolean) => {
    if (starting && event.button !== 0) return;
    const now = live.current;
    if (!starting && now?.kind !== 'vel') return;
    if (starting) byKeys.current = false;
    const found =
      typeof document.elementFromPoint === 'function'
        ? document.elementFromPoint(event.clientX, event.clientY)
        : event.target;
    const column = found instanceof Element ? found.closest<HTMLElement>('[data-rack-vel]') : null;
    const vels = now?.kind === 'vel' && !starting ? now.vels : {};
    if (column === null || !event.currentTarget.contains(column)) {
      if (starting) put({ kind: 'vel', pitch, vels });
      return;
    }
    const at = Number(column.dataset.rackVel);
    const rect = column.getBoundingClientRect();
    const velocity = velocityAt(rect.top, rect.height, event.clientY);
    if (cells.get(cellKey(pitch, at)) === undefined || vels[at] === velocity) {
      if (starting) put({ kind: 'vel', pitch, vels });
      return;
    }
    put({ kind: 'vel', pitch, vels: { ...vels, [at]: velocity } });
  };

  /**
   * ⛔ **A lane column from the keyboard** — R5C-6: the arrows move its bar
   * (`velocityKey`), drawn as they are pressed and written as ONE edit when
   * the key comes up, as a drag is when the button does.
   */
  const onLaneKey = (
    event: React.KeyboardEvent<HTMLDivElement>,
    pitch: number,
    at: number,
    velocity: number,
  ): void => {
    const next = velocityKey(event.key, event.shiftKey, velocity);
    if (next === null) return;
    // ⚠ The arrows are the slider's here: no scroll, no transport, no nudge.
    event.preventDefault();
    event.stopPropagation();
    const now = live.current;
    // ⚠ Not over a drag still in the hand: that one is the button's.
    if (now !== null && !byKeys.current) return;
    byKeys.current = true;
    const vels = now?.kind === 'vel' && now.pitch === pitch ? now.vels : {};
    put({ kind: 'vel', pitch, vels: { ...vels, [at]: next } });
  };

  const lit = held?.kind === 'paint' ? held : null;
  const swept = new Set(lit?.swept.map((cell) => cellKey(cell.pitch, cell.step)) ?? []);
  /** ⚠ The gestures still out on THIS pattern. */
  const waiting = pending.filter((each) => each.on === pattern.id).map((each) => each.held);
  /**
   * ⛔ **Whether a step is DRAWN on** — the paint in the hand, else the newest
   * paint let go and not yet read back (R5C-5), else the last read. ⚠ What a
   * press decides from: a second press on a step whose first is still out
   * clears it.
   */
  const drawnOn = (key: string, hit: CellHit | undefined): boolean => {
    if (lit !== null && swept.has(key)) return lit.adding;
    for (let at = waiting.length - 1; at >= 0; at -= 1) {
      const one = waiting[at];
      if (one?.kind === 'paint' && one.swept.some((cell) => cellKey(cell.pitch, cell.step) === key))
        return one.adding;
    }
    return hit !== undefined;
  };
  /** ⚠ A hit's velocity as drawn — the hand's, else one let go and not yet read back. */
  const shownVelocity = (pitch: number, at: number, hit: CellHit | undefined) => {
    if (held?.kind === 'vel' && held.pitch === pitch && held.vels[at] !== undefined)
      return held.vels[at];
    for (let back = waiting.length - 1; back >= 0; back -= 1) {
      const one = waiting[back];
      if (one?.kind === 'vel' && one.pitch === pitch && one.vels[at] !== undefined)
        return one.vels[at];
    }
    return hit?.note.velocity;
  };
  const lane = velocityOf?.track === row.track ? velocityOf.pitch : null;
  const laneName = voices.find((voice) => voice.pitch === lane)?.name ?? '';
  const indices = Array.from({ length: pattern.steps }, (_, at) => at);

  return (
    <div
      className="wavelyne-pattern-steps"
      data-testid={`rack-steps-${row.track}`}
      // ⛔ A double-click on the steps is two clicks on steps — never the row's
      // own double-click, which opens the editor.
      onDoubleClick={(event) => event.stopPropagation()}
      // ⛔ The right button clears a run: no menu opens over it.
      onContextMenu={(event) => event.preventDefault()}
    >
      {steps.drumKit && (
        // ⛔ **A drum row opens out into its sounds** — and folds shut, the
        // page's choice, never committed.
        <button
          type="button"
          className="wavelyne-drums-name wavelyne-pattern-fold"
          aria-expanded={!folded}
          aria-label={t('patterns.sounds', { name: row.name })}
          data-testid={`rack-fold-${row.track}`}
          onClick={() => toggleFold(pattern.id, row.track)}
        >
          {folded ? '▸' : '▾'} {t('patterns.soundsShort')} <span>{voices.length}</span>
        </button>
      )}
      {!(steps.drumKit && folded) && (
        <div className="wavelyne-pattern-voices" onPointerMove={onSweep}>
          {voices.map((voice) => (
            <div
              key={voice.pitch}
              className="wavelyne-pattern-voice"
              data-testid={`rack-voice-${row.track}-${voice.pitch}`}
            >
              <div className="wavelyne-pattern-voice-head">
                {!steps.drumKit && (
                  // ⛔ **The note a melodic row's steps sit on** — changeable;
                  // the part's most-used pitch, or middle C, until it is.
                  <select
                    className="wavelyne-drums-choke wavelyne-pattern-note"
                    aria-label={t('patterns.stepNote', { name: row.name })}
                    data-testid={`rack-note-${row.track}`}
                    value={String(steps.note)}
                    onChange={(event) => {
                      void editPatternRack({
                        kind: 'setRowNote',
                        pattern: pattern.id,
                        track: row.track,
                        note: Number(event.target.value),
                      });
                    }}
                  >
                    {NOTES.map((pitch) => (
                      <option key={pitch} value={String(pitch)}>
                        {pitchName(pitch)}
                      </option>
                    ))}
                  </select>
                )}
                {/* ⛔ The sound whose velocities the lane shows — the grid's
                    name button, a toggle in the fleet's look. */}
                <button
                  type="button"
                  className="wavelyne-drums-name"
                  aria-pressed={lane === voice.pitch}
                  title={t('score:drums.seq.velocity', { name: voice.name })}
                  data-testid={`rack-name-${row.track}-${voice.pitch}`}
                  onClick={() =>
                    showVelocities(
                      lane === voice.pitch ? null : { track: row.track, pitch: voice.pitch },
                    )
                  }
                >
                  {voice.name}
                </button>
              </div>
              <div className="wavelyne-drums-steps">
                {indices.map((at) => {
                  const key = cellKey(voice.pitch, at);
                  const hit = cells.get(key);
                  const on = drawnOn(key, hit);
                  const shown = shownVelocity(voice.pitch, at, hit);
                  return (
                    <button
                      key={key}
                      type="button"
                      className="wavelyne-drums-cell"
                      data-testid={`rack-step-${row.track}-${voice.pitch}-${at}`}
                      // ⚠ What the sweep reads back off the step under the
                      // pointer — see `stepUnder`.
                      data-rack-pitch={voice.pitch}
                      data-rack-step={at}
                      data-on={on ? 'true' : 'false'}
                      data-beat={at % 4 === 0 ? 'true' : 'false'}
                      // ⛔ TASK-387C: which step this is, for the playhead the
                      // rack's root names (`--rack-step`, `patterns.css`).
                      style={{ '--rack-cell': at } as React.CSSProperties}
                      aria-pressed={on}
                      aria-label={t('editor.step', { voice: voice.name, step: at + 1 })}
                      onPointerDown={(event) => {
                        // ⛔ CRA5: no pointer capture — the sweep follows the
                        // pointer by where it is.
                        if (event.button === 2) {
                          event.preventDefault();
                          // ⛔ R5C-9: no menu of the browser's own, wherever
                          // the button comes up.
                          menu.current?.stop();
                          menu.current = holdMenu();
                          put({
                            kind: 'paint',
                            adding: false,
                            swept: [{ pitch: voice.pitch, step: at }],
                          });
                          return;
                        }
                        if (event.button !== 0) return;
                        // ⛔ The first step decides: fill, or clear — as it is
                        // DRAWN (R5C-5), a paint still out included.
                        put({
                          kind: 'paint',
                          adding: !on,
                          swept: [{ pitch: voice.pitch, step: at }],
                        });
                      }}
                      onClick={(event) => {
                        // ⛔ R5C-6: Enter or Space on a focused step — a click
                        // with no pointer behind it (`detail` 0) — paints that
                        // one step. ⚠ A pointer's click was painted on its press.
                        if (event.detail !== 0) return;
                        finish({
                          kind: 'paint',
                          adding: !on,
                          swept: [{ pitch: voice.pitch, step: at }],
                        });
                      }}
                      onKeyDown={(event) => {
                        // ⛔ R6C-6: a held key paints ONCE. Chromium clicks a
                        // focused button again on every repeat of Enter (Space
                        // clicks on its keyup, and its repeats go too).
                        if (event.repeat && (event.key === 'Enter' || event.key === ' ')) {
                          event.preventDefault();
                        }
                      }}
                    >
                      {on && hit !== undefined && shown !== undefined && (
                        <span
                          className="wavelyne-drums-hit"
                          style={{ height: `${Math.round((shown / 127) * 100)}%` }}
                          data-off={hit.off < 0 ? 'early' : hit.off > 0 ? 'late' : undefined}
                        />
                      )}
                    </button>
                  );
                })}
              </div>
            </div>
          ))}
          {lane !== null && voices.some((voice) => voice.pitch === lane) && (
            // ⛔ **The selected sound's velocity lane** — the grid's: a drag
            // across its bars is one edit, sent when the button comes up.
            <div
              className="wavelyne-pattern-voice wavelyne-drums-lane"
              data-testid={`rack-velocity-${row.track}`}
              onPointerDown={(event) => onLane(event, lane, true)}
              onPointerMove={(event) => onLane(event, lane, false)}
            >
              <div className="wavelyne-pattern-voice-head">
                <span className="wavelyne-drums-lane-name">
                  {t('score:drums.seq.velocity', { name: laneName })}
                </span>
              </div>
              <div className="wavelyne-drums-steps">
                {indices.map((at) => {
                  const hit = cells.get(cellKey(lane, at));
                  const velocity = shownVelocity(lane, at, hit);
                  const bar = hit !== undefined && velocity !== undefined;
                  return bar ? (
                    // ⛔ R5C-6: a column with a hit is a slider — in the tab
                    // order, named, its value said.
                    <div
                      key={at}
                      className="wavelyne-drums-vel"
                      data-rack-vel={at}
                      data-testid={`rack-vel-${row.track}-${at}`}
                      role="slider"
                      tabIndex={0}
                      aria-label={t('editor.stepVelocity', { voice: laneName, step: at + 1 })}
                      aria-orientation="vertical"
                      aria-valuemin={1}
                      aria-valuemax={127}
                      aria-valuenow={velocity}
                      onKeyDown={(event) => onLaneKey(event, lane, at, velocity)}
                      onKeyUp={(event) => {
                        if (velocityKey(event.key, false, velocity) !== null) letGo();
                      }}
                      onBlur={letGo}
                    >
                      <span
                        className="wavelyne-drums-vel-bar"
                        style={{ height: `${Math.round((velocity / 127) * 100)}%` }}
                        data-vel={velocity}
                      />
                    </div>
                  ) : (
                    <div
                      key={at}
                      className="wavelyne-drums-vel"
                      data-rack-vel={at}
                      data-testid={`rack-vel-${row.track}-${at}`}
                    />
                  );
                })}
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
