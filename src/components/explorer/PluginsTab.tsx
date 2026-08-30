/**
 * ⛔ **The Plugins tab of the File Explorer** — TASK-070, FR-041.
 *
 * ⛔ **It never blocks.** A scan spawns a process per plugin with a timeout, and
 * a producer must be able to keep working through it. So this draws what the
 * last scan found *while the next one runs*, and the progress line says which
 * file is being looked at **by name** — which is the one a producer needs to see
 * when it hangs.
 *
 * ⛔ **A blocked plugin is shown, never hidden.** Two crashes puts a file on the
 * blocklist; the row says which file, how many times, and what happened, and
 * offers *Try again*. A quarantine nobody can see is a plugin that has silently
 * disappeared from a producer's collection.
 *
 * ⚠ **Adding a device is a click, not a drag.** The rack accepts a drop
 * (`ChainDropTarget`), and this offers *Add* as well — a drag between two panels
 * that may be in two different windows is a gesture that cannot always be made,
 * and FR-008 says either of them may be on another display.
 */

import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { PluginFormat } from '../../bindings/PluginFormat';
import {
  dragMember,
  startPointerDrag,
  PLUGIN_DRAG_GROUP,
  type PointerDrag,
} from '../../lib/pointerDrag';
import {
  addDevice,
  pickUpPlugin,
  refreshPlugins,
  startScan,
  unblock,
  usePlugins,
  useRack,
} from '../../state/plugins';
import { previewDevice } from '../../state/preview';
import { useMixer } from '../../state/seam';
import { FolderBrowser } from './FolderBrowser';
import { PreviewPlayer } from './PreviewPlayer';

/**
 * ⛔ **What each format is called on a card**, and it is never translated —
 * `VST3` and `CLAP` are the formats' own names.
 *
 * ⚠ **A record rather than a ternary**, so a fourth format is a TypeScript
 * error here instead of silently rendering as whichever branch loses.
 */
const BADGE: Record<PluginFormat, string> = {
  stock: 'Ronin',
  vst3: 'VST3',
  clap: 'CLAP',
};

