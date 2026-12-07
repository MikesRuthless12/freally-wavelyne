/**
 * ⛔⛔ **THE PAN AND FINE-PITCH LANES** — TASK-437R (FL Studio's piano roll edits a note's pan
 * and its fine pitch in the lanes under it; this roll drew velocity, range and chance only).
 *
 * One bar per note, either side of a middle line: pan from hard left at the bottom to hard
 * right at the top, fine pitch from a semitone flat to a semitone sharp. ⚠ The surface is
 * `NoteLane`'s; a sweep is ONE `setNoteValues` edit. ⚠ The numbers are the note's own
 * (`Note::pan`, `Note::fine`, TASK-398C) — heard by the stock instruments that play samples,
 * as the Pattern Rack's graph already draws them.
 *
 * ⛔ TASK-437T adds three seven-bit lanes on the same surface: **release velocity** (how hard
 * each note is let go, FL Studio's *release*; MIDI's 64 where nobody set one), **Mod X** (the
 * mod wheel at each note's strike) and **Mod Y** (channel pressure at it).
 *
 * ⚠ Each lane's range and reading are the note properties dialog's own (`NOTE_NUMBER_RANGE`,
 * `numberOf`), so a lane and the dialog cannot disagree about a note.
 */

import { useTranslation } from 'react-i18next';

import type { NoteValueField } from '../../../bindings/NoteValueField';
import { NOTE_NUMBER_RANGE, numberOf, setNoteValues, type NoteNumber } from '../../../state/editor';

import { NoteLane } from './NoteLane';

/** One of a note's own numbers, as a lane: which it is, how the seam names it, and its words. */
interface ValueLaneProps {
  readonly number: NoteNumber;
  readonly field: NoteValueField;
  readonly testId: string;
  readonly label: string;
  readonly hint: string;
}

function ValueLane({ number, field, testId, label, hint }: ValueLaneProps) {
  const { t } = useTranslation();
  const { min, max } = NOTE_NUMBER_RANGE[number];
  return (
    <NoteLane
      read={(note) => numberOf(note, number)}
      min={min}
      max={max}
      commit={(changed) => {
        void setNoteValues(
          field,
          changed.map(([note, value]) => ({ note, value })),
        );
      }}
      testId={testId}
      label={t(label)}
      hint={t(hint)}
    />
  );
}

export function PanLane() {
  return (
    <ValueLane
      number="pan"
      field="pan"
      testId="roll-pan-lane"
      label="editor.panLane"
      hint="hints.panLane"
    />
  );
}

export function FineLane() {
  return (
    <ValueLane
      number="fine"
      field="fine"
      testId="roll-fine-lane"
      label="editor.fineLane"
      hint="hints.fineLane"
    />
  );
}

export function ReleaseLane() {
  return (
    <ValueLane
      number="release"
      field="releaseVelocity"
      testId="roll-release-lane"
      label="editor.releaseLane"
      hint="hints.releaseLane"
    />
  );
}

export function ModXLane() {
  return (
    <ValueLane
      number="modX"
      field="modX"
      testId="roll-modx-lane"
      label="editor.modXLane"
      hint="hints.modXLane"
    />
  );
}

export function ModYLane() {
  return (
    <ValueLane
      number="modY"
      field="modY"
      testId="roll-mody-lane"
      label="editor.modYLane"
      hint="hints.modYLane"
    />
  );
}
