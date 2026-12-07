/**
 * ⛔⛔ **THE AUDIO ↔ MIDI SLIDER** — Phase M4, TASK-393B (owner, 2026-11-02, TASK-390; Handscore's
 * `SheetTray/MixSlider.tsx`, TASK-316).
 *
 * The project's **audio tracks against its MIDI tracks**: left only the audio, right only the
 * MIDI, the middle both at full (`edits.ts`). Heard at once as it moves, saved with the project.
 *
 * - ⛔ **The rendered slider** (`hardware/Range.tsx`, the Freally hardware set's), a native range:
 *   its keys, its value and its name are the browser's.
 * - ⚠ **Held while its value is on its way**: the project's value comes back a round trip later,
 *   and a controlled range drawn from the store alone would jump back under the hand each frame.
 *   Once the newest value sent has landed, it draws the project's again — refused, the truth.
 * - A double-click puts it back in the middle, both at full.
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import { useArrangement } from '../../state/seam';
import { Range } from '../hardware/Range';
import { balanceOf, setAudioMidiBalance } from './edits';

/** How loud each side plays at `balance`, in percent: one side fades as the other stays full. */
function levelsOf(balance: number): { audio: number; midi: number } {
  return {
    audio: Math.round((balance <= 0 ? 1 : 1 - balance) * 100),
    midi: Math.round((balance >= 0 ? 1 : 1 + balance) * 100),
  };
}

export function BalanceSlider() {
  const { t } = useTranslation();
  const stored = useArrangement((state) => balanceOf(state.view));
  const [held, setHeld] = useState<number | null>(null);
  const balance = held ?? stored;
  const { audio, midi } = levelsOf(balance);
  const move = (next: number) => {
    setHeld(next);
    void setAudioMidiBalance(next).then(() => {
      // ⚠ Only the newest: a value overtaken by the hand is not let go of.
      setHeld((was) => (was === next ? null : was));
    });
  };
  return (
    <label
      className="wavelyne-sheets-balance"
      data-tip={t('tray.balanceTitle')}
      data-testid="sheets-balance"
    >
      <span>{t('score:import.mixAudio')}</span>
      <Range
        value={balance}
        min={-1}
        max={1}
        step={0.01}
        aria-label={t('score:import.mix')}
        aria-valuetext={t('score:import.mixValue', { audio, parts: midi })}
        data-testid="sheets-balance-slider"
        onChange={(event) => {
          move(Number(event.target.value));
        }}
        onDoubleClick={() => {
          move(0);
        }}
      />
      <span>{t('score:import.mixParts')}</span>
    </label>
  );
}
