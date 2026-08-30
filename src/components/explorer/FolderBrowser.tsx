/**
 * ⛔ **Browsing to a sample on the machine, and hearing it.**
 *
 * ▶ Owner instruction: *"you should have a preview player of the samples from
 * folders as well"*. ⚠ This is the **minimum** of the File Explorer that the
 * preview needs — a chosen root, a folder walk and audio files. The full
 * explorer of `docs/build-explorer-prompts.md`, with its categories and its
 * search, is Phase 8 and is still TASK-018.
 *
 * ⛔ **A root is chosen in a native dialog and nowhere else.** The whole
 * security argument for `preview_file` rests on it: a page can hand a command
 * any string, and the only reason one is accepted is that it resolves inside a
 * folder the producer picked. See `ronin_app::preview::Roots`.
 */

import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import {
  previewBrowse,
  previewFile,
  previewPickRoot,
  previewRefreshRoots,
  usePreview,
} from '../../state/preview';

export function FolderBrowser() {
  const { t } = useTranslation();
  const listing = usePreview((store) => store.listing);
  const loaded = usePreview((store) => store.loaded);

  useEffect(() => {
    void previewRefreshRoots();
  }, []);

  return (
    <section className="ronin-folders" data-testid="folder-browser">
      <header className="ronin-folders-header" data-fluid-row>
        <h3 className="ronin-folders-title">{t('folders.title')}</h3>
        <span className="ronin-region-fill" aria-hidden="true" />
        <button
          type="button"
          data-testid="folders-pick"
          title={t('folders.pickWhy')}
          data-hint={t('hints.foldersPick')}
          onClick={() => {
            void previewPickRoot();
          }}
        >
          {t('folders.pick')}
        </button>
      </header>

      {!listing.hasRoot ? (
        /* ⚠ **Not an empty list.** A list with nothing in it looks like a
           failure to read the disk; this says what to do instead. */
        <p className="ronin-folders-empty" data-testid="folders-empty">
          {t('folders.none')}
        </p>
      ) : (
        <>
          <p className="ronin-folders-where" data-testid="folders-where">
            {listing.path}
          </p>
          <ul className="ronin-folders-list">
            {/* ⚠ Offered only while the folder above is still inside a chosen
                root, so "up" can never walk out of what was picked. */}
            {listing.parent !== null ? (
              <li>
                <button
                  type="button"
                  data-testid="folders-up"
                  onClick={() => {
                    void previewBrowse(listing.parent ?? '');
                  }}
                >
                  {t('folders.up')}
                </button>
              </li>
            ) : null}
            {listing.entries.map((entry) => (
              <li key={entry.path}>
                <button
                  type="button"
                  /* ⚠ **A state attribute, not two classes.** A `className`
                     chosen by a ternary is invisible to `classes.defined`,
                     which reads the source for literals — so two styled
                     classes would look unused and a typo in either would look
                     fine. One class and a data attribute are both checkable. */
                  className="ronin-folders-entry"
                  data-kind={entry.isFolder ? 'folder' : 'file'}
                  data-testid={entry.isFolder ? 'folders-folder' : 'folders-file'}
                  aria-current={
                    !entry.isFolder && loaded?.label === entry.name ? 'true' : undefined
                  }
                  onClick={() => {
                    void (entry.isFolder
                      ? previewBrowse(entry.path)
                      : previewFile(entry.path, entry.name));
                  }}
                >
                  {entry.isFolder ? '▸ ' : ''}
                  {entry.name}
                </button>
              </li>
            ))}
          </ul>
          {listing.entries.length === 0 ? (
            <p className="ronin-folders-empty">{t('folders.nothingHere')}</p>
          ) : null}
        </>
      )}
    </section>
  );
}
