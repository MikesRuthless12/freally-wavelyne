/**
 * ⛔⛔ **THE FINAL CHECK WINDOW** — Phase M6 (PRD FR-125–127, FR-129; TASK-417–419),
 * laid out anew by THE LAYOUT PASS (TASK-437C; the owner, 2026-11-04: *"the
 * "Final Check" needs to be laid out better with a dropdown for the different
 * selections for "Spotify", "Phone", etc. not buttons for each one"*), in his
 * picked direction (`design-system/freally-wavelyne/pages/final-check.md`).
 *
 * - **The header**: the tab rail — **Masters · Speakers · Loudness Staircase ·
 *   Spec Gate** — and *Hear it as*, a dropdown, mirrored from the Speakers tab,
 *   with the LED word saying what the monitor is heard as.
 * - **Masters** (TASK-417): the destinations, ONE multi-select; a table of only
 *   the ticked rows, each with its figures, its source and, once made, its master
 *   measured.
 * - **Speakers** (TASK-418), **Loudness Staircase** and **Spec Gate** (TASK-419).
 * - **The foot**: the export's state as an LED word, *Mix it for me* as a lesser
 *   button, and **EXPORT THE MASTERS (n)** — the window's one rendered key.
 *
 * ▶ **Loaded lazily** (`regionContent.tsx`' `import()`): hidden by default, so a
 * producer who never opens it never downloads it. ⛔ Nothing here changes the
 * project (but *Mix it for me*, one undo).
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
import { Tabs } from '../kit/Tabs';
import { Destinations } from './Destinations';
import { FinalCheckFoot } from './FinalCheckFoot';
import { HearAs, SpeakersTab } from './SpeakersTab';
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
    masters: t('finalcheck.layout.tabMasters'),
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
      {open === null ? (
        <p className="wavelyne-finalcheck-empty">{t('finalcheck.loading')}</p>
      ) : (
        <>
          {/* ⚠ The kit's panel header (its chassis and its lit edge), titled by the window. */}
          <header className="wavelyne-kit-panel-head wavelyne-finalcheck-head">
            <Tabs
              label={t('panels.finalcheck')}
              value={tab}
              onChange={showFinalCheckTab}
              testId="finalcheck-tab"
              tabs={FINAL_CHECK_TABS.map((id) => ({
                value: id,
                label: labels[id],
                panelId: 'finalcheck-page',
                id: `finalcheck-tab-${id}`,
              }))}
            />
            <span className="wavelyne-region-fill" aria-hidden="true" />
            <HearAs testId="finalcheck-hear-as-head" />
          </header>
          {done !== null && (
            <p role="status" className="wavelyne-finalcheck-done" data-testid="finalcheck-done">
              {t(done)}
            </p>
          )}
          <div
            id="finalcheck-page"
            className="wavelyne-finalcheck-body"
            role="tabpanel"
            aria-labelledby={`finalcheck-tab-${tab}`}
            data-testid="finalcheck-panel-body"
            // ⛔ It scrolls, so it takes the focus: a keyboard reads all of it (WCAG 2.1.1).
            tabIndex={0}
          >
            {tab === 'masters' && <Destinations />}
            {tab === 'speakers' && <SpeakersTab />}
            {tab === 'staircase' && <StaircaseTab />}
            {tab === 'specgate' && <SpecGateTab />}
          </div>
          <FinalCheckFoot />
        </>
      )}
    </section>
  );
}
