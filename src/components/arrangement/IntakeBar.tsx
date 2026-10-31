/**
 * ⛔⛔ **WHAT AN IMPORT AS PARTS IS DOING, AND WHAT IT FOUND** — TASK-362.
 *
 * ▶ Freally Handscore's `ImportOverlay` (TASK-102), on Wavelyne's kit (TASK-353):
 * while a file is read, its name, how far it has got and a Cancel that leaves
 * the project as it was; once it has landed, the parts it found and what it
 * could not hear; or why it did not come in, naming the file's format. It sits
 * beside the clip conversion's bar, the other long job a producer starts and
 * waits on, on the same line (`StatusBar.tsx`).
 *
 * ⚠ **Handscore's drop-here offer does not come.** Its stage took any file let
 * go over it; Wavelyne's arrangement takes a drop as a clip (`DropNotice`,
 * TASK-049), and parts are only ever asked for: from the explorer, or from an
 * audio clip's own menu once it has landed.
 *
 * ⛔ **Determinate**: the figure is the job's own; nothing here predicts it.
 * ⚠ The answer stays until it is read, like the conversion's.
 */

import { useTranslation } from 'react-i18next';

import {
  cancelIntake,
  dismissIntake,
  refusalLine,
  saidLines,
  stepLine,
  useIntake,
} from '../../state/intake';
import { HardButton } from '../hardware/HardButton';

import { ProgressBar } from './ProgressBar';
import { DismissButton, StatusBar } from './StatusBar';

export function IntakeBar() {
  const { t, i18n } = useTranslation();
  const running = useIntake((state) => state.running);
  const answer = useIntake((state) => state.answer);

  if (running !== null) {
    const line = stepLine(running.step, running.name, t);
    return (
      <StatusBar testId="intake-progress">
        <span className="wavelyne-convert-what">{line}</span>
        <ProgressBar percent={running.percent} label={line} testId="intake-bar" />
        {/* ⛔ **A real key**, as Handscore's Cancel was: the one action this
            bar offers while it runs. */}
        <HardButton data-testid="intake-cancel" onClick={() => void cancelIntake()}>
          {t('score:import.cancel')}
        </HardButton>
      </StatusBar>
    );
  }

  if (answer === null) return null;
  const dismiss = <DismissButton onClick={dismissIntake} testId="intake-dismiss" />;

  if (!('said' in answer)) {
    const problem = 'error' in answer ? answer.error : refusalLine(answer.refused, t);
    // ⚠ A job let go says nothing: Rust drops it, and so does the bar.
    if (problem === '') return null;
    return (
      <StatusBar testId="intake-refused">
        <span className="wavelyne-convert-what">{problem}</span>
        {dismiss}
      </StatusBar>
    );
  }

  const [found, ...notes] = saidLines(answer.said, t, i18n.language);
  return (
    <StatusBar testId="intake-result">
      <span className="wavelyne-convert-what">{found}</span>
      {notes.map((line) => (
        <span key={line} className="wavelyne-convert-note">
          {line}
        </span>
      ))}
      {dismiss}
    </StatusBar>
  );
}
