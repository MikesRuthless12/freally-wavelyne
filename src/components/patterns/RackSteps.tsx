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
 *
 * ⛔⛔ **TASK-398C — polished the way FL Studio's Channel Rack is** (owner,
 * 2026-10-31, over FL's rack: *"with the ability to see the velocity's, etc."*):
 * - **Groups of four, shaded in turn**, each step lit as bright as its velocity
 *   (`rackLayout.ts`: `groupOf`, `litShare`).
 * - **The steps past the end, dimmed**, to the end of the bar and one more
 *   (`shownSteps`). A press on one — or on the grip at the last step — drags the
 *   pattern's length to where the pointer is, ONE edit when it comes up
 *   (`setSteps`); Enter on one lengthens it to there.
 * - **The MIDI in the pattern**: a melodic row whose part holds what steps
 *   cannot draw (`isMelody`) shows it as a small piano roll across its steps; a
 *   double-click, or Enter, opens it in the editor. A kit folded shut shows its
 *   hits the same way.
 * - **The graph under the selected row** — the velocity lane grown into one
 *   for each value a step carries: velocity, pan, fine pitch, chance and spread
 *   (`graphLane.ts`), each a sweep as ONE edit and every column a slider.
 */

import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { PatternRackPattern } from '../../bindings/PatternRackPattern';
import type { PatternRackRow } from '../../bindings/PatternRackRow';
import type { PatternRackSteps } from '../../bindings/PatternRackSteps';
import {
  cellKey,
  padOf,
  paintOf,
  rackVoices,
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

import { chooseLane, useGraphLane } from './graphLane';
import {
  LANE,
  LANES,
  barOf,
  groupOf,
  laneKey,
  laneValueAt,
  litShare,
  melodyOf,
  previewOf,
  rowCells,
  shownSteps,
  type Lane,
} from './rackLayout';

/** ⚠ The velocity a step is switched on at — the drum grid's. */
const DEFAULT_VELOCITY = 100;

/**
 * ⛔ **Each lane's name, a key the catalogue already has where one fits** —
 * the piano roll's own Velocity, Chance and Velocity range, the mixer's Pan.
 * ⚠ A lookup, never a templated key, so every key is a literal one.
 */
const LANE_LABEL = {
  velocity: 'editor.velocity',
  pan: 'mixer.knob.pan',
  fine: 'patterns.finePitch',
  chance: 'editor.chance',
  spread: 'editor.deviation',
} as const satisfies Record<Lane, string>;

/** Every MIDI note, for a melodic row's step note. */
const NOTES = Array.from({ length: 128 }, (_, pitch) => pitch);

/** ⛔ A gesture drawn while held and sent, as one edit, when let go. */
type Held =
  /** The left button fills or clears, as its first step decided; the right clears. */
  | { readonly kind: 'paint'; readonly adding: boolean; readonly swept: readonly Swept[] }
  /** The graph: each step's new value in one lane, for one sound. */
  | {
      readonly kind: 'vel';
      readonly lane: Lane;
      readonly pitch: number;
      readonly vels: Readonly<Record<number, number>>;
    }
  /** ⛔ TASK-398C: the pattern's length, dragged out or in — to this many steps. */
  | { readonly kind: 'length'; readonly to: number };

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
    length: shown.steps,
    grid: { step: shown.stepTicks, swing: steps.swing, ppq: view.ppq, plays: steps.plays },
    cells: rowCells(steps, shown.stepTicks, shown.steps, view.ppq),
  };
}

/**
 * ⛔⛔ **THE MELODY, DRAWN IN THE ROW** — TASK-398C. A small piano roll across
 * the pattern's steps; a double-click (or Enter, or Space) opens the row in
 * its editor, which is where a melody is written.
 */
