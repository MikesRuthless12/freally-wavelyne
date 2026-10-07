/**
 * ⛔ **Save a whole rack, and recall one** — TASK-084A.
 *
 * ▶ **Owner's question, 2026-08-25:** *"can we save groups of VST3s and their
 * settings as presets — or groups of stock plugins?"* This is where a producer
 * does it: Ableton's *Audio Effect Rack* and FL's *mixer state*, and the
 * most-used preset feature in both.
 *
 * ## ⛔ The path comes from a native dialog and from nowhere else
 *
 * Neither button takes a path. The backend asks the operating system, and a
 * cancelled dialog answers "nothing happened" rather than an error — a producer
 * who changed their mind has not made a mistake. ⚠ This is the same rule
 * `project_save_as` follows and for the same reason: a page can hand a command
 * any string; it cannot pick a file for somebody.
 *
 * ## ⚠ What a recall cannot promise is shown, not buried
 *
 * A preset carries the plugin version it was saved with. Recalled against a
 * different version, the state is restored and the difference is **said** —
 * a vendor is free to change what a state means between releases, and silently
 * loading a mangled one is worse than a sentence nobody has to act on.
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { HardButton } from '../hardware/HardButton';

export interface ChainPresetMenuProps {
  /** ⚠ Whether there is anything to save. A rack with no devices has nothing. */
  readonly hasDevices: boolean;
  /** Save. Answers `false` when the producer cancelled the dialog. */
  readonly onSave: (name: string) => Promise<boolean>;
  /**
   * Recall. Answers the warnings the preset came back with — empty for the
   * ordinary case — or `undefined` when the producer cancelled.
   */
  readonly onRecall: () => Promise<readonly string[] | undefined>;
}

export function ChainPresetMenu({ hasDevices, onSave, onRecall }: ChainPresetMenuProps) {
  const { t } = useTranslation();
  const [naming, setNaming] = useState(false);
  const [name, setName] = useState('');
  const [warnings, setWarnings] = useState<readonly string[]>([]);

  async function save(): Promise<void> {
    const wanted = name.trim();
    if (wanted === '') return;
    await onSave(wanted);
    setNaming(false);
    setName('');
  }

  async function recall(): Promise<void> {
    const got = await onRecall();
    // ⚠ `undefined` is a cancelled dialog. Clearing the warnings on it would
    // wipe a sentence the producer may still be reading from the last recall.
    if (got !== undefined) setWarnings(got);
  }

  return (
    <div className="wavelyne-chain-preset">
      <HardButton
        disabled={!hasDevices}
        onClick={() => setNaming(!naming)}
        data-testid="chain-preset-save-open"
      >
        {t('devices.chainSave')}
      </HardButton>
      <HardButton onClick={() => void recall()} data-testid="chain-preset-recall">
        {t('devices.chainRecall')}
      </HardButton>

      {naming && (
        <span className="wavelyne-chain-preset-name">
          <input
            type="text"
            value={name}
            aria-label={t('devices.chainName')}
            placeholder={t('devices.chainName')}
            onChange={(event) => setName(event.currentTarget.value)}
            data-testid="chain-preset-name"
          />
          <HardButton
            disabled={name.trim() === ''}
            onClick={() => void save()}
            data-testid="chain-preset-save"
          >
            {t('devices.chainSaveConfirm')}
          </HardButton>
        </span>
      )}

      {/* ⛔ **Shown, not buried.** A restored state a vendor may have changed the
          meaning of is the one thing a recall cannot promise, and a producer who
          later hears something wrong should be able to remember reading this. */}
      {warnings.length > 0 && (
        <ul
          className="wavelyne-chain-preset-warnings"
          role="status"
          data-testid="chain-preset-warnings"
        >
          {warnings.map((said) => (
            <li key={said}>{said}</li>
          ))}
        </ul>
      )}
    </div>
  );
}
