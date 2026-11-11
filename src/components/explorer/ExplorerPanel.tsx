/**
 * ⛔ **The File Explorer**, set up the way Ableton's browser is — TASK-018.
 *
 * ▶ Owner instruction: *"the File Explorer should be like Freally MIDI
 * Master's, not like this at all … it should have a list like Plugins,
 * Instruments, then a button to Add Folder … just like Ableton's browser is set
 * up"*, and *"the preview player should still be below the File Explorer"*.
 *
 * ⛔ **Three parts, in this order and no other**: a filter, the browser, and the
 * player. The browser is the part that navigates; the player is the part that
 * sounds; the filter narrows whichever list the browser is showing.
 *
 * ⚠ **The scan lives here, not in the browser.** It is a background process
 * with progress and failures, and those belong beside the thing that started
 * them rather than inside a list that is sometimes showing folders.
 */

import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { useShallow } from 'zustand/react/shallow';

import type { BlockedPlugin } from '../../bindings/BlockedPlugin';

import { refreshPlugins, startScan, unblock, usePlugins } from '../../state/plugins';
import { setPreviewFilter, usePreview } from '../../state/preview';

import { IconButton } from '../kit/IconButton';
import { Browser } from './Browser';
import { FindSimilar } from './FindSimilar';
import { KickBassMatch } from './KickBassMatch';
import { PackRack } from './PackRack';
import { PreviewPlayer } from './PreviewPlayer';

/** What nothing blocked looks like before the first answer arrives. */
const NONE_BLOCKED: readonly BlockedPlugin[] = [];

