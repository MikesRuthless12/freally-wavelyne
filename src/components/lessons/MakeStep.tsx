/**
 * ⛔⛔ **A MAKING STEP** — Phase M5, TASK-402 and TASK-406 (Handscore's PRD FR-127): the tool it
 * works in, its example, its timer, and Check — what each target found, said in craft terms, each
 * one markable as intended. ⛔ Never a verdict on taste: **a creative target marked *intended*
 * passes**, and the step with every target met or marked.
 *
 * ▶ Carried from Handscore's `src/components/Lessons/MakeStep.tsx` at `7949472`. Wavelyne's:
 *
 * - ⛔ **The tools are Wavelyne's own** (owner, 2026-11-04): the step's tool key opens it again —
 *   the arrangement, the Lyric Lane and its flow grid, the mixer the way its titlebar key does —
 *   and **the notebook is a page right here** in the Lessons panel.
 * - ⚠ The portfolio's PDF is Wavelyne's sheets PDF of the lesson's song (`pdf/export.ts`, M4's):
 *   the lead sheet with the words under the melody. Handscore's own song PDF did not come.
 * - A hit-readiness target says its reasons as the grade does (`score/components/Grade/found.ts`).
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { CheckId, Missing } from '../../bindings/score';
import { clockTime } from '../../lessons/time';
import { exportSheetsPdf } from '../../pdf/export';
import { usePdfJob } from '../../pdf/job';
import { CHECK_KEYS, foundOf } from '../../score/components/Grade/found';
import type { FoundView, StepView } from '../../score/lib/bridge-types';
import { onSong, openTool, RAP_COURSE, toolOf, useLessons } from '../../score/state/lessons';
import { Toggle } from '../controls/Toggle';
import { HardButton } from '../hardware/HardButton';
import { pocketText } from '../lyrics/checks';
import { ListenLight } from './listen/ListenLight';

/** A target's finding in words, in the learner's language. */
function useSentence() {
  const { t } = useTranslation();
  return (f: FoundView): string => {
    // A hit-readiness check: its reasons as the grade panel gives them.
    if (f.key === 'grade') {
      const { check, missing, ...found } = f.args;
      const id = check as CheckId;
      const keys = CHECK_KEYS[id] as (typeof CHECK_KEYS)[CheckId] | undefined;
      if (keys === undefined) return t('score:lessons.make.notYet');
      const measured = foundOf(
        {
          id,
          ...(missing === undefined ? {} : { missing: missing as Missing }),
          found: Object.fromEntries(Object.entries(found).map(([k, v]) => [k, Number(v)])),
        },
        t,
      );
      return `${t(keys.name)}: ${measured} ${t(keys.aim)}`;
    }
    // The values that are words (a section, a strip, a rhyme type …), in the learner's language.
    const args = Object.fromEntries(
      Object.entries(f.args).map(([k, v]) => [
        k,
        f.words.includes(k) ? t(`score:lessons.word.${v}`, { defaultValue: v }) : v,
      ]),
    );
    return t(`score:lessons.found.${f.key}`, args);
  };
}

/** The time left on the step's timer, in m:ss (`null` without one). */
function useTimer(minutes: number | null, openedAt: number): string | null {
  const [now, setNow] = useState(() => performance.now());
  useEffect(() => {
    if (!minutes) return;
    const id = window.setInterval(() => {
      setNow(performance.now());
    }, 1000);
    return () => {
      window.clearInterval(id);
    };
  }, [minutes]);
  if (!minutes) return null;
  return clockTime(Math.max(0, minutes * 60 - Math.floor((now - openedAt) / 1000)) * 1000);
}

/**
 * ⛔⛔ **RAP IT** — Rap & Flow's flow step (Handscore's FR-161, its flow grid's *Rap it* at
 * `7949472`): the working song rolls and the learner raps over it; Wavelyne's input hears the
 * syllables as they come (live listening, TASK-405 — ⛔ nothing recorded, nothing written), the
 * count shown as it grows; stopped, its last syllables settle and the take is timed against the
 * placed ones — how many were heard, and its pocket. ⛔ The step's Check judges that take's pocket,
 * and only until then. Offered in Rap & Flow only, as Handscore offered it: with its Listen switch
 * off, the switch itself stands here.
 */
