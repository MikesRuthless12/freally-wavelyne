/**
 * Settings → Recording — the count-in.
 *
 * ⛔ **Off is the default, and that is the point** — owner's requirement,
 * 2026-08-26: *"it shouldn't have a count in delay unless you have it on in the
 * Settings modal."* Record means record, on the press. A count-in is a thing a
 * producer asks for, not a thing that happens to them.
 *
 * ⚠ **Seconds and bars are the same mechanism.** The choice here is a mode and
 * an amount, and it reaches the engine as exactly that — see
 * `wavelyne_audio::transport::CountIn`. Two mechanisms would be two answers to
 * "how long is the count-in".
 *
 * ⛔ **And it is not resolved here, or anywhere on this side.** Until Phase 5
 * the seam turned the choice into one number of subticks the moment this panel
 * was touched, against whatever project was open and wherever the playhead was
 * — so choosing *3 seconds* and then opening a 60 BPM project gave a count-in
 * of a second and a half, and a *1 bar* count-in in a 7/8 section was still a
 * 4/4 bar. `Transport::record` resolves it, which is the only moment both the
 * tempo and the position are known.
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
    <div className="wavelyne-settings-group">
      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <label className="wavelyne-field-label" htmlFor="count-in">
            {t('recording.countIn')}
          </label>
          <span className="wavelyne-field-description">{t('recording.countInDescription')}</span>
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
