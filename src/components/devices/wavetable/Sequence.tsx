/**
 * ⛔⛔ **SEQUENCE: THE ARPEGGIATOR AND THE CLIPS** — TASK-674 (TASK-670's note stage, the face's
 * half). The arpeggiator's controls, and its pattern — the one its *Arp Pattern* names — lane by
 * lane (trigger, velocity, chance, octave, transpose, length, key), each lane its own length;
 * the clip sequencer's controls, and its clip — the one its *Clip Slot* names — on a grid of
 * sixteenths, each note held through its length (dragged longer or shorter), its velocity in a
 * lane under the grid, transposed or pulled to the grid in one press.
 *
 * ⛔ A step and a cell are real buttons: a trigger step cycles rest, note and tie (said in words
 * as well as drawn), a value step is a slider the arrows move, a clip cell is a toggle (the
 * toggles' four looks). Every change is one edit of the patch, one undo step.
 */

import { useRef, useState, type KeyboardEvent, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';

import type { ClipNoteView } from '../../../bindings/ClipNoteView';
import type { PatchEdit } from '../../../bindings/PatchEdit';
import type { PatchView } from '../../../bindings/PatchView';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { Group } from '../../kit/Panel';
import { Segmented } from '../../kit/Segmented';
import { pitchName } from '../../../lib/notes';
import { useFace, valueOf } from './face';
import {
  SIXTEENTH,
  TICKS_PER_BEAT,
  cellOf,
  covering,
  nextTrigger,
  resized,
  spanOf,
  toggled,
  velocityAt,
  withVelocity,
} from './clipGrid';
import { ARP_BLOCKS, CLIP_BLOCKS } from './layout';
import { Blocks } from './Sources';

/** The lanes, in the section's order, and each one's range. */
export const LANES = [
  { key: 'trigger', min: 0, max: 2 },
  { key: 'velocity', min: 1, max: 127 },
  { key: 'chance', min: 0, max: 100 },
  { key: 'octave', min: -4, max: 4 },
  { key: 'transpose', min: -24, max: 24 },
  { key: 'length', min: 10, max: 400 },
  { key: 'key', min: 0, max: 32 },
] as const;

/** How many pitches the clip grid shows. */
const ROWS = 13;

/** A lane's name. */
function laneName(t: TFunction, key: (typeof LANES)[number]['key']): string {
  switch (key) {
    case 'trigger':
      return t('wavetable.sequence.lanes.trigger');
    case 'velocity':
      return t('wavetable.sequence.lanes.velocity');
    case 'chance':
      return t('wavetable.sequence.lanes.chance');
    case 'octave':
      return t('wavetable.sequence.lanes.octave');
    case 'transpose':
      return t('wavetable.sequence.lanes.transpose');
    case 'length':
      return t('wavetable.sequence.lanes.length');
    default:
      return t('wavetable.sequence.lanes.key');
  }
}

/** A trigger step's state in words. */
function triggerWord(t: TFunction, value: number): string {
  if (value === 0) return t('wavetable.sequence.rest');
  if (value === 2) return t('wavetable.sequence.tie');
  return t('wavetable.sequence.note');
}

/** ⛔ One pattern's lanes. */
function PatternEditor({
  index,
  patch,
  edit,
}: {
  readonly index: number;
  readonly patch: PatchView | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
}) {
  const { t } = useTranslation();
  const [laneAt, setLaneAt] = useState(0);
  const pattern = patch?.patterns[index];
  const lane = LANES[laneAt] ?? LANES[0];
  const steps = pattern?.lanes[laneAt] ?? [];
  const send = (step: number, value: number) =>
    void edit({ op: 'patternStep', pattern: index, lane: laneAt, step, value });
  const onKey = (event: KeyboardEvent<HTMLElement>, step: number, value: number) => {
    const by = event.key === 'ArrowUp' ? 1 : event.key === 'ArrowDown' ? -1 : 0;
    if (by === 0) return;
    event.preventDefault();
    send(step, Math.max(lane.min, Math.min(lane.max, value + (event.shiftKey ? by * 10 : by))));
  };
  const onBar = (event: PointerEvent<HTMLElement>, step: number) => {
    if (event.button !== 0) return;
    const box = event.currentTarget.getBoundingClientRect();
    if (box.height === 0) return;
    const share = 1 - (event.clientY - box.top) / box.height;
    send(step, Math.round(lane.min + Math.max(0, Math.min(1, share)) * (lane.max - lane.min)));
  };
  if (pattern === undefined) return null;
  return (
    <Group label={t('wavetable.sequence.pattern', { n: index + 1 })} testId="wt-pattern">
      <div className="wavelyne-wt-controls">
        <Dropdown
          label={t('wavetable.sequence.lane')}
          testId="wt-pattern-lane"
          value={String(laneAt)}
          options={LANES.map((each, at) => ({ value: String(at), label: laneName(t, each.key) }))}
          onChange={(value) => setLaneAt(Number(value))}
        />
        <NumberField
          label={t('wavetable.sequence.steps')}
          value={steps.length}
          min={1}
          max={32}
          width="5em"
          testId="wt-pattern-length"
          onCommit={(length) =>
            void edit({ op: 'patternLength', pattern: index, lane: laneAt, length })
          }
        />
      </div>
      <div className="wavelyne-wt-steps" data-testid="wt-pattern-steps" data-lane={lane.key}>
        {steps.map((value, step) =>
          lane.key === 'trigger' ? (
            <button
              key={step}
              type="button"
              className="wavelyne-wt-step"
              data-state={value === 0 ? 'rest' : value === 2 ? 'tie' : 'note'}
              aria-label={t('wavetable.sequence.stepIs', {
                n: step + 1,
                what: triggerWord(t, value),
              })}
              data-testid={`wt-pattern-step-${String(step + 1)}`}
              onClick={() => send(step, nextTrigger(value))}
            >
              <span aria-hidden="true">{value === 0 ? '·' : value === 2 ? '—' : '●'}</span>
            </button>
          ) : (
            <span
              key={step}
              role="slider"
              tabIndex={0}
              className="wavelyne-wt-step wavelyne-wt-step-bar"
              aria-label={t('wavetable.sequence.stepN', { n: step + 1 })}
              aria-valuemin={lane.min}
              aria-valuemax={lane.max}
              aria-valuenow={value}
              data-testid={`wt-pattern-step-${String(step + 1)}`}
              onKeyDown={(event) => onKey(event, step, value)}
              onPointerDown={(event) => onBar(event, step)}
            >
              <span
                className="wavelyne-wt-step-fill"
                aria-hidden="true"
                style={{
                  blockSize: `${String(Math.round(((value - lane.min) / (lane.max - lane.min)) * 100))}%`,
                }}
              />
            </span>
          ),
        )}
      </div>
    </Group>
  );
}

/** The lengths a new note can be drawn at, sixteenths. */
const DRAW_LENGTHS = [1, 2, 4, 8, 16] as const;

/** A drawn length's name. */
function lengthName(t: TFunction, sixteenths: number): string {
  return sixteenths === 16 ? t('wavetable.clip.bar') : `1/${String(16 / sixteenths)}`;
}

/** The column under a point, from the cell it lies over — or `null`. */
function columnAt(x: number, y: number): number | null {
  // ⚠ A page with no layout (a test's) has no point to look under.
  const under =
    typeof document.elementFromPoint === 'function' ? document.elementFromPoint(x, y) : null;
  const cell = under?.closest<HTMLElement>('[data-column]');
  const column = cell?.dataset['column'];
  return column === undefined ? null : Number(column);
}

/**
 * ⛔ One clip, on a grid of sixteenths: each note held through the cells its length covers (drag
 * a note's first cell sideways to lengthen or shorten it, or Shift and the arrows), a new note
 * drawn at the length chosen, and a lane of velocities under the grid (drag a bar, or the
 * arrows). Every change is one edit (`setClip`), a drag's when the press lets go.
 */
function ClipEditor({
  index,
  patch,
  edit,
}: {
  readonly index: number;
  readonly patch: PatchView | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
}) {
  const { t } = useTranslation();
  const clip = patch?.clips[index];
  const lowest = clip?.notes.reduce((low, note) => Math.min(low, note.pitch), 127) ?? 60;
  const [base, setBase] = useState(clip !== undefined && clip.notes.length > 0 ? lowest : 60);
  const [drawLength, setDrawLength] = useState(1);
  const [draft, setDraft] = useState<readonly ClipNoteView[] | null>(null);
  const resizing = useRef<{ readonly note: ClipNoteView; readonly column: number } | null>(null);
  const painting = useRef(false);
  /** ⚠ A drag ends in a click too; the click after a drag does nothing. */
  const dragged = useRef(false);
  if (clip === undefined) return null;
  const notes = draft ?? clip.notes;
  const columns = Math.max(1, Math.min(64, Math.round(clip.length / SIXTEENTH)));
  const set = (next: readonly ClipNoteView[], length = clip.length) =>
    void edit({ op: 'setClip', clip: index, length, notes: [...next] });
  const template = `auto repeat(${String(columns)}, minmax(14px, 1fr))`;

  const onCellDown = (
    event: PointerEvent<HTMLButtonElement>,
    note: ClipNoteView,
    column: number,
  ) => {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    resizing.current = { note, column };
    dragged.current = false;
  };
  const onCellMove = (event: PointerEvent<HTMLButtonElement>) => {
    const held = resizing.current;
    if (held === null) return;
    const column = columnAt(event.clientX, event.clientY);
    if (column === null) return;
    const span = column - held.column + 1;
    if (span === spanOf(held.note) && !dragged.current) return;
    dragged.current = true;
    setDraft(resized(clip.notes, held.note, span, clip.length));
  };
  const onCellUp = () => {
    if (resizing.current === null) return;
    resizing.current = null;
    if (dragged.current && draft !== null) set(draft);
    setDraft(null);
  };
  const onCellKey = (event: KeyboardEvent<HTMLButtonElement>, note: ClipNoteView | undefined) => {
    if (note === undefined || !event.shiftKey) return;
    const by = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0;
    if (by === 0) return;
    event.preventDefault();
    set(resized(clip.notes, note, spanOf(note) + by, clip.length));
  };
  const velocityFrom = (event: PointerEvent<HTMLElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    return box.height > 0
      ? Math.round((1 - (event.clientY - box.top) / box.height) * 126 + 1)
      : null;
  };
  const onLaneDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    const column = columnAt(event.clientX, event.clientY);
    const velocity = velocityFrom(event);
    if (column === null || velocity === null || velocityAt(clip.notes, column) === undefined)
      return;
    event.currentTarget.setPointerCapture(event.pointerId);
    painting.current = true;
    setDraft(withVelocity(clip.notes, column, velocity));
  };
  const onLaneMove = (event: PointerEvent<HTMLDivElement>) => {
    if (!painting.current) return;
    const column = columnAt(event.clientX, event.clientY);
    const velocity = velocityFrom(event);
    if (column === null || velocity === null) return;
    setDraft((was) => withVelocity(was ?? clip.notes, column, velocity));
  };
  const onLaneUp = () => {
    if (!painting.current) return;
    painting.current = false;
    if (draft !== null) set(draft);
    setDraft(null);
  };
  const onVelocityKey = (event: KeyboardEvent<HTMLSpanElement>, column: number, now: number) => {
    const by = event.key === 'ArrowUp' ? 1 : event.key === 'ArrowDown' ? -1 : 0;
    if (by === 0) return;
    event.preventDefault();
    set(withVelocity(clip.notes, column, now + (event.shiftKey ? by * 10 : by)));
  };

  return (
    <Group label={t('wavetable.sequence.clip', { n: index + 1 })} testId="wt-clip">
      <div className="wavelyne-wt-controls">
        <NumberField
          label={t('wavetable.sequence.beats')}
          value={clip.length / TICKS_PER_BEAT}
          min={0.25}
          max={64}
          step={0.25}
          width="6em"
          testId="wt-clip-length"
          onCommit={(beats) => {
            const length = Math.round(beats * TICKS_PER_BEAT);
            set(
              clip.notes
                .filter((note) => note.start < length)
                .map((note) => ({ ...note, length: Math.min(note.length, length - note.start) })),
              length,
            );
          }}
        />
        <Segmented
          label={t('wavetable.clip.drawLength')}
          showLabel
          testId="wt-clip-draw-length"
          value={String(drawLength)}
          options={DRAW_LENGTHS.map((each) => ({
            value: String(each),
            label: lengthName(t, each),
          }))}
          onChange={(value) => setDrawLength(Number(value))}
        />
        <IconButton
          glyph="stepLess"
          size="sm"
          label={t('wavetable.sequence.down')}
          testId="wt-clip-down"
          onClick={() => void edit({ op: 'transposeClip', clip: index, semitones: -1 })}
        />
        <IconButton
          glyph="stepMore"
          size="sm"
          label={t('wavetable.sequence.up')}
          testId="wt-clip-up"
          onClick={() => void edit({ op: 'transposeClip', clip: index, semitones: 1 })}
        />
        <IconButton
          glyph="quantize"
          size="sm"
          label={t('wavetable.sequence.quantise')}
          testId="wt-clip-quantise"
          onClick={() =>
            void edit({ op: 'quantiseClip', clip: index, grid: SIXTEENTH, strength: 1 })
          }
        />
        <IconButton
          glyph="trash"
          size="sm"
          label={t('wavetable.sequence.clear')}
          testId="wt-clip-clear"
          disabled={clip.notes.length === 0}
          onClick={() => set([])}
        />
        <IconButton
          glyph="zoomOut"
          size="sm"
          label={t('wavetable.sequence.lower')}
          testId="wt-clip-lower"
          disabled={base <= 0}
          onClick={() => setBase((b) => Math.max(0, b - 12))}
        />
        <IconButton
          glyph="zoomIn"
          size="sm"
          label={t('wavetable.sequence.higher')}
          testId="wt-clip-higher"
          disabled={base + ROWS > 127}
          onClick={() => setBase((b) => Math.min(127 - ROWS + 1, b + 12))}
        />
      </div>
      <p className="wavelyne-wt-note">{t('wavetable.clip.hint')}</p>
      <div
        className="wavelyne-wt-clip-grid"
        role="grid"
        aria-label={t('wavetable.sequence.grid', { n: index + 1 })}
        data-testid="wt-clip-grid"
        style={{ gridTemplateColumns: template }}
      >
        {Array.from({ length: ROWS }, (_, row) => {
          const pitch = base + ROWS - 1 - row;
          return (
            <div key={pitch} role="row" className="wavelyne-wt-clip-row">
              <span role="rowheader" className="wavelyne-wt-clip-pitch">
                {pitchName(pitch)}
              </span>
              {Array.from({ length: columns }, (_, column) => {
                const state = cellOf(notes, column, pitch);
                const note = covering(notes, column, pitch);
                const said =
                  note === undefined
                    ? t('wavetable.sequence.cell', { pitch: pitchName(pitch), step: column + 1 })
                    : state === 'start'
                      ? t('wavetable.clip.noteCell', {
                          pitch: pitchName(pitch),
                          step: column + 1,
                          length: spanOf(note),
                          velocity: note.velocity,
                        })
                      : t('wavetable.clip.heldCell', {
                          pitch: pitchName(pitch),
                          step: column + 1,
                          from: Math.floor(note.start / SIXTEENTH) + 1,
                        });
                return (
                  <span key={column} role="gridcell">
                    <button
                      type="button"
                      className="wavelyne-wt-cell"
                      aria-pressed={state !== 'off'}
                      aria-label={said}
                      data-beat={column % 4 === 0 ? 'true' : undefined}
                      data-held={state === 'held' ? 'true' : undefined}
                      data-column={column}
                      data-testid={`wt-clip-cell-${String(pitch)}-${String(column + 1)}`}
                      onPointerDown={(event) => {
                        if (state === 'start' && note !== undefined)
                          onCellDown(event, note, column);
                      }}
                      onPointerMove={onCellMove}
                      onPointerUp={onCellUp}
                      onPointerCancel={onCellUp}
                      onKeyDown={(event) => onCellKey(event, state === 'start' ? note : undefined)}
                      onClick={() => {
                        if (dragged.current) {
                          dragged.current = false;
                          return;
                        }
                        set(toggled(clip.notes, column, pitch, drawLength, clip.length));
                      }}
                    />
                  </span>
                );
              })}
            </div>
          );
        })}
      </div>
      <div
        className="wavelyne-wt-velocity-lane"
        role="group"
        aria-label={t('wavetable.clip.velocities')}
        data-testid="wt-clip-velocities"
        style={{ gridTemplateColumns: template }}
        onPointerDown={onLaneDown}
        onPointerMove={onLaneMove}
        onPointerUp={onLaneUp}
        onPointerCancel={onLaneUp}
      >
        <span className="wavelyne-wt-clip-pitch" aria-hidden="true">
          {t('wavetable.clip.velocity')}
        </span>
        {Array.from({ length: columns }, (_, column) => {
          const velocity = velocityAt(notes, column);
          if (velocity === undefined) {
            return (
              <span key={column} data-column={column} className="wavelyne-wt-velocity-slot" />
            );
          }
          return (
            <span key={column} data-column={column} className="wavelyne-wt-velocity-slot">
              <span
                role="slider"
                tabIndex={0}
                className="wavelyne-wt-velocity-bar"
                aria-label={t('wavetable.clip.velocityAt', { step: column + 1 })}
                aria-valuemin={1}
                aria-valuemax={127}
                aria-valuenow={velocity}
                data-testid={`wt-clip-velocity-${String(column + 1)}`}
                onKeyDown={(event) => onVelocityKey(event, column, velocity)}
              >
                <span
                  className="wavelyne-wt-velocity-fill"
                  aria-hidden="true"
                  style={{ blockSize: `${String(Math.round((velocity / 127) * 100))}%` }}
                />
              </span>
            </span>
          );
        })}
      </div>
    </Group>
  );
}

/** ⛔⛔ **The sequence section.** */
export function SequenceSection({
  patch,
  edit,
}: {
  readonly patch: PatchView | null;
  readonly edit: (edit: PatchEdit) => Promise<void>;
}) {
  const { t } = useTranslation();
  const { byId } = useFace();
  const pattern = Math.max(0, Math.round(valueOf(byId, 'arp_pattern', 1)) - 1);
  const clip = Math.max(0, Math.round(valueOf(byId, 'clip_slot', 1)) - 1);
  return (
    <div className="wavelyne-wt-sequence" data-testid="wt-sequence">
      <section aria-label={t('wavetable.sequence.arp')} data-testid="wt-arp">
        <Blocks blocks={ARP_BLOCKS} testId="wt-arp-blocks" />
        <PatternEditor index={pattern} patch={patch} edit={edit} />
      </section>
      <section aria-label={t('wavetable.sequence.clips')} data-testid="wt-clips">
        <Blocks blocks={CLIP_BLOCKS} testId="wt-clip-blocks" />
        <ClipEditor key={clip} index={clip} patch={patch} edit={edit} />
      </section>
    </div>
  );
}
