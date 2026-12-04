/**
 * Settings → Shortcuts — **rendered from the same table the handlers read.**
 *
 * ⛔ *"Two places that both know a shortcut is how a shortcut starts lying."*
 * Every row here comes from `SHORTCUTS` and every chord from `useChords()`,
 * which is what the dispatcher calls. There is no second list of bindings
 * anywhere in Wavelyne, and there cannot be one that disagrees.
 *
 * ⛔ **Conflicts are refused rather than resolved.** `actionFor` returns the
 * *first* match, so binding two actions to one chord silently makes the second
 * unreachable — the user meets that as "this key does the wrong thing
 * sometimes", with nothing anywhere saying why. So the capture refuses and
 * names the action that already owns it.
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import {
  SHORTCUTS,
  chordFromEvent,
  conflictFor,
  defaultChordFor,
  formatChord,
  type ShortcutId,
} from '../../lib/shortcuts';
import { usePreferenceDraft, useRestoreDefaults } from '../../state/settingsDraft';

import { IconButton } from '../kit/IconButton';

export function ShortcutsSection() {
  const { t } = useTranslation();
  // ⛔⛔ Staged, bound by Apply or OK (the owner, 2026-11-17: Settings saves nothing until then):
  // a key captured or reset is drawn here at once, checked against the other staged keys, and the
  // window keeps answering the chords in effect until Apply.
  const [overrides, setOverrides] = usePreferenceDraft('shortcuts', 'shortcuts');
  useRestoreDefaults('shortcuts', ['shortcuts']);
  const chords = Object.fromEntries(
    SHORTCUTS.map((shortcut) => [shortcut.id, overrides[shortcut.id] ?? shortcut.chord]),
  ) as Record<ShortcutId, string>;
  const [capturing, setCapturing] = useState<ShortcutId | null>(null);
  const [conflict, setConflict] = useState<{ id: ShortcutId; with: ShortcutId } | null>(null);

  return (
    <div className="wavelyne-settings-group">
      <p className="wavelyne-field-description">{t('settings.shortcutsDescription')}</p>

      <table className="wavelyne-shortcut-table">
        <thead>
          <tr>
            <th scope="col">{t('settings.action')}</th>
            <th scope="col">{t('settings.shortcut')}</th>
            <th scope="col">
              <span className="wavelyne-visually-hidden">{t('settings.reset')}</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {SHORTCUTS.map((shortcut) => {
            const chord = chords[shortcut.id];
            const remapped = chord !== defaultChordFor(shortcut.id);
            const isCapturing = capturing === shortcut.id;
            return (
              <tr key={shortcut.id}>
                <th scope="row" className="wavelyne-shortcut-action">
                  {t(`shortcuts.${shortcut.id}`)}
                </th>
                <td>
                  <button
                    type="button"
                    className="wavelyne-shortcut-chord"
                    data-capturing={isCapturing}
                    data-testid={`shortcut-${shortcut.id}`}
                    aria-label={t('settings.rebind', { action: t(`shortcuts.${shortcut.id}`) })}
                    onClick={() => {
                      setConflict(null);
                      setCapturing(shortcut.id);
                    }}
                    onBlur={() => {
                      if (isCapturing) setCapturing(null);
                    }}
                    onKeyDown={(event) => {
                      if (!isCapturing) return;
                      // ⛔ Everything, so a chord that means something to the
                      // browser (Tab, Space, Enter) can still be bound.
                      event.preventDefault();
                      event.stopPropagation();
                      if (event.key === 'Escape') {
                        setCapturing(null);
                        return;
                      }
                      // ⛔ CRB8: the space bar comes back as `Space`, the
                      // table's own spelling — `chordFromEvent` normalises it,
                      // so the conflict check below can see Play/Pause owns it.
                      // `shortcuts.test.tsx` holds this section to that.
                      const next = chordFromEvent(event);
                      // ⚠ A bare modifier is not a chord — the user is on their
                      // way to one, and capturing `Shift` would bind the key
                      // they press before every other chord.
                      if (next === undefined) return;
                      const clash = conflictFor(next, shortcut.id, overrides);
                      if (clash === undefined) setOverrides({ ...overrides, [shortcut.id]: next });
                      if (clash === undefined) {
                        setCapturing(null);
                        setConflict(null);
                      } else {
                        setConflict({ id: shortcut.id, with: clash });
                      }
                    }}
                  >
                    {isCapturing ? t('settings.pressAKey') : formatChord(chord)}
                  </button>
                </td>
                <td>
                  {/* ⛔ THE LAYOUT PASS (TASK-437I): a small icon from the family —
                      the arrow that turns back — never the ↺ character; its name
                      its tooltip, and why it is disabled when it is. */}
                  <IconButton
                    glyph="undo"
                    size="sm"
                    testId={`shortcut-reset-${shortcut.id}`}
                    // ⚠ Disabled rather than hidden. A button that appears and
                    // disappears as you edit makes the row jump under the
                    // pointer.
                    disabled={!remapped}
                    disabledReason={t('settings.layout.atDefault')}
                    label={t('settings.resetAction', { action: t(`shortcuts.${shortcut.id}`) })}
                    onClick={() => {
                      // ⛔⛔ **CRB14 — RESET IS REFUSED THE SAME WAY A CAPTURE
                      // IS.** `resetChord` puts the shipped chord back without
                      // asking whether another action has taken it since — so
                      // move Pencil off `P`, give `P` to Fold, reset Pencil, and
                      // two actions shared one key with the second unreachable:
                      // the exact state this section exists to refuse.
                      const clash = conflictFor(
                        defaultChordFor(shortcut.id),
                        shortcut.id,
                        overrides,
                      );
                      if (clash !== undefined) {
                        setConflict({ id: shortcut.id, with: clash });
                        return;
                      }
                      const next = { ...overrides };
                      delete next[shortcut.id];
                      setOverrides(next);
                      setConflict(null);
                    }}
                  />
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>

      {conflict !== null && (
        // ⛔ Names the action that already owns the chord. "That shortcut is
        // taken" without saying by what leaves the user hunting the table.
        <p role="alert" className="wavelyne-shortcut-conflict" data-testid="shortcut-conflict">
          {t('settings.conflict', { action: t(`shortcuts.${conflict.with}`) })}
        </p>
      )}
    </div>
  );
}
