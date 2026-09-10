/**
 * The status bar — one thin strip across the whole bottom of the window.
 *
 * ⛔ **It replaced a footer, and the difference is the point.** What was here
 * carried a 3D wordmark, the tagline, a theme cycler, a language `<select>` and
 * a build string: five things competing for the eye at the bottom of a window
 * whose whole job is to get out of the way of an arrangement. The identity
 * moved to the titlebar, where a window's identity belongs; the two controls
 * moved into Settings, where every other preference already lives; the build
 * string moved to Settings → About, which already showed it. What is left is
 * the one thing a bottom strip is genuinely good at: **saying what the thing
 * under your pointer does.**
 *
 * ⚠ **Thin, but not small.** The strip is `--statusbar-height` — a single line
 * of `--text-small`, the same size a track name is — rather than `--text-micro`,
 * which `tokens.css` reserves for numbers and forbids for sentences. A status
 * bar nobody can read is a decoration, and this one is prose in eighteen
 * languages.
 *
 * ⛔ **The line is `aria-hidden`, deliberately.** Every sentence it shows is
 * also the hovered control's own `title`, which is exactly what a screen reader
 * already announces as that control's description. Leaving this visible to the
 * accessibility tree would say every hint twice — once for the control, once
 * for the echo — and a live region would say it a third time on every pointer
 * move. Nothing is lost: the text has one source and the control is the source.
 *
 * ⛔ **The trailing end carries the engine, and every number in it is real.**
 * Phase 1 left it empty on purpose — *"a readout showing 48 000 Hz from a device
 * nothing has opened is the decorative control § F-34 is written against"* — and
 * Phase 2 filled it with a device that can answer. When nothing is open it says
 * so and offers *Resume*, which is TASK-035's banner: an interface that has been
 * unplugged is **named**, because "the audio device stopped" tells a producer
 * with three interfaces nothing at all.
 */

import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import { reopenDevice, useAudioStatus, watchAudio } from '../../state/audio';
import { useStatusHint, useStatusRegion } from '../../state/status';

export function StatusBar() {
  const { t } = useTranslation();
  const hint = useStatusHint();
  // ⛔ **Where you are, which is a different question from what you are over.**
  // `data-hint` lived on a region's header alone, so standing anywhere inside
  // the mixer left this strip saying nothing — and "where am I" is the question
  // a status bar is most often asked.
  const region = useStatusRegion();
  const status = useAudioStatus((state) => state.status);

  useEffect(() => watchAudio(), []);
  // ⚠ Idle is a **sentence in the catalogue**, not an empty string. A blank
  // strip across the bottom of a window reads as a panel that failed to draw,
  // and it is the state the bar is in most of the time.
  const line = hint ?? t('status.idle');

  return (
    // ⚠ `<footer>` with a name: it is a real landmark at the bottom of the
    // application, and naming it is what stops a screen reader announcing an
    // anonymous "content information" region containing nothing.
    <footer
      aria-label={t('status.label')}
      data-testid="status-bar"
      className="wavelyne-statusbar"
      data-fluid-row
    >
      {/* ⚠ The region is its own element rather than being pasted into the
          sentence, so it can be styled apart and so a test can read either
          half without parsing a separator out of a translated string. */}
      {region !== null && (
        <span className="wavelyne-status-region" data-testid="status-region" aria-hidden="true">
          {region}
        </span>
      )}
      <p className="wavelyne-status-line" data-testid="status-hint" aria-hidden="true">
        {line}
      </p>
      {/* ⛔ § F-35: the stretch that takes the leftover width, so the strip meets
          the window's trailing edge at every size instead of leaving a gutter
          there. */}
      <span className="wavelyne-region-fill" aria-hidden="true" />

      {/* ⚠ Nothing at all outside Tauri, rather than a placeholder. `vite dev`
          and Playwright have no engine, and a greyed-out "—" would be a readout
          about a device that does not exist. */}
      {status !== null && (
        <span className="wavelyne-status-engine" data-testid="status-engine">
          {status.running ? (
            <>
              <span data-testid="status-device">{status.device ?? ''}</span>
              {/* ⚠ Monospace, because these digits change and a proportional
                  face makes the whole line shuffle sideways when they do. */}
              <span className="wavelyne-status-number">
                {t('status.sampleRate', {
                  rate: (status.sampleRate / 1000).toFixed(1),
                })}
              </span>
              {/* ⛔ Reported, never smoothed and never hidden at zero. A
                  producer needs to know an xrun count is 0 as much as they need
                  to know it is 40 — a readout that only appears when something
                  is wrong is one nobody trusts when it is absent. */}
              <span
                className="wavelyne-status-number"
                data-hot={status.xruns > 0}
                data-testid="status-xruns"
              >
                {t('status.xruns', { count: status.xruns })}
              </span>
            </>
          ) : (
            <>
              {/* ⛔ TASK-035: the device is NAMED. */}
              <span data-testid="status-failure">
                {t('status.deviceStopped', {
                  device: status.device ?? t('status.unknownDevice'),
                })}
              </span>
              <button
                type="button"
                className="wavelyne-status-resume"
                data-testid="status-resume"
                data-hint={t('hints.resume')}
                onClick={() => {
                  void reopenDevice();
                }}
              >
                {t('status.resume')}
              </button>
            </>
          )}
        </span>
      )}
    </footer>
  );
}
