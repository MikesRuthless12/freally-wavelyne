/**
 * ⛔⛔ **A PICKER OF ANOTHER TRACK, OR NONE** — the mixer's *Notes from*
 * (TASK-088C) and a rack card's *Sidechain from* (TASK-361H), one control for
 * both. M2's `/simplify`, 2026-10-30: the card's copy was the strip's, line for
 * line.
 *
 * ⚠ **None is always offered**, so a route can be undone — a picker you cannot
 * back out of is a trap. ⚠ The empty value is *none*, never a track: a track id
 * is never empty.
 *
 * ⚠ `className` names the label — the strip's `wavelyne-strip-input`, the
 * card's `wavelyne-device-sidechain`, one look (`layout.css`) — and its words
 * wear the page's one picker label, as every toolbar's do.
 */

import type { TrackSource } from './trackSources';

interface Props {
  /** The label's class. */
  readonly className: string;
  /** What the picker is, beside it. */
  readonly label: string;
  /** Its accessible name — which strip or card it is on. */
  readonly ariaLabel: string;
  /** What the first option, *none*, says. */
  readonly none: string;
  /** The track it routes from now, or `null`. */
  readonly value: string | null;
  readonly sources: readonly TrackSource[];
  /** A pick — a track's id, or `null` for none. */
  readonly onChange: (source: string | null) => void;
  readonly testId: string;
  /** ⚠ The label's tooltip, where the picker needs a sentence of why. */
  readonly title?: string;
}

export function TrackSourcePicker({
  className,
  label,
  ariaLabel,
  none,
  value,
  sources,
  onChange,
  testId,
  title,
}: Props) {
  return (
    <label className={className} title={title}>
      <span className="wavelyne-strip-input-label">{label}</span>
      <select
        value={value ?? ''}
        aria-label={ariaLabel}
        data-testid={testId}
        onChange={(event) => {
          const raw = event.target.value;
          onChange(raw === '' ? null : raw);
        }}
      >
        <option value="">{none}</option>
        {sources.map((source) => (
          <option key={source.trackId} value={source.trackId}>
            {source.name}
          </option>
        ))}
      </select>
    </label>
  );
}