export function ExplorerPanel() {
  const { t } = useTranslation();
  // ⛔ **The two things drawn here, not the whole `PluginsState`.** The state —
  // the plugin index with it — is replaced on every 250 ms poll of a scan, and
  // a subscriber to all of it re-rendered this panel, and the browser inside it,
  // on every poll whether or not the progress had moved. ⚠ Compared shallowly,
  // because each poll decodes a fresh object with the same numbers in it: the
  // progress field by field, and the blocked list while it is empty — which is
  // almost always.
  const scanning = usePlugins(useShallow((store) => store.state?.scanning ?? null));
  const blocked = usePlugins(useShallow((store) => store.state?.index.blocked ?? NONE_BLOCKED));
  const problem = usePlugins((store) => store.problem);
  const filter = usePreview((store) => store.filter);
  const loaded = usePlugins((store) => store.loaded);
  const indexing = usePreview((store) => store.indexing);

  useEffect(() => {
    void refreshPlugins();
  }, []);

  // ⛔⛔ **NO ENGINE MEANS SAY SO, NOT DRAW AN EMPTY BROWSER.**
  //
  // ▶ Outside Tauri — a plain browser, which is where the whole e2e suite runs
  // — there is no backend, so `browser_home` answers nothing and every place
  // would render with a count of zero. ⚠ **That is a lie about the state of the
  // application**, not an empty state: it says *you have no instruments* where
  // the truth is *nothing asked*.
  //
  // ⛔ **The browser rewrite dropped this and the suite caught it.** It is the
  // same argument `Settings.tsx` makes at length about a folder list with no
  // engine behind it, and `says honestly that there is no engine` is the gate.
  if (!loaded) {
    return (
      <p className="wavelyne-region-empty" data-testid="plugins-empty">
        {t('plugins.noEngine')}
      </p>
    );
  }

  return (
    <section
      className="wavelyne-plugins"
      data-testid="plugins-tab"
      aria-label={t('plugins.title')}
    >
      <header className="wavelyne-plugins-head" data-fluid-row aria-label={t('plugins.filter')}>
        {/* ⚠ Owner instruction: *"you should be able to filter the
            instruments/samples from the folders you are viewing"*. One box,
            over whichever list the browser is showing. */}
        <input
          type="search"
          value={filter}
          placeholder={t('plugins.filter')}
          aria-label={t('plugins.filter')}
          data-testid="plugins-filter"
          onChange={(event) => {
            setPreviewFilter(event.target.value);
          }}
        />
        {/* ⛔ THE LAYOUT PASS (TASK-437I): an icon, its name its tooltip — and
            while a scan runs, the tooltip says why it is refused. */}
        <IconButton
          glyph="refresh"
          label={t('plugins.rescan')}
          description={t('plugins.rescanWhy')}
          testId="plugins-rescan"
          disabled={scanning !== null}
          disabledReason={t('plugins.alreadyScanning')}
          onClick={() => {
            startScan();
          }}
        />
      </header>

      {scanning !== null ? (
        <p className="wavelyne-plugins-progress" role="status" data-testid="plugins-progress">
          {t('plugins.progress', {
            done: scanning.done,
            total: scanning.total,
            name: scanning.current,
          })}
        </p>
      ) : null}

      {/*
        ⛔⛔ **THE INDEXING BAR — TASK-092, AND IT IS A NUMBER.**

        ▶ *"A determinate indexing bar with a file count — **never** an
        indeterminate spinner."* An indexer knows exactly how many files it has
        to look at, because finding them is the first thing it does; a spinner
        in front of a number the program is holding is a decision to withhold
        one.

        ⚠ **A real `<progress>`**, not a styled `<div>`: it carries `value` and
        `max` to a screen reader without being told to, and a producer using one
        hears *"four thousand of eleven thousand"* rather than *"busy"*.
      */}
      {indexing !== null ? (
        <p className="wavelyne-plugins-progress" role="status" data-testid="index-progress">
          <progress
            className="wavelyne-index-bar"
            data-testid="index-bar"
            value={indexing.done}
            max={Math.max(indexing.total, 1)}
          />
          {t('plugins.indexing', {
            done: indexing.done,
            total: indexing.total,
            name: indexing.current,
          })}
        </p>
      ) : null}

      {problem !== undefined ? (
        <p className="wavelyne-plugins-problem" role="alert" data-testid="plugins-problem">
          {problem}
        </p>
      ) : null}

      <div className="wavelyne-plugins-scroll">
        <Browser />

        {/* ⛔ **A blocked plugin is shown, never hidden.** Two crashes puts a
            file aside; the row says which, how many times and why, and offers
            *Try again*. ⚠ A rescan now also forgives blocks earned while the
            sandbox binary was missing — those were never the plugin's fault. */}
        {blocked.length > 0 ? (
          <section className="wavelyne-plugins-blocked" data-testid="plugins-blocked">
            <h3>{t('plugins.blocked')}</h3>
            <ul>
              {blocked.map((entry) => (
                <li key={entry.path}>
                  <span className="wavelyne-plugin-name">{entry.path}</span>
                  <span className="wavelyne-plugin-vendor">
                    {t('plugins.blockedWhy', {
                      failures: entry.failures,
                      reason: entry.reason,
                    })}
                  </span>
                  <button
                    type="button"
                    className="wavelyne-textbutton"
                    data-testid={`plugin-unblock-${entry.path}`}
                    onClick={() => {
                      void unblock(entry.path);
                    }}
                  >
                    {t('plugins.tryAgain')}
                  </button>
                </li>
              ))}
            </ul>
          </section>
        ) : null}
      </div>

      {/* ⛔⛔ **BELOW THE PANE, AND OUTSIDE ITS DESTINATION SWITCH.**

          ▶ § 4A: *"pressing the left arrow while a sample is playing must not
          stop it — a producer auditioning a kick and going back to Categories
          to find another folder has not asked for silence."*

          ⚠ **Being a SIBLING of `Browser` is what makes that true**, and it is
          load-bearing rather than a layout choice. Rendered inside `Browser`'s
          `folder` branch, Back would unmount the player — which stops the sound
          by destroying the thing holding it, and would sail past any gate that
          only watched for a `preview_stop` command going out. */}
      {/* ⛔ **PACK, between the browser and the player** — TASK-382: added to
          from any shelf, so outside the destination switch for the same reason
          the player is, and auditioned through the player beneath it. */}
      {/* ⛔ TASK-444 — Kick and Bass Match: a kick against the folder's basses, auditioned
          through the player under it, so it is a sibling of the player like PACK. */}
      <KickBassMatch />
      {/* ⛔ TASK-484 — Find Similar: a sound or a loop against every folder the explorer
          knows, its A / B / A+B through the player under it — a sibling of the player too. */}
      <FindSimilar />
      <PackRack />
      <PreviewPlayer />
    </section>
  );
}
