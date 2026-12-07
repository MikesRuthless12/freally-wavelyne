/**
 * ⛔⛔ **HISTORY AND THE PORTFOLIO** — Phase M5, TASK-407 (Handscore's PRD FR-129, its TASK-276,
 * TASK-296): what the bridge keeps in Wavelyne's data folder, shown —
 *
 * - **the progress and the clocks**: each course's Days passed, this Day's time, every lesson's
 *   together and the days practised;
 * - **the notebook pages**: the Day's notebook steps, each a key to its page (the page itself is
 *   the Lessons panel's, `MakeStep`) — and ⛔ every page the portfolio keeps, every course's and
 *   every Day's (Wavelyne's own `lessons_notebook_pages`), each opening the Day and the step it was
 *   written on;
 * - **named versions with their diffs** (Handscore's `VersionsPanel`): the learner's song kept as
 *   it is now under a name, a version picked to see what changed since — its words line by line,
 *   its sections added, taken out, moved, renamed or resized, the notes each part gained or lost —
 *   and a version brought back, one step Undo takes back;
 * - **the lead sheet**: the lesson's song in Wavelyne's own Sheets panel (M4), and its PDF.
 *
 * ▶ Handscore's `VersionsPanel.tsx` at `7949472` came here, its commands (`song_versions`,
 * `song_version_keep`, `song_version_diff`, `song_version_restore`) and their shapes exactly
 * Handscore's. ⚠ Its Song view did not come (owner, 2026-11-04): the song is the lesson's scratch
 * project in the arrangement.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { Diff } from '../../bindings/score';
import { exportSheetsPdf } from '../../pdf/export';
import { usePdfJob } from '../../pdf/job';
import { showPanel } from '../../state/layout';
import type { SongView } from '../../score/lib/bridge-types';
import { invoke } from '../../score/lib/ipc';
import { answered, said, useLessons } from '../../score/state/lessons';
import { HardButton } from '../hardware/HardButton';
import { Clocks } from './Clocks';
import { changeOf } from './said';

/** A version's longest name (the core's `versions::MAX_NAME`). */
const MAX_NAME = 40;

