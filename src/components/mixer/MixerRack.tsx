/**
 * The mixer rack: a strip per channel, the master last.
 *
 * ⛔ **The meters are polled once for the whole rack**, by `watchMeters`, and
 * each strip selects out of the result. Forty strips each opening their own read
 * would each *drain* the engine's accumulators, so every meter would show a
 * fraction of the peaks — the exact failure the accumulator design exists to
 * prevent, reintroduced by the UI.
 *
 * ⚠ **The poller runs only while this is mounted.** A session with the mixer
 * panel hidden does no work at all, which matters because this is a 60 Hz loop
 * for the life of the session.
 *
 * ⚠ **The empty state is honest.** Outside Tauri — `vite dev`, Playwright —
 * there is no engine, so there are no strips and it says so rather than drawing
 * a master that is not connected to anything.
 */

import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import { watchMeters } from '../../state/meters';
import { addTrack, refreshMixer, useMixer } from '../../state/mixer';

import { ChannelStripView } from './ChannelStrip';

export function MixerRack() {
  const { t } = useTranslation();
  const strips = useMixer((state) => state.strips);
  const loaded = useMixer((state) => state.loaded);

  useEffect(() => {
    void refreshMixer();
  }, []);

  useEffect(() => watchMeters(), []);

  if (!loaded) {
    return (
      <p className="ronin-region-empty" data-testid="mixer-empty">
        {t('mixer.noEngine')}
      </p>
    );
  }

  return (
    <div className="ronin-mixer" data-testid="mixer-rack">
      {/* ⛔ `data-fluid-row`: the rack must meet the panel's trailing edge at
          every width, which `resize.spec.ts` sweeps at eight of them. */}
      <div data-fluid-row className="ronin-mixer-strips">
        {/* ⚠ Master last, and it is sorted here rather than assumed. The engine
            returns creation order, and the master is created first. */}
        {[...strips]
          .sort((left, right) => Number(left.kind === 'master') - Number(right.kind === 'master'))
          .map((strip) => (
            <ChannelStripView key={strip.id} strip={strip} />
          ))}
        <span className="ronin-region-fill" aria-hidden="true" />
      </div>

      <button
        type="button"
        className="ronin-mixer-add"
        data-testid="mixer-add-track"
        data-hint={t('hints.addTrack')}
        onClick={() => {
          // ⚠ Named by position, which is what every DAW does and what a
          // producer immediately renames. An untitled strip is one nobody can
          // refer to out loud in a session.
          void addTrack(t('mixer.newTrack', { number: strips.length }));
        }}
      >
        {t('mixer.addTrack')}
      </button>
    </div>
  );
}
