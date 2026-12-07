/**
 * ⛔ **The drum grid** — TASK-057, FR-021; **the step sequencer folded into
 * it** — TASK-380A (Freally Handscore's FR-147; its `Sequencer.tsx` did not
 * come, its gestures did).
 *
 * ⛔ **Same gestures, same shortcuts, same undo granularity as the piano roll.**
 * That is the roadmap's requirement and it is met by using the roll's own store
 * and the roll's own commands: this surface adds a *shape* — steps and voices —
 * and no second implementation of anything.
 *
 * ⛔ **A cell is one press.** Click an empty cell and a note appears; click a
 * filled one and it goes. Drag across cells and every one of them is filled,
 * still as one gesture — ⛔ and ONE edit, sent when the button comes up
 * (TASK-387B: it was an edit per cell, a press of undo for every step the
 * drag crossed; `layout.ts`' `paintOf`, which the Pattern Rack paints with
 * too). ⛔ **A right-drag takes the hits in its box away, and
 * dragging back puts them back** (Handscore's owner instruction 68): nothing
 * is sent until the button comes up, one undo step; a right-click without a
 * drag takes the one hit under it.
 *
 * ⛔ **Each hit is drawn with its velocity as its height**, and a hit played
 * early or late of its step is marked so. **The selected row's velocities**
 * are a lane under the grid: a drag across its bars is one `setVelocities`.
 * **Swing** (50–75 %) moves the pattern's off-beat sixteenths, one undo step
 * (`drumgrid::swing_gesture`).
 *
 * ⚠ **The rows are the KIT's**, which is what makes this a drum grid: only the
 * voices that have notes, plus the ones a producer has named, muted, soloed or
 * choked — FR-021's *note folding*, carried here from TASK-055. On a track
 * whose instrument is the drum machine, a row is named by its pad, and its
 * choke picker writes the pad's own Choke control.
 */

import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { EditorDrumLane } from '../../../bindings/EditorDrumLane';
import type { EditorPad } from '../../../bindings/EditorPad';
import {
  edit as editorEdit,
  editNotes,
  selectNotes,
  setFolded,
  snapTicks,
  useEditor,
} from '../../../state/editor';

import { Knob } from '../../controls/Knob';
import { DrumMapPanel } from './DrumMapPanel';
import { useResting } from './resting';
import { Toggle } from '../../controls/Toggle';
import { HardToggle } from '../../hardware/HardButton';
import {
  LANE_HEIGHT,
  MAX_SWING,
  boxOf,
  cellKey,
  hitsByCell,
  padOf,
  paintOf,
  rowsOf,
  stepCount,
  stepTicksFor,
  velocityAt,
  velocityKey,
  voiceName,
  type Cell,
  type CellHit,
  type Swept,
} from './layout';
import { holdMenu, type HeldMenu } from '../../../lib/heldMenu';
import { IconButton } from '../../kit/IconButton';

/** ⚠ The velocity a cell is filled at. */
const DEFAULT_VELOCITY = 100;
/** How long the swing knob rests before its change is written (one undo step). */
const SETTLE_MS = 250;
/** ⚠ The groups a plain lane offers; a pad's Choke control runs to 15. */
const LANE_GROUPS = [1, 2, 3, 4];
const PAD_GROUPS = Array.from({ length: 15 }, (_, at) => at + 1);

/** ⛔ A gesture that is drawn while it is held and sent when it is let go. */
type Gesture =
  /**
   * ⛔ The left button: the cells it crosses, filled or cleared as the first
   * one decided — drawn while held, sent as ONE edit when let go (TASK-387B).
   */
  | { readonly kind: 'paint'; readonly adding: boolean; readonly swept: readonly Swept[] }
  /** The right button: the box from where it went down takes the hits in it away. */
  | { readonly kind: 'erase'; readonly from: Cell; readonly to: Cell; readonly left: boolean }
  /** A velocity bar dragged: each step's new velocity. */
  | { readonly kind: 'vel'; readonly vels: Readonly<Record<number, number>> };

