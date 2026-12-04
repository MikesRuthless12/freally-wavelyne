/**
 * ⛔⛔ **THE AUDITION PLAYER, BELOW THE FILE EXPLORER.**
 *
 * ▶ Owner instruction: *"the preview player should be below the File
 * Explorer"*, and *"the File Explorer should be like Freally MIDI Master's"*.
 * So this is FMM's `Explorer/PreviewPlayer.tsx` ported: the strip with
 * click-to-seek and drag-to-scrub, play/pause and stop as two controls, reverse
 * and loop as toggles that report their state, and the time as `0:01.5`.
 *
 * ⛔ **Six of those are one number.** The marker, the fill, the readout,
 * click-to-seek, reverse and loop all resolve to the read position — which is
 * why this draws from `position` and nothing else, and why the position arrives
 * as one polled value rather than six channels that could disagree.
 *
 * ⛔ THE LAYOUT PASS (TASK-437I): no rendered key — the player is a transport,
 * not a place with a main action. Play/Pause and Stop are the kit's icons (the
 * family's wedge, its two bars and its block), the direction a segmented switch
 * (backwards · forwards — one of two, the arrows moving and choosing), Loop an
 * icon toggle with its LED pip; the time sits in a recessed display window.
 */

import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';

import {
  previewPause,
  previewPlay,
  previewScrub,
  previewSeek,
  previewSetLooping,
  previewSetReverse,
  previewStop,
  usePreview,
  usePreviewPolling,
} from '../../state/preview';

import { formatSeconds } from '../../lib/bars';
import { IconButton, IconToggle } from '../kit/IconButton';
import { Segmented } from '../kit/Segmented';

import { PreviewStrip } from './PreviewStrip';
import { outlineOf, waveOf } from './waveform';

