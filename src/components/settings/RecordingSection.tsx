/**
 * Settings → Recording — the count-in.
 *
 * ⛔ **Off is the default, and that is the point** — owner's requirement,
 * 2026-08-26: *"it shouldn't have a count in delay unless you have it on in the
 * Settings modal."* Record means record, on the press. A count-in is a thing a
 * producer asks for, not a thing that happens to them.
 *
 * ⚠ **Seconds and bars are the same mechanism.** The choice here is a mode and
 * an amount; Rust turns both into one distance in subticks, using the project's
 * tempo map for seconds and its metre map for bars. Two mechanisms would be two
 * answers to "how long is the count-in", and the engine holds one number —
 * `Transport::set_count_in_subticks`.
 *
 * ⚠ **Per machine, like every other preference.** A count-in belongs to how
 * somebody works, not to the project — a session opened on somebody else's
 * machine must not silently start counting them in.
 */

import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import { COUNT_IN_CHOICES, countInFor } from '../../state/countIn';
import { usePreferences } from '../../state/preferences';
import { setCountIn } from '../../state/transport';

export function RecordingSection() {
  const { t } = useTranslation();
  const chosen = usePreferences((state) => state.countIn);
  const update = usePreferences((state) => state.update);

  // ⛔ **Pushed to the engine on every change and on mount.** The preference is
  // read from disk at startup, and an engine that never heard about it would
  // count in by nothing while the picker said four bars.
  useEffect(() => {
    const choice = countInFor(chosen);
    void setCountIn(choice.mode, choice.amount);
  }, [chosen]);

  return (
    <div className="ronin-settings-group">
      <div className="ronin-field-row">
        <span className="ronin-field-text">
          <label className="ronin-field-label" htmlFor="count-in">
            {t('recording.countIn')}
          </label>
          <span className="ronin-field-description">{t('recording.countInDescription')}</span>
        </span>
        <select
          id="count-in"
          value={chosen}
          data-testid="count-in"
          onChange={(event) => {
            update({ countIn: event.target.value });
          }}
        >
          {COUNT_IN_CHOICES.map((choice) => (
            <option key={choice.id} value={choice.id}>
              {t(`countIn.${choice.id}`)}
            </option>
          ))}
        </select>
      </div>
    </div>
  );
}
