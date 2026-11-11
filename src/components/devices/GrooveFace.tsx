/**
 * ⛔⛔ **WAVELYNE GROOVE'S FACE: ITS LIBRARY, A FEEL OF YOUR OWN, AND THE PRINT** — TASK-447
 * (Freally Feel's plan, its FR-011, FR-015 and FR-016).
 *
 * ▶ Under the panel's own controls — Feel A and B, Blend, Depth, Between Steps and each lane's
 * offset and depth, which are the feel's editor and are automated like any knob:
 *
 * - **The library**: the forty and the producer's own feels; one chosen is loaded into the
 *   device's **Custom** and Feel A turned to it, in ONE undo step (`groove_set_custom`).
 * - **Save as a feel**: what the controls play now, baked into a `.feel.toml` of the producer's
 *   and added to the library (`groove_save_current`).
 * - **Print**: the drum clip open in the editor, re-timed in this feel, written as a new MIDI
 *   clip right after it — the panel's one main key.
 * - **The honest limit**, said: a note played live waits out the Lookahead to be moved early; a
 *   clip's notes are read ahead and never late.
 *
 * ⛔ THE LAYOUT PASS's look (`design-system/freally-wavelyne/MASTER.md`): a selector window, an
 * icon button for an action, one rendered key.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { GrooveFeelEntry } from '../../bindings/GrooveFeelEntry';
import type { ParamChanged } from '../../bindings/ParamChanged';
import type { SeamState } from '../../bindings/SeamState';

import { callBackend } from '../../lib/backend';
import { useEditor } from '../../state/editor';
import { landParamChanged } from '../../state/plugins';
import { absorb } from '../../state/seam';
import { HardButton } from '../hardware/HardButton';
import { Dropdown } from '../kit/Dropdown';
import { IconButton } from '../kit/IconButton';
import { Group } from '../kit/Panel';

import './groove.css';

/** Where Custom sits in Feel A's selector: after the forty. */
export const CUSTOM_FEEL = 40;
/** The live lookahead's choices, in milliseconds, in the selector's order. */
const LOOKAHEAD_MS = [0, 5, 10, 20, 40, 80];

interface Props {
  readonly track: string;
  readonly device: string;
  /** The live Lookahead's choice, from the panel. */
  readonly lookahead: number;
  /** Whether this is the kit, which plays its own pattern and prints nothing. */
  readonly kit?: boolean;
}

export function GrooveFace({ track, device, lookahead, kit = false }: Props) {
  const { t } = useTranslation();
  const [library, setLibrary] = useState<readonly GrooveFeelEntry[]>([]);
  const [picked, setPicked] = useState('');
  const [name, setName] = useState('');
  const [said, setSaid] = useState<string | null>(null);
  const openClip = useEditor((store) => store.view?.clip ?? null);

  const refresh = async () => {
    const entries = await callBackend<GrooveFeelEntry[]>('groove_library');
    setLibrary(entries ?? []);
  };
  useEffect(() => {
    void refresh();
  }, []);

  const load = async (id: string) => {
    setPicked(id);
    const text = await callBackend<string>('groove_feel', { id });
    if (text === undefined) return;
    // ⛔ One undo: the feel and the knob turned to it go in one operation (`groove::load_feel`).
    const changed = await callBackend<ParamChanged>('groove_set_custom', {
      track,
      device,
      text,
      param: kit ? 1 : 0,
      value: CUSTOM_FEEL,
    });
    if (changed === undefined) return;
    landParamChanged(device, changed);
  };

  const save = async () => {
    const entry = await callBackend<GrooveFeelEntry>('groove_save_current', {
      track,
      device,
      name,
    });
    if (entry === undefined) {
      setSaid(t('groove.saveRefused'));
      return;
    }
    setSaid(t('groove.saved', { name: entry.name }));
    void refresh();
  };

  const print = async () => {
    if (openClip === null) return;
    const seam = await callBackend<SeamState>('groove_print', { clip: openClip, device });
    if (seam === undefined) {
      setSaid(t('groove.printRefused'));
      return;
    }
    absorb(seam);
    setSaid(t('groove.printed'));
  };

  const options = [
    { value: '', label: t('groove.choose'), disabled: true },
    ...library.map((entry) => ({
      value: entry.id,
      label: entry.name,
      detail: entry.problem ?? (entry.factory ? t('groove.factory') : t('groove.yours')),
      disabled: entry.problem !== null,
    })),
  ];

  return (
    <div className="wavelyne-groove-face" data-testid={`groove-face-${device}`}>
      <Group label={t('groove.library')}>
        <Dropdown
          label={t('groove.load')}
          value={picked}
          testId="groove-library"
          options={options}
          onChange={(id) => {
            void load(id);
          }}
        />
      </Group>
      <Group label={t('groove.saveAs')}>
        <input
          type="text"
          className="wavelyne-groove-name"
          value={name}
          maxLength={64}
          aria-label={t('groove.name')}
          placeholder={t('groove.name')}
          data-testid="groove-name"
          onChange={(event) => {
            setName(event.target.value);
          }}
        />
        <IconButton
          glyph="savePreset"
          label={t('groove.save')}
          testId="groove-save"
          onClick={() => {
            void save();
          }}
        />
      </Group>
      {!kit ? (
        <p className="wavelyne-groove-note" data-testid="groove-live-note">
          {t('groove.liveNote', { ms: LOOKAHEAD_MS[lookahead] ?? 20 })}
        </p>
      ) : null}
      {said !== null ? (
        <p className="wavelyne-groove-note" role="status" data-testid="groove-said">
          {said}
        </p>
      ) : null}
      {!kit ? (
        <div className="wavelyne-groove-main">
          <HardButton
            primary
            data-testid="groove-print"
            disabled={openClip === null}
            title={openClip === null ? t('groove.printNoClip') : undefined}
            onClick={() => {
              void print();
            }}
          >
            {t('groove.print')}
          </HardButton>
          {openClip === null ? (
            <p className="wavelyne-groove-note">{t('groove.printNoClip')}</p>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
