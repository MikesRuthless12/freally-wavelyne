/**
 * ⛔ **A place's folders, above its list** — TASK-382, § 8.13's *"categories,
 * folders and chips"*: a shelf's families and *My Sounds*' own folders, one
 * row each with its count (`foldersOf`). Opening one is a destination the
 * arrows retrace (`Destination.folder`).
 *
 * ⚠ The name is the folder's own word, untranslated — a family is the
 * taxonomy's (the rule `TagFilter` keeps), a sound's folder the producer's.
 */

import { useTranslation } from 'react-i18next';

import type { Place } from '../../bindings/Place';
import { go } from '../../state/browser';

interface Props {
  /** The place the folders are inside. */
  readonly place: Place;
  /** Each folder and how many it holds, in order. */
  readonly folders: readonly (readonly [string, number])[];
  /** The list's test id; each row's is `<rowTestId><name>`. */
  readonly testId: string;
  readonly rowTestId: string;
}

export function PlaceFolders({ place, folders, testId, rowTestId }: Props) {
  const { t } = useTranslation();
  return (
    <ul
      className="wavelyne-browser-list"
      data-composite-rows
      data-testid={testId}
      aria-label={t('folders.title')}
    >
      {folders.map(([name, count]) => (
        <li key={name}>
          <button
            type="button"
            className="wavelyne-browser-row"
            data-kind="folder"
            data-testid={`${rowTestId}${name}`}
            onClick={() => void go({ kind: 'place', place, folder: name })}
          >
            <span className="wavelyne-browser-name">{name}</span>
            <span className="wavelyne-browser-count">{count}</span>
            <span className="wavelyne-browser-chevron" aria-hidden="true">
              ›
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}
