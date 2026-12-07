/**
 * ⛔⛔ **MY SOUNDS — SAVE A SOUND, AND EVERY SOUND SAVED** — TASK-382.
 *
 * ▶ The roadmap's *save a sound*, after MIDI Master's TASK-153: *"the ability
 * to create new 'Presets' under its own category and preset name, which the end
 * user will pick."* A sound is an instrument with its settings — what the
 * producer has shaped on a track — kept under a name and a folder of their own
 * (`wavelyne_app::soundbook`, a recipe line on disk).
 *
 * ⛔ **Saved from here, from the selected MIDI track's instrument.** The
 * browser is where sounds are found, so it is where one is kept: shape the
 * instrument on the track, come to *My Sounds*, name it, save. ⚠ The device
 * card's own *Save sound* is left for the rack's next task — the rack's files
 * belong to another task in this phase, and two doors to one store is a second
 * place to keep in step.
 *
 * ⚠ **The place is drawn the way a shelf is**: its folders above its whole
 * list, a folder a destination the arrows retrace, the search box over all of
 * it, a click and ↑/↓ playing a row — through the selected MIDI track's own
 * notes when there is one (FR-102), on its instrument's own note when not.
 *
 * ⛔ THE LAYOUT PASS (TASK-437I): *Save sound* is this place's one main key;
 * each sound's *Remove* and *Add* are the kit's small icons, named, their names
 * their tooltips; the instrument a sound plays rides on the kit's tooltip.
 *
 * ⛔⛔ **THE LIST IS A GRID** (TASK-437I's axe pass, `grid.ts`): it was a
 * listbox whose rows carried Remove and Add beside the option, which a listbox
 * may not hold. Each sound is a row, its name, Remove and Add each a cell, the
 * list one tab stop: ↑/↓ walk the sounds and play each, ←/→ step along a row
 * (mirrored right to left), Home/End go to its ends and with Ctrl to the
 * list's, Enter plays a name and presses an action.
 */

import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { Sound } from '../../bindings/Sound';
import { addSound, hearSound, removeSound, saveSound, useSoundbook } from '../../state/soundbook';
import { HardButton } from '../hardware/HardButton';
import { IconButton } from '../kit/IconButton';
import { tipOf } from '../kit/layer';
import {
  cellAt,
  focusCell,
  gridKeyDown,
  holding,
  NAME_COL,
  tabIndexAt,
  tabStop,
  type HeldCell,
} from './grid';
import { GridCell } from './GridCell';
import { foldersOf } from './navigation';
import { PlaceFolders } from './PlaceFolders';

/** ⛔ My Sounds' columns: the name, Remove, Add — every row has all three. */
const COL = { name: NAME_COL, remove: 2, add: 3 } as const;
const COLUMNS: readonly number[] = [COL.name, COL.remove, COL.add];

interface Props {
  /** The folder being shown, or `undefined` at the place's root. */
  readonly folder: string | undefined;
  /** The selected track, which *Add* puts a sound on. */
  readonly track: string | null;
  /** ⛔ The selected track when it is a MIDI track — whose instrument is saved, and whose notes a sound plays. */
  readonly midiTrack: string | null;
  /** The search box's text, lowercased and trimmed. */
  readonly needle: string;
}

/** ⚠ Every column a producer might type: the name, the folder, the instrument. */
const matches = (sound: Sound, needle: string): boolean =>
  needle === '' ||
  [sound.name, sound.category, sound.instrument].some((field) =>
    field.toLowerCase().includes(needle),
  );

