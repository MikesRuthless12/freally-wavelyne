/**
 * ⛔⛔ **THE SPEAKERS: *HEAR IT AS*, AND THE CAR AND PHONE CHECKS** — Phase M6,
 * TASK-418 (PRD FR-126), laid out anew by THE LAYOUT PASS (TASK-437C; the owner,
 * 2026-11-04: *"a dropdown for the different selections for … "Phone", etc. not
 * buttons for each one"*).
 *
 * - ***Hear it as***: ONE dropdown — Flat, Phone, Car, Laptop, Small speaker,
 *   Earbuds — still click-free to switch (the lens crossfades in 10 ms); beside
 *   it, the A/B against flat as an icon toggle; the same control in the window's
 *   header. Level-matched, so a change of speaker changes the tone and not the
 *   loudness. ⛔ **Monitoring only — never in a master, a bounce or an export.**
 * - **The checks**: every master made (TASK-417) as a phone's speaker and a car's
 *   cabin would play it — passed, or what to change, with the readings judged by.
 *
 * ⚠ An approximation of a kind of speaker, never a measurement of any product:
 * said beside the control, always (Finalcheck FR-030).
 */

import { useTranslation } from 'react-i18next';

import { hearAs, useFinalCheck } from '../../state/finalcheck';
import { Dropdown } from '../kit/Dropdown';
import { IconToggle } from '../kit/IconButton';
import { LedWord } from '../kit/Panel';
import { figure } from '../../finalcheck/report';

import type { MasterRow } from '../../bindings/MasterRow';
import type { Speaker } from '../../bindings/Speaker';
import type { SpeakerCheck } from '../../bindings/SpeakerCheck';

/** The speakers, Flat first, in the order the dropdown lists them. */
const SPEAKERS: readonly Speaker[] = ['flat', 'phone', 'car', 'laptop', 'smallSpeaker', 'earbuds'];

/**
 * ⛔ ***Hear it as*** — the dropdown, and (in the tab) the A/B toggle and the
 * word for what is heard. One component, so the header's and the tab's are the
 * same control over the same state.
 */
export function HearAs({ testId, full = false }: { testId: string; full?: boolean }) {
  const { t } = useTranslation();
  const open = useFinalCheck((state) => state.open);
  if (open === null) return null;
  const view = open.hearAs;
  // ⚠ The flat monitor is heard when A is held or no speaker is chosen.
  const hearingFlat = view.flat || view.speaker === 'flat';
  return (
    <div className="wavelyne-finalcheck-hearas" data-full={full}>
      <Dropdown
        label={t('finalcheck.speakers.hearAs')}
        value={view.speaker}
        testId={testId}
        options={SPEAKERS.map((speaker) => ({
          value: speaker,
          label: t(`finalcheck.speakers.speaker.${speaker}`),
        }))}
        onChange={(speaker) => {
          void hearAs({ speaker, flat: false });
        }}
      />
      {full && (
        <>
          {/* ⛔ A/B: the flat monitor against the chosen speaker, level-matched. ⚠ Its name's
              *(A)* is the A side, flat — no key flips it, so its tooltip names none (488.2: a
              shortcut `A` was shown, and `A` plays a note on the computer keyboard). */}
          <IconToggle
            label={t('finalcheck.layout.compare')}
            glyph="compare"
            on={view.flat}
            disabled={view.speaker === 'flat'}
            disabledReason={t('finalcheck.speakers.abHint')}
            onChange={(flat) => {
              void hearAs({ speaker: view.speaker, flat });
            }}
            testId="finalcheck-speaker-flat"
          />
          <span role="status" data-testid="finalcheck-hearing">
            <LedWord state={hearingFlat ? 'off' : 'on'}>
              {hearingFlat
                ? t('finalcheck.speakers.hearingFlat')
                : t('finalcheck.speakers.hearing', {
                    speaker: t(`finalcheck.speakers.speaker.${view.speaker}`),
                  })}
            </LedWord>
          </span>
        </>
      )}
    </div>
  );
}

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
  const masters: readonly MasterRow[] = open.state.masters?.masters ?? [];

  return (
    <div className="wavelyne-finalcheck-speakers" data-testid="finalcheck-speakers">
      <p className="wavelyne-finalcheck-banner" data-testid="finalcheck-approximation">
        {t('finalcheck.speakers.approximation')}
      </p>
      <HearAs testId="finalcheck-hear-as" full />
      <p className="wavelyne-finalcheck-note">{t('finalcheck.speakers.monitorOnly')}</p>

      <h3 className="wavelyne-kit-eng">{t('finalcheck.checks.title')}</h3>
      {masters.length === 0 ? (
        <p className="wavelyne-finalcheck-empty" data-testid="finalcheck-checks-empty">
          {t('finalcheck.checks.none')}
        </p>
      ) : (
        <div className="wavelyne-kit-well wavelyne-finalcheck-tablewell">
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
        </div>
      )}
    </div>
  );
}