export function PluginsTab() {
  const { t } = useTranslation();
  const state = usePlugins((store) => store.state);
  const loaded = usePlugins((store) => store.loaded);
  const problem = usePlugins((store) => store.problem);
  const track = useMixer((store) => store.selected);
  const cards = useRack((store) => store.view.cards);
  const [filter, setFilter] = useState('');
  /**
   * ⚠ **A ref, not state.** The stopper is never rendered, and holding it in
   * state re-rendered the whole list the moment a scan started — which is the
   * one moment the list is longest.
   */
  const stop = useRef<(() => void) | undefined>(undefined);

  useEffect(() => {
    void refreshPlugins();
  }, []);

  // ⚠ Stop the poller when the panel goes away, whatever ended it. A poller
  // that outlived its panel would be a timer per visit.
  useEffect(() => () => stop.current?.(), []);

  const plugins = useMemo(() => {
    const all = state?.index.plugins ?? [];
    const needle = filter.trim().toLowerCase();
    if (needle === '') return all;
    return all.filter(
      (plugin) =>
        plugin.descriptor.identity.name.toLowerCase().includes(needle) ||
        plugin.descriptor.identity.vendor.toLowerCase().includes(needle) ||
        // ⛔ **What it IS, not just what it is called.** Ronin's own names are
        // evocative — `Vise`, `Hilt`, `Temper` — and § 1 is explicit that
        // shipping them without a search over this column makes the whole set
        // worse than generic names would have been.
        plugin.descriptor.whatItIs.toLowerCase().includes(needle),
    );
  }, [state, filter]);

  if (!loaded) {
    return (
      <p className="ronin-region-empty" data-testid="plugins-empty">
        {t('plugins.noEngine')}
      </p>
    );
  }

  const scanning = state?.scanning ?? null;

  /**
   * ⛔ **Dragging a plugin onto the rack.** `to` is a gap's id — see
   * `ChainDropTarget` — and the rack is what turns it into a position.
   */
  const drag: PointerDrag = {
    group: PLUGIN_DRAG_GROUP,
    // ⛔ **Picked up when the drag actually STARTS, not on `pointerdown`.**
    // `startPointerDrag` calls neither `onStart` nor `onEnd` for a press that
    // never becomes a drag — a plain click, a right-click, a press on a control
    // of its own — so setting `picked` in the `pointerdown` handler left it set
    // for the rest of the session, and every gap in the rack stayed lit with a
    // refusal sentence in it. ⚠ The pair has to be the same pair.
    onStart: (uid) => {
      const found = plugins.find((plugin) => plugin.descriptor.identity.uid === uid);
      pickUpPlugin(found === undefined ? null : { uid, domain: found.descriptor.domain });
    },
    onEnd: (uid, to) => {
      pickUpPlugin(null);
      const gap = to?.startsWith('gap:') === true ? Number(to.slice(4)) : Number.NaN;
      if (track === null || Number.isNaN(gap)) return;
      void addDevice(track, uid, gap);
    },
  };

  return (
    <section className="ronin-plugins" data-testid="plugins-tab" aria-label={t('plugins.title')}>
      <header className="ronin-plugins-head">
        <h2>{t('plugins.title')}</h2>
        <input
          type="search"
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
          placeholder={t('plugins.filter')}
          aria-label={t('plugins.filter')}
          data-testid="plugins-filter"
        />
        <button
          type="button"
          data-testid="plugins-rescan"
          disabled={scanning !== null}
          onClick={() => {
            stop.current?.();
            stop.current = startScan();
          }}
          // ⚠ § F-34: a disabled control explains itself.
          title={scanning === null ? t('plugins.rescanWhy') : t('plugins.alreadyScanning')}
        >
          {t('plugins.rescan')}
        </button>
      </header>

      {scanning !== null ? (
        <p className="ronin-plugins-progress" role="status" data-testid="plugins-progress">
          {t('plugins.progress', {
            done: scanning.done,
            total: scanning.total,
            name: scanning.current,
          })}
        </p>
      ) : null}

      {problem !== undefined ? (
        <p className="ronin-plugins-problem" role="alert" data-testid="plugins-problem">
          {problem}
        </p>
      ) : null}

      {plugins.length === 0 ? (
        <p className="ronin-region-empty" data-testid="plugins-none">
          {t('plugins.none')}
        </p>
      ) : (
        <ul className="ronin-plugins-list">
          {plugins.map((plugin) => (
            <li
              key={`${plugin.descriptor.format}:${plugin.descriptor.identity.uid}`}
              data-testid={`plugin-${plugin.descriptor.identity.uid}`}
              {...dragMember(PLUGIN_DRAG_GROUP, plugin.descriptor.identity.uid)}
              onPointerDown={(event) =>
                startPointerDrag(event, plugin.descriptor.identity.uid, drag)
              }
            >
              <span className="ronin-device-badge" data-format={plugin.descriptor.format}>
                {/* ⛔ The format's own name, untranslated. ⚠ A ternary on
                    `=== 'vst3'` labelled every one of Ronin's own seventy-five
                    "CLAP" the moment they reached this list — a two-branch
                    expression over a three-variant type, which is why
                    `plugins::domain_name`'s rule is that a name comes from the
                    thing rather than from a comparison. */}
                {BADGE[plugin.descriptor.format]}
              </span>
              <span className="ronin-plugin-name">{plugin.descriptor.identity.name}</span>
              <span className="ronin-plugin-vendor">{plugin.descriptor.identity.vendor}</span>
              {/* ⛔ **Hear it before adding it.** ▶ Only Ronin's own devices
                  can demonstrate themselves — a hosted plugin would have to be
                  instantiated in the sandbox and given a note, which is a
                  process spawn per row and is not what a browser should do on a
                  click. ⚠ Said by its absence rather than by a disabled button
                  on every VST: a control that is never enabled is noise. */}
              {plugin.descriptor.format === 'stock' ? (
                <button
                  type="button"
                  className="ronin-plugin-preview"
                  data-testid={`plugin-preview-${plugin.descriptor.identity.uid}`}
                  title={t('preview.hear')}
                  aria-label={t('preview.hear')}
                  data-hint={t('hints.previewHear')}
                  onClick={() => {
                    void previewDevice(
                      plugin.descriptor.identity.uid,
                      plugin.descriptor.identity.name,
                    );
                  }}
                >
                  ▶
                </button>
              ) : null}
              <button
                type="button"
                data-testid={`plugin-add-${plugin.descriptor.identity.uid}`}
                disabled={track === null}
                title={track === null ? t('plugins.noTrack') : t('plugins.add')}
                onClick={() => {
                  if (track === null) return;
                  // ⚠ Onto the end of the chain, which is where an audio effect
                  // belongs and the only position that is always legal. § 2.4a's
                  // rule refuses the rest, with a sentence.
                  void addDevice(track, plugin.descriptor.identity.uid, cards.length);
                }}
              >
                {t('plugins.add')}
              </button>
            </li>
          ))}
        </ul>
      )}

      {/* ⛔ **Below the File Explorer**, as asked. ▶ One player for the whole
          browser: the transport and the waveform have somewhere to live, and
          only one sound can be auditioning at a time anyway. */}
      <FolderBrowser />
      <PreviewPlayer />

      {(state?.index.blocked.length ?? 0) > 0 ? (
        <section className="ronin-plugins-blocked" data-testid="plugins-blocked">
          <h3>{t('plugins.blocked')}</h3>
          <ul>
            {state?.index.blocked.map((entry) => (
              <li key={entry.path}>
                <span className="ronin-plugin-name">{entry.path}</span>
                <span className="ronin-plugin-reason">
                  {t('plugins.blockedWhy', { failures: entry.failures, reason: entry.reason })}
                </span>
                <button
                  type="button"
                  data-testid={`plugin-unblock-${entry.path}`}
                  onClick={() => void unblock(entry.path)}
                >
                  {t('plugins.tryAgain')}
                </button>
              </li>
            ))}
          </ul>
        </section>
      ) : null}
    </section>
  );
}