export function SoundsPlace({ folder, track, midiTrack, needle }: Props) {
  const { t, i18n } = useTranslation();
  const sounds = useSoundbook((store) => store.book.sounds);
  const problem = useSoundbook((store) => store.problem);
  const [name, setName] = useState('');
  // ⚠ Saving inside a folder files the sound there unless the producer says otherwise.
  const [category, setCategory] = useState(folder ?? '');
  const [saved, setSaved] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  /** ⛔ The cell the walk holds — the grid's one tab stop (see `grid.ts`' `tabStop`). */
  const [held, setHeld] = useState<HeldCell | null>(null);

  /** ⛔ The folders, with how many each holds — counted on the whole book. */
  const folders = useMemo(
    () =>
      foldersOf(
        sounds.map((sound) => sound.category),
        i18n.language,
      ),
    [sounds, i18n.language],
  );

  /** ⚠ The whole book at the root, as a shelf lists its whole roster; a folder's own inside it. */
  const rows = sounds
    .filter((sound) => folder === undefined || sound.category === folder)
    .filter((sound) => matches(sound, needle));

  const stop = tabStop(
    held,
    selected,
    rows.map((sound) => ({ key: sound.id, cols: COLUMNS })),
  );
  const tabOf = (id: string, col: number) => tabIndexAt(stop, id, col);

  /** ⚠ A name taking focus selects it, and plays nothing: the key or click that brought it decides. */
  const hold = (event: React.FocusEvent<HTMLElement>) => {
    const at = cellAt(event.target);
    const sound = at === null ? undefined : rows[at.row];
    if (at === null || sound === undefined) return;
    setHeld(holding(sound.id, at.col));
    if (at.col === COL.name) setSelected(sound.id);
  };

  /**
   * ⛔ **The grid's keys** (`gridKeyDown`) — the instrument list's (`Browser.tsx`' `walkDevices`)
   * but for the name's ←/→, which here step along the row: a sound has no direction to play in.
   * ⛔ ↑/↓ walk and play, and stop at the ends — the device list's rule (CRA8) — and the
   * arrangement never hears them.
   */
  const walk = (event: React.KeyboardEvent<HTMLElement>) => {
    const at = cellAt(event.target);
    const sound = at === null ? undefined : rows[at.row];
    if (at === null || sound === undefined) return;
    gridKeyDown(
      event,
      at,
      rows.length,
      () => COLUMNS,
      () => {
        setSelected(sound.id);
        void hearSound(sound.id, sound.name, midiTrack);
      },
      (to, grid) => {
        const next = rows[to.row];
        if (next === undefined) return;
        setSelected(next.id);
        setHeld({ key: next.id, col: to.col });
        focusCell(grid, to);
        void hearSound(next.id, next.name, midiTrack);
      },
    );
  };

  const save = async () => {
    if (midiTrack === null || name.trim() === '') return;
    const kept = name.trim();
    if (await saveSound(midiTrack, kept, category)) {
      setName('');
      setSaved(kept);
    } else {
      setSaved(null);
    }
  };

  return (
    <>
      <form
        className="wavelyne-sounds-save"
        aria-label={t('sounds.save')}
        data-testid="sounds-save-form"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <input
          type="text"
          value={name}
          maxLength={80}
          placeholder={t('sounds.name')}
          aria-label={t('sounds.name')}
          data-testid="sound-name"
          onChange={(event) => {
            setName(event.target.value);
            setSaved(null);
          }}
        />
        <input
          type="text"
          value={category}
          maxLength={40}
          placeholder={t('sounds.category')}
          aria-label={t('sounds.category')}
          data-testid="sound-category"
          onChange={(event) => setCategory(event.target.value)}
        />
        {/* ⚠ Why it is refused is said under it (`sounds-no-track`) and on
            the kit's tooltip. */}
        <HardButton
          primary
          type="submit"
          data-testid="sound-save"
          disabled={midiTrack === null || name.trim() === ''}
          data-tip={midiTrack === null ? t('sounds.noTrack') : t('sounds.saveHint')}
          data-hint={t('sounds.saveHint')}
        >
          {t('sounds.save')}
        </HardButton>
      </form>
      {midiTrack === null ? (
        <p className="wavelyne-browser-note" data-testid="sounds-no-track">
          {t('sounds.noTrack')}
        </p>
      ) : null}
      {saved !== null ? (
        <p className="wavelyne-browser-note" role="status" data-testid="sounds-saved">
          {t('sounds.saved', { name: saved })}
        </p>
      ) : null}
      {/* ⛔ **Rust's sentence, verbatim** — the rule the rack's refusal keeps. */}
      {problem !== null ? (
        <p className="wavelyne-browser-wrong-lane" role="alert" data-testid="sounds-problem">
          {problem}
        </p>
      ) : null}
      {sounds.length === 0 ? (
        <p className="wavelyne-browser-note" data-testid="sounds-none">
          {t('sounds.none')}
        </p>
      ) : null}
      {folder === undefined && folders.length > 0 ? (
        <PlaceFolders
          place="sounds"
          folders={folders}
          testId="sounds-folders"
          rowTestId="sounds-folder-"
        />
      ) : null}
      <ul
        className="wavelyne-browser-list"
        data-composite-rows
        data-testid="sounds-list"
        role="grid"
        aria-label={folder ?? t('places.sounds')}
        onFocus={hold}
        onKeyDown={walk}
      >
        {rows.map((sound, index) => (
          <li
            key={sound.id}
            role="row"
            aria-rowindex={index + 1}
            aria-selected={selected === sound.id}
            aria-label={sound.name}
          >
            <span
              className="wavelyne-browser-row"
              role="gridcell"
              aria-colindex={COL.name}
              tabIndex={tabOf(sound.id, COL.name)}
              // ⛔ The fleet cursor's ring grows over it: a press plays the sound.
              data-cursor="hover"
              data-selected={selected === sound.id ? 'true' : undefined}
              data-testid={`sound-${sound.id}`}
              data-sound={sound.id}
              data-tip={sound.instrument}
              onClick={() => {
                setSelected(sound.id);
                void hearSound(sound.id, sound.name, midiTrack);
              }}
            >
              <span className="wavelyne-browser-name">{sound.name}</span>
              {/* ⚠ The instrument's own name, untranslated — the taxonomy's word. */}
              <span className="wavelyne-browser-count">{sound.instrument}</span>
            </span>
            {/* ⚠ Layout only: the cells are the row's own, the row's name says whose. */}
            <span className="wavelyne-browser-actions">
              <GridCell col={COL.remove} tab={tabOf(sound.id, COL.remove)}>
                <IconButton
                  glyph="cancel"
                  size="sm"
                  label={t('sounds.remove', { name: sound.name })}
                  testId={`sound-remove-${sound.id}`}
                  tabIndex={tabOf(sound.id, COL.remove)}
                  onClick={() => void removeSound(sound.id)}
                />
              </GridCell>
              <GridCell
                col={COL.add}
                tab={tabOf(sound.id, COL.add)}
                disabled={track === null}
                tip={tipOf(t('plugins.add'), true, t('plugins.noTrack'))}
              >
                <IconButton
                  glyph="add"
                  size="sm"
                  label={t('plugins.add')}
                  testId={`sound-add-${sound.id}`}
                  disabled={track === null}
                  disabledReason={t('plugins.noTrack')}
                  // ⚠ Disabled, it is the cell that takes the stop.
                  tabIndex={track === null ? -1 : tabOf(sound.id, COL.add)}
                  onClick={() => {
                    if (track !== null) void addSound(track, sound.id);
                  }}
                />
              </GridCell>
            </span>
          </li>
        ))}
      </ul>
    </>
  );
}