export function PreviewPlayer() {
  const { t } = useTranslation();
  const state = usePreview((store) => store.state);
  const shape = usePreview((store) => store.shape);
  const loaded = usePreview((store) => store.loaded);
  const refusal = usePreview((store) => store.refusal);

  usePreviewPolling();

  const outline = useMemo(() => outlineOf(shape.low, shape.high), [shape]);
  // ⛔ TASK-679I: the same peaks in depth, the engine's loudness lit inside them.
  const wave = useMemo(() => waveOf(shape.low, shape.high, shape.rms), [shape]);

  const elapsed = state.sampleRate > 0 ? state.position / state.sampleRate : 0;

  /**
   * ⛔⛔ **HOW LONG THE THING BEING HEARD IS — AND FOR A `.mid` THAT IS NOT THE
   * BUFFER.**
   *
   * ▶ TASK-093: *"the playhead marker must sit over the note being heard, all
   * the way to the end — Freally MIDI Master got this wrong twice, once by
   * drawing to the bar line and once by **rendering a longer buffer than the
   * clip**."*
   *
   * ⚠ **The second bug was live here.** A `.mid` is rendered with a release
   * tail (`MIDI_TAIL_SECONDS`, because a piano's last chord rings), so
   * `state.frames` is genuinely longer than the music — and dividing by it put
   * the playhead four fifths of the way along as the final note ended, then
   * crawled it through two seconds of decay.
   *
   * ⛔ `loaded.music` is the music's own length, and it is what both the
   * readout and the playhead use.
   */
  const total = loaded?.music ?? (state.sampleRate > 0 ? state.frames / state.sampleRate : 0);
  const progress = total > 0 ? Math.min(1, elapsed / total) : 0;
  const hasSound = outline !== '' || (loaded?.clip?.notes.length ?? 0) > 0;

  /** ⚠ A direction chosen, or chosen again: either way it plays that way. */
  const playTowards = (direction: 'reverse' | 'forward') => {
    void previewSetReverse(direction === 'reverse');
  };

  return (
    <section className="wavelyne-preview" data-testid="preview-player">
      <header
        className="wavelyne-preview-header"
        data-fluid-row
        aria-label={t('preview.waveform')}
      >
        <h3 className="wavelyne-preview-title" data-testid="preview-title">
          {loaded ? loaded.label : t('preview.nothing')}
        </h3>
      </header>

      {/* ⛔ **The refusal is a sentence, not a dead button**, and it says WHICH
          refusal. A sampler needs a file; an effect has no voice and never
          will. Saying the first about the second is what shipped for one
          build, when clicking a compressor answered "load a sample into it". */}
      {refusal !== null ? (
        <p className="wavelyne-preview-refusal" data-testid="preview-refusal">
          {refusal === 'needsSample'
            ? t('preview.needsSample')
            : refusal === 'noVoice'
              ? t('preview.noVoice')
              : t('preview.unreadable')}
        </p>
      ) : null}

      <PreviewStrip
        clip={loaded?.clip}
        path={outline}
        wave={wave}
        placeholder={t('preview.empty')}
        label={loaded ? t('preview.waveformOf', { name: loaded.label }) : t('preview.waveform')}
        progress={progress}
        /* ⛔ **The drawing says which way it is going** — owner, 2026-09-05:
           *"when i hit the 'reverse' enabler ... it should reverse the shown
           audio clip so that you can see that it is being played backwards."*
           ⚠ Read from the engine's own state, not from which arrow was pressed
           last, so the picture cannot disagree with the sound. */
        reversed={state.reverse}
        // ⛔ **Seek *and* play** — clicking the waveform is one gesture. Seeking
        // silently and waiting for a second press on play is not what "click
        // anywhere and play from there" describes.
        onPress={(fraction) => void previewSeek(fraction)}
        onDrag={(fraction) => void previewScrub(fraction)}
      />

      <div className="wavelyne-preview-bar" data-fluid-row>
        <IconButton
          glyph={state.playing ? 'pause' : 'play'}
          label={state.playing ? t('preview.pause') : t('preview.play')}
          testId="preview-playstop"
          disabled={!hasSound}
          data-hint={t('hints.previewPlay')}
          onClick={() => {
            void (state.playing ? previewPause() : previewPlay());
          }}
        />

        {/* ⛔ **Stop rewinds; pause holds.** Two buttons because they are two
            behaviours — which is how Freally MIDI Master names them, and it is
            right: comparing the tail of two samples wants pause, starting the
            comparison again wants stop. */}
        <IconButton
          glyph="stop"
          label={t('preview.stop')}
          testId="preview-stop"
          disabled={!hasSound}
          data-hint={t('hints.previewStop')}
          onClick={() => {
            void previewStop();
          }}
        />

        {/* ⚠ Owner instruction: *"Left arrow plays backwards, Right arrow plays
            forwards"*. ⛔ One of two, so a segmented switch (TASK-437I): a radio
            group whose checked segment a producer using a screen reader hears
            read back, the segments keeping the arrows' test ids. ⚠ Choosing a
            direction plays that way, and choosing the one already chosen plays
            it again — what each arrow did on its own press. ⚠ Read from the
            engine's own state, so the switch cannot disagree with the sound. */}
        <Segmented
          label={t('controlLabels.direction')}
          testId="preview"
          value={state.reverse ? 'reverse' : 'forward'}
          disabled={!hasSound}
          hint={`${t('hints.previewReverse')} ${t('hints.previewForward')}`}
          options={[
            { value: 'reverse', label: t('preview.reverse'), glyph: 'playBackwards' },
            { value: 'forward', label: t('preview.forward'), glyph: 'play' },
          ]}
          onChange={playTowards}
          onReselect={playTowards}
        />

        {/* ⚠ Owner instruction: *"loop button that can be enabled/disabled"* —
            a toggle that reports its state, not a button that latches. */}
        <IconToggle
          glyph="repeat"
          label={t('preview.loop')}
          testId="preview-loop"
          disabled={!hasSound}
          data-hint={t('hints.previewLoop')}
          on={state.looping}
          onChange={(looping) => {
            void previewSetLooping(looping);
          }}
        />

        <span className="wavelyne-region-fill" aria-hidden="true" />

        {/* ⚠ Owner instruction: *"seconds / total seconds"*, in FMM's format —
            in a recessed display window (TASK-437I), the display's ink. */}
        <span className="wavelyne-preview-display">
          <span className="wavelyne-preview-time" data-testid="preview-time">
            {formatSeconds(elapsed)} / {formatSeconds(total)}
          </span>
        </span>
      </div>
    </section>
  );
}
