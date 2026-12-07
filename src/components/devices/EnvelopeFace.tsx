/**
 * ⛔⛔ **AN INSTRUMENT'S ENVELOPES, AS A VOICE RUNS THEM** — TASK-378.
 *
 * ▶ `Wavelyne Modelled Synth`'s Volume, Filter, Pitch and Pan envelopes — Freally Handscore's,
 * merged. Each line here is `wavelyne_dsp::contour::trace`: the very runtime
 * that plays a note, stepped through one held to its hold point and let go,
 * read from the saved controls by the same door the device reads them through.
 * ⚠ So a loop shows as it goes round, a morph as the blend it is and a step as
 * a step — never a line drawn from the knobs, which is § 3.5's rule.
 *
 * ⚠ **Every line is named in words beside its picture, with its length** —
 * § 9 forbids meaning that lives only in a shape or a colour. An envelope that
 * is off is not drawn; with none on, the face draws nothing at all, as every
 * face here does when it has nothing to say.
 */

import { useTranslation } from 'react-i18next';

import type { EnvelopeTrace } from '../../bindings/EnvelopeTrace';

// ⚠ Each envelope's name, as Handscore's editor already says it in eighteen
// languages — one place for the face and the editor below it.
import { useKindName } from './envelopes/names';

interface EnvelopeFaceProps {
  /** Every envelope, on or off, in the instrument's order. */
  readonly traces: readonly EnvelopeTrace[];
}

/** The plot's own units; the SVG scales them to its box. */
const WIDTH = 100;
const HEIGHT = 100;

/** One trace as an SVG path over `longest` seconds. */
function pathOf(trace: EnvelopeTrace, longest: number): string {
  const last = Math.max(1, trace.levels.length - 1);
  return trace.levels
    .map((level, index) => {
      const x = ((index / last) * trace.seconds * WIDTH) / longest;
      // ⚠ SVG's y grows downwards and a level does not.
      const y = HEIGHT - Math.max(0, Math.min(1, level)) * HEIGHT;
      return `${index === 0 ? 'M' : 'L'}${x.toFixed(2)},${y.toFixed(2)}`;
    })
    .join(' ');
}

export function EnvelopeFace({ traces }: EnvelopeFaceProps) {
  const { t } = useTranslation();
  const kindName = useKindName();
  const shown = traces.filter((trace) => trace.on && trace.levels.length > 1);
  if (shown.length === 0) return null;
  // ⚠ One time axis for every line, so two envelopes can be read against
  // each other.
  const longest = Math.max(...shown.map((trace) => trace.seconds), 1e-3);
  return (
    <div className="wavelyne-face wavelyne-face-envelope" data-testid="face-envelope">
      <svg
        className="wavelyne-face-envelope-plot"
        viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={t('devices.faces.envelope')}
        data-testid="face-envelope-plot"
      >
        {shown.map((trace) => (
          <path
            key={trace.kind}
            className="wavelyne-face-envelope-path"
            data-kind={trace.kind}
            d={pathOf(trace, longest)}
            data-testid={`face-envelope-path-${trace.kind}`}
          />
        ))}
      </svg>
      <ul className="wavelyne-face-envelope-legend">
        {shown.map((trace) => (
          <li
            key={trace.kind}
            className="wavelyne-face-readout"
            data-kind={trace.kind}
            data-testid={`face-envelope-readout-${trace.kind}`}
          >
            {kindName(trace.kind)} {trace.seconds.toFixed(2)} s
          </li>
        ))}
      </ul>
    </div>
  );
}