function Preview({
  testId,
  label,
  span,
  steps,
  lengthTicks,
  onOpen,
}: {
  readonly testId: string;
  readonly label: string;
  readonly span: number;
  readonly steps: PatternRackSteps;
  readonly lengthTicks: number;
  readonly onOpen: () => void;
}) {
  const notes = useMemo(() => previewOf(steps.notes, lengthTicks), [steps.notes, lengthTicks]);
  return (
    <div
      className="wavelyne-pattern-preview"
      data-testid={testId}
      role="button"
      tabIndex={0}
      aria-label={label}
      title={label}
      style={{ gridColumn: `1 / span ${String(span)}` }}
      onDoubleClick={(event) => {
        event.stopPropagation();
        onOpen();
      }}
      onKeyDown={(event) => {
        if (event.key !== 'Enter' && event.key !== ' ') return;
        event.preventDefault();
        event.stopPropagation();
        onOpen();
      }}
    >
      {/* ⚠ The notes inside a field inset from the edges, so the highest and
          the lowest are drawn whole. */}
      <span className="wavelyne-pattern-preview-field" aria-hidden="true">
        {notes.map((note, at) => (
          <span
            // ⚠ The index is the key: the preview is rebuilt whole, as the strip is.
            key={at}
            className="wavelyne-pattern-preview-note"
            style={{
              left: `${String(note.left * 100)}%`,
              width: `${String(note.width * 100)}%`,
              top: `${String(note.top * 100)}%`,
            }}
          />
        ))}
      </span>
    </div>
  );
}

