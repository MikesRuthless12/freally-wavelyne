/**
 * ⛔⛔ **THE DAY PLAYER** — Phase M5, TASK-401, TASK-403 to TASK-406 (Handscore's PRD FR-095,
 * FR-097–098, FR-101–102, FR-164): the Day's steps; the step's text — the word being read lit like
 * a karaoke screen and its sentence faintly, kept in view like a teleprompter, only while Read
 * Aloud reads or holds a word; the reader bar; and for a step that plays, its Start and *Show me*,
 * **the lesson bar** (Listen, *Monitor*, the privacy light, Input…), the practice tools (one hand
 * or both, the A/B loop, the tempo), how the run stands and, once judged, what went well and what
 * to fix — or a making step's tool and its notebook, or a chart.
 *
 * ▶ Carried from Handscore's `src/components/Lessons/LessonText.tsx` at `7949472` (and its day's
 * steps from `LessonPanel.tsx`). Wavelyne's, each marked where it is:
 *
 * - ⛔ **The Monitor switch** (TASK-400's answer, owner 2026-11-04): in the lesson bar of a course
 *   that listens, **off by default**, remembered per course — hearing yourself, guitar and bass
 *   through the stock amp. The hardware set's rendered switch (`controls/Toggle`), as every
 *   switch in the panel is (425.2: the owner's rule, the controls are the hardware set's).
 * - ⛔ **The privacy light** is the bridge's `open`, never the page's wish: lit exactly while the
 *   input is open for the lesson.
 * - ⚠ The lesson TEXT is English until the merged beta (owner, 2026-11-04): it is shown with
 *   `lang="en"`, so a screen reader reads it in English under any interface language; everything
 *   around it is in all eighteen.
 * - ⚠ Handscore's guitar dot-lead slider did not come: the stage's neck has no lead setting yet.
 */

import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { sentenceStarts, wordAt } from '../../lessons/readAloud';
import { useReducedMotion } from '../../state/motion';
import { courseListens, modeOf, useLessons, type Practice } from '../../score/state/lessons';
import { loadDevices, useListen } from '../../score/state/listen';
import { Toggle } from '../controls/Toggle';
import { HardButton } from '../hardware/HardButton';
import { Range } from '../hardware/Range';
import { ListenDialog } from './listen/ListenDialog';
import { ListenLight } from './listen/ListenLight';
import { Feedback } from './Feedback';
import { MakeStep } from './MakeStep';
import { NumberChart } from './NumberChart';
import { ReadAloud } from './ReadAloud';
import { ShowMe } from './ShowMe';

const HANDS: Practice['hands'][] = ['both', 'right', 'left'];

/** The Day's steps, each a key to open it (Handscore's `LessonPanel`' list). */
function Steps() {
  const { t } = useTranslation();
  const day = useLessons((s) => s.day);
  const step = useLessons((s) => s.step);
  const goStep = useLessons((s) => s.goStep);
  if (!day) return null;
  return (
    <ol className="wavelyne-lessons-steps" aria-label={t('score:lessons.steps')}>
      {day.steps.map((s, i) => (
        <li key={i}>
          <button
            type="button"
            className="wavelyne-lessons-row"
            data-testid={`lesson-step-${String(i)}`}
            data-kind={s.kind}
            aria-current={i === step ? 'step' : undefined}
            onClick={() => {
              goStep(i);
            }}
          >
            <span className="wavelyne-lessons-kind">{t(`score:lessons.kind.${s.kind}`)}</span>
            <span className="wavelyne-lessons-line" lang="en">
              {s.text?.split('\n')[0]}
            </span>
          </button>
        </li>
      ))}
    </ol>
  );
}

/**
 * ⛔⛔ **THE LESSON BAR** — the course's Listen switch, its **Monitor** switch (off by default),
 * the privacy light while the lesson listens, and the input. Only in a course that listens, and
 * never for a watch step (nothing is played).
 */
