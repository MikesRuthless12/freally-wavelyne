/**
 * ⛔⛔ **THE COURSE MAP** — Phase M5, TASK-401 (Handscore's PRD FR-095, FR-122; its owner
 * instruction 106): the fifteen courses, then — a course open — Continue and the clocks, and the
 * map: the sections, their weeks and Days, which are done and where the learner is. Any Day can be
 * opened by hand; one not reached yet says so and still opens.
 *
 * ▶ Carried from Handscore's `src/components/Lessons/LessonPanel.tsx` (the map) and its
 * `ModePicker`' lessons card at `7949472`. Wavelyne's: ⛔ **the fifteen courses are the panel's
 * first face** — Handscore's picker offered the piano alone and the rest behind it; here each
 * course is a key that opens its lessons (`enterCourse`), the producer's project set aside.
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import { COURSES, enterCourse, useLessons } from '../../score/state/lessons';
import { HardButton } from '../hardware/HardButton';
import { Clocks } from './Clocks';
import { Continue } from './Continue';

function range(from: number, to: number): number[] {
  return Array.from({ length: to - from + 1 }, (_, i) => from + i);
}

/** The section's Days in weeks of seven, by the course's own numbering. */
function weeksOf(first: number, last: number): [number, number][] {
  const out: [number, number][] = [];
  for (let start = first; start <= last;) {
    const end = Math.min(last, Math.ceil(start / 7) * 7);
    out.push([start, end]);
    start = end + 1;
  }
  return out;
}

/** ⛔ The fifteen courses, each a key: the course's lessons open on it. */
function Courses() {
  const { t } = useTranslation();
  const open = useLessons((s) => s.open);
  const here = useLessons((s) => (s.open ? (s.course?.course ?? null) : null));
  const cards = useLessons((s) => s.course?.courses);
  return (
    <ul
      className="wavelyne-lessons-courses"
      aria-label={t('score:lessons.coursePicker')}
      data-testid="lesson-courses"
    >
      {COURSES.map((id) => {
        const card = cards?.find((c) => c.id === id);
        return (
          <li key={id} className="wavelyne-lessons-course" data-here={id === here || undefined}>
            <HardButton
              data-testid={`lesson-course-${id}`}
              aria-current={id === here ? 'true' : undefined}
              title={
                card?.after
                  ? t('score:lessons.after', {
                      course: t(`score:lessons.course.${card.after[0]}`),
                      day: card.after[1],
                    })
                  : undefined
              }
              onClick={() => void enterCourse(id)}
            >
              {t(`score:lessons.course.${id}`)}
            </HardButton>
            {open && card && (
              <span className="wavelyne-lessons-level">
                {t('score:lessons.courseDays', { passed: card.passed, days: card.days })}
              </span>
            )}
          </li>
        );
      })}
    </ul>
  );
}

/** The open course's map: its sections, their weeks, each week's Days. */
function DayMap() {
  const { t } = useTranslation();
  const courseId = useLessons((s) => s.course?.course ?? 'piano');
  const sections = useLessons((s) => s.course?.sections);
  const days = useLessons((s) => s.course?.days);
  const done = useLessons((s) => s.course?.passed);
  const day = useLessons((s) => s.day);
  const openDay = useLessons((s) => s.openDay);
  const [week, setWeek] = useState<number | null>(null);
  if (!sections || !days || !done) return null;
  const passed = new Set(done);
  const reached = Math.max(0, ...done) + 1;
  const openWeek = week ?? Math.ceil((day?.day ?? 1) / 7);
  return (
    <nav className="wavelyne-lessons-map" aria-label={t('score:lessons.map')}>
      {sections.map((section) => (
        <section key={section.id} className="wavelyne-lessons-section">
          <h4 className="wavelyne-lessons-heading">
            {t(`score:lessons.section.${section.id}`)}{' '}
            <span className="wavelyne-lessons-level">
              {courseId === 'piano'
                ? t(`score:lessons.level.${section.id}`)
                : t('score:lessons.courseLevel', { first: section.first, last: section.last })}
            </span>
          </h4>
          {weeksOf(section.first, section.last).map(([from, to]) => {
            const n = Math.ceil(from / 7);
            const isOpen = n === openWeek;
            return (
              <div key={from} className="wavelyne-lessons-week">
                <button
                  type="button"
                  className="wavelyne-lessons-row"
                  aria-expanded={isOpen}
                  data-testid={`lesson-week-${String(n)}`}
                  onClick={() => {
                    setWeek(isOpen ? -1 : n);
                  }}
                >
                  {t('score:lessons.week', { n })}
                </button>
                {isOpen && (
                  <ol className="wavelyne-lessons-days">
                    {range(from, to).map((d) => {
                      const info = days[d - 1];
                      return (
                        <li key={d}>
                          <button
                            type="button"
                            className="wavelyne-lessons-row"
                            data-testid={`lesson-day-${String(d)}`}
                            data-done={passed.has(d) || undefined}
                            data-ahead={d > reached || undefined}
                            aria-current={day?.day === d ? 'true' : undefined}
                            title={d > reached ? t('score:lessons.ahead') : undefined}
                            onClick={() => void openDay(d)}
                          >
                            <span className="wavelyne-lessons-n">{d}</span>
                            <span className="wavelyne-lessons-line" lang="en">
                              {info?.title}
                            </span>
                            {passed.has(d) && (
                              <span
                                className="wavelyne-lessons-done"
                                role="img"
                                aria-label={t('score:lessons.done')}
                              >
                                ✓
                              </span>
                            )}
                          </button>
                        </li>
                      );
                    })}
                  </ol>
                )}
              </div>
            );
          })}
        </section>
      ))}
    </nav>
  );
}

export function CourseMap() {
  const open = useLessons((s) => s.open);
  const day = useLessons((s) => s.day?.day ?? null);
  return (
    <div className="wavelyne-lessons-page" data-testid="lesson-panel">
      <Courses />
      {open && (
        <>
          <Continue />
          <Clocks day={day} />
          <DayMap />
        </>
      )}
    </div>
  );
}
