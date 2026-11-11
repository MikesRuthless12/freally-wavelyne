/**
 * ⛔⛔ **THE NOTE PROPERTIES DIALOG** — TASK-437T (FL Studio's piano roll opens a note's
 * properties on a double-click: every number of it, typed).
 *
 * Every number of the chosen notes, each in the kit's number field (`kit/NumberField`): where
 * it starts and how long it is (in ticks), its pitch, velocity, release velocity, chance,
 * velocity range, pan, fine pitch, Mod X, Mod Y and colour — and its two flags, slide and
 * portamento. ⚠ Notes that differ show *mixed*; a number typed sets every chosen note, ONE
 * edit (`setChosenNumber`), through the edit that number already has. Wavelyne's modal
 * contract (`useModalKeys`): focus in and given back, `Tab` kept inside, `Esc` closes.
 */

import { useEffect, useId } from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';

import {
  NOTE_NUMBERS,
  NOTE_NUMBER_RANGE,
  chosenAre,
  closeProperties,
  setChosenNumber,
  sharedNumber,
  toggleFlag,
  useEditor,
  type NoteNumber,
} from '../../../state/editor';
import { pitchName } from '../../../lib/notes';

import { IconToggle } from '../../kit/IconButton';
import { NumberField } from '../../kit/NumberField';
import { useModalKeys } from '../../motion/useModal';

/** ⚠ The two signs every language writes alike; ticks are said in its own word. */
const SIGNS: Partial<Record<NoteNumber, string>> = { chance: '%', pan: '%', fine: '¢' };

export function NoteProperties() {
  const { t } = useTranslation();
  const title = useId();
  const open = useEditor((state) => state.propertiesOpen);
  const view = useEditor((state) => state.view);
  const selection = useEditor((state) => state.selection);
  const keys = useModalKeys<HTMLDivElement>(open, closeProperties);
  const chosen = new Set(selection);
  // ⚠ Read only while open: closed, nothing is drawn and nothing need be filtered.
  const notes = open && view !== undefined ? view.notes.filter((note) => chosen.has(note.id)) : [];
  // ⛔ R3-6 (488.2): its notes gone under it — an undo of the paste that made them, a peer's
  // delete — the dialog CLOSES. Left open and drawing nothing, it came back unasked with the
  // next notes chosen, and with no focus in it to hear `Esc` or `Tab`.
  const empty = notes.length === 0;
  useEffect(() => {
    if (open && empty) closeProperties();
  }, [open, empty]);
  // ⛔ R3-10 (488.2): and when the roll it belongs to goes (the region closed or detached, the
  // rack's tab, the drum grid) — left open with nothing drawing it, it came back unasked the
  // next time the roll was drawn. ⚠ Mounted with the roll, never with the dialog's opening, so
  // a development double mount only closes what was never open.
  useEffect(() => closeProperties, []);

  if (!open || empty) return null;
  const pitch = sharedNumber(notes, 'pitch');

  return createPortal(
    <div
      className="wavelyne-modal-scrim"
      data-testid="note-props-scrim"
      onMouseDown={closeProperties}
    >
      <div
        ref={keys.ref}
        role="dialog"
        aria-modal="true"
        aria-labelledby={title}
        tabIndex={-1}
        className="wavelyne-modal wavelyne-note-props"
        data-testid="note-props"
        onMouseDown={(event) => {
          event.stopPropagation();
        }}
        onKeyDown={keys.onKeyDown}
      >
        <header className="wavelyne-modal-header" data-fluid-row>
          <h2 id={title} className="wavelyne-modal-title">
            {t('editor.props.title', { number: notes.length })}
          </h2>
          <span className="wavelyne-region-fill" aria-hidden="true" />
          <button
            type="button"
            className="wavelyne-modal-close"
            aria-label={t('editor.props.close')}
            title={t('editor.props.close')}
            data-testid="note-props-close"
            onClick={closeProperties}
          >
            ✕
          </button>
        </header>
        <div className="wavelyne-note-props-grid">
          {NOTE_NUMBERS.map((field) => {
            const { min, max } = NOTE_NUMBER_RANGE[field];
            const unit =
              field === 'start' || field === 'length'
                ? t('editor.props.units.ticks')
                : SIGNS[field];
            return (
              <NumberField
                key={field}
                label={t(`editor.props.${field}`)}
                value={sharedNumber(notes, field)}
                min={min}
                max={max}
                unit={unit}
                mixed={t('editor.props.mixed')}
                testId={`note-props-${field}`}
                onCommit={(value) => {
                  void setChosenNumber(field, value);
                }}
              />
            );
          })}
          {/* ⚠ The pitch, named, beside its number. */}
          <span className="wavelyne-note-props-name" data-testid="note-props-pitch-name">
            {pitch === null ? t('editor.props.mixed') : pitchName(pitch)}
          </span>
        </div>
        <div
          className="wavelyne-note-props-flags"
          role="group"
          aria-label={t('editor.props.flags')}
        >
          <IconToggle
            glyph="slide"
            label={t('editor.props.slide')}
            description={t('editor.props.slideWhy')}
            on={chosenAre('slide')}
            testId="note-props-slide"
            onChange={() => {
              void toggleFlag('slide');
            }}
          />
          <IconToggle
            glyph="portamento"
            label={t('editor.props.portamento')}
            description={t('editor.props.portamentoWhy')}
            on={chosenAre('portamento')}
            testId="note-props-portamento"
            onChange={() => {
              void toggleFlag('portamento');
            }}
          />
        </div>
      </div>
    </div>,
    document.body,
  );
}