function RapIt() {
  const { t } = useTranslation();
  const listening = useLessons((s) => s.course?.listen === true);
  const setListen = useLessons((s) => s.setListen);
  const rap = useLessons((s) => s.rap);
  const rapStart = useLessons((s) => s.rapStart);
  const rapStop = useLessons((s) => s.rapStop);
  return (
    <div className="wavelyne-lessons-keys" data-testid="make-rap">
      {!listening && rap.kind === 'idle' ? (
        <Toggle
          label={t('score:lessons.listen.switch')}
          hint={t('score:lessons.listen.title')}
          checked={false}
          onChange={(on) => void setListen(on)}
          testId="make-rap-listen"
        />
      ) : rap.kind === 'idle' ? (
        <HardButton
          data-testid="make-rap-it"
          title={t('score:lessons.listen.rapTitle')}
          onClick={() => void rapStart()}
        >
          {t('score:lessons.listen.rapIt')}
        </HardButton>
      ) : (
        <HardButton
          data-testid="make-rap-stop"
          disabled={rap.kind === 'settling'}
          onClick={() => void rapStop()}
        >
          {t('score:lessons.listen.rapStop')}
        </HardButton>
      )}
      {/* ⛔ The privacy light: lit exactly while the take's input is open (FR-165). */}
      <ListenLight testId="make-rap-light" />
      {rap.kind === 'rapping' && (
        <span className="wavelyne-lessons-rapped" role="status" data-testid="make-rap-heard">
          {t('score:lessons.listen.rapping', { n: rap.heard })}
        </span>
      )}
      {rap.kind === 'settling' && (
        <span className="wavelyne-lessons-rapped" role="status">
          {t('score:lessons.listen.settling')}
        </span>
      )}
      {rap.kind === 'idle' && rap.rapped && (
        <span className="wavelyne-lessons-rapped" role="status" data-testid="make-rapped">
          {t('score:lessons.listen.rapped', {
            matched: rap.rapped.matched,
            syllables: rap.rapped.syllables,
          })}{' '}
          · {pocketText(t, rap.rapped.lean, rap.rapped.off)}
        </span>
      )}
    </div>
  );
}

export function MakeStep({ step }: { step: StepView }) {
  const { t } = useTranslation();
  const rapsHere = useLessons((s) => s.course?.course === RAP_COURSE) && step.tool === 'flow';
  const take = useLessons((s) => s.take);
  const notebook = useLessons((s) => s.notebook);
  const openedAt = useLessons((s) => s.openedAt);
  const makeStart = useLessons((s) => s.makeStart);
  const makeCheck = useLessons((s) => s.makeCheck);
  const setIntended = useLessons((s) => s.setIntended);
  const setNotebook = useLessons((s) => s.setNotebook);
  const sentence = useSentence();
  const writing = usePdfJob((s) => s.busy !== null);
  const left = useTimer(step.minutes, openedAt);
  const result = take.kind === 'checked' ? take.result : null;
  const tool = step.tool ?? 'song';

  return (
    <div className="wavelyne-lessons-make" data-testid="make-step" data-tool={tool}>
      <div className="wavelyne-lessons-keys">
        {tool === 'notebook' ? (
          <span className="wavelyne-lessons-tool">{t('score:lessons.make.tool.notebook')}</span>
        ) : (
          // ⛔ The tool, opened again the way its own key opens it (TASK-402).
          <HardButton data-testid="make-tool" onClick={() => openTool(toolOf(step))}>
            {t(`score:lessons.make.tool.${tool}`)}
          </HardButton>
        )}
        {left !== null && (
          <span className="wavelyne-lessons-timer" data-testid="make-timer">
            {left === '0:00'
              ? t('score:lessons.make.timerDone')
              : t('score:lessons.make.timer', { left })}
          </span>
        )}
        {step.start && tool !== 'notebook' && (
          <HardButton
            data-testid="make-example"
            title={t('score:lessons.make.exampleNote')}
            onClick={() => void makeStart(true)}
          >
            {t('score:lessons.make.example')}
          </HardButton>
        )}
        {onSong(step.tool) && (
          <HardButton
            data-testid="make-portfolio"
            disabled={writing}
            onClick={() => void exportSheetsPdf()}
          >
            {t('score:lessons.make.portfolio')}
          </HardButton>
        )}
        <HardButton
          data-testid="make-check"
          primary
          disabled={take.kind === 'checking'}
          onClick={() => void makeCheck()}
        >
          {take.kind === 'checking'
            ? t('score:lessons.make.checking')
            : t('score:lessons.make.check')}
        </HardButton>
      </div>
      {rapsHere && <RapIt />}
      {tool === 'notebook' && (
        // ⛔ The notebook: a page inside the Lessons panel (owner, 2026-11-04).
        <textarea
          className="wavelyne-lessons-notebook"
          data-testid="make-notebook"
          aria-label={t('score:lessons.make.notebook')}
          value={notebook}
          spellCheck
          onChange={(e) => {
            setNotebook(e.target.value);
          }}
        />
      )}
      {result && (
        <>
          <ul className="wavelyne-lessons-found" data-testid="make-found">
            {result.found.map((f) => (
              <li
                key={f.target}
                className="wavelyne-lessons-finding"
                data-pass={f.pass || undefined}
                data-intended={f.intended || undefined}
                data-testid={`make-found-${f.target}`}
              >
                <span className="wavelyne-lessons-mark" aria-hidden="true">
                  {f.pass ? '✓' : f.intended ? '◆' : '•'}
                </span>
                <span className="wavelyne-lessons-said">{sentence(f)}</span>
                {!f.pass && (
                  <HardButton
                    data-testid={`make-intended-${f.target}`}
                    aria-pressed={f.intended}
                    onClick={() => void setIntended(f.target, !f.intended)}
                  >
                    {f.intended
                      ? t('score:lessons.make.unmark')
                      : t('score:lessons.make.markIntended')}
                  </HardButton>
                )}
              </li>
            ))}
          </ul>
          <p
            className="wavelyne-lessons-result"
            data-testid="make-result"
            data-passed={result.passed}
          >
            {result.passed ? t('score:lessons.make.passed') : t('score:lessons.make.notYet')}
          </p>
        </>
      )}
    </div>
  );
}