/** The learner's song's named versions (Handscore's `VersionsPanel`). */
function Versions() {
  const { t } = useTranslation();
  const [names, setNames] = useState<readonly string[]>([]);
  const [busy, setBusy] = useState(false);
  const [name, setName] = useState('');
  const [picked, setPicked] = useState(-1);
  // ⚠ Bumped by every keep and every restore: the picked version's diff is asked again.
  const [changed, setChanged] = useState(0);
  const at = picked < names.length ? picked : -1;
  const [diff, setDiff] = useState<{ index: number; diff: Diff | null } | null>(null);

  useEffect(() => {
    let live = true;
    void invoke<string[]>('song_versions')
      .then((list) => {
        if (live) setNames(list);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, []);

  // The picked version's diff against the song now, asked again whenever the song changes.
  useEffect(() => {
    if (at < 0) return;
    let live = true;
    void invoke<Diff>('song_version_diff', { index: at })
      .catch(() => null)
      .then((d) => {
        if (live) setDiff({ index: at, diff: d });
      });
    return () => {
      live = false;
    };
  }, [at, changed]);

  const shown = diff && diff.index === at ? diff.diff : null;
  const empty = shown && !shown.title && shown.words.length === 0 && shown.sections.length === 0;

  /**
   * A song command answered: its versions are the list now. ⛔ Refused, why is said in the panel's
   * line (`problem`), as every lesson refusal is — 425.2: it was swallowed, a Keep or a Restore
   * doing nothing and saying nothing.
   */
  const ask = async (command: string, args: Record<string, unknown>): Promise<boolean> => {
    setBusy(true);
    try {
      const view = await invoke<SongView>(command, args);
      setNames(view.versions ?? []);
      setChanged((n) => n + 1);
      answered(command);
      return true;
    } catch (error) {
      said(error, command);
      return false;
    } finally {
      setBusy(false);
    }
  };

  const save = async () => {
    const wanted = name.trim();
    if (!wanted || !(await ask('song_version_keep', { name: wanted }))) return;
    setName('');
  };

  // The version just kept, picked: nothing has changed since.
  useEffect(() => {
    if (changed > 0 && picked < 0 && names.length > 0) setPicked(names.length - 1);
  }, [changed, names.length, picked]);

  return (
    <section
      className="wavelyne-lessons-versions"
      aria-label={t('score:songTools.versions')}
      data-testid="song-versions-panel"
    >
      <h4 className="wavelyne-lessons-heading">{t('score:songTools.versions')}</h4>
      <label className="wavelyne-lessons-field">
        <span>{t('score:songTools.versionName')}</span>
        <input
          className="wavelyne-lessons-text"
          value={name}
          maxLength={MAX_NAME}
          spellCheck={false}
          onChange={(event) => {
            setName(event.target.value);
          }}
          onKeyDown={(event) => {
            if (event.key === 'Enter') void save();
          }}
          data-testid="song-version-name"
        />
      </label>
      <HardButton
        disabled={!name.trim() || busy}
        onClick={() => void save()}
        data-testid="song-version-save"
      >
        {t('score:songTools.saveVersion')}
      </HardButton>
      {names.length === 0 ? (
        <p className="wavelyne-lessons-note">{t('score:songTools.noVersions')}</p>
      ) : (
        <>
          <label className="wavelyne-lessons-field">
            <span>{t('score:songTools.compare')}</span>
            <select
              className="wavelyne-select"
              value={at}
              onChange={(event) => {
                setPicked(Number(event.target.value));
              }}
              data-testid="song-version-pick"
            >
              <option value={-1}>{t('score:songTools.pickVersion')}</option>
              {names.map((n, i) => (
                <option key={`${String(i)}-${n}`} value={i}>
                  {n}
                </option>
              ))}
            </select>
          </label>
          {shown && (
            <ul className="wavelyne-lessons-diff" data-testid="song-diff">
              {empty && <li data-testid="song-diff-none">{t('score:songTools.diff.none')}</li>}
              {shown.title && (
                <li data-testid="song-diff-title">
                  {t('score:songTools.diff.title', { before: shown.title[0], now: shown.title[1] })}
                </li>
              )}
              {shown.words.map((w) => (
                <li key={`w${String(w.bar)}`} data-testid="song-diff-words">
                  {t(
                    !w.before
                      ? 'score:songTools.diff.wordsAdded'
                      : !w.now
                        ? 'score:songTools.diff.wordsRemoved'
                        : 'score:songTools.diff.wordsChanged',
                    { bar: w.bar + 1, before: w.before, now: w.now },
                  )}
                </li>
              ))}
              {shown.sections.map((c, i) => (
                <li
                  key={`s${String(i)}`}
                  data-change={c.change}
                  data-testid={`song-diff-${c.change}`}
                >
                  {changeOf(c, t)}
                </li>
              ))}
            </ul>
          )}
          <HardButton
            disabled={at < 0 || busy}
            title={t('score:songTools.restoreTitle')}
            onClick={() => void ask('song_version_restore', { index: at })}
            data-testid="song-version-restore"
          >
            {t('score:songTools.restore')}
          </HardButton>
        </>
      )}
    </section>
  );
}

/**
 * ⚠ **One empty list, never a new one per read**: a store selector that answers a fresh `[]` while
 * the Day (or the map) is between two — `pickCourse` clears the Day before the next comes — is a
 * new snapshot every render, and React gives up ("Maximum update depth exceeded"). Found by the
 * history's own test of a page opened on another course.
 */
const NONE: readonly never[] = [];

/** Each course's Days passed (the map's own counts). */
function Progress() {
  const { t } = useTranslation();
  const courses = useLessons((s) => s.course?.courses ?? NONE);
  const started = courses.filter((c) => c.passed > 0);
  if (started.length === 0) return null;
  return (
    <ul className="wavelyne-lessons-progress" data-testid="lesson-progress">
      {started.map((c) => (
        <li key={c.id} className="wavelyne-lessons-row-static">
          <span>{t(`score:lessons.course.${c.id}`)}</span>
          <span className="wavelyne-lessons-level">
            {t('score:lessons.courseDays', { passed: c.passed, days: c.days })}
          </span>
        </li>
      ))}
    </ul>
  );
}

/**
 * The notebook: the open Day's notebook steps, each a key to its page — and ⛔ **every page the
 * portfolio keeps**, every course's and every Day's (Wavelyne's own `lessons_notebook_pages`,
 * TASK-407), each a key to the Day and the step it was written on, its first words as its hint.
 * ⚠ A page of the open Day is its key above, never listed twice.
 */
function Notebook({ onOpen }: { onOpen: () => void }) {
  const { t } = useTranslation();
  const steps = useLessons((s) => s.day?.steps ?? NONE);
  const open = useLessons((s) => s.day);
  const goStep = useLessons((s) => s.goStep);
  const kept = useLessons((s) => s.pages);
  const loadPages = useLessons((s) => s.loadPages);
  const openPage = useLessons((s) => s.openPage);
  // Asked as the history shows: a page written since is in the next look.
  useEffect(() => {
    void loadPages();
  }, [loadPages]);
  const pages = steps.flatMap((s, i) => (s.kind === 'make' && s.tool === 'notebook' ? [i] : []));
  const elsewhere = (kept ?? []).filter(
    (page) => !(open && page.course === open.course && page.day === open.day),
  );
  if (pages.length === 0 && elsewhere.length === 0) return null;
  return (
    <section className="wavelyne-lessons-section" data-testid="lesson-notebook-pages">
      <h4 className="wavelyne-lessons-heading">{t('score:lessons.make.tool.notebook')}</h4>
      <div className="wavelyne-lessons-keys">
        {pages.map((i) => (
          <HardButton
            key={i}
            data-testid={`lesson-notebook-page-${String(i)}`}
            onClick={() => {
              goStep(i);
              onOpen();
            }}
          >
            {t('score:lessons.make.notebook')}
          </HardButton>
        ))}
        {elsewhere.map((page) => {
          const id = `${page.course}-${String(page.day)}-${page.step}`;
          return (
            <HardButton
              key={id}
              data-testid={`lesson-notebook-kept-${id}`}
              title={page.preview}
              onClick={() => {
                void openPage(page).then(onOpen);
              }}
            >
              {`${t(`score:lessons.course.${page.course}`)} · ${t('score:lessons.day', { n: page.day })}`}
            </HardButton>
          );
        })}
      </div>
    </section>
  );
}

/** ⛔ The lead sheet: the lesson's song in the Sheets panel, and its PDF (M4's). */
function LeadSheet() {
  const { t } = useTranslation();
  const writing = usePdfJob((s) => s.busy !== null);
  return (
    <div className="wavelyne-lessons-keys" data-testid="lesson-lead-sheet">
      <HardButton
        data-testid="lesson-lead-sheet-open"
        onClick={() => {
          showPanel('sheets');
        }}
      >
        {t('lessonsPanel.leadSheet')}
      </HardButton>
      <HardButton
        data-testid="lesson-lead-sheet-pdf"
        disabled={writing}
        onClick={() => void exportSheetsPdf()}
      >
        {t('score:lessons.make.portfolio')}
      </HardButton>
    </div>
  );
}

export function History({ onPage }: { onPage: () => void }) {
  const { t } = useTranslation();
  const open = useLessons((s) => s.open);
  const day = useLessons((s) => s.day?.day ?? null);
  if (!open) {
    return (
      <div className="wavelyne-lessons-page" data-testid="lesson-history">
        <p className="wavelyne-lessons-note">{t('lessonsPanel.historyEmpty')}</p>
      </div>
    );
  }
  return (
    <div className="wavelyne-lessons-page" data-testid="lesson-history">
      <Clocks day={day} />
      <Progress />
      {/* A notebook page opens on the Day's own page. */}
      <Notebook onOpen={onPage} />
      <Versions />
      <LeadSheet />
    </div>
  );
}
