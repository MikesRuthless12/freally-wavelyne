/**
 * ⛔⛔ **THE ARRANGEMENT PICKER** — TASK-437S (FL Studio's playlist
 * arrangements, by function): which arrangement is on the timeline (a
 * dropdown), and a menu that makes a new one, copies this one, renames or
 * deletes it, and merges another one into it. Each one operation
 * (`state/arrangements.ts`); a switch, a new one and a copy are nobody's undo
 * step, so `Ctrl+Z` never flips the timeline.
 *
 * ⚠ The rename is a field in the toolbar, where the dropdown was: Enter keeps
 * it, Escape or leaving it drops it.
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ArrangementView } from '../../bindings/ArrangementView';
import {
  ONLY,
  currentOf,
  deleteCurrent,
  editArrangements,
  entriesOf,
  nextName,
  switchTo,
} from '../../state/arrangements';
import { Dropdown } from '../kit/Dropdown';
import { IconMenu, type MenuItem } from '../kit/IconMenu';

export function ArrangementPicker({ view }: { view: ArrangementView }) {
  const { t } = useTranslation();
  const [renaming, setRenaming] = useState(false);
  const entries = entriesOf(view);
  const current = currentOf(view);
  const firstName = t('arrangements.numbered', { number: 1 });
  const named = (number: number): string => t('arrangements.numbered', { number });
  const options =
    entries.length === 0
      ? [{ value: ONLY, label: firstName }]
      : entries.map((entry) => ({ value: entry.id, label: entry.name }));
  const currentName = options.find((option) => option.value === current)?.label ?? firstName;
  // ⚠ The project's one arrangement, with no list yet, has no id: the edit says `null`.
  const currentId = current === ONLY ? null : current;
  const others = entries.filter((entry) => !entry.current);

  const items: MenuItem[] = [
    {
      id: 'new',
      label: t('arrangements.new'),
      onSelect: () => {
        void editArrangements({ do: 'add', name: nextName(entries, named), firstName }, firstName);
      },
    },
    {
      id: 'copy',
      label: t('arrangements.copy'),
      onSelect: () => {
        void editArrangements(
          {
            do: 'duplicate',
            id: currentId,
            name: t('arrangements.copyName', { name: currentName }),
            firstName,
          },
          firstName,
        );
      },
    },
    {
      id: 'rename',
      label: t('arrangements.rename'),
      onSelect: () => {
        setRenaming(true);
      },
    },
    {
      id: 'delete',
      label: t('arrangements.delete'),
      // ⚠ The last one cannot go: a project always has a timeline.
      disabled: entries.length < 2,
      onSelect: () => {
        void deleteCurrent(entries, firstName);
      },
    },
    ...others.map((other) => ({
      id: `merge-${other.id}`,
      label: t('arrangements.merge', { name: other.name }),
      onSelect: () => {
        void editArrangements({ do: 'merge', from: other.id }, firstName);
      },
    })),
  ];

  return (
    <div className="wavelyne-kit-group" role="group" aria-label={t('arrangements.label')}>
      {renaming ? (
        <RenameField
          name={currentName}
          label={t('arrangements.renameField')}
          className="wavelyne-arr-rename"
          hint={t('hints.arrangements')}
          testId="arrangements-rename"
          onRename={(name) => {
            void editArrangements({ do: 'rename', id: currentId, name }, firstName);
          }}
          onDone={() => {
            setRenaming(false);
          }}
        />
      ) : (
        <Dropdown
          label={t('arrangements.label')}
          hideLabel
          value={current}
          width="9.5em"
          testId="arrangements-picker"
          hint={t('hints.arrangements')}
          options={options}
          onChange={(id: string) => {
            if (id !== ONLY) void switchTo(id, firstName);
          }}
        />
      )}
      <IconMenu
        label={t('arrangements.menu')}
        glyph="arrangement"
        size="sm"
        items={items}
        testId="arrangements-menu"
      />
    </div>
  );
}

/**
 * ⛔ **A name typed in place** — the arrangement's, and a launcher scene's
 * (`launch/Launcher.tsx`). Focused as it appears: the menu item that opened it
 * was the press. Enter keeps a changed, non-empty name; Escape or leaving it
 * drops it. ⚠ A letter typed here is a name, never a tool's shortcut.
 */
export function RenameField({
  name,
  label,
  className,
  hint,
  testId,
  onRename,
  onDone,
}: {
  readonly name: string;
  readonly label: string;
  readonly className: string;
  readonly hint?: string;
  readonly testId: string;
  /** A new name, trimmed: never empty, never the one it had. */
  readonly onRename: (name: string) => void;
  /** The field is done with — kept, dropped or left. */
  readonly onDone: () => void;
}) {
  return (
    <input
      autoFocus
      type="text"
      className={className}
      defaultValue={name}
      maxLength={512}
      aria-label={label}
      data-hint={hint}
      data-testid={testId}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.key === 'Escape') {
          event.preventDefault();
          onDone();
          return;
        }
        if (event.key !== 'Enter') return;
        event.preventDefault();
        const typed = event.currentTarget.value.trim();
        onDone();
        if (typed !== '' && typed !== name) onRename(typed);
      }}
      onBlur={onDone}
    />
  );
}
