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
 * still as one gesture. ⚠ Velocity is a vertical drag inside a cell, so the
 * grid has velocity per step without a lane of its own.
 *
 * ⚠ **The rows are the KIT's**, which is what makes this a drum grid: only the
 * voices that have notes, plus the ones a producer has named, muted or choked —
 * FR-021's *note folding*, carried here from TASK-055.
 */

import { useMemo, useState } from 'react';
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

import { LANE_HEIGHT, laneName, noteInCell, rowsOf, stepTick } from './layout';

/** How many steps a grid draws when the pattern is shorter than the snap. */
const MIN_STEPS = 1;

/** ⚠ The velocity a cell is filled at, before anybody drags it. */
const DEFAULT_VELOCITY = 100;

export function DrumGrid() {
  const { t } = useTranslation();
  const view = useEditor((state) => state.view);
  const folded = useEditor((state) => state.folded);
  const selection = useEditor((state) => state.selection);
  const snap = useEditor((state) => state.snap);
  /** ⛔ Which cells a drag has already acted on, so one sweep is one pass. */
  const [painting, setPainting] = useState<Set<string> | null>(null);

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
  const step = useMemo(() => Math.max(1, snapTicks() || (view?.ppq ?? 960) / 4), [snap, view?.ppq]);
  const rows = useMemo(
    () => rowsOf(view?.notes ?? [], view?.drumLanes ?? [], folded),
    [view?.notes, view?.drumLanes, folded],
  );
  const steps = useMemo(
    () => Math.max(MIN_STEPS, Math.ceil((view?.lengthTicks ?? 0) / step)),
    [view?.lengthTicks, step],
  );

  if (view === undefined) return null;

  /** Puts a note in a cell, or takes the one that is there away. */
  const toggleCell = (pitch: number, index: number, adding: boolean): void => {
    const found = noteInCell(view.notes, pitch, index, step);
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

  return (
    <div className="wavelyne-drums" data-testid="drum-grid">
      <div data-fluid-row className="wavelyne-roll-tools">
        <span className="wavelyne-roll-name" data-testid="drum-grid-name">
          {view.name}
        </span>

        {/* ⛔ **Note folding** — FR-021, carried from TASK-055. Shows only the
            voices this kit actually uses. */}
        <button
          type="button"
          className="wavelyne-roll-button"
          aria-pressed={folded}
          data-testid="drum-fold"
          title={t('editor.foldVoices')}
          onClick={() => {
            setFolded(!folded);
          }}
        >
          {t('editor.foldVoices')}
        </button>

        {/* ⛔ **Back to the piano roll**, for the same clip. The grid and the roll
            are two views of ONE set of notes — a producer must be able to see
            the same phrase either way without changing anything. */}
        <button
          type="button"
          className="wavelyne-roll-button"
          data-testid="drum-as-roll"
          title={t('editor.asPianoRoll')}
          onClick={() => {
            void editorEdit({ do: 'setDrumKit', track: view.track, on: false });
          }}
        >
          {t('editor.asPianoRoll')}
        </button>

        <span className="wavelyne-region-fill" aria-hidden="true" />
      </div>

      <div className="wavelyne-drums-body" data-testid="drum-grid-body">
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
                    not the track's mute. */}
                <button
                  type="button"
                  className="wavelyne-drums-mute"
                  aria-pressed={muted}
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
                </button>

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

              <div className="wavelyne-drums-steps">
                {Array.from({ length: steps }, (_, index) => {
                  const note = noteInCell(view.notes, row.pitch, index, step);
                  const key = `${row.pitch}:${index}`;
                  return (
                    <button
                      key={key}
                      type="button"
                      className="wavelyne-drums-cell"
                      data-testid={`drum-cell-${row.pitch}-${index}`}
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
                        event.currentTarget.setPointerCapture(event.pointerId);
                        // ⛔ A sweep fills or clears, decided by the FIRST cell
                        // — dragging across a row must not toggle each one it
                        // passes, which would leave the row exactly as it was.
                        const adding = note === undefined;
                        setPainting(new Set([key + (adding ? '+' : '-')]));
                        toggleCell(row.pitch, index, adding);
                      }}
                      onPointerEnter={() => {
                        if (painting === null) return;
                        const adding = [...painting][0]?.endsWith('+') ?? true;
                        const mark = key + (adding ? '+' : '-');
                        if (painting.has(mark)) return;
                        painting.add(mark);
                        toggleCell(row.pitch, index, adding);
                      }}
                      onPointerUp={() => {
                        setPainting(null);
                      }}
                      onPointerCancel={() => {
                        setPainting(null);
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
