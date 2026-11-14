/**
 * ⛔⛔ **SEQUENCE: THE ARPEGGIATOR AND THE CLIPS** — TASK-674 (TASK-670's note stage, the face's
 * half). The arpeggiator's controls, and its pattern — the one its *Arp Pattern* names — lane by
 * lane (trigger, velocity, chance, octave, transpose, length, key), each lane its own length;
 * the clip sequencer's controls, and its clip — the one its *Clip Slot* names — on a grid of
 * sixteenths, transposed or pulled to the grid in one press.
 *
 * ⛔ A step and a cell are real buttons: a trigger step cycles rest, note and tie (said in words
 * as well as drawn), a value step is a slider the arrows move, a clip cell is a toggle (the
 * toggles' four looks). Every change is one edit of the patch, one undo step.
 */

import { useState, type KeyboardEvent, type PointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';

import type { ClipNoteView } from '../../../bindings/ClipNoteView';
import type { PatchEdit } from '../../../bindings/PatchEdit';
import type { PatchView } from '../../../bindings/PatchView';
import { Dropdown } from '../../kit/Dropdown';
import { IconButton } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { Group } from '../../kit/Panel';
import { pitchName } from '../../../lib/notes';
import { useFace, valueOf } from './controls';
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

/** Ticks a beat, and a sixteenth's. */
export const TICKS_PER_BEAT = 96;
export const SIXTEENTH = TICKS_PER_BEAT / 4;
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

/** ⛔ The next state of a trigger step: rest → note → tie → rest. */
export function nextTrigger(value: number): number {
  return (value + 1) % 3;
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

/** ⛔ Whether a clip has a note starting in sixteenth `column` on `pitch`. */
export function noteAt(notes: readonly ClipNoteView[], column: number, pitch: number): boolean {
  return notes.some(
    (note) =>
      note.pitch === pitch &&
      note.start >= column * SIXTEENTH &&
      note.start < (column + 1) * SIXTEENTH,
  );
}

/** ⛔ A clip's notes with the cell at `column` and `pitch` turned on or off. */
export function toggled(
  notes: readonly ClipNoteView[],
  column: number,
  pitch: number,
): ClipNoteView[] {
  if (noteAt(notes, column, pitch)) {
    return notes.filter(
      (note) =>
        !(
          note.pitch === pitch &&
          note.start >= column * SIXTEENTH &&
          note.start < (column + 1) * SIXTEENTH
        ),
    );
  }
  return [...notes, { start: column * SIXTEENTH, length: SIXTEENTH, pitch, velocity: 100 }];
}

/** ⛔ One clip, on a grid of sixteenths. */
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
  if (clip === undefined) return null;
  const columns = Math.max(1, Math.min(64, Math.round(clip.length / SIXTEENTH)));
  const set = (notes: readonly ClipNoteView[], length = clip.length) =>
    void edit({ op: 'setClip', clip: index, length, notes: [...notes] });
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
              clip.notes.filter((note) => note.start < length),
              length,
            );
          }}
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
      <div
        className="wavelyne-wt-clip-grid"
        role="grid"
        aria-label={t('wavetable.sequence.grid', { n: index + 1 })}
        data-testid="wt-clip-grid"
        style={{ gridTemplateColumns: `auto repeat(${String(columns)}, minmax(14px, 1fr))` }}
      >
        {Array.from({ length: ROWS }, (_, row) => {
          const pitch = base + ROWS - 1 - row;
          return (
            <div key={pitch} role="row" className="wavelyne-wt-clip-row">
              <span role="rowheader" className="wavelyne-wt-clip-pitch">
                {pitchName(pitch)}
              </span>
              {Array.from({ length: columns }, (_, column) => {
                const on = noteAt(clip.notes, column, pitch);
                return (
                  <span key={column} role="gridcell">
                    <button
                      type="button"
                      className="wavelyne-wt-cell"
                      aria-pressed={on}
                      aria-label={t('wavetable.sequence.cell', {
                        pitch: pitchName(pitch),
                        step: column + 1,
                      })}
                      data-beat={column % 4 === 0 ? 'true' : undefined}
                      data-testid={`wt-clip-cell-${String(pitch)}-${String(column + 1)}`}
                      onClick={() => set(toggled(clip.notes, column, pitch))}
                    />
                  </span>
                );
              })}
            </div>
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
