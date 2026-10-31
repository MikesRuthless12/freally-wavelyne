/**
 * ⛔⛔ **THE HIT-READINESS GRADE, AS AN WAVELYNE PANEL** — TASK-364 (Handscore's
 * PRD FR-121; owner instruction 99, kept 2026-10-28).
 *
 * The arrangement's letter and score, then every check — what it measured,
 * what it aims for and the points it earned — grouped by what it reads, so the
 * grade teaches; then what it was read from (the sections the markers open,
 * the tracks the parts are, the lyric sheet) and the drops, as suggestions.
 *
 * ▶ **Handscore's panel, re-pointed.** Its words box and title field are gone:
 * the words are the Lyric Lane's and the title is the project's name, so the
 * panel says where each came from instead of keeping a second copy. Its
 * sentences are Handscore's own (`score:grade.…`); the panel's new ones are
 * Wavelyne's (`gradePanel.…`). It wears Wavelyne's tokens and its strip
 * button, and nothing of Handscore's or MIDI Master's kit (`kit.test.ts`).
 *
 * ⛔ **Hit-readiness, never a probability or a prediction**: the bridge grades
 * by rule (`wavelyne_score::grade`), and every string here says so (the gate in
 * `grade.test.ts`). ⛔ **And nothing here writes**: a suggestion is advice, and
 * the bridge's `song_craft` only reads.
 */

import type { TFunction } from 'i18next';
import { useTranslation } from 'react-i18next';

import type { Group, Outcome } from '../../../bindings/score';
import { listOf } from '../../../i18n/list';
import type { CraftDrop, CraftPart, CraftSection, SongCraft } from '../../lib/bridge-types';
import { useLayerEscape } from '../../../components/motion/useLayerEscape';
import { closeGrade, useGrade } from '../../state/grade';
import {
  CHECK_KEYS,
  GROUP_KEYS,
  KIND_KEYS,
  OUTCOME_KEYS,
  PART_KEYS,
  UNGRADED_KEYS,
  foundOf,
  refusalOf,
} from './found';
import './grade.css';

const GROUPS: readonly Group[] = ['arrangement', 'parts', 'words'];

/** Each outcome's mark beside its check — a shape, never only a colour. */
const MARK: Record<Outcome, string> = { pass: '✓', partly: '½', miss: '✗', notGraded: '–' };

/** A section's kind as the panel says it: its own, or a kind of its own. */
function kindOf(section: CraftSection, t: TFunction): string {
  return section.known ? t(KIND_KEYS[section.kind]) : t('gradePanel.ownKind');
}

/** Parts named in a sentence, in the reader's language's own list. */
function partsIn(parts: readonly CraftPart['part'][], t: TFunction, language: string): string {
  return listOf(
    parts.map((part) => t(PART_KEYS[part])),
    language,
  );
}

/** The grade itself: its letter, its score and every check under what it reads. */
function Checks({ craft }: { craft: SongCraft }) {
  const { t } = useTranslation();
  const grade = craft.grade;
  if (grade === null) {
    return (
      <p className="wavelyne-grade-ungraded" data-testid="grade-ungraded">
        {craft.ungraded === null
          ? t('gradePanel.unavailable')
          : t(UNGRADED_KEYS[craft.ungraded], { name: craft.long ?? '' })}
      </p>
    );
  }
  return (
    <>
      <header className="wavelyne-grade-head">
        <span
          className="wavelyne-grade-letter"
          data-letter={grade.letter}
          data-testid="grade-letter"
        >
          {grade.letter}
        </span>
        <div className="wavelyne-grade-named">
          {craft.title !== null && <span className="wavelyne-grade-song">{craft.title}</span>}
          <span className="wavelyne-grade-score" data-testid="grade-score">
            {t('score:grade.score', { score: grade.score })}
          </span>
        </div>
      </header>
      <p className="wavelyne-grade-note">{t('score:grade.note')}</p>
      {GROUPS.map((group) => (
        <section key={group} className="wavelyne-grade-group">
          <h4 className="wavelyne-grade-group-name">{t(GROUP_KEYS[group])}</h4>
          <ul className="wavelyne-grade-checks">
            {grade.checks
              .filter((check) => check.group === group)
              .map((check) => (
                <li
                  key={check.id}
                  className="wavelyne-grade-check"
                  data-outcome={check.outcome}
                  data-testid={`grade-check-${check.id}`}
                >
                  <span
                    className="wavelyne-grade-mark"
                    aria-label={t(OUTCOME_KEYS[check.outcome])}
                  >
                    {MARK[check.outcome]}
                  </span>
                  <div className="wavelyne-grade-body">
                    <div className="wavelyne-grade-line">
                      <strong>{t(CHECK_KEYS[check.id].name)}</strong>
                      <span className="wavelyne-grade-points">
                        {check.outcome === 'notGraded'
                          ? t(OUTCOME_KEYS.notGraded)
                          : t('score:grade.points', { points: check.points, weight: check.weight })}
                      </span>
                    </div>
                    <p className="wavelyne-grade-found">{foundOf(check, t)}</p>
                    <p className="wavelyne-grade-aim">{t(CHECK_KEYS[check.id].aim)}</p>
                  </div>
                </li>
              ))}
          </ul>
        </section>
      ))}
    </>
  );
}