/** The grid cell under a point, read off the cell's own marks. */
function cellUnder(found: Element | null, grid: Element): Cell | null {
  const cell = found?.closest<HTMLElement>('[data-drum-step]') ?? null;
  if (cell === null || !grid.contains(cell)) return null;
  const row = Number(cell.dataset.drumRow);
  const step = Number(cell.dataset.drumStep);
  return Number.isInteger(row) && Number.isInteger(step) ? { row, step } : null;
}

/** What is under the pointer — `elementFromPoint`, or the event's target where there is none. */
function under(event: React.PointerEvent): Element | null {
  const found =
    typeof document.elementFromPoint === 'function'
      ? document.elementFromPoint(event.clientX, event.clientY)
      : event.target;
  return found instanceof Element ? found : null;
}

export function DrumGrid() {
  const { t } = useTranslation();
  const view = useEditor((state) => state.view);
  const folded = useEditor((state) => state.folded);
  const selection = useEditor((state) => state.selection);
  const snap = useEditor((state) => state.snap);
  /**
   * ⛔ **The paint, the erase or the velocity drag**, which IS drawn (painted
   * cells light or go dark, the box's hits fade, the bars move) — state for the
   * drawing, a ref for the handlers between one render and the next.
   */
  const [gesture, setGesture] = useState<Gesture | null>(null);
  const live = useRef<Gesture | null>(null);
  const put = (next: Gesture | null): void => {
    live.current = next;
    setGesture(next);
  };
  /** ⚠ What the gesture is let go AS — refreshed each render, read on the release. */
  const finishRef = useRef<(done: Gesture) => void>(() => undefined);
  /** The row whose velocities the lane shows, by pitch. */
  const [lanePitch, setLanePitch] = useState<number | undefined>(undefined);
  /**
   * The swing as the knob is turned, until it is written and read back — and
   * ⛔ **the pattern it was turned on** (F2P-2): another clip opened inside
   * the rest shows its own swing, never this one's turn.
   */
  const [swingTurn, setSwingTurn] = useState<
    { readonly source: string; readonly amount: number } | undefined
  >(undefined);
  /**
   * ⛔ **The turns waiting for the knob to rest, ONE PER PATTERN** — F3P-1.
   * ▶ This was one slot, so a turn on clip B inside clip A's rest replaced A's
   * timer and A's swing was never written. ⚠ `useResting` sends the others when
   * another pattern is turned, and every one still resting as the grid closes
   * (S5-2).
   */
  const resting = useResting(SETTLE_MS);
  /**
   * ⛔ The swing last sent **per pattern**, while its answer is out — R5-6 and
   * F2P-2, see `turnSwing`. ⚠ One value for every pattern measured a turn on
   * the second clip against a write still out for the first.
   */
  const swingSent = useRef(new Map<string, number>());

  // ⛔⛔ **`snap` IS LOAD-BEARING AND ESLINT CANNOT SEE IT.**
  //
  // ▶ `react-hooks/exhaustive-deps` calls it an *unnecessary* dependency, because
  // `snapTicks()` takes no arguments and the rule cannot look inside it. ⚠ But
  // `snapTicks` reads `useEditor.getState().snap` itself (`state/editor.ts`), so
  // the value this memo produces depends on `snap` without ever naming it.
  //
  // ⛔ **Taking the rule's advice is a bug**: `step` would stop recomputing when
  // the producer changes the snap setting, and the grid would keep drawing at a
  // stale step size with nothing to show why.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const step = useMemo(() => stepTicksFor(snapTicks(), view?.ppq ?? 960), [snap, view?.ppq]);
  const machine = view?.drumMachine ?? null;
  // ⛔ TASK-380B: what each note sounds as through the track's Drum Map.
  const plays = view?.drumMap?.plays;
  const rows = useMemo(
    () => rowsOf(view?.notes ?? [], view?.drumLanes ?? [], folded, machine, plays),
    [view?.notes, view?.drumLanes, folded, machine, plays],
  );
  const steps = useMemo(() => stepCount(view?.lengthTicks ?? 0, step), [view?.lengthTicks, step]);
  const swing = view?.swing ?? 0;
  const ppq = view?.ppq ?? 960;
  // ⚠ **One pass over the notes, not one per cell** — see `hitsByCell`.
  const cells = useMemo(
    () => hitsByCell(view?.notes ?? [], step, steps, swing, ppq, plays),
    [view?.notes, step, steps, swing, ppq, plays],
  );
  /** Whether the Drum Map panel is open. */
  const [mapOpen, setMapOpen] = useState(false);

  /** ⛔ The browser's own menu, refused while a right-drag is held (R5C-9). */
  const menu = useRef<HeldMenu | null>(null);
  /**
   * ⚠ Whether the velocity gesture in the hand was made by the KEYS (R5C-6) —
   * only that one ends when a key comes up or focus leaves; a drag started on
   * a column (which takes the focus) ends when the button does.
   */
  const byKeys = useRef(false);

  // ⛔ **Every gesture ends on ANY release, wherever it happens** — CRA5. A cell
  // no longer captures the pointer (see `onPointerDown` below), so a release
  // off the grid reaches no cell; the window hears every one. ⛔ **And a
  // gesture the browser CANCELS changes nothing** — R5C-8, M3's closeout round
  // five (2026-10-31): a touch it took for a scroll used to place what it
  // crossed. ⚠ The steps' `touch-action: none` keeps a touch on them the grid's.
  useEffect(() => {
    const end = (keep: boolean): void => {
      const held = live.current;
      live.current = null;
      setGesture(null);
      menu.current?.release();
      menu.current = null;
      if (held !== null && keep) finishRef.current(held);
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
  // ⛔ **A turn still resting is written as the editor closes, not dropped** —
  // S5-2, M3's closeout (2026-10-31): `useResting` flushes on unmount.

  const hitAt = (row: number, at: number): CellHit | undefined => {
    const pitch = rows[row]?.pitch;
    return pitch === undefined ? undefined : cells.get(cellKey(pitch, at));
  };
  const laneRow = rows.some((row) => row.pitch === lanePitch) ? lanePitch : rows[0]?.pitch;
  const laneIndex = rows.findIndex((row) => row.pitch === laneRow);

  /** ⛔ The cells a paint has crossed, by key — what it draws while held. */
  const painted = (held: Gesture | null): ReadonlySet<string> =>
    held?.kind === 'paint'
      ? new Set(held.swept.map((cell) => cellKey(cell.pitch, cell.step)))
      : new Set();

  /** ⛔ The hits an erase's box holds now — none before it moves, none back at its start. */
  const erasing = (held: Gesture | null): Cell[] => {
    if (held?.kind !== 'erase' || !held.left) return [];
    if (held.to.row === held.from.row && held.to.step === held.from.step) return [];
    return boxOf(held.from, held.to).filter((cell) => hitAt(cell.row, cell.step) !== undefined);
  };

  /** ⛔ The gesture let go: one edit. */
  const finish = (done: Gesture): void => {
    if (done.kind === 'paint') {
      // ⛔ TASK-380A: an off-beat step sits where the swing put it; TASK-380B:
      // the note written is the one that sounds on the row through the map.
      const { add, remove } = paintOf(done.swept, done.adding, cells, {
        step,
        swing,
        ppq,
        plays: plays ?? [],
        velocity: DEFAULT_VELOCITY,
      });
      if (add.length > 0) void editNotes((source) => ({ do: 'addNotes', source, notes: add }));
      if (remove.length > 0) {
        selectNotes(selection.filter((id) => !remove.includes(id)));
        void editNotes((source) => ({ do: 'removeNotes', source, notes: remove }));
      }
      return;
    }
    if (done.kind === 'erase') {
      // ⚠ A right-click that never moved takes the one hit under it, if any.
      const taken = done.left ? erasing(done) : [done.from];
      const ids = taken.flatMap((cell) => {
        const hit = hitAt(cell.row, cell.step);
        return hit === undefined ? [] : [hit.note.id];
      });
      if (ids.length === 0) return;
      selectNotes(selection.filter((id) => !ids.includes(id)));
      void editNotes((source) => ({ do: 'removeNotes', source, notes: ids }));
      return;
    }
    const velocities = Object.entries(done.vels).flatMap(([at, velocity]) => {
      const hit = hitAt(laneIndex, Number(at));
      return hit === undefined || hit.note.velocity === velocity
        ? []
        : [{ note: hit.note.id, velocity }];
    });
    if (velocities.length > 0)
      void editNotes((source) => ({ do: 'setVelocities', source, velocities }));
  };
  // ⚠ The window's release reads this render's `finish`, never a stale one.
  useEffect(() => {
    finishRef.current = finish;
  });

  if (view === undefined) return null;

  /**
   * ⛔⛔ **THE SWEEP FOLLOWS THE POINTER BY WHERE IT IS, NOT BY WHICH CELL
   * HEARD IT** — CRA5.
   *
   * ▶ Every cell called `setPointerCapture` on its press, and a captured pointer
   * sends no `pointerenter` to anything else — so in Chromium and WebView2 the
   * sweep painted the first cell and nothing after it. The one test of it
   * called `fireEvent.pointerEnter` directly, an event the real app never gets.
   *
   * ⚠ **One move handler on the grid, asking the document what is under the
   * pointer.** That answer is the same whether the move was delivered to the
   * cell under it (an uncaptured mouse) or to the cell the press began on (a
   * touch, which captures implicitly) — so neither needs a special case. The
   * right-drag's box follows the pointer the same way.
   */
  const onSweep = (event: React.PointerEvent<HTMLDivElement>): void => {
    const cell = cellUnder(under(event), event.currentTarget);
    if (cell === null) return;
    const held = live.current;
    if (held?.kind === 'erase') {
      if (held.to.row === cell.row && held.to.step === cell.step) return;
      put({ ...held, to: cell, left: true });
      return;
    }
    const row = rows[cell.row];
    if (held?.kind !== 'paint' || row === undefined) return;
    // ⚠ Each cell once, however often the pointer crosses it.
    if (held.swept.some((each) => each.pitch === row.pitch && each.step === cell.step)) return;
    put({ ...held, swept: [...held.swept, { pitch: row.pitch, step: cell.step }] });
  };

  /** ⛔ A velocity bar dragged: the lane's column under the pointer, and its height there. */
  const onLane = (event: React.PointerEvent<HTMLDivElement>, starting: boolean): void => {
    if (starting && event.button !== 0) return;
    const held = live.current;
    if (!starting && held?.kind !== 'vel') return;
    if (starting) byKeys.current = false;
    const column = under(event)?.closest<HTMLElement>('[data-vel-step]') ?? null;
    if (column === null || !event.currentTarget.contains(column)) {
      if (starting) put({ kind: 'vel', vels: {} });
      return;
    }
    const at = Number(column.dataset.velStep);
    const rect = column.getBoundingClientRect();
    const velocity = velocityAt(rect.top, rect.height, event.clientY);
    const vels = held?.kind === 'vel' && !starting ? held.vels : {};
    if (hitAt(laneIndex, at) === undefined || vels[at] === velocity) {
      if (starting) put({ kind: 'vel', vels });
      return;
    }
    put({ kind: 'vel', vels: { ...vels, [at]: velocity } });
  };

  /**
   * ⛔ **A lane column from the keyboard** — R5C-6, M3's closeout round five
   * (2026-10-31): the arrows move its bar (`velocityKey`), drawn as they are
   * pressed and written as ONE `setVelocities` when the key comes up, as a
   * drag is when the button does.
   */
  const onLaneKey = (
    event: React.KeyboardEvent<HTMLDivElement>,
    at: number,
    velocity: number,
  ): void => {
    const next = velocityKey(event.key, event.shiftKey, velocity);
    if (next === null) return;
    // ⚠ The arrows are the slider's here: no scroll, no transport, no nudge.
    event.preventDefault();
    event.stopPropagation();
    const held = live.current;
    // ⚠ Not over a gesture still in the hand: that one is the button's.
    if (held !== null && !byKeys.current) return;
    byKeys.current = true;
    const vels = held?.kind === 'vel' ? held.vels : {};
    put({ kind: 'vel', vels: { ...vels, [at]: next } });
  };

  /** ⛔ A gesture the KEYS made, let go — a lane's key coming up, or focus leaving. */
  const letGo = (): void => {
    const held = live.current;
    if (held === null || !byKeys.current) return;
    byKeys.current = false;
    live.current = null;
    setGesture(null);
    finish(held);
  };

  /**
   * ⛔ The swing turned: shown at once, written when the knob rests.
   *
   * ⛔⛔ **"No change" is measured against what the pattern HAS, or is about
   * to have** — R5-6, M3's closeout (2026-10-31). ▶ It was the swing this
   * render was drawn with, which is the old value until a write's answer
   * lands: turned up, rested, and turned back before the first answer came,
   * the way back read as no change and was never sent, and the pattern kept
   * the value the hand had left. ⚠ So the write still out wins, else the
   * store as it is when the knob rests.
   *
   * ⛔⛔ **…and both are THE TURNED PATTERN's** — F2P-2, round two of the same
   * review. ▶ "The store as it is when the knob rests" was the editor open
   * THEN: closed inside the rest, there was no view and "no swing" read as 0,
   * so a turn down to 0 was never sent; another clip opened inside the rest
   * was the one measured. ⚠ So the turn keeps its pattern and that pattern's
   * swing as it stood (`base`); at the rest the pattern's own write still out
   * wins, then the store if it still shows that pattern, then `base`.
   */
  const turnSwing = (value: number): void => {
    const amount = Math.round(Math.min(MAX_SWING, Math.max(0, value)));
    const source = view.sourceId;
    setSwingTurn({ source, amount });
    const base = swingSent.current.get(source) ?? view.swing;
    const settle = (): void => setSwingTurn((turn) => (turn?.source === source ? undefined : turn));
    const send = (): void => {
      const now = useEditor.getState().view;
      const standing =
        swingSent.current.get(source) ?? (now?.sourceId === source ? now.swing : base);
      if (amount === standing) {
        // ⚠ A write still out settles the knob when it answers.
        if (!swingSent.current.has(source)) settle();
        return;
      }
      swingSent.current.set(source, amount);
      void editorEdit({ do: 'setSwing', source, swing: amount }).finally(() => {
        // ⚠ A newer write is out: its answer settles the knob, not this one.
        if (swingSent.current.get(source) !== amount) return;
        swingSent.current.delete(source);
        // ⚠ And a turn still resting keeps showing itself.
        if (!resting.holds(source)) settle();
      });
    };
    resting.rest(source, send);
  };

  /** One lane's settings, written whole, with one of them changed. */
  const writeLane = (
    pitch: number,
    lane: EditorDrumLane | undefined,
    change: Partial<Pick<EditorDrumLane, 'muted' | 'soloed' | 'chokeGroup'>>,
  ): void => {
    void editorEdit({
      do: 'setDrumLane',
      track: view.track,
      pitch,
      name: lane?.name ?? '',
      muted: lane?.muted ?? false,
      chokeGroup: lane?.chokeGroup ?? null,
      soloed: lane?.soloed ?? false,
      ...change,
    });
  };

  /** ⛔ What a row is called — `voiceName`, the rack's answer too (TASK-387B). */
  const nameOf = (pitch: number, lane: EditorDrumLane | undefined, pad: EditorPad | undefined) =>
    voiceName(pitch, lane, pad, t);

  const erased = new Set(erasing(gesture).map((cell) => `${cell.row}:${cell.step}`));
  const lit = painted(gesture);
  const adding = gesture?.kind === 'paint' && gesture.adding;
  const shownSwing = swingTurn?.source === view.sourceId ? swingTurn.amount : swing;
  /** ⚠ A hit's velocity as drawn — on the lane's row, the drag's while one is held. */
  const dragged = gesture?.kind === 'vel' ? gesture.vels : undefined;
  const velocityShown = (row: number, at: number, hit: CellHit | undefined) =>
    (row === laneIndex ? dragged?.[at] : undefined) ?? hit?.note.velocity;
  /** ⚠ What the lane's sound is called — its heading and each column's name. */
  const laneVoice =
    laneRow === undefined ? '' : nameOf(laneRow, rows[laneIndex]?.lane, padOf(machine, laneRow));

  return (
    <div className="wavelyne-drums" data-testid="drum-grid">
      <div data-fluid-row className="wavelyne-roll-tools">
        <span className="wavelyne-roll-name" data-testid="drum-grid-name">
          {view.name}
        </span>

        {/* ⛔ **Note folding** — FR-021, carried from TASK-055. Shows only the
            voices this kit actually uses. ⚠ On or off, so the rendered switch
            (owner, 2026-10-06). */}
        <Toggle
          label={t('editor.foldVoices')}
          checked={folded}
          onChange={setFolded}
          testId="drum-fold"
        />

        {/* ⛔ **Swing**, 50–75 % — TASK-380A. Moves the off-beat sixteenths on
            the grid; a hit played off it stays where it was played. */}
        <Knob
          label={t('score:drums.seq.swing')}
          value={shownSwing}
          min={0}
          max={MAX_SWING}
          defaultValue={0}
          step={1}
          format={(value) => `${50 + Math.round(value)} %`}
          size={32}
          testId="drum-swing"
          onChange={turnSwing}
        />

        {/* ⛔ **The Drum Map** — TASK-380B: which piece each imported row
            plays, non-destructively. */}
        {view.drumMap !== null && (
          <button
            type="button"
            className="wavelyne-roll-button"
            aria-pressed={mapOpen}
            data-testid="drum-map-open"
            onClick={() => setMapOpen(!mapOpen)}
          >
            {t('score:drums.map.title')}
          </button>
        )}

        {/* ⛔ **Back to the piano roll**, for the same clip. The grid and the roll
            are two views of ONE set of notes — a producer must be able to see
            the same phrase either way without changing anything. */}
        <IconButton
          size="sm"
          glyph="pianoRoll"
          label={t('editor.asPianoRoll')}
          testId="drum-as-roll"
          onClick={() => {
            void editorEdit({ do: 'setDrumKit', track: view.track, on: false });
          }}
        />

        <span className="wavelyne-region-fill" aria-hidden="true" />
      </div>

      {mapOpen && view.drumMap !== null && <DrumMapPanel track={view.track} view={view.drumMap} />}

      <div
        className="wavelyne-drums-body"
        data-testid="drum-grid-body"
        data-gesture={gesture?.kind}
        onPointerMove={onSweep}
        // ⛔ The right button is the erase: no menu opens over it.
        onContextMenu={(event) => event.preventDefault()}
      >
        {rows.map((row, rowIndex) => {
          const muted = row.lane?.muted ?? false;
          const soloed = row.lane?.soloed ?? false;
          const pad = padOf(machine, row.pitch);
          const name = nameOf(row.pitch, row.lane, pad);
          return (
            <div
              key={row.pitch}
              className="wavelyne-drums-row"
              style={{ height: `${LANE_HEIGHT}px` }}
              data-testid={`drum-row-${row.pitch}`}
              data-muted={muted ? 'true' : 'false'}
            >
              <div className="wavelyne-drums-head">
                {/* ⛔ TASK-380A: the row whose velocities the lane below shows. */}
                <button
                  type="button"
                  className="wavelyne-drums-name"
                  aria-pressed={row.pitch === laneRow}
                  data-testid={`drum-name-${row.pitch}`}
                  title={t('score:drums.seq.velocity', { name })}
                  onClick={() => setLanePitch(row.pitch)}
                >
                  {name}
                </button>

                {/* ⛔ **A LANE mute** — the rest of the kit still plays. That is
                    the whole point of muting one voice, and it is why this is
                    not the track's mute. ⚠ The track's own M key, drawn
                    (`HardToggle`) — its LED lit when the voice is silent. */}
                <HardToggle
                  on={muted}
                  label={t('editor.muteVoice')}
                  data-testid={`drum-mute-${row.pitch}`}
                  title={t('editor.muteVoice')}
                  onClick={() => writeLane(row.pitch, row.lane, { muted: !muted })}
                >
                  M
                </HardToggle>

                {/* ⛔ **A LANE solo** — TASK-380A: while any voice is soloed, only
                    the soloed play, in playback, the export and the preview
                    alike (`track::kit_plays`). The drum machine's per-pad solo
                    has its one home here. */}
                <HardToggle
                  on={soloed}
                  label={t('editor.soloVoice')}
                  data-testid={`drum-solo-${row.pitch}`}
                  title={t('editor.soloVoice')}
                  onClick={() => writeLane(row.pitch, row.lane, { soloed: !soloed })}
                >
                  S
                </HardToggle>

                {/* ⛔ **The choke group** — a voice in a group silences every
                    other voice in it. The one thing a kit needs that a piano
                    roll has no idea about. ⚠ Numbered, because the number IS
                    the producer's label. ⛔ TASK-380A: on a drum machine's pad
                    it is the pad's own Choke control. */}
                <select
                  className="wavelyne-drums-choke"
                  value={pad === undefined ? (row.lane?.chokeGroup ?? '') : pad.choke || ''}
                  aria-label={t('editor.chokeGroup')}
                  data-testid={`drum-choke-${row.pitch}`}
                  onChange={(event) => {
                    const chosen = event.target.value;
                    const group = chosen === '' ? null : Number(chosen);
                    if (pad !== undefined) {
                      void editorEdit({
                        do: 'setPadChoke',
                        track: view.track,
                        pitch: row.pitch,
                        group,
                      });
                      return;
                    }
                    writeLane(row.pitch, row.lane, { chokeGroup: group });
                  }}
                >
                  <option value="">—</option>
                  {(pad === undefined ? LANE_GROUPS : PAD_GROUPS).map((group) => (
                    <option key={group} value={String(group)}>
                      {group}
                    </option>
                  ))}
                </select>
              </div>

              {/* ⚠ The step size rides on the element, so the automation lane
                  under the grid measures THESE steps — see `measureSteps`. */}
              <div className="wavelyne-drums-steps" data-step-ticks={step}>
                {Array.from({ length: steps }, (_, index) => {
                  const key = cellKey(row.pitch, index);
                  const hit = cells.get(key);
                  const fading = erased.has(`${rowIndex}:${index}`);
                  const shown = velocityShown(rowIndex, index, hit);
                  // ⛔ A cell a held paint crossed is drawn as the paint will
                  // leave it, before the one edit is sent.
                  const on = lit.has(key) ? adding : hit !== undefined && !fading;
                  return (
                    <button
                      key={key}
                      type="button"
                      className="wavelyne-drums-cell"
                      data-testid={`drum-cell-${row.pitch}-${index}`}
                      // ⚠ What the sweep reads back off the cell under the
                      // pointer — see `onSweep`.
                      data-drum-row={rowIndex}
                      data-drum-step={index}
                      data-on={on ? 'true' : 'false'}
                      data-state={fading ? 'erasing' : undefined}
                      // ⚠ **The beat this step falls on**, so the CSS can mark
                      // every fourth one without the component knowing a metre.
                      data-beat={index % 4 === 0 ? 'true' : 'false'}
                      aria-pressed={on}
                      aria-label={t('editor.step', { voice: name, step: index + 1 })}
                      onPointerDown={(event) => {
                        // ⛔ CRA5: NO `setPointerCapture`. A captured pointer
                        // tells no other cell it arrived, which is what killed
                        // the sweep — `onSweep` on the grid follows it instead.
                        if (event.button === 2) {
                          // ⛔ TASK-380A: the right button opens the erase box.
                          event.preventDefault();
                          // ⛔ R5C-9: no menu of the browser's own, wherever
                          // the button comes up.
                          menu.current?.stop();
                          menu.current = holdMenu();
                          const at = { row: rowIndex, step: index };
                          put({ kind: 'erase', from: at, to: at, left: false });
                          return;
                        }
                        // ⛔ CRA5: the LEFT button paints. Any other is a
                        // gesture nobody made.
                        if (event.button !== 0) return;
                        // ⛔ A sweep fills or clears, decided by the FIRST cell
                        // — dragging across a row must not toggle each one it
                        // passes, which would leave the row exactly as it was.
                        put({
                          kind: 'paint',
                          adding: hit === undefined,
                          swept: [{ pitch: row.pitch, step: index }],
                        });
                      }}
                      onClick={(event) => {
                        // ⛔ R5C-6: Enter or Space on a focused cell — a click
                        // with no pointer behind it (`detail` 0) — places or
                        // clears that one hit. ⚠ A pointer's click was painted
                        // on its press.
                        if (event.detail !== 0) return;
                        finish({
                          kind: 'paint',
                          adding: hit === undefined,
                          swept: [{ pitch: row.pitch, step: index }],
                        });
                      }}
                      onKeyDown={(event) => {
                        // ⛔ R6C-6: a held key places ONE hit. Chromium clicks
                        // a focused button again on every repeat of Enter
                        // (Space clicks on its keyup, and its repeats go too).
                        if (event.repeat && (event.key === 'Enter' || event.key === ' ')) {
                          event.preventDefault();
                        }
                      }}
                    >
                      {hit !== undefined && (
                        <span
                          className="wavelyne-drums-hit"
                          style={{ height: `${Math.round(((shown ?? 0) / 127) * 100)}%` }}
                          // ⛔ TASK-380A: a hit played off its step, marked.
                          data-off={hit.off < 0 ? 'early' : hit.off > 0 ? 'late' : undefined}
                          data-testid={`drum-hit-${row.pitch}-${index}`}
                        />
                      )}
                    </button>
                  );
                })}
              </div>
            </div>
          );
        })}
      </div>

      {/* ⛔ **The selected row's velocity lane** — TASK-380A. A drag across its
          bars is one `setVelocities`, sent when the button comes up. */}
      {laneRow !== undefined && (
        <div
          className="wavelyne-drums-row wavelyne-drums-lane"
          data-testid="drum-velocity-lane"
          onPointerDown={(event) => onLane(event, true)}
          onPointerMove={(event) => onLane(event, false)}
        >
          <div className="wavelyne-drums-head">
            <span className="wavelyne-drums-lane-name">
              {t('score:drums.seq.velocity', { name: laneVoice })}
            </span>
          </div>
          <div className="wavelyne-drums-steps">
            {Array.from({ length: steps }, (_, index) => {
              const hit = hitAt(laneIndex, index);
              const velocity = velocityShown(laneIndex, index, hit);
              return hit !== undefined && velocity !== undefined ? (
                // ⛔ R5C-6: a column with a hit is a slider — in the tab order,
                // named, its value said.
                <div
                  key={index}
                  className="wavelyne-drums-vel"
                  data-vel-step={index}
                  data-testid={`drum-vel-${index}`}
                  role="slider"
                  tabIndex={0}
                  aria-label={t('editor.stepVelocity', { voice: laneVoice, step: index + 1 })}
                  aria-orientation="vertical"
                  aria-valuemin={1}
                  aria-valuemax={127}
                  aria-valuenow={velocity}
                  onKeyDown={(event) => onLaneKey(event, index, velocity)}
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
                  key={index}
                  className="wavelyne-drums-vel"
                  data-vel-step={index}
                  data-testid={`drum-vel-${index}`}
                />
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}
