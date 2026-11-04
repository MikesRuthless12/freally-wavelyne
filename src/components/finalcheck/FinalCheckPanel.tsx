/**
 * ⛔⛔ **THE FINAL CHECK WINDOW** — Phase M6 (PRD FR-125–127, FR-129; TASK-417–419).
 *
 * ▶ Owner, 2026-11-04 (TASK-410's answer): *"One Final check window, like the
 * Mixer: a titlebar key and View ▸ Final check, three tabs (the Loudness
 * Staircase, the Spec Gate, Speaker Lens); the car and phone checks and hear it
 * as live in its Speaker Lens tab."*
 *
 * - **Destinations** (TASK-417), above the tabs: the platform table's rows, each
 *   with its loudness, its ceiling, its file, its sources and the day they were
 *   read; tick them and *Export masters* makes one master each from the same mix.
 * - **Speakers** (TASK-418): *hear it as* — the monitor as a phone, a car, a
 *   laptop, a small speaker or earbuds, level-matched, A/B against flat — and
 *   every master's phone and car checks.
 * - **Loudness Staircase** (TASK-419): each marker's section against its step.
 * - **Spec Gate** (TASK-419): an exported file against a delivery spec, its fixes,
 *   and the report as HTML, JSON or PDF.
 *
 * ▶ **Loaded lazily** (`regionContent.tsx`' `import()`): hidden by default, so a
 * producer who never opens it never downloads it. ⛔ Nothing here changes the
 * project.
 */

import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import {
  FINAL_CHECK_TABS,
  loadFinalCheck,
  showFinalCheckTab,
  useFinalCheck,
  type FinalCheckTab,
} from '../../state/finalcheck';
import { DismissButton } from '../arrangement/StatusBar';
import { Destinations } from './Destinations';
import { SpeakersTab } from './SpeakersTab';
import { SpecGateTab } from './SpecGateTab';
import { StaircaseTab } from './StaircaseTab';
import '../../styles/finalcheck.css';

export function FinalCheckPanel() {
  const { t } = useTranslation();
  const open = useFinalCheck((state) => state.open);
  const tab = useFinalCheck((state) => state.tab);
  const error = useFinalCheck((state) => state.error);
  const done = useFinalCheck((state) => state.done);

  useEffect(() => {
    void loadFinalCheck();
  }, []);

  const labels: Record<FinalCheckTab, string> = {
    speakers: t('finalcheck.tabs.speakers'),
    staircase: t('finalcheck.tabs.staircase'),
    specgate: t('finalcheck.tabs.specgate'),
  };

  return (
    <section
      className="wavelyne-finalcheck"
      data-testid="finalcheck-panel"
      aria-label={t('panels.finalcheck')}
    >
      {error !== null && (
        <div role="alert" className="wavelyne-finalcheck-problem" data-testid="finalcheck-error">
          <span>{error}</span>
          <DismissButton
            testId="finalcheck-error-dismiss"
            onClick={() => {
              useFinalCheck.setState({ error: null });
            }}
          />
        </div>
      )}
      {done !== null && (
        <p role="status" className="wavelyne-finalcheck-done" data-testid="finalcheck-done">
          {t(done)}
        </p>
      )}
      {open === null ? (
        <p className="wavelyne-finalcheck-empty">{t('finalcheck.loading')}</p>
      ) : (
        <>
          <Destinations />
          <div
            className="wavelyne-finalcheck-tabs"
            role="tablist"
            aria-label={t('panels.finalcheck')}
          >
            {FINAL_CHECK_TABS.map((id) => (
              <button
                key={id}
                type="button"
                role="tab"
                id={`finalcheck-tab-${id}`}
                aria-selected={tab === id}
                aria-controls="finalcheck-page"
                className="wavelyne-finalcheck-tab"
                data-testid={`finalcheck-tab-${id}`}
                onClick={() => {
                  showFinalCheckTab(id);
                }}
              >
                {labels[id]}
              </button>
            ))}
          </div>
          <div
            id="finalcheck-page"
            className="wavelyne-finalcheck-body"
            role="tabpanel"
            aria-labelledby={`finalcheck-tab-${tab}`}
            // ⛔ It scrolls, so it takes the focus: a keyboard reads all of it (WCAG 2.1.1).
            tabIndex={0}
          >
            {tab === 'speakers' && <SpeakersTab />}
            {tab === 'staircase' && <StaircaseTab />}
            {tab === 'specgate' && <SpecGateTab />}
          </div>
        </>
      )}
    </section>
  );
}
