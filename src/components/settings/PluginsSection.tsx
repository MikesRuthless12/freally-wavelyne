/**
 * ⛔ **Where a scan looks** — TASK-070A, the owner's requirement of 2026-08-25.
 *
 * ## The three rules this panel exists to keep
 *
 * 1. ⛔ **The standard folders are shown as the FOLDERS THEY ARE**, not as the
 *    word "default", and they can be **switched off but not edited**. A user who
 *    has moved their plugins *adds* the new folder rather than rewriting the
 *    standard one, so the list always shows what the specification says as well
 *    as what this machine does.
 * 2. ⛔ **Five folders of the user's own, said out loud and enforced.** At five,
 *    *Add folder* disables and its tooltip says why (§ F-34: a disabled control
 *    explains itself). Scanning spawns a process per plugin with a timeout, and
 *    an unbounded list of network drives is how a scan takes an hour.
 * 3. ⚠ **A folder that is not there is shown as missing and KEPT.** An external
 *    drive unplugged today is plugged in tomorrow, and silently dropping the row
 *    loses the setting without saying so.
 *
 * ⛔ **Browse opens the operating system's own folder picker** — and it costs no
 * capability. The roadmap expected this to be *"the first permission this
 * application grants"*; it is not, because Wavelyne calls `DialogExt` from inside a
 * Rust command rather than using the plugin's JavaScript bridge. Same native
 * picker, nothing new exposed to the webview. See `plugins_add_folder`.
 */

import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import {
  addPickedFolder,
  pickFolder,
  refreshPlugins,
  removeFolder,
  setFolderEnabled,
  usePlugins,
} from '../../state/plugins';
import {
  stageSetting,
  unstageSetting,
  useRestoreDefaults,
  useSettingsDraft,
} from '../../state/settingsDraft';

import { IconButton } from '../kit/IconButton';

