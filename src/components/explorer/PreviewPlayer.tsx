/**
 * ⛔⛔ **THE PREVIEW PLAYER, BELOW THE FILE EXPLORER.**
 *
 * ▶ Owner instruction: *"you should have a preview player of the samples from
 * folders as well with playhead, play/stop buttons, loop button that can be
 * enabled/disabled, Left arrow plays backwards, Right arrow plays forwards,
 * with a waveform for both instruments and one shots and samples"*, and *"the
 * preview player should be below the File Explorer"*.
 *
 * ⛔ **One player, not one per row.** A transport on every row would be seventy
 * five transports, only one of which could ever be playing, and the waveform
 * would have nowhere to go. Clicking a row loads this; this is where the
 * controls live.
 *
 * ⚠ **The waveform is an SVG, not a canvas.** It is redrawn when the sound
 * changes and never per frame — the playhead and the coloured fill are two
 * elements whose geometry moves, which the browser composites without touching
 * the several hundred bars behind them.
 */

import { useTranslation } from 'react-i18next';

import {
  elapsedOf,
  formatSeconds,
  previewPlay,
  previewSetLooping,
  previewSetReverse,
  previewStop,
  progressOf,
  totalOf,
  usePreview,
  usePreviewPolling,
} from '../../state/preview';

/**
 * ⛔ **The drawn height of the waveform**, in the SVG's own units.
 *
 * ⚠ The view box is a fixed grid and the element scales to whatever width the
 * panel has, so a resize costs no re-fetch and no re-layout of the bars.
 */
const HEIGHT = 64;
const WIDTH = 1000;

export function PreviewPlayer() {
  const { t } = useTranslation();
  const state = usePreview((store) => store.state);
  const shape = usePreview((store) => store.shape);
  const loaded = usePreview((store) => store.loaded);
  const refusal = usePreview((store) => store.refusal);

  usePreviewPolling();

  const progress = progressOf(state);
  const columns = shape.high.length;
  const hasSound = columns > 0;

  return (
    <section className="ronin-preview" data-testid="preview-player">
      <header className="ronin-preview-header" data-fluid-row>
        <h3 className="ronin-preview-title" data-testid="preview-title">
          {loaded ? loaded.label : t('preview.nothing')}
        </h3>
        <span className="ronin-region-fill" aria-hidden="true" />
        {/* ⚠ Owner instruction: *"it should have a seconds / total seconds"*. */}
        <span className="ronin-preview-time" data-testid="preview-time">
          {formatSeconds(elapsedOf(state))} / {formatSeconds(totalOf(state))}
        </span>
      </header>

      {/* ⛔ **The refusal is a sentence, not a dead button.** Five of the eleven
          instruments are samplers and cannot sound until a file is in them;
          saying so is the difference between "this build is broken" and "load
          something into it first". */}
      {refusal !== null ? (
        <p className="ronin-preview-refusal" data-testid="preview-refusal">
          {refusal === 'needsSample' ? t('preview.needsSample') : t('preview.unreadable')}
        </p>
      ) : null}

      <div
        className="ronin-preview-wave"
        data-testid="preview-wave"
        data-playing={state.playing ? 'yes' : 'no'}
      >
        {hasSound ? (
          <svg
            viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
            preserveAspectRatio="none"
            role="img"
            aria-label={t('preview.waveform')}
          >
            {/* ⛔⛔ **THE BACKGROUND THAT CHANGES COLOUR AS IT PLAYS.**

                ▶ Owner instruction: *"the background of the waveform should turn
                a different color as the sample/one shot plays"*. ⚠ **Behind the
                bars, not over them** — a fill drawn on top would tint the
                waveform itself, and the point is that the part already played
                sits on a different ground. */}
            <rect
              className="ronin-preview-played"
              data-testid="preview-played"
              x={0}
              y={0}
              width={WIDTH * progress}
              height={HEIGHT}
            />
            <g className="ronin-preview-bars">
              {shape.high.map((high, index) => {
                const low = shape.low[index] ?? 0;
                // ⚠ **A minimum of one unit tall.** A column of pure silence
                // would otherwise draw nothing at all, and a gap in a waveform
                // reads as missing data rather than as quiet.
                const top = ((1 - high) / 2) * HEIGHT;
                const bottom = ((1 - low) / 2) * HEIGHT;
                const height = Math.max(1, bottom - top);
                return (
                  <rect
                    key={index}
                    x={(index / columns) * WIDTH}
                    y={top}
                    width={WIDTH / columns}
                    height={height}
                  />
                );
              })}
            </g>
            {/* ⚠ The playhead, drawn last so it is never behind a bar. */}
            <line
              className="ronin-preview-head"
              data-testid="preview-head"
              x1={WIDTH * progress}
              x2={WIDTH * progress}
              y1={0}
              y2={HEIGHT}
            />
          </svg>
        ) : (
          <p className="ronin-preview-empty">{t('preview.empty')}</p>
        )}
      </div>

      <div className="ronin-preview-transport" data-fluid-row>
        {/* ⛔ **One button, two states.** A separate play and stop would leave a
            producer guessing which one is live; the label says what pressing it
            will do. */}
        <button
          type="button"
          className="ronin-preview-button"
          data-testid="preview-playstop"
          disabled={!hasSound}
          aria-label={state.playing ? t('preview.stop') : t('preview.play')}
          title={state.playing ? t('preview.stop') : t('preview.play')}
          data-hint={t('hints.previewPlay')}
          onClick={() => {
            void (state.playing ? previewStop() : previewPlay());
          }}
        >
          {state.playing ? '■' : '▶'}
        </button>

        {/* ⚠ Owner instruction: *"Left arrow plays backwards, Right arrow plays
            forwards"*. `aria-pressed` because these are a direction, and a
            producer using a screen reader needs to know which way it is set. */}
        <button
          type="button"
          className="ronin-preview-button"
          data-testid="preview-reverse"
          disabled={!hasSound}
          aria-pressed={state.reverse}
          aria-label={t('preview.reverse')}
          title={t('preview.reverse')}
          data-hint={t('hints.previewReverse')}
          onClick={() => {
            void previewSetReverse(true);
          }}
        >
          ◀
        </button>
        <button
          type="button"
          className="ronin-preview-button"
          data-testid="preview-forward"
          disabled={!hasSound}
          aria-pressed={!state.reverse}
          aria-label={t('preview.forward')}
          title={t('preview.forward')}
          data-hint={t('hints.previewForward')}
          onClick={() => {
            void previewSetReverse(false);
          }}
        >
          ▶
        </button>

        {/* ⚠ Owner instruction: *"loop button that can be enabled/disabled"* —
            so it is a toggle that reports its state, not a button that latches. */}
        <button
          type="button"
          className="ronin-preview-button"
          data-testid="preview-loop"
          disabled={!hasSound}
          aria-pressed={state.looping}
          aria-label={t('preview.loop')}
          title={t('preview.loop')}
          data-hint={t('hints.previewLoop')}
          onClick={() => {
            void previewSetLooping(!state.looping);
          }}
        >
          ⟳
        </button>
      </div>
    </section>
  );
}