function LessonBar() {
  const { t } = useTranslation();
  const listen = useLessons((s) => s.course?.listen === true);
  // ⛔ Off unless the bridge says this course is monitored (TASK-400's answer): its last
  // `listen_monitor` answer, else the course map's own (`CourseView.monitor`), else the listening
  // settings it keeps on this machine.
  const course = useLessons((s) => s.course?.course ?? '');
  const answered = useLessons((s) => s.monitored[course]);
  const mapped = useLessons((s) => s.course?.monitor);
  const kept = useListen((s) => s.devices?.settings.monitor?.[course]);
  const monitor = (answered ?? mapped ?? kept) === true;
  const setListen = useLessons((s) => s.setListen);
  const setMonitor = useLessons((s) => s.setMonitor);
  const [input, setInput] = useState(false);
  // The settings as the bridge keeps them — the Monitor switch among them.
  useEffect(() => {
    void loadDevices();
  }, []);
  return (
    <div className="wavelyne-lessons-bar" data-testid="lesson-listen">
      <Toggle
        label={t('score:lessons.listen.switch')}
        hint={t('score:lessons.listen.title')}
        checked={listen}
        onChange={(on) => void setListen(on)}
        testId="lesson-listen-switch"
      />
      <Toggle
        label={t('lessonsPanel.monitor')}
        hint={t('lessonsPanel.monitorHint')}
        checked={monitor}
        onChange={(on) => void setMonitor(on)}
        testId="lesson-monitor"
      />
      {/* ⛔ The privacy light: lit exactly while the lesson's input is open (the bridge's word,
          never this switch's) — and always there, so a screen reader hears it come and go. */}
      <ListenLight testId="lesson-listen-light" />
      {listen && (
        <HardButton
          aria-haspopup="dialog"
          aria-expanded={input}
          data-testid="lesson-listen-input"
          onClick={() => {
            setInput(true);
          }}
        >
          {t('score:lessons.listen.input')}
        </HardButton>
      )}
      {input && (
        <ListenDialog
          onClose={() => {
            setInput(false);
          }}
        />
      )}
    </div>
  );
}