export function RackSteps({
  pattern,
  row,
  steps,
  ppq,
  onOpen,
}: {
  readonly pattern: PatternRackPattern;
  readonly row: PatternRackRow;
  readonly steps: PatternRackSteps;
  readonly ppq: number;
  /** ⛔ Opens the row in its editor — the melody's double-click. */
  readonly onOpen: () => void;
}) {
  const { t } = useTranslation();
  const folded = usePatternRack((state) => state.folded.includes(foldKey(pattern.id, row.track)));
  const velocityOf = usePatternRack((state) => state.velocityOf);
  const graphLane = useGraphLane((state) => state.lane);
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
   * ⚠ Whether the graph gesture in the hand was made by the KEYS — only that
   * one ends when a key comes up or focus leaves; a drag started on a column
   * (which takes the focus) ends when the button does.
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
    () => rowCells(steps, pattern.stepTicks, pattern.steps, ppq),
    [steps, pattern.stepTicks, pattern.steps, ppq],
  );
  // ⛔ TASK-398C: a melodic row whose part steps cannot draw shows it whole —
  // read off the cells just laid out, never a second pass.
  const melody = useMemo(
    () => melodyOf(steps, pattern.stepTicks, cells),
    [steps, pattern.stepTicks, cells],
  );

  const lit = held?.kind === 'paint' ? held : null;
  const swept = new Set(lit?.swept.map((cell) => cellKey(cell.pitch, cell.step)) ?? []);
  /** ⚠ The gestures still out on THIS pattern. */
  const waiting = pending.filter((each) => each.on === pattern.id).map((each) => each.held);
  /**
   * ⛔ **How many steps are drawn as the pattern's** — the drag in the hand,
   * else the newest let go and not yet read back, else the pattern's.
   */
  const length = ((): number => {
    if (held?.kind === 'length') return held.to;
    for (let at = waiting.length - 1; at >= 0; at -= 1) {
      const one = waiting[at];
      if (one?.kind === 'length') return one.to;
    }
    return pattern.steps;
  })();
  const shown = Math.max(length, shownSteps(pattern.steps, pattern.barSteps, pattern.maxSteps));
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
  /** ⚠ A hit's value in `lane` as drawn — the hand's, else one let go and not yet read back. */
  const shownValue = (lane: Lane, pitch: number, at: number, hit: CellHit | undefined) => {
    if (held?.kind === 'vel' && held.lane === lane && held.pitch === pitch) {
      const value = held.vels[at];
      if (value !== undefined) return value;
    }
    for (let back = waiting.length - 1; back >= 0; back -= 1) {
      const one = waiting[back];
      if (one?.kind === 'vel' && one.lane === lane && one.pitch === pitch) {
        const value = one.vels[at];
        if (value !== undefined) return value;
      }
    }
    return hit === undefined ? undefined : LANE[lane].read(hit.note);
  };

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
        // ⚠ TASK-398C: only the pattern's own steps paint; a dimmed one is length.
        const swept = done.swept.filter((cell) => cell.step < now.length);
        const { add, remove } = paintOf(swept, done.adding, now.cells, {
          ...now.grid,
          velocity: DEFAULT_VELOCITY,
        });
        if (add.length > 0 || remove.length > 0) await editSteps(id, track, { add, remove });
      });
      return;
    }
    if (done.kind === 'length') {
      queue(done, async () => {
        const now = stepsNow(id, track);
        if (now === null || done.to === now.length) return;
        await editPatternRack({ kind: 'setSteps', pattern: id, steps: done.to });
      });
      return;
    }
    queue(done, async () => {
      const now = stepsNow(id, track);
      if (now === null) return;
      const changed = Object.entries(done.vels).flatMap(([at, value]) => {
        const hit = now.cells.get(cellKey(done.pitch, Number(at)));
        return hit === undefined || LANE[done.lane].read(hit.note) === value
          ? []
          : [{ note: hit.note.id, value }];
      });
      if (changed.length === 0) return;
      // ⚠ Velocity keeps the rack's own door (`steps`, and its audition rule);
      // every other lane is `values` (TASK-398C), one edit either way.
      if (done.lane === 'velocity') {
        await editSteps(id, track, {
          velocities: changed.map(({ note, value }) => ({ note, velocity: value })),
        });
      } else {
        await editPatternRack({
          kind: 'values',
          pattern: id,
          track,
          lane: done.lane,
          values: changed,
        });
      }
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
    if (now?.kind !== 'paint' && now?.kind !== 'length') return;
    const cell = stepUnder(event, event.currentTarget);
    if (cell === null) return;
    if (now.kind === 'length') {
      const to = Math.min(pattern.maxSteps, Math.max(1, cell.step + 1));
      if (to !== now.to) put({ kind: 'length', to });
      return;
    }
    if (now.swept.some((each) => each.pitch === cell.pitch && each.step === cell.step)) return;
    put({ ...now, swept: [...now.swept, cell] });
  };

  /** ⛔ A graph bar dragged: the column under the pointer, and its height there. */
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
    const lane = now?.kind === 'vel' && !starting ? now.lane : graphLane;
    if (column === null || !event.currentTarget.contains(column)) {
      if (starting) put({ kind: 'vel', lane, pitch, vels });
      return;
    }
    const at = Number(column.dataset.rackVel);
    const rect = column.getBoundingClientRect();
    const value = laneValueAt(lane, rect.top, rect.height, event.clientY);
    if (at >= length || cells.get(cellKey(pitch, at)) === undefined || vels[at] === value) {
      if (starting) put({ kind: 'vel', lane, pitch, vels });
      return;
    }
    put({ kind: 'vel', lane, pitch, vels: { ...vels, [at]: value } });
  };

  /**
   * ⛔ **A graph column from the keyboard** — R5C-6: the arrows move its bar
   * (`laneKey`), drawn as they are pressed and written as ONE edit when the
   * key comes up, as a drag is when the button does.
   */
  const onLaneKey = (
    event: React.KeyboardEvent<HTMLDivElement>,
    pitch: number,
    at: number,
    value: number,
  ): void => {
    const next = laneKey(graphLane, event.key, event.shiftKey, value);
    if (next === null) return;
    // ⚠ The arrows are the slider's here: no scroll, no transport, no nudge.
    event.preventDefault();
    event.stopPropagation();
    const now = live.current;
    // ⚠ Not over a drag still in the hand: that one is the button's.
    if (now !== null && !byKeys.current) return;
    byKeys.current = true;
    const vels =
      now?.kind === 'vel' && now.pitch === pitch && now.lane === graphLane ? now.vels : {};
    put({ kind: 'vel', lane: graphLane, pitch, vels: { ...vels, [at]: next } });
  };

  const lane = velocityOf?.track === row.track ? velocityOf.pitch : null;
  const laneName = voices.find((voice) => voice.pitch === lane)?.name ?? '';
  const indices = Array.from({ length: shown }, (_, at) => at);
  /** ⛔ The steps' columns: `shown` of them, every row's the same width. */
  const columns = { '--rack-shown': shown } as React.CSSProperties;

  /** ⛔ A press on the grip at the last step: the length, dragged. */
  const grip = (event: React.PointerEvent): void => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    put({ kind: 'length', to: length });
  };

  const fold = steps.drumKit ? (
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
      {folded ? '▸' : '▾'}
      {folded && (
        <>
          {' '}
          {t('patterns.soundsShort')} <span>{voices.length}</span>
        </>
      )}
    </button>
  ) : null;

  const melodyLabel = t('patterns.openMelody', { name: row.name, notes: steps.notes.length });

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
      {(melody || (steps.drumKit && folded)) && (
        // ⛔⛔ TASK-398C: **the MIDI in the pattern** — a melody, or a kit
        // folded shut, drawn as its notes across the pattern's steps.
        <div className="wavelyne-pattern-voices">
          <div
            className="wavelyne-pattern-voice"
            data-testid={`rack-melody-${row.track}`}
            data-melody={melody ? 'true' : 'false'}
          >
            <div className="wavelyne-pattern-voice-head">
              {fold}
              {melody && <span className="wavelyne-pattern-melody">{t('roles.melody')}</span>}
            </div>
            <div className="wavelyne-drums-steps" style={columns}>
              <Preview
                testId={`rack-preview-${row.track}`}
                label={melodyLabel}
                span={pattern.steps}
                steps={steps}
                lengthTicks={pattern.lengthTicks}
                onOpen={onOpen}
              />
            </div>
          </div>
        </div>
      )}
      {!melody && !(steps.drumKit && folded) && (
        <div className="wavelyne-pattern-voices" onPointerMove={onSweep}>
          {voices.map((voice, line) => (
            <div
              key={voice.pitch}
              className="wavelyne-pattern-voice"
              data-testid={`rack-voice-${row.track}-${voice.pitch}`}
            >
              <div className="wavelyne-pattern-voice-head">
                {line === 0
                  ? fold
                  : steps.drumKit && <span className="wavelyne-pattern-fold-gap" />}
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
                {/* ⛔ The sound whose values the graph shows — the grid's name
                    button, a toggle in the fleet's look. */}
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
              <div className="wavelyne-drums-steps" style={columns}>
                {indices.map((at) => {
                  const key = cellKey(voice.pitch, at);
                  const past = at >= length;
                  const hit = past ? undefined : cells.get(key);
                  const on = !past && drawnOn(key, hit);
                  const velocity = shownValue('velocity', voice.pitch, at, hit);
                  const style: Record<string, string | number> = { '--rack-cell': at };
                  if (on && velocity !== undefined)
                    style['--rack-lit'] = `${String(litShare(velocity))}%`;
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
                      // ⛔ TASK-398C: the groups of four, shaded in turn, and
                      // the steps past the pattern's end, dimmed.
                      data-group={groupOf(at)}
                      data-past={past ? 'true' : undefined}
                      // ⛔ TASK-387C: which step this is, for the playhead the
                      // rack's root names (`--rack-step`, `patterns.css`); and
                      // TASK-398C: how lit, its velocity.
                      style={style}
                      aria-pressed={past ? undefined : on}
                      aria-label={
                        past
                          ? t('patterns.pastStep', { step: at + 1 })
                          : t('editor.step', { voice: voice.name, step: at + 1 })
                      }
                      onPointerDown={(event) => {
                        // ⛔ CRA5: no pointer capture — the sweep follows the
                        // pointer by where it is.
                        if (past) {
                          // ⛔ TASK-398C: a dimmed step drags the length out.
                          if (event.button !== 0) return;
                          put({ kind: 'length', to: at + 1 });
                          return;
                        }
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
                        if (past) {
                          finish({ kind: 'length', to: at + 1 });
                          return;
                        }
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
                      {on && hit !== undefined && velocity !== undefined && (
                        <span
                          className="wavelyne-drums-hit"
                          style={{ height: `${String(Math.round((velocity / 127) * 100))}%` }}
                          data-off={hit.off < 0 ? 'early' : hit.off > 0 ? 'late' : undefined}
                        />
                      )}
                      {at === length - 1 && (
                        // ⛔ TASK-398C: the end of the pattern, to drag. ⚠ The
                        // keyboard's way is the bar's Steps control.
                        <span
                          className="wavelyne-pattern-grip"
                          aria-hidden="true"
                          data-testid={`rack-grip-${row.track}-${voice.pitch}`}
                          onPointerDown={grip}
                        />
                      )}
                    </button>
                  );
                })}
              </div>
            </div>
          ))}
          {lane !== null && voices.some((voice) => voice.pitch === lane) && (
            // ⛔⛔ **The graph** (TASK-398C): the selected sound's steps, in the
            // value chosen above it — a drag across its bars is one edit, sent
            // when the button comes up.
            <div
              className="wavelyne-pattern-voice wavelyne-drums-lane wavelyne-pattern-graph"
              data-testid={`rack-velocity-${row.track}`}
              data-lane={graphLane}
              onPointerDown={(event) => onLane(event, lane, true)}
              onPointerMove={(event) => onLane(event, lane, false)}
            >
              <div className="wavelyne-pattern-voice-head wavelyne-pattern-graph-head">
                <select
                  className="wavelyne-drums-choke wavelyne-pattern-lane"
                  aria-label={t('patterns.graphLane', { name: laneName })}
                  data-testid={`rack-lane-${row.track}`}
                  value={graphLane}
                  onPointerDown={(event) => event.stopPropagation()}
                  onChange={(event) => chooseLane(event.target.value as Lane)}
                >
                  {LANES.map((each) => (
                    <option key={each} value={each}>
                      {t(LANE_LABEL[each])}
                    </option>
                  ))}
                </select>
                <span className="wavelyne-drums-lane-name">{laneName}</span>
              </div>
              <div className="wavelyne-drums-steps" style={columns}>
                {indices.map((at) => {
                  const hit = at < length ? cells.get(cellKey(lane, at)) : undefined;
                  const value = shownValue(graphLane, lane, at, hit);
                  const bar = hit !== undefined && value !== undefined;
                  const spec = LANE[graphLane];
                  return bar ? (
                    // ⛔ R5C-6: a column with a hit is a slider — in the tab
                    // order, named, its value said.
                    <div
                      key={at}
                      className="wavelyne-drums-vel"
                      data-rack-vel={at}
                      data-testid={`rack-vel-${row.track}-${at}`}
                      data-group={groupOf(at)}
                      role="slider"
                      tabIndex={0}
                      aria-label={
                        graphLane === 'velocity'
                          ? t('editor.stepVelocity', { voice: laneName, step: at + 1 })
                          : t('patterns.stepValue', {
                              lane: t(LANE_LABEL[graphLane]),
                              voice: laneName,
                              step: at + 1,
                            })
                      }
                      aria-orientation="vertical"
                      aria-valuemin={spec.min}
                      aria-valuemax={spec.max}
                      aria-valuenow={value}
                      aria-valuetext={spec.text(value)}
                      onKeyDown={(event) => onLaneKey(event, lane, at, value)}
                      onKeyUp={(event) => {
                        if (laneKey(graphLane, event.key, false, value) !== null) letGo();
                      }}
                      onBlur={letGo}
                    >
                      <span
                        className="wavelyne-drums-vel-bar"
                        style={barOf(graphLane, value)}
                        data-vel={value}
                      />
                    </div>
                  ) : (
                    <div
                      key={at}
                      className="wavelyne-drums-vel"
                      data-rack-vel={at}
                      data-testid={`rack-vel-${row.track}-${at}`}
                      data-group={groupOf(at)}
                      data-past={at >= length ? 'true' : undefined}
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
