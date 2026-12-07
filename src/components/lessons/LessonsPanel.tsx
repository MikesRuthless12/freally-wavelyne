/**
 * ⛔⛔ **THE LESSONS PANEL** — Phase M5, TASK-401 to TASK-408 (owner, 2026-11-04, TASK-400's
 * answer: *"A Lessons panel of its own, like the Stage and Sheets: a titlebar key, View ▸ Lessons,
 * a `Mod+` number, hidden by default. It holds the course map, the day player and the reader bar;
 * the stage follows the lesson's track"*). PRD § 8.12.
 *
 * Freally Handscore's lessons, inside the DAW. Four pages:
 *
 * - **Courses** — the fifteen courses (Piano, Reading, Rhythm, Ear, Theory, Songwriting, Lyrics,
 *   Rap & Flow, Arrangement, Mixing, Finger Drumming, Drum Kit, Guitar, Classical Guitar, Bass),
 *   then the open course's Continue, clocks and map (`CourseMap`);
 * - **Today** — the day player: the step's text with the reader bar (*Read Aloud*, TASK-404), its
 *   Start and *Show me* (TASK-403), the lesson bar (Listen, *Monitor*, the privacy light; TASK-405),
 *   the practice tools, the grade's feedback (TASK-406), a making step's tool and notebook page
 *   (TASK-402) — and a finger-drumming lesson's pads (`LessonDay`, `DrumLesson`);
 * - **History** — progress and clocks, the notebook pages, named versions and their diffs, the lead
 *   sheet (TASK-407);
 * - **Classics** — the classics and the passages, opened as a lesson or as a project; no Re-Dream
 *   (TASK-408).
 *
 * ⛔ **While a lesson is open, a band says the producer's project is set aside, safe**, with *Back to
 * my project* (`ProjectBand`, TASK-400's answer). ⛔ A refusal is said here, in the producer's
 * language, until the next answer or a dismissal.
 *
 * ▶ **Loaded lazily** (`components/layout/regionContent.tsx`' `import()`): a producer who never
 * opens it never downloads it. Its strings: Handscore's own around the lesson text (the `score`
 * namespace, all eighteen languages since M2) and the panel's new ones (`lessonsPanel.*`); the
 * lesson TEXT itself is English until the merged beta (owner, 2026-11-04).
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { useLessons } from '../../score/state/lessons';
import { startListen } from '../../score/state/listen';
import { DismissButton } from '../arrangement/StatusBar';
import { Tabs } from '../kit/Tabs';
import { Classics } from './Classics';
import { CourseMap } from './CourseMap';
import { DrumLesson } from './DrumLesson';
import { History } from './History';
import { LessonDay } from './LessonDay';
import { ProjectBand } from './ProjectBand';
import { problemOf } from './said';
import { useLessonClock } from './useLessonClock';
import '../../styles/lessons.css';

/** The panel's pages, in its tab row's order. */
export const PAGES = ['courses', 'today', 'history', 'classics'] as const;
export type Page = (typeof PAGES)[number];

export function LessonsPanel() {
  const { t, i18n } = useTranslation();
  const open = useLessons((s) => s.open);
  /** ⛔ TASK-437H: WHICH Day is open, if one is — another one opened from the track shows it too. */
  const dayNumber = useLessons((s) => s.day?.day ?? null);
  const dayOpen = dayNumber !== null;
  const problem = useLessons((s) => s.problem);
  const [page, setPage] = useState<Page>(() => (dayOpen ? 'today' : 'courses'));
  useLessonClock();

  // ⛔ The bridge's input as it stands — and one left open with nobody on this page asking for it
  // (a window before this one opened it) closed: no microphone listens unasked (FR-165).
  useEffect(() => {
    void startListen();
  }, []);

  // ⛔ A Day opened — from the map, Continue or a classic — is shown at once; leaving the lessons
  // goes back to the courses.
  useEffect(() => {
    setPage(dayOpen ? 'today' : 'courses');
  }, [dayOpen, dayNumber, open]);

  const labels: Record<Page, string> = {
    courses: t('lessonsPanel.tabs.courses'),
    today: t('lessonsPanel.tabs.today'),
    history: t('lessonsPanel.tabs.history'),
    classics: t('score:mode.classics'),
  };

  return (
    <div className="wavelyne-lessons-panel" data-testid="lessons-panel" data-lessons-panel="">
      {open && <ProjectBand />}
      {problem && (
        <div className="wavelyne-lessons-problem" role="alert" data-testid="lessons-problem">
          {/* ⚠ A key from the bridge, never a template group of the catalogues: said as it came. */}
          <span>{problemOf(problem, i18n)}</span>
          <DismissButton
            testId="lessons-problem-dismiss"
            onClick={() => {
              useLessons.setState({ problem: null });
            }}
          />
        </div>
      )}
      {/* ⛔ TASK-437H: the kit's tab rail (`pages/lessons.md`). */}
      <div className="wavelyne-lessons-head">
        <Tabs
          label={t('panels.lessons')}
          value={page}
          onChange={setPage}
          testId="lessons-tab"
          tabs={PAGES.map((id) => ({
            value: id,
            label: labels[id],
            panelId: 'lessons-page',
            id: `lessons-tab-${id}`,
            // ⚠ Today is a Day's: before one is open there is nothing to play.
            disabled: id === 'today' && !dayOpen,
          }))}
        />
      </div>
      <div
        id="lessons-page"
        className="wavelyne-lessons-body"
        role="tabpanel"
        aria-labelledby={`lessons-tab-${page}`}
        // ⛔ It scrolls, so it takes the focus: a keyboard reads all of it (WCAG 2.1.1).
        tabIndex={0}
      >
        {page === 'courses' && <CourseMap />}
        {page === 'today' && (
          <>
            <LessonDay />
            <DrumLesson />
          </>
        )}
        {page === 'history' && (
          <History
            onPage={() => {
              setPage('today');
            }}
          />
        )}
        {page === 'classics' && <Classics />}
      </div>
    </div>
  );
}