/** What the grade was read from: the sections, the tracks, the words. */
function ReadFrom({ craft }: { craft: SongCraft }) {
  const { t } = useTranslation();
  return (
    <section className="wavelyne-grade-group" data-testid="grade-read-from">
      {craft.sections.length > 0 && (
        <>
          <h4 className="wavelyne-grade-group-name">{t('gradePanel.sections')}</h4>
          <ul className="wavelyne-grade-sections">
            {craft.sections.map((section, at) => (
              <li
                key={`${section.firstBar}`}
                className="wavelyne-grade-section"
                data-testid={`grade-section-${at}`}
              >
                <strong>{section.name}</strong>
                <span>{kindOf(section, t)}</span>
                <span className="wavelyne-grade-points">
                  {t('gradePanel.bars', {
                    from: section.firstBar + 1,
                    to: section.firstBar + section.bars,
                  })}
                </span>
                {section.energy !== null && (
                  <span className="wavelyne-grade-points">
                    {t('gradePanel.energy', { energy: section.energy })}
                  </span>
                )}
              </li>
            ))}
          </ul>
          {craft.before > 0 && (
            <p className="wavelyne-grade-aim">
              {t('gradePanel.before', { bar: craft.before + 1 })}
            </p>
          )}
        </>
      )}
      {craft.parts.length > 0 && (
        <>
          <h4 className="wavelyne-grade-group-name">{t('gradePanel.readFrom')}</h4>
          <ul className="wavelyne-grade-sections">
            {craft.parts.map((part) => (
              <li
                key={part.part}
                className="wavelyne-grade-section"
                data-testid={`grade-part-${part.part}`}
              >
                <strong>{t(PART_KEYS[part.part])}</strong>
                <span>{part.track}</span>
              </li>
            ))}
          </ul>
          <p className="wavelyne-grade-aim" data-testid="grade-words-from">
            {craft.words === null
              ? t('gradePanel.noWords')
              : t('gradePanel.words', { track: craft.words })}
          </p>
        </>
      )}
    </section>
  );
}

/** The big drop's sentence, and what would make it one. */
function DropLines({ drop, craft }: { drop: CraftDrop; craft: SongCraft }) {
  const { t, i18n } = useTranslation();
  const section = craft.sections[drop.section];
  if (section === undefined) return null;
  const at = { name: section.name, bar: section.firstBar + 1 };
  return (
    <>
      <li className="wavelyne-grade-suggestion" data-testid="grade-drop">
        {drop.named
          ? t('gradePanel.drop.named', at)
          : t('gradePanel.drop.suggested', { ...at, from: drop.from ?? 0, to: drop.to })}
      </li>
      {drop.bringIn.length === 0 && drop.takeOut.length === 0 && (
        <li className="wavelyne-grade-suggestion">{t('gradePanel.drop.ready')}</li>
      )}
      {drop.bringIn.length > 0 && (
        <li className="wavelyne-grade-suggestion" data-testid="grade-drop-bring-in">
          {t('gradePanel.drop.bringIn', { parts: partsIn(drop.bringIn, t, i18n.language) })}
        </li>
      )}
      {drop.takeOut.length > 0 && (
        <li className="wavelyne-grade-suggestion" data-testid="grade-drop-take-out">
          {t('gradePanel.drop.takeOut', { parts: partsIn(drop.takeOut, t, i18n.language) })}
        </li>
      )}
    </>
  );
}

