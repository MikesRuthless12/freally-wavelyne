/**
 * ⛔⛔ **THE COURSE MAP — A JOURNEY TRACK** — Phase M5, TASK-401 (Handscore's PRD FR-095,
 * FR-122), laid out anew by THE LAYOUT PASS, TASK-437H (the owner, 2026-11-04: *"the "lessons"
 * needs to have a better layout than just buttons going all the way down to click on each"*), in
 * his picked direction (`design-system/freally-wavelyne/pages/lessons.md`):
 *
 * 1. **the courses** — a dropdown to choose one, and a strip of fifteen cartridges, each with its
 *    LED progress bar and *x of y Days passed* (one not begun yet says what it begins after, and
 *    still opens);
 * 2. **the Days** — the open course's Days along a timeline, grouped by week, a marker where each
 *    section begins (and a key to jump to it); each Day a node told apart by SHAPE as well as
 *    colour: passed (lit, a tick), today (ringed), a review Day (a notch), a checkpoint (a
 *    diamond), not reached yet (dim — it still opens). Arrows move along it; Enter opens one;
 * 3. **the foot** — the clocks in a display strip, and **Continue**, the panel's one rendered key.
 *
 * ⛔ Every course and every Day one press away, by keyboard too.
 */

import { useRef, type KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';

import { COURSES, enterCourse, useLessons } from '../../score/state/lessons';
import { Dropdown } from '../kit/Dropdown';
import { pageIsRtl } from '../kit/layer';
import { Clocks } from './Clocks';
import { Continue } from './Continue';

/** How many LED segments a cartridge's progress bar has. */
const SEGMENTS = 10;

/** ⛔ The fifteen courses: a dropdown, and a strip of cartridges. */
function Courses() {
  const { t } = useTranslation();
  const open = useLessons((s) => s.open);
  const here = useLessons((s) => (s.open ? (s.course?.course ?? null) : null));
  const cards = useLessons((s) => s.course?.courses);
  return (
    <>
      <div className="wavelyne-lessons-pick">
        <Dropdown
          label={t('score:lessons.coursePicker')}
          hideLabel
          value={here ?? ''}
          width="14em"
          testId="lesson-course-pick"
          options={[
            ...(here === null ? [{ value: '', label: t('score:lessons.coursePicker') }] : []),
            ...COURSES.map((id) => ({ value: id, label: t(`score:lessons.course.${id}`) })),
          ]}
          onChange={(id) => {
            if (id !== '') void enterCourse(id);
          }}
        />
      </div>
      <ul
        className="wavelyne-lessons-cartridges"
        aria-label={t('score:lessons.coursePicker')}
        data-testid="lesson-courses"
      >
        {COURSES.map((id) => {
          const card = cards?.find((c) => c.id === id);
          const lit =
            card === undefined || card.days === 0
              ? 0
              : Math.round((card.passed / card.days) * SEGMENTS);
          // ⚠ What a course not begun yet begins after: its tip, and the words under it.
          const after = card?.after
            ? t('score:lessons.after', {
                course: t(`score:lessons.course.${card.after[0]}`),
                day: card.after[1],
              })
            : undefined;
          return (
            <li
              key={id}
              className="wavelyne-lessons-cartridge"
              data-here={id === here || undefined}
            >
              <button
                type="button"
                className="wavelyne-lessons-cartridge-key"
                data-testid={`lesson-course-${id}`}
                aria-current={id === here ? 'true' : undefined}
                data-tip={after}
                onClick={() => void enterCourse(id)}
              >
                {t(`score:lessons.course.${id}`)}
              </button>
              {/* ⚠ The bar is a picture of the words beside it: hidden from a reader. */}
              <span className="wavelyne-lessons-ledbar" aria-hidden="true">
                {Array.from({ length: SEGMENTS }, (_, i) => (
                  <i key={i} data-on={i < lit || undefined} />
                ))}
              </span>
              {open && card && (
                <span className="wavelyne-lessons-level">
                  {t('score:lessons.courseDays', { passed: card.passed, days: card.days })}
                </span>
              )}
              {after !== undefined && <span className="wavelyne-lessons-after">{after}</span>}
            </li>
          );
        })}
      </ul>
    </>
  );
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

function range(from: number, to: number): number[] {
  return Array.from({ length: to - from + 1 }, (_, i) => from + i);
}

/** ⛔ The open course's Days along a timeline: its sections, their weeks, each Day a node. */
function DayTrack() {
  const { t } = useTranslation();
  const courseId = useLessons((s) => s.course?.course ?? 'piano');
  const sections = useLessons((s) => s.course?.sections);
  const days = useLessons((s) => s.course?.days);
  const done = useLessons((s) => s.course?.passed);
  const day = useLessons((s) => s.day);
  const place = useLessons((s) => s.course?.place?.day ?? null);
  const openDay = useLessons((s) => s.openDay);
  const track = useRef<HTMLDivElement | null>(null);
  if (!sections || !days || !done) return null;
  const passed = new Set(done);
  const reached = Math.max(0, ...done) + 1;
  // ⚠ The last Day ON THE TRACK — the sections' own end, which a course's list of Days can outrun.
  const last = Math.max(1, ...sections.map((section) => section.last));
  // The Day the learner is on: the one open, else the course's place.
  const today = day?.day ?? place;
  // ⚠ One tab stop: the Day the learner is on (else the next one to reach). ⛔ R1-3 (488.2): only
  // a Day ON the track — a place kept off it (a progress file another version wrote) left no node
  // the stop, and Tab passed the whole track by.
  const onTrack = today !== null && today >= 1 && today <= last;
  const focusDay = onTrack ? today : Math.min(reached, last);

  const focusNode = (n: number): void => {
    const target = track.current?.querySelector<HTMLButtonElement>(
      `[data-testid="lesson-day-${String(Math.min(Math.max(1, n), last))}"]`,
    );
    target?.focus();
    target?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
  };

  const onKeyDown = (event: KeyboardEvent, n: number): void => {
    const rtl = pageIsRtl();
    if (event.key === (rtl ? 'ArrowLeft' : 'ArrowRight')) focusNode(n + 1);
    else if (event.key === (rtl ? 'ArrowRight' : 'ArrowLeft')) focusNode(n - 1);
    else if (event.key === 'Home') focusNode(1);
    else if (event.key === 'End') focusNode(last);
    else return;
    event.preventDefault();
  };

  return (
    <nav className="wavelyne-lessons-map" aria-label={t('score:lessons.map')}>
      {/* ⛔ A key to each section's start: a rail drawn to scale leaves a short one unlabelled. */}
      <div className="wavelyne-lessons-jumps" role="group" aria-label={t('score:lessons.map')}>
        {sections.map((section) => (
          <button
            key={section.id}
            type="button"
            className="wavelyne-kit-tab"
            data-testid={`lesson-section-${section.id}`}
            onClick={() => {
              focusNode(section.first);
            }}
          >
            {t(`score:lessons.section.${section.id}`)}
          </button>
        ))}
      </div>
      <div className="wavelyne-lessons-track wavelyne-kit-well" ref={track}>
        {sections.map((section) => (
          <section
            key={section.id}
            className="wavelyne-lessons-section"
            aria-label={t(`score:lessons.section.${section.id}`)}
          >
            <h4 className="wavelyne-kit-eng wavelyne-lessons-milestone">
              {t(`score:lessons.section.${section.id}`)}{' '}
              <span className="wavelyne-lessons-level">
                {courseId === 'piano'
                  ? t(`score:lessons.level.${section.id}`)
                  : t('score:lessons.courseLevel', { first: section.first, last: section.last })}
              </span>
            </h4>
            <div className="wavelyne-lessons-weeks">
              {weeksOf(section.first, section.last).map(([from, to]) => {
                const n = Math.ceil(from / 7);
                return (
                  <div
                    key={from}
                    className="wavelyne-lessons-week"
                    role="group"
                    aria-label={t('score:lessons.week', { n })}
                    data-testid={`lesson-week-${String(n)}`}
                  >
                    <span className="wavelyne-lessons-week-n" aria-hidden="true">
                      {n}
                    </span>
                    <ol className="wavelyne-lessons-days">
                      {range(from, to).map((d) => {
                        const info = days[d - 1];
                        const isPassed = passed.has(d);
                        const isToday = today === d;
                        const ahead = d > reached;
                        const state = isPassed
                          ? 'passed'
                          : isToday
                            ? 'today'
                            : ahead
                              ? 'ahead'
                              : 'open';
                        // ⛔ R1-4 (488.2): named for what its shape shows — the ring, the notch,
                        // the diamond said it to the eye alone (the legend's own words).
                        const label = [
                          t('score:lessons.dayLabel', { n: d }),
                          info?.title ?? '',
                          state === 'today' ? t('score:lessons.legendKind.today') : '',
                          info?.review === true ? t('score:lessons.legendKind.review') : '',
                          info?.checkpoint === true ? t('score:lessons.legendKind.checkpoint') : '',
                          isPassed ? t('score:lessons.done') : '',
                          ahead ? t('score:lessons.ahead') : '',
                        ]
                          .filter((part) => part !== '')
                          .join(' — ');
                        return (
                          <li key={d}>
                            <button
                              type="button"
                              className="wavelyne-lessons-node"
                              data-testid={`lesson-day-${String(d)}`}
                              data-state={state}
                              data-review={info?.review === true || undefined}
                              data-checkpoint={info?.checkpoint === true || undefined}
                              data-done={isPassed || undefined}
                              data-ahead={ahead || undefined}
                              aria-current={day?.day === d ? 'true' : undefined}
                              aria-label={label}
                              data-tip={label}
                              tabIndex={d === focusDay ? 0 : -1}
                              onKeyDown={(event) => {
                                onKeyDown(event, d);
                              }}
                              onClick={() => void openDay(d)}
                            />
                          </li>
                        );
                      })}
                    </ol>
                  </div>
                );
              })}
            </div>
          </section>
        ))}
      </div>
      <ul className="wavelyne-lessons-legend" aria-label={t('score:lessons.legend')}>
        {(['passed', 'today', 'review', 'checkpoint', 'ahead'] as const).map((kind) => (
          <li key={kind}>
            <span
              className="wavelyne-lessons-node"
              data-state={kind === 'review' || kind === 'checkpoint' ? 'open' : kind}
              data-review={kind === 'review' || undefined}
              data-checkpoint={kind === 'checkpoint' || undefined}
              aria-hidden="true"
            />
            {t(`score:lessons.legendKind.${kind}`)}
          </li>
        ))}
      </ul>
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
          <DayTrack />
          {/* ⛔ The foot: the clocks in their display strip, and Continue — the panel's one
              rendered key. */}
          <div className="wavelyne-lessons-foot">
            <Clocks day={day} />
            <Continue />
          </div>
        </>
      )}
    </div>
  );
}
