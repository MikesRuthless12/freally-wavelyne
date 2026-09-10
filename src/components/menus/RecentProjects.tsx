/**
 * The session history — ⛔ **a list you can act on, not a list you can read.**
 *
 * **Owner's question, 2026-08-25:** *"Do we have a history of saved sessions we
 * can view, open, and open their locations?"* TASK-041 already listed recent
 * projects; what was missing is what a row can **do**.
 *
 * ⛔ **Reveal in the file manager is the action people reach for most after
 * open**, and it was not specified anywhere until TASK-041A.
 *
 * ⚠ **A missing file greys out and keeps its row.** A recent list full of dead
 * entries from an unplugged drive is worse than a short one — but a row that
 * *vanished* is worse still, because plugging the drive back in would not bring
 * it back. Rust re-checks presence on every read.
 */

import { useTranslation } from 'react-i18next';

import type { RecentProject } from '../../bindings/RecentProject';
import {
  clearRecent,
  forgetRecent,
  openProject,
  revealProject,
  useProject,
} from '../../state/project';

/** How long ago, in the coarsest unit that is still true. */
function when(millis: number, locale: string): string {
  // ⚠ `Intl.RelativeTimeFormat` rather than a hand-rolled "3 days ago": it is
  // in every one of the eighteen locales already and it gets the plural rules
  // right in the six languages where they are not two-way.
  const format = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' });
  const seconds = Math.round((millis - Date.now()) / 1000);
  const units: readonly (readonly [Intl.RelativeTimeFormatUnit, number])[] = [
    ['year', 31_536_000],
    ['month', 2_592_000],
    ['day', 86_400],
    ['hour', 3_600],
    ['minute', 60],
  ];
  for (const [unit, size] of units) {
    if (Math.abs(seconds) >= size) return format.format(Math.round(seconds / size), unit);
  }
  return format.format(Math.round(seconds), 'second');
}

function Row({ entry }: { readonly entry: RecentProject }) {
  const { t, i18n } = useTranslation();

  return (
    <li className="wavelyne-recent-row" data-present={entry.present} data-testid="recent-row">
      <button
        type="button"
        className="wavelyne-recent-open"
        // ⛔ Greyed out, not removed. See the module note.
        disabled={!entry.present}
        onClick={() => void openProject(entry.path)}
        data-hint={t('hints.recentOpen')}
        data-testid="recent-open"
      >
        <span className="wavelyne-recent-name">{entry.name}</span>
        {/* ⚠ The path is shown as well as the name, because two projects called
            "Untitled" in two folders are the commonest pair in this list. */}
        <span className="wavelyne-recent-path" title={entry.path}>
          {entry.path}
        </span>
        <span className="wavelyne-recent-when">
          {entry.present
            ? when(Number(entry.lastOpened), i18n.language)
            : t('project.recentMissing')}
        </span>
      </button>

      <button
        type="button"
        className="wavelyne-recent-action"
        onClick={() => void revealProject(entry.path)}
        // ⚠ Enabled even when the file is missing: revealing where it *was* is
        // how somebody works out which drive to plug in.
        aria-label={t('project.reveal')}
        data-hint={t('hints.recentReveal')}
        data-testid="recent-reveal"
      >
        {t('project.reveal')}
      </button>

      <button
        type="button"
        className="wavelyne-recent-action"
        onClick={() => void forgetRecent(entry.path)}
        aria-label={t('project.forget')}
        data-hint={t('hints.recentForget')}
        data-testid="recent-forget"
      >
        {t('project.forget')}
      </button>
    </li>
  );
}

export function RecentProjectsList() {
  const { t } = useTranslation();
  const recent = useProject((state) => state.recent);

  // ⛔ The empty state is designed, like the other three. A first run has no
  // recent projects and a blank rectangle reads as a bug.
  if (recent.entries.length === 0) {
    return (
      <p className="wavelyne-recent-empty" data-testid="recent-empty">
        {t('project.recentEmpty')}
      </p>
    );
  }

  return (
    <div className="wavelyne-recent">
      <ul className="wavelyne-recent-list" data-testid="recent-list">
        {recent.entries.map((entry) => (
          <Row key={entry.path} entry={entry} />
        ))}
      </ul>
      <button
        type="button"
        className="wavelyne-recent-action"
        onClick={() => void clearRecent()}
        data-hint={t('hints.recentClear')}
        data-testid="recent-clear"
      >
        {t('project.clearRecent')}
      </button>
    </div>
  );
}