/** ⛔ The drops, as suggestions — nothing here is applied. */
function Drops({ craft }: { craft: SongCraft }) {
  const { t } = useTranslation();
  return (
    <section className="wavelyne-grade-group" data-testid="grade-drops">
      <h4 className="wavelyne-grade-group-name">{t('gradePanel.drops')}</h4>
      <ul className="wavelyne-grade-suggestions">
        {craft.drop === null ? (
          <li className="wavelyne-grade-suggestion" data-testid="grade-drop">
            {t('gradePanel.drop.none')}
          </li>
        ) : (
          <DropLines drop={craft.drop} craft={craft} />
        )}
        {craft.dropOuts.length === 0 && (
          <li className="wavelyne-grade-suggestion">{t('gradePanel.dropOut.none')}</li>
        )}
        {craft.dropOuts.map((dropOut) => (
          <li
            key={dropOut.before}
            className="wavelyne-grade-suggestion"
            data-present={dropOut.present}
            data-testid={`grade-drop-out-${dropOut.before}`}
          >
            {t(dropOut.present ? 'gradePanel.dropOut.present' : 'gradePanel.dropOut.suggested', {
              name: craft.sections[dropOut.before]?.name ?? '',
              bar: dropOut.bar + 1,
            })}
          </li>
        ))}
        {craft.sitsOut !== null && (
          <li className="wavelyne-grade-suggestion" data-testid="grade-sits-out">
            {craft.sitsOut ? t('gradePanel.sitsOut.yes') : t('gradePanel.sitsOut.no')}
          </li>
        )}
      </ul>
    </section>
  );
}

/** ⛔ **The grade of one answer** — what the floating panel draws. */
export function GradePanel({ craft }: { craft: SongCraft }) {
  return (
    <div className="wavelyne-grade" data-testid="grade-body">
      <Checks craft={craft} />
      {craft.grade !== null && <Drops craft={craft} />}
      <ReadFrom craft={craft} />
    </div>
  );
}

/**
 * ⛔⛔ **THE PANEL ITSELF, OVER THE ARRANGEMENT** — opened from the View menu
 * (`toggleGrade`), closed by its ✕ or `Esc`.
 *
 * ⚠ **A layer like the floating prompter, not a sixth titlebar region**: the
 * grade reads the arrangement, so it sits beside it rather than taking a
 * column from it, and it draws under every modal (`grade.css`).
 */
function GradeLayer() {
  const { t } = useTranslation();
  const craft = useGrade((state) => state.craft);
  const refusal = useGrade((state) => state.refusal);
  useLayerEscape(closeGrade);
  return (
    <aside
      className="wavelyne-float wavelyne-grade-float"
      aria-label={t('score:grade.title')}
      data-testid="grade-panel"
    >
      <div className="wavelyne-float-bar wavelyne-grade-bar">
        <h3 className="wavelyne-float-title">{t('score:grade.title')}</h3>
        <button
          type="button"
          className="wavelyne-strip-button"
          aria-label={t('gradePanel.close')}
          title={t('gradePanel.close')}
          data-testid="grade-close"
          onClick={closeGrade}
        >
          ✕
        </button>
      </div>
      {refusal !== null && (
        <p className="wavelyne-grade-ungraded" data-testid="grade-refused">
          {refusalOf(refusal, t)}
        </p>
      )}
      {craft === null ? (
        refusal === null && (
          <p className="wavelyne-grade-note" data-testid="grade-reading">
            {t('gradePanel.reading')}
          </p>
        )
      ) : (
        <GradePanel craft={craft} />
      )}
    </aside>
  );
}

/**
 * ⛔ **The grade's mount point, and it is `AppFrame`** — beside the floating
 * prompter's. It reads the flag itself, so the frame does not re-render its
 * whole layout when the grade opens.
 */
export function FloatingGrade() {
  const open = useGrade((state) => state.open);
  if (!open) return null;
  return <GradeLayer />;
}