export function LessonDay() {
  const { t } = useTranslation();
  const step = useLessons((s) => (s.day ? (s.day.steps[s.step] ?? null) : null));
  const day = useLessons((s) => s.day);
  const take = useLessons((s) => s.take);
  const word = useLessons((s) => s.word);
  const reader = useLessons((s) => s.reader);
  const streak = useLessons((s) => s.streak);
  const reps = useLessons((s) => s.reps);
  const bpm = useLessons((s) => s.bpm);
  const practice = useLessons((s) => s.practice);
  const setPractice = useLessons((s) => s.setPractice);
  const start = useLessons((s) => s.start);
  const preview = useLessons((s) => s.preview);
  const showMe = useLessons((s) => s.showMe);
  const goStep = useLessons((s) => s.goStep);
  const index = useLessons((s) => s.step);
  const count = useLessons((s) => s.day?.steps.length ?? 0);
  const on = useLessons((s) => s.course?.readAloud.on ?? false);
  const chart = useLessons((s) => s.chart);
  const listens = useLessons(courseListens);
  const reduce = useReducedMotion();
  const lit = useRef<HTMLSpanElement | null>(null);
  const text = step?.text ?? '';
  const exercise = day?.exercises.find((e) => e.item === step?.exercise) ?? null;
  const mode = step ? modeOf(step) : null;
  // The practice tools (hands, the loop, the tempo) are a played exercise's: not an ear drill's.
  const checked = mode !== null && mode !== 'watch' && mode !== 'ask';

  // Lit only while Read Aloud is on and reading, holding or running a word.
  const span = useMemo(
    () => (on && reader !== 'stopped' ? wordAt(text, word) : null),
    [on, reader, text, word],
  );
  const starts = useMemo(() => sentenceStarts(text), [text]);
  const sentence = useMemo((): [number, number] | null => {
    if (!span) return null;
    const from = [...starts].reverse().find((s) => s <= span[0]) ?? 0;
    return [from, starts.find((s) => s > span[0]) ?? text.length];
  }, [span, starts, text]);

  // The teleprompter: the lit line kept in view (Reduce motion: it jumps), moved once a word.
  const litStart = span?.[0] ?? null;
  useEffect(() => {
    if (litStart !== null)
      lit.current?.scrollIntoView?.({ block: 'nearest', behavior: reduce ? 'auto' : 'smooth' });
  }, [reduce, litStart]);

  if (!day) return null;

  const status = (() => {
    if (preview) return t('score:lessons.showMe.status');
    switch (take.kind) {
      case 'watching':
        return t('score:lessons.watching');
      case 'waiting':
        return t('score:lessons.waiting');
      case 'countIn':
        return t('score:lessons.countIn', { beats: take.beats });
      case 'playing':
        return t('score:lessons.listening');
      case 'asking':
        return t('score:lessons.asking', { q: take.q + 1, of: take.of });
      case 'answering':
        return t('score:lessons.answering', { q: take.q + 1, of: take.of });
      case 'judged':
        if (take.outcome.dayPassed) return t('score:lessons.dayPassed', { n: day.day });
        if (take.outcome.passed) return t('score:lessons.passed');
        if (take.outcome.eased) return t('score:lessons.eased', { bpm: take.outcome.bpm });
        return reps > 1 ? t('score:lessons.streak', { n: streak }) : null;
      default:
        return null;
    }
  })();

  return (
    <section className="wavelyne-lessons-day" data-testid="lesson-text" aria-live="off">
      <h3 className="wavelyne-lessons-heading">
        {t('score:lessons.day', { n: day.day })} · <span lang="en">{day.title}</span>
      </h3>
      <Steps />
      {/* ⚠ The lesson's own words: English until the merged beta, said as English. */}
      <div className="wavelyne-lessons-words" data-testid="lesson-words" lang="en">
        {span && sentence ? (
          <>
            {text.slice(0, sentence[0])}
            <span className="wavelyne-lessons-sentence">
              {text.slice(sentence[0], span[0])}
              <span ref={lit} className="wavelyne-lessons-lit" data-testid="lesson-lit">
                {text.slice(span[0], span[1])}
              </span>
              {text.slice(span[1], sentence[1])}
            </span>
            {text.slice(sentence[1])}
          </>
        ) : (
          text
        )}
      </div>
      <ReadAloud text={text} />
      {mode !== null && (
        <div className="wavelyne-lessons-run" data-testid="lesson-run" data-state={take.kind}>
          <div className="wavelyne-lessons-keys">
            <HardButton data-testid="lesson-start" primary onClick={() => void start()}>
              {take.kind === 'idle' || preview
                ? t('score:lessons.start')
                : t('score:lessons.again')}
            </HardButton>
            {mode !== 'ask' && step?.exercise && !preview && (
              <HardButton
                data-testid="lesson-show-me"
                title={t('score:lessons.showMe.title')}
                onClick={() => void showMe()}
              >
                {t('score:lessons.showMe.open')}
              </HardButton>
            )}
          </div>
          {preview && <ShowMe preview={preview} />}
          {listens && mode !== 'watch' && <LessonBar />}
          {checked && exercise && (
            <div className="wavelyne-lessons-tools">
              {exercise.hands === 'both' && (
                <div
                  className="wavelyne-lessons-keys"
                  role="radiogroup"
                  aria-label={t('score:lessons.handsSeparate')}
                >
                  {HANDS.map((h) => (
                    <HardButton
                      key={h}
                      role="radio"
                      aria-checked={practice.hands === h}
                      data-testid={`lesson-hands-${h}`}
                      onClick={() => {
                        setPractice({ hands: h });
                      }}
                    >
                      {t(`score:lessons.hands.${h}`)}
                    </HardButton>
                  ))}
                </div>
              )}
              <label className="wavelyne-lessons-bars">
                {t('score:chips.bars')}
                <input
                  type="number"
                  className="wavelyne-lessons-number"
                  min={1}
                  max={exercise.bars}
                  value={practice.from ?? ''}
                  placeholder="1"
                  data-testid="lesson-from"
                  onChange={(e) => {
                    setPractice({ from: e.target.value ? Number(e.target.value) : null });
                  }}
                />
                –
                <input
                  type="number"
                  className="wavelyne-lessons-number"
                  min={1}
                  max={exercise.bars}
                  value={practice.to ?? ''}
                  placeholder={String(exercise.bars)}
                  data-testid="lesson-to"
                  onChange={(e) => {
                    setPractice({ to: e.target.value ? Number(e.target.value) : null });
                  }}
                />
              </label>
              <label className="wavelyne-lessons-tempo">
                <span data-testid="lesson-bpm">
                  {exercise.ladder
                    ? t('score:lessons.ladder', {
                        bpm: bpm ?? exercise.ladder.at,
                        target: exercise.ladder.to,
                      })
                    : `${t('score:chips.tempo')} ♩ = ${String(practice.bpm ?? bpm ?? exercise.tempo)}`}
                </span>
                <Range
                  min={20}
                  max={Math.max(exercise.tempo, exercise.ladder?.to ?? 0, 60) + 40}
                  step={1}
                  value={practice.bpm ?? bpm ?? exercise.tempo}
                  aria-label={t('score:chips.tempo')}
                  data-testid="lesson-tempo"
                  onChange={(e) => {
                    setPractice({ bpm: Number(e.target.value) });
                  }}
                />
              </label>
            </div>
          )}
          {status && (
            <span className="wavelyne-lessons-status" data-testid="lesson-status" role="status">
              {status}
            </span>
          )}
        </div>
      )}
      {step?.kind === 'make' && <MakeStep step={step} />}
      {step?.kind === 'chart' &&
        (chart === undefined ? (
          <p className="wavelyne-lessons-note">{t('score:lessons.chart.loading')}</p>
        ) : (
          <NumberChart chart={chart} />
        ))}
      {take.kind === 'judged' && <Feedback summary={take.outcome.summary} />}
      {take.kind === 'judged' && (
        <span
          className="wavelyne-lessons-result"
          data-testid="lesson-result"
          data-correct={take.outcome.correct}
          data-passed={take.outcome.passed}
        >
          {t('score:lessons.result', {
            notes: take.outcome.summary.notes,
            timing: take.outcome.summary.timing,
          })}
        </span>
      )}
      {index + 1 < count && (
        <HardButton
          data-testid="lesson-next"
          onClick={() => {
            goStep(index + 1);
          }}
        >
          {t('score:lessons.next')}
        </HardButton>
      )}
    </section>
  );
}
