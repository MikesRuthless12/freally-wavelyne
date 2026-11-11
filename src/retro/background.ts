/**
 * ⛔ **Retro Record's background in a window** — TASK-481–483: the status poll the indicator and
 * the panel read, and (in the application window alone) the opt-in triggers kept in step with the
 * in-app key's chord and the window's language.
 *
 * ⛔ **At launch with both switches off, nothing is asked of the system at all**: the global
 * hotkey's plugin is not even added until the switch is first turned on (`src-tauri/src/retro.rs`).
 */

import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import { usePreferences } from '../state/preferences';

import { applyRetroTriggers, startRetroPolling, useRetro } from './state';

export function useRetroBackground(ownsTriggers: boolean): void {
  useEffect(() => startRetroPolling(), []);
  const known = useRetro((s) => s.status !== null);
  const hotkey = useRetro((s) => s.status?.settings.globalHotkey ?? false);
  const tray = useRetro((s) => s.status?.settings.tray ?? false);
  const shortcuts = usePreferences((s) => s.shortcuts);
  const { i18n } = useTranslation();
  const language = i18n.language;
  useEffect(() => {
    if (!ownsTriggers || !known || (!hotkey && !tray)) return;
    // ⚠ Again whenever the chord or the language changes, so the system's key is the table's and
    // the tray speaks the window's language.
    void applyRetroTriggers(hotkey, tray);
  }, [ownsTriggers, known, hotkey, tray, shortcuts, language]);
}
