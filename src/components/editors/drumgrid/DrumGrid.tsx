/**
 * ⛔ **The drum grid** — TASK-057, FR-021.
 *
 * ⛔ **Same gestures, same shortcuts, same undo granularity as the piano roll.**
 * That is the roadmap's requirement and it is met by using the roll's own store
 * and the roll's own commands: this surface adds a *shape* — steps and voices —
 * and no second implementation of anything.
 *
 * ⛔ **A cell is one press.** Click an empty cell and a note appears; click a
 * filled one and it goes. Drag across cells and every one of them is filled,
 * still as one gesture. ⚠ Velocity is SHOWN here and not edited: a filled cell
 * is shaded by its note's velocity, and changing it is the piano roll's
 * velocity lane — the same notes, one button away.
 *
 * ⚠ **The rows are the KIT's**, which is what makes this a drum grid: only the
 * voices that have notes, plus the ones a producer has named, muted or choked —
 * FR-021's *note folding*, carried here from TASK-055.
 */

import { useEffect, useMemo, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import type { EditorNote } from '../../../bindings/EditorNote';
import {
  edit as editorEdit,
  editNotes,
  selectNotes,
  setFolded,
  snapTicks,
  useEditor,
} from '../../../state/editor';

import { Toggle } from '../../controls/Toggle';
import { HardButton, HardToggle } from '../../hardware/HardButton';
import {
  LANE_HEIGHT,
  cellKey,
  laneName,
  notesByCell,
  rowsOf,
  stepCount,
  stepTick,
  stepTicksFor,
} from './layout';

/** ⚠ The velocity a cell is filled at. */
const DEFAULT_VELOCITY = 100;

export function DrumGrid() {
  const { t } = useTranslation();
  const view = useEditor((state) => state.view);
  const folded = useEditor((state) => state.folded);
  const selection = useEditor((state) => state.selection);
  const snap = useEditor((state) => state.snap);
  /**
   * ⛔ **The sweep in flight**: whether it fills or clears, and which cells it
   * has already acted on, so one sweep is one pass.
   *
   * ⚠ **A ref, not state.** Nothing drawn reads it — only the handlers do — and
   * as state it re-rendered the whole grid at the press and at the release.
   */
  const painting = useRef<{ readonly adding: boolean; readonly seen: Set<string> } | null>(null);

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
  const rows = useMemo(
    () => rowsOf(view?.notes ?? [], view?.drumLanes ?? [], folded),
    [view?.notes, view?.drumLanes, folded],
  );
  const steps = useMemo(() => stepCount(view?.lengthTicks ?? 0, step), [view?.lengthTicks, step]);
  // ⚠ **One pass over the notes, not one per cell.** A render draws every step
  // of every voice, and asking the notes cell by cell was a scan of the whole
  // pattern for each of them — see `notesByCell`.
  const cells = useMemo(() => notesByCell(view?.notes ?? [], step), [view?.notes, step]);

  // ⛔ **The sweep ends on ANY release, wherever it happens** — CRA5. A cell no
  // longer captures the pointer (see `onPointerDown` below), so a release off
  // the grid reaches no cell; the window hears every one.
  useEffect(() => {
    const end = (): void => {
      painting.current = null;
    };
    window.addEventListener('pointerup', end);
    window.addEventListener('pointercancel', end);
    return () => {
      window.removeEventListener('pointerup', end);
      window.removeEventListener('pointercancel', end);
    };
  }, []);

  if (view === undefined) return null;

  /** Puts a note in a cell, or takes the one that is there away. */
  const toggleCell = (pitch: number, index: number, adding: boolean): void => {
    const found = cells.get(cellKey(pitch, index));
    if (found !== undefined) {
      if (adding) return;
      selectNotes(selection.filter((id) => id !== found.id));
      void editNotes((source) => ({ do: 'removeNotes', source, notes: [found.id] }));
      return;
    }
    if (!adding) return;
    void editNotes((source) => ({
      do: 'addNotes',
      source,
      notes: [
        {
          startTick: stepTick(index, step),
          lengthTicks: step,
          pitch,
          velocity: DEFAULT_VELOCITY,
        },
      ],
    }));
  };

  /** ⚠ How hard a step is struck, as a fraction, so the cell can shade it. */
  const shadeOf = (note: EditorNote): number => Math.max(0.25, note.velocity / 127);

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
   * touch, which captures implicitly) — so neither needs a special case.
   */
  const onSweep = (event: React.PointerEvent<HTMLDivElement>): void => {
    const sweep = painting.current;
    if (sweep === null) return;
    const found =
      typeof document.elementFromPoint === 'function'
        ? document.elementFromPoint(event.clientX, event.clientY)
        : event.target;
    const cell = found instanceof Element ? found.closest<HTMLElement>('[data-drum-step]') : null;
    if (cell === null || !event.currentTarget.contains(cell)) return;
    const pitch = Number(cell.dataset.drumPitch);
    const index = Number(cell.dataset.drumStep);
    if (!Number.isInteger(pitch) || !Number.isInteger(index)) return;
    const key = cellKey(pitch, index);
    if (sweep.seen.has(key)) return;
    sweep.seen.add(key);
    toggleCell(pitch, index, sweep.adding);
  };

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

        {/* ⛔ **Back to the piano roll**, for the same clip. The grid and the roll
            are two views of ONE set of notes — a producer must be able to see
            the same phrase either way without changing anything. */}
        <HardButton
          data-testid="drum-as-roll"
          title={t('editor.asPianoRoll')}
          onClick={() => {
            void editorEdit({ do: 'setDrumKit', track: view.track, on: false });
          }}
        >
          {t('editor.asPianoRoll')}
        </HardButton>

        <span className="wavelyne-region-fill" aria-hidden="true" />
      </div>

      <div className="wavelyne-drums-body" data-testid="drum-grid-body" onPointerMove={onSweep}>
        {rows.map((row) => {
          const muted = row.lane?.muted ?? false;
          return (
            <div
              key={row.pitch}
              className="wavelyne-drums-row"
              style={{ height: `${LANE_HEIGHT}px` }}
              data-testid={`drum-row-${row.pitch}`}
              data-muted={muted ? 'true' : 'false'}
            >
              <div className="wavelyne-drums-head">
                <span className="wavelyne-drums-name">{laneName(row.pitch, row.lane)}</span>

                {/* ⛔ **A LANE mute** — the rest of the kit still plays. That is
                    the whole point of muting one voice, and it is why this is
                    not the track's mute. ⚠ The track's own M key, drawn
                    (`HardToggle`) — its LED lit when the voice is silent. */}
                <HardToggle
                  on={muted}
                  label={t('editor.muteVoice')}
                  data-testid={`drum-mute-${row.pitch}`}
                  title={t('editor.muteVoice')}
                  onClick={() => {
                    void editorEdit({
                      do: 'setDrumLane',
                      track: view.track,
                      pitch: row.pitch,
                      name: row.lane?.name ?? '',
                      muted: !muted,
                      chokeGroup: row.lane?.chokeGroup ?? null,
                    });
                  }}
                >
                  M
                </HardToggle>

                {/* ⛔ **The choke group** — a voice in a group silences every
                    other voice in it. The one thing a kit needs that a piano
                    roll has no idea about. ⚠ Numbered, because the number IS
                    the producer's label. */}
                <select
                  className="wavelyne-drums-choke"
                  value={row.lane?.chokeGroup ?? ''}
                  aria-label={t('editor.chokeGroup')}
                  data-testid={`drum-choke-${row.pitch}`}
                  onChange={(event) => {
                    const chosen = event.target.value;
                    void editorEdit({
                      do: 'setDrumLane',
                      track: view.track,
                      pitch: row.pitch,
                      name: row.lane?.name ?? '',
                      muted,
                      chokeGroup: chosen === '' ? null : Number(chosen),
                    });
                  }}
                >
                  <option value="">—</option>
                  {[1, 2, 3, 4].map((group) => (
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
                  const note = cells.get(key);
                  return (
                    <button
                      key={key}
                      type="button"
                      className="wavelyne-drums-cell"
                      data-testid={`drum-cell-${row.pitch}-${index}`}
                      // ⚠ What the sweep reads back off the cell under the
                      // pointer — see `onSweep`.
                      data-drum-pitch={row.pitch}
                      data-drum-step={index}
                      data-on={note === undefined ? 'false' : 'true'}
                      // ⚠ **The beat this step falls on**, so the CSS can mark
                      // every fourth one without the component knowing a metre.
                      data-beat={index % 4 === 0 ? 'true' : 'false'}
                      aria-pressed={note !== undefined}
                      aria-label={t('editor.step', {
                        voice: laneName(row.pitch, row.lane),
                        step: index + 1,
                      })}
                      style={note === undefined ? undefined : { opacity: shadeOf(note) }}
                      onPointerDown={(event) => {
                        // ⛔ CRA5: the LEFT button only. A right-click opens a
                        // menu, and a hit appearing under it is a gesture
                        // nobody made.
                        if (event.button !== 0) return;
                        // ⛔ CRA5: NO `setPointerCapture`. A captured pointer
                        // tells no other cell it arrived, which is what killed
                        // the sweep — `onSweep` on the grid follows it instead.
                        // ⛔ A sweep fills or clears, decided by the FIRST cell
                        // — dragging across a row must not toggle each one it
                        // passes, which would leave the row exactly as it was.
                        const adding = note === undefined;
                        painting.current = { adding, seen: new Set([key]) };
                        toggleCell(row.pitch, index, adding);
                      }}
                    />
                  );
                })}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
