/**
 * ⛔⛔ **HONEST MASTER METERING AND THE PLATFORM TABLE** — TASK-124, FR-035,
 * § F-17.
 *
 * Everybody has LUFS. **Nobody says what it means for where the record is
 * going.** This panel is the second half: the master's integrated and short-term
 * loudness, its range and its true peak — and beside each service's published
 * target, what that service would actually do to this master.
 *
 * # ⛔ Three rules from § F-17, and each one is visible in this file
 *
 * 1. **Never round in a way that flatters.** Two decimals, always, through
 *    [`fixed`] — a master at −9.16 LUFS is not "−9".
 * 2. **Never present a target as a rule.** Every row carries its note, and the
 *    notes say plainly that most of these are playback normalisation a listener
 *    can switch off rather than a specification anybody is held to.
 * 3. **Never let the meter and the number disagree.** These figures come from the
 *    same tap the mixer's own ladder reads — one source, one reader.
 *
 * # ⛔ Nothing measured is drawn as nothing
 *
 * A figure that has not been measured is an em dash, never a number. The meter's
 * internal silence is −200 dB, and a producer shown "−200.00 LUFS" would read it
 * as a measurement of their master rather than as its absence.
 */

import { useTranslation } from 'react-i18next';

import { useLoudness } from '../../state/loudness';

/** ⛔ § F-17: "Never round in a way that flatters. Two decimals, always." */
function fixed(value: number | null | undefined, suffix: string): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '—';
  return `${value.toFixed(2)} ${suffix}`;
}

export function LoudnessPanel() {
  const { t } = useTranslation();
  const view = useLoudness((state) => state.view);

  if (view === null || !view.on) return null;

  return (
    <section
      className="wavelyne-loudness"
      data-testid="loudness-panel"
      aria-label={t('mixer.loudness')}
    >
      {/* ⛔⛔ **AN INCOMPLETE INTEGRATION IS NOT A BS.1770 MEASUREMENT.** The
          meter reads the master's tap ring; if it ever falls behind, audio is
          overwritten before it is measured and the LUFS figure below stands for
          less music than was played. ⚠ § F-17's whole premise is that these
          numbers mean what they say, so the panel says when one does not — the
          figure stays visible and qualified rather than vanishing, because a
          producer needs to know it is there AND that it is short. */}
      {!view.complete && (
        <p role="status" className="wavelyne-loudness-warning" data-testid="loudness-incomplete">
          {t('mixer.loudnessIncomplete')}
        </p>
      )}

      <dl className="wavelyne-loudness-figures">
        <div>
          <dt>{t('mixer.loudnessIntegrated')}</dt>
          <dd data-testid="loudness-integrated">{fixed(view.integratedLufs, 'LUFS')}</dd>
        </div>
        <div>
          <dt>{t('mixer.loudnessShort')}</dt>
          <dd data-testid="loudness-short">{fixed(view.shortTermLufs, 'LUFS')}</dd>
        </div>
        <div>
          <dt>{t('mixer.loudnessRange')}</dt>
          <dd data-testid="loudness-lra">{fixed(view.lra, 'LU')}</dd>
        </div>
        <div>
          <dt>{t('mixer.loudnessTruePeak')}</dt>
          {/* ⛔ dBTP, not dBFS. A sample peak of −0.1 and a true peak of +0.6 are
              the same signal, and only one of them tells you it will clip. */}
          <dd data-testid="loudness-truepeak">{fixed(view.truePeakDbtp, 'dBTP')}</dd>
        </div>
      </dl>

      <table className="wavelyne-loudness-table" data-testid="loudness-platforms">
        <caption>{t('mixer.loudnessCaption')}</caption>
        <thead>
          <tr>
            <th scope="col">{t('mixer.loudnessPlatform')}</th>
            <th scope="col">{t('mixer.loudnessTarget')}</th>
            <th scope="col">{t('mixer.loudnessWouldDo')}</th>
          </tr>
        </thead>
        <tbody>
          {view.platforms.map((row) => (
            <tr key={row.target.id} data-testid={`loudness-row-${row.target.id}`}>
              <th scope="row">
                {row.target.name}
                {/* ⛔ § F-17: the note is what says a target is not a rule. It is
                    part of the row, not a tooltip somebody has to find. */}
                <span className="wavelyne-loudness-note">{row.target.note}</span>
              </th>
              <td>{fixed(row.target.lufs, 'LUFS')}</td>
              <td data-testid={`loudness-change-${row.target.id}`}>
                {row.changeDb === null || row.changeDb === undefined
                  ? '—'
                  : t('mixer.loudnessChange', { db: row.changeDb.toFixed(2) })}
                {row.overTruePeak && (
                  <span
                    className="wavelyne-loudness-over"
                    data-testid={`loudness-over-${row.target.id}`}
                  >
                    {t('mixer.loudnessOverPeak')}
                  </span>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>

      {view.targetsUpdated !== '' && (
        <p className="wavelyne-loudness-note" data-testid="loudness-updated">
          {t('mixer.loudnessUpdated', { date: view.targetsUpdated })}
        </p>
      )}
    </section>
  );
}
