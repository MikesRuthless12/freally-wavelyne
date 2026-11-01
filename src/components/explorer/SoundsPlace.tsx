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
 */

import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { Sound } from '../../bindings/Sound';
import { addSound, hearSound, removeSound, saveSound, useSoundbook } from '../../state/soundbook';
import { HardButton } from '../hardware/HardButton';
import { CrossMark } from './marks';
import { foldersOf } from './navigation';
import { PlaceFolders } from './PlaceFolders';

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
        <HardButton
          type="submit"
          data-testid="sound-save"
          disabled={midiTrack === null || name.trim() === ''}
          title={midiTrack === null ? t('sounds.noTrack') : t('sounds.saveHint')}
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
        role="listbox"
        aria-label={folder ?? t('places.sounds')}
      >
        {rows.map((sound) => (
          <li key={sound.id}>
            <span
              className="wavelyne-browser-row"
              role="option"
              tabIndex={0}
              aria-selected={selected === sound.id}
              data-selected={selected === sound.id ? 'true' : undefined}
              data-testid={`sound-${sound.id}`}
              data-sound={sound.id}
              title={sound.instrument}
              onClick={() => {
                setSelected(sound.id);
                void hearSound(sound.id, sound.name, midiTrack);
              }}
              onFocus={() => setSelected(sound.id)}
              onKeyDown={(event) => {
                // ⛔ ↑/↓ walk and play, and stop at the ends — the device
                // list's rule (CRA8), and the arrangement never hears them.
                if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
                event.preventDefault();
                event.stopPropagation();
                const at = rows.findIndex((each) => each.id === sound.id);
                const next = rows[at + (event.key === 'ArrowDown' ? 1 : -1)];
                if (next === undefined) return;
                event.currentTarget
                  .closest('[role="listbox"]')
                  ?.querySelector<HTMLElement>(`[data-sound="${next.id}"]`)
                  ?.focus();
                setSelected(next.id);
                void hearSound(next.id, next.name, midiTrack);
              }}
            >
              <span className="wavelyne-browser-name">{sound.name}</span>
              {/* ⚠ The instrument's own name, untranslated — the taxonomy's word. */}
              <span className="wavelyne-browser-count">{sound.instrument}</span>
            </span>
            <button
              type="button"
              className="wavelyne-browser-hear"
              data-testid={`sound-remove-${sound.id}`}
              aria-label={t('sounds.remove', { name: sound.name })}
              title={t('sounds.remove', { name: sound.name })}
              onClick={() => void removeSound(sound.id)}
            >
              <CrossMark />
            </button>
            <HardButton
              data-testid={`sound-add-${sound.id}`}
              disabled={track === null}
              title={track === null ? t('plugins.noTrack') : t('plugins.add')}
              onClick={() => {
                if (track !== null) void addSound(track, sound.id);
              }}
            >
              {t('plugins.add')}
            </HardButton>
          </li>
        ))}
      </ul>
    </>
  );
}
