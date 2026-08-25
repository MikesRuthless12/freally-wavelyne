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
 * ⚠ The trailing end is deliberately empty until Phase 2. Sample rate, buffer
 * size and the xrun counter belong there, and each of them arrives with the
 * engine that can answer honestly — a readout showing `48 000 Hz` from a device
 * nothing has opened is the decorative control § F-34 is written against.
 */

import { useTranslation } from 'react-i18next';

import { useStatusHint } from '../../state/status';

export function StatusBar() {
  const { t } = useTranslation();
  const hint = useStatusHint();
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
      className="ronin-statusbar"
      data-fluid-row
    >
      <p className="ronin-status-line" data-testid="status-hint" aria-hidden="true">
        {line}
      </p>
      {/* ⛔ § F-35: the stretch that takes the leftover width, so the strip meets
          the window's trailing edge at every size instead of leaving a gutter
          there. It is also where Phase 2's readouts land. */}
      <span className="ronin-region-fill" aria-hidden="true" />
    </footer>
  );
}
