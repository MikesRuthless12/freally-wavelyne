/**
 * ⛔⛔ **THE USER'S CHORDS: EIGHT SLOTS, BUILT BY NOTES** — TASK-448 (Freally Playmaker's plan, its
 * FR-007: *"editor works with mouse, keyboard and switch"*; its TASK-057: *"edit by toggling
 * intervals on a large grid"*).
 *
 * ▶ A slot chosen is **recalled** into the editor; its notes are toggled on a grid of three
 * octaves round the root (an octave below for a drop voicing, the root's, the one above), six at
 * most; it is **named** and **saved** — one undo step — and **played**: the Shape control turned to
 * that slot. Every control here is a real button, reached by Tab and by the scan; the name is the
 * one field typed.
 *
 * ⚠ The draft is the editor's until it is saved: toggling a note changes nothing the device plays.
 */

import { useTranslation } from 'react-i18next';

import type { UserChord } from '../../../bindings/UserChord';
import { IconButton, IconToggle } from '../../kit/IconButton';
import { Group, LedWord } from '../../kit/Panel';

import { MAX_NAME, MAX_NOTES, NOTE_ROWS, noteName } from './library';
import { scanMark, type Lit } from './scan';

interface Props {
  readonly slot: number;
  readonly slots: readonly (UserChord | null)[];
  readonly slotName: (at: number) => string;
  readonly draft: UserChord;
  /** Whether the draft is a chord the slot does not hold yet. */
  readonly canSave: boolean;
  /** Whether the chosen slot holds a chord. */
  readonly saved: boolean;
  readonly lit: Lit | null;
  readonly onSlot: (at: number) => void;
  readonly onName: (name: string) => void;
  readonly onNote: (semitones: number) => void;
  readonly onSave: () => void;
  readonly onUse: () => void;
  readonly onClear: () => void;
}

export function ChordLibraryEditor({
  slot,
  slots,
  slotName,
  draft,
  canSave,
  saved,
  lit,
  onSlot,
  onName,
  onNote,
  onSave,
  onUse,
  onClear,
}: Props) {
  const { t } = useTranslation();
  const n = slot + 1;
  const full = draft.intervals.length >= MAX_NOTES;
  return (
    <Group label={t('chordTrigger.library')} testId="chord-trigger-library">
      <div
        role="group"
        aria-label={t('chordTrigger.slots')}
        className="wavelyne-chordtrigger-slots"
        data-scan={scanMark(lit, 'scan-slots', 'group')}
      >
        {slots.map((_, at) => (
          <button
            // ⚠ Positions, not ids: the eight slots are places, never reordered.
            key={`slot-${String(at)}`}
            type="button"
            className="wavelyne-chordtrigger-slot"
            aria-pressed={at === slot}
            data-testid={`chord-trigger-slot-${String(at + 1)}`}
            data-scan={scanMark(lit, `slot-${String(at)}`, 'item')}
            data-tip={slotName(at)}
            onClick={() => {
              onSlot(at);
            }}
          >
            <span className="wavelyne-chordtrigger-slot-n" aria-hidden="true">
              {at + 1}
            </span>
            <span className="wavelyne-chordtrigger-slot-name">{slotName(at)}</span>
          </button>
        ))}
      </div>
      <input
        type="text"
        className="wavelyne-chordtrigger-name"
        value={draft.name}
        maxLength={MAX_NAME}
        aria-label={t('chordTrigger.name')}
        placeholder={t('chordTrigger.slot', { n })}
        data-testid="chord-trigger-name"
        onChange={(event) => {
          onName(event.target.value);
        }}
        onKeyDown={(event) => {
          // ⚠ Typed letters are the name's, never the page's shortcuts.
          event.stopPropagation();
        }}
      />
      <div className="wavelyne-chordtrigger-grid">
        {NOTE_ROWS.map((row, index) => (
          <div
            key={`row-${String(index)}`}
            role="group"
            aria-label={t(`chordTrigger.rows.${String(index)}`)}
            className="wavelyne-chordtrigger-row"
            data-scan={scanMark(lit, `scan-notes-${String(index)}`, 'group')}
          >
            {row.map((semitones) => {
              const on = draft.intervals.includes(semitones);
              return (
                <IconToggle
                  key={semitones}
                  label={t('chordTrigger.note', { n: noteName(semitones) })}
                  icon={<span className="wavelyne-chordtrigger-semi">{noteName(semitones)}</span>}
                  on={on}
                  disabled={!on && full}
                  disabledReason={t('chordTrigger.full')}
                  testId={`chord-trigger-note-${String(semitones)}`}
                  data-root={semitones === 0 ? 'true' : undefined}
                  data-scan={scanMark(lit, `note-${String(semitones)}`, 'item')}
                  onChange={() => {
                    onNote(semitones);
                  }}
                />
              );
            })}
          </div>
        ))}
      </div>
      <div className="wavelyne-chordtrigger-status">
        <span className="wavelyne-chordtrigger-note" data-testid="chord-trigger-count">
          {t('chordTrigger.count', { n: draft.intervals.length, max: MAX_NOTES })}
        </span>
        {canSave && <LedWord state="warn">{t('chordTrigger.unsaved')}</LedWord>}
      </div>
      <div
        role="group"
        aria-label={t('chordTrigger.actions')}
        className="wavelyne-chordtrigger-actions"
        data-scan={scanMark(lit, 'scan-actions', 'group')}
      >
        <IconButton
          glyph="savePreset"
          label={t('chordTrigger.save', { n })}
          disabled={!canSave}
          disabledReason={t('chordTrigger.nothingToSave')}
          testId="chord-trigger-save"
          data-scan={scanMark(lit, 'save', 'item')}
          onClick={onSave}
        />
        <IconButton
          glyph="play"
          label={t('chordTrigger.use', { n })}
          disabled={!saved}
          disabledReason={t('chordTrigger.emptySlot')}
          testId="chord-trigger-use"
          data-scan={scanMark(lit, 'use', 'item')}
          onClick={onUse}
        />
        <IconButton
          glyph="trash"
          label={t('chordTrigger.clear', { n })}
          disabled={!saved}
          disabledReason={t('chordTrigger.emptySlot')}
          testId="chord-trigger-clear"
          data-scan={scanMark(lit, 'clear', 'item')}
          onClick={onClear}
        />
      </div>
    </Group>
  );
}
