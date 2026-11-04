/**
 * ⛔⛔ **THE SPEAKERS: *HEAR IT AS*, AND THE CAR AND PHONE CHECKS** — Phase M6,
 * TASK-418 (PRD FR-126).
 *
 * - ***Hear it as***: the monitor as a phone, a car, a laptop, a small speaker or
 *   earbuds — Freally Finalcheck's Speaker Lens profiles beside Handscore's phone
 *   and car — level-matched, so a change of speaker changes the tone and not the
 *   loudness; *Flat (A)* compares against the monitor as it is, crossfaded.
 *   ⛔ **Monitoring only — never in a master, a bounce or an export.**
 * - **The checks**: every master made (TASK-417) as a phone's speaker and a car's
 *   cabin would play it — passed, or what to change, with the readings judged by.
 *
 * ⚠ An approximation of a kind of speaker, never a measurement of any product:
 * said beside the keys, always (Finalcheck FR-030).
 */

import { useTranslation } from 'react-i18next';

import { hearAs, useFinalCheck } from '../../state/finalcheck';
import { HardButton } from '../hardware/HardButton';
import { figure } from '../../finalcheck/report';

import type { MasterRow } from '../../bindings/MasterRow';
import type { Speaker } from '../../bindings/Speaker';
import type { SpeakerCheck } from '../../bindings/SpeakerCheck';

/** The speaker keys, in the order they are drawn. */
const SPEAKERS: readonly Speaker[] = ['phone', 'car', 'laptop', 'smallSpeaker', 'earbuds'];

function Check({ check, label, testId }: { check: SpeakerCheck; label: string; testId: string }) {
  const { t, i18n } = useTranslation();
  const readings = check.readings
    .map(
      (reading) =>
        `${t(`finalcheck.checks.reading.${reading.what}`)} ${figure(
          reading.value,
          i18n.language,
          reading.what === 'correlation' ? 2 : 1,
        )}${reading.what === 'correlation' ? '' : ' dB'}`,
    )
    .join(' · ');
  return (
    <td data-testid={testId} data-verdict={check.passed ? 'pass' : 'fail'}>
      {/* ⛔ Never colour alone: a mark and a word. */}
      <span className="wavelyne-finalcheck-verdict">
        {check.passed ? `✓ ${t('finalcheck.checks.passed', { speaker: label })}` : `✗ ${label}`}
      </span>
      {check.notes.length > 0 && (
        <ul className="wavelyne-finalcheck-advice">
          {check.notes.map((note) => (
            <li key={note}>{t(`finalcheck.checks.advice.${note}`)}</li>
          ))}
        </ul>
      )}
      <span className="wavelyne-finalcheck-readings">{readings}</span>
    </td>
  );
}

export function SpeakersTab() {
  const { t } = useTranslation();
  const open = useFinalCheck((state) => state.open);
  if (open === null) return null;
  const view = open.hearAs;
  // ⚠ The flat monitor is heard when A is held or no speaker is chosen.
  const hearingFlat = view.flat || view.speaker === 'flat';
  const masters: readonly MasterRow[] = open.state.masters?.masters ?? [];

  return (
    <div className="wavelyne-finalcheck-speakers" data-testid="finalcheck-speakers">
      <p className="wavelyne-finalcheck-banner" data-testid="finalcheck-approximation">
        {t('finalcheck.speakers.approximation')}
      </p>
      <h3 className="wavelyne-finalcheck-heading" id="finalcheck-hear-as">
        {t('finalcheck.speakers.hearAs')}
      </h3>
      <p className="wavelyne-finalcheck-note">{t('finalcheck.speakers.monitorOnly')}</p>
      <div className="wavelyne-finalcheck-keys" role="group" aria-labelledby="finalcheck-hear-as">
        {SPEAKERS.map((speaker) => (
          <HardButton
            key={speaker}
            aria-pressed={view.speaker === speaker && !view.flat}
            onClick={() => {
              void hearAs({ speaker, flat: false });
            }}
            data-testid={`finalcheck-speaker-${speaker}`}
          >
            {t(`finalcheck.speakers.speaker.${speaker}`)}
          </HardButton>
        ))}
        {/* ⛔ A/B: the flat monitor against the chosen speaker, level-matched. */}
        <HardButton
          aria-pressed={hearingFlat}
          onClick={() => {
            void hearAs({ speaker: view.speaker, flat: !hearingFlat });
          }}
          data-testid="finalcheck-speaker-flat"
          title={t('finalcheck.speakers.abHint')}
        >
          {t('finalcheck.speakers.flat')}
        </HardButton>
      </div>
      <p className="wavelyne-finalcheck-note" role="status" data-testid="finalcheck-hearing">
        {hearingFlat
          ? t('finalcheck.speakers.hearingFlat')
          : t('finalcheck.speakers.hearing', {
              speaker: t(`finalcheck.speakers.speaker.${view.speaker}`),
            })}
      </p>

      <h3 className="wavelyne-finalcheck-heading">{t('finalcheck.checks.title')}</h3>
      {masters.length === 0 ? (
        <p className="wavelyne-finalcheck-empty" data-testid="finalcheck-checks-empty">
          {t('finalcheck.checks.none')}
        </p>
      ) : (
        <table className="wavelyne-finalcheck-table" data-testid="finalcheck-checks">
          <caption>{t('finalcheck.checks.caption')}</caption>
          <thead>
            <tr>
              <th scope="col">{t('finalcheck.masters.destination')}</th>
              <th scope="col">{t('finalcheck.speakers.speaker.phone')}</th>
              <th scope="col">{t('finalcheck.speakers.speaker.car')}</th>
            </tr>
          </thead>
          <tbody>
            {masters.map((master) => (
              <tr key={master.id}>
                <th scope="row">{master.name}</th>
                <Check
                  check={master.phone}
                  label={t('finalcheck.speakers.speaker.phone')}
                  testId={`finalcheck-phone-${master.id}`}
                />
                <Check
                  check={master.car}
                  label={t('finalcheck.speakers.speaker.car')}
                  testId={`finalcheck-car-${master.id}`}
                />
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