export function PluginsSection() {
  const { t } = useTranslation();
  const state = usePlugins((store) => store.state);
  const loaded = usePlugins((store) => store.loaded);
  const problem = usePlugins((store) => store.problem);
  const staged = useSettingsDraft((store) => store.staged);
  // ⚠ Restore Defaults: every standard folder walked again and none of the user's own, staged
  // (Apply writes it); a folder picked and not yet added is simply not added.
  useRestoreDefaults('plugins', [], () => {
    const { staged: now } = useSettingsDraft.getState();
    for (const key of now.keys()) if (key.startsWith('plugins.add:')) unstageSetting(key);
    for (const folder of usePlugins.getState().state?.folders ?? []) {
      if (folder.source === 'user') {
        stageSetting('plugins', `plugins.remove:${folder.path}`, true, {
          commit: () => removeFolder(folder.path),
        });
      } else {
        stageSetting('plugins', `plugins.enabled:${folder.path}`, true, {
          live: folder.enabled,
          commit: () => setFolderEnabled(folder.path, true),
        });
      }
    }
  });

  useEffect(() => {
    void refreshPlugins();
  }, []);

  if (!loaded) {
    return (
      <p className="wavelyne-region-empty" data-testid="plugin-paths-empty">
        {t('plugins.noEngine')}
      </p>
    );
  }

  /**
   * ⛔⛔ **STAGED, WRITTEN BY APPLY** (the owner, 2026-11-17: Settings saves nothing until Apply or
   * OK). A standard folder switched shows switched; a folder removed leaves the list; a folder
   * picked is listed, its add waiting for Apply (the picker's token, `plugins_add_picked`). Cancel
   * does none of them.
   */
  const pending = [...staged.entries()].filter(([key]) => key.startsWith('plugins.'));
  const removing = new Set(
    pending.filter(([key]) => key.startsWith('plugins.remove:')).map(([key]) => key.slice(15)),
  );
  const adding = pending
    .filter(([key]) => key.startsWith('plugins.add:'))
    .map(([key, change]) => ({ key, path: String(change.value) }));
  const walking = (path: string, live: boolean): boolean => {
    const change = staged.get(`plugins.enabled:${path}`);
    return change === undefined ? live : change.value === true;
  };
  const folders = (state?.folders ?? []).filter((folder) => !removing.has(folder.path));
  const remaining = Math.max(0, (state?.foldersRemaining ?? 0) - adding.length + removing.size);
  const full = remaining === 0;
  const add = async (): Promise<void> => {
    const picked = await pickFolder();
    if (picked === null) return;
    stageSetting('plugins', `plugins.add:${String(picked.token)}`, picked.path, {
      commit: () => addPickedFolder(picked.token),
    });
  };

  return (
    <section
      className="wavelyne-settings-section"
      data-testid="plugin-paths"
      aria-label={t('plugins.paths')}
    >
      {/* ⛔⛔ THE LAYOUT PASS (TASK-437I): the heading, and at its end the small
          icon that adds a folder — its name its tooltip, and while five is the
          limit the tooltip says so (§ F-34: a disabled control explains itself). */}
      <div className="wavelyne-settings-head">
        <h3 className="wavelyne-kit-eng">{t('plugins.paths')}</h3>
        <IconButton
          glyph="add"
          label={t('plugins.addFolder')}
          description={t('plugins.addFolderWhy')}
          disabled={full}
          disabledReason={t('plugins.folderLimit')}
          testId="plugin-path-add"
          onClick={() => void add()}
        />
      </div>
      <p className="wavelyne-settings-help">{t('plugins.pathsHelp')}</p>

      {problem !== undefined ? (
        <p className="wavelyne-settings-problem" role="alert" data-testid="plugin-paths-problem">
          {problem}
        </p>
      ) : null}

      <ul className="wavelyne-plugin-paths">
        {folders.map((folder) => (
          <li
            key={folder.path}
            data-testid={`plugin-path-${folder.path}`}
            data-source={folder.source}
            data-missing={folder.missing ? 'true' : 'false'}
          >
            <label className="wavelyne-field-inline">
              <input
                type="checkbox"
                checked={walking(folder.path, folder.enabled)}
                // ⛔ A user folder is *removed* rather than disabled: it is
                // already the user's own list, and two ways to say "do not walk
                // this" is one too many.
                disabled={folder.source === 'user'}
                onChange={(event) => {
                  const enabled = event.target.checked;
                  stageSetting('plugins', `plugins.enabled:${folder.path}`, enabled, {
                    live: folder.enabled,
                    commit: () => setFolderEnabled(folder.path, enabled),
                  });
                }}
                aria-label={t('plugins.walkThis', { path: folder.path })}
              />
              {/* ⛔ The full path IS the label. A nickname is a second name for a
                  path and the two drift the first time a folder moves. */}
              <span className="wavelyne-plugin-path">{folder.path}</span>
            </label>
            {folder.missing ? (
              <span className="wavelyne-plugin-path-missing">{t('plugins.folderMissing')}</span>
            ) : null}
            {folder.source === 'user' ? (
              <IconButton
                glyph="trash"
                size="sm"
                label={t('plugins.removeFolder')}
                testId={`plugin-path-remove-${folder.path}`}
                onClick={() => {
                  stageSetting('plugins', `plugins.remove:${folder.path}`, true, {
                    commit: () => removeFolder(folder.path),
                  });
                }}
              />
            ) : (
              <span className="wavelyne-plugin-path-standard">{t('plugins.standardFolder')}</span>
            )}
          </li>
        ))}
        {/* ⚠ A folder picked and not yet added: listed, its add waiting for Apply; removed here,
            it is simply never added. */}
        {adding.map(({ key, path }) => (
          <li key={key} data-testid={`plugin-path-${path}`} data-source="user" data-pending="true">
            <span className="wavelyne-plugin-path">{path}</span>
            <IconButton
              glyph="trash"
              size="sm"
              label={t('plugins.removeFolder')}
              testId={`plugin-path-remove-${path}`}
              onClick={() => {
                unstageSetting(key);
              }}
            />
          </li>
        ))}
      </ul>

      <p className="wavelyne-settings-help" data-testid="plugin-path-remaining">
        {t('plugins.foldersRemaining', { left: remaining })}
      </p>
    </section>
  );
}
