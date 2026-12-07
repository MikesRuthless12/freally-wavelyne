/**
 * A strip's meter — the engine's numbers, drawn by Phase 1's `Meter`.
 *
 * ⛔ **Nothing here smooths anything.** The attack, the 300 ms decay and the
 * 1.5 s peak hold all live in `controls/ballistics.ts`; the linear-to-decibel
 * conversion lives here and is the only arithmetic this file does. Build
 * Philosophy §5 — *"never smooth a meter to look nicer"* — is why the split
 * exists: what the engine measured and how it is animated are different
 * questions and they are answered in different files.
 *
 * ⚠ **A strip with no meter slot renders the floor, not a guess.** Before the
 * engine has reported anything — no device, or the first frame — the honest
 * value is silence rather than a plausible-looking level.
 */

import { FLOOR_DB } from '../controls/ballistics';
import { Meter } from '../controls/Meter';
import { useMeterClipped, useMeterPeak } from '../../state/meters';
import { clearClip } from '../../state/mixer';

import { toDecibels } from './decibels';

export function MeterBar({
  label,
  slot,
  testId,
}: {
  label: string;
  /** Which meter slot the engine reports this strip on, or `null`. */
  slot: number | null;
  testId?: string;
}) {
  // ⚠ `peak`, not `rms`. A peak meter is what a producer sets levels with; the
  // RMS is carried alongside it for the loudness readout that arrives with the
  // master strip in Phase 12. ⚠ Two numbers rather than the reading, so a strip
  // in silence does not re-render at frame rate — see `useMeterPeak`.
  const peak = useMeterPeak(slot);
  const clipped = useMeterClipped(slot);

  return (
    <Meter
      label={label}
      level={peak === null ? FLOOR_DB : toDecibels(peak)}
      clipped={clipped}
      onClearClip={() => {
        if (slot !== null) void clearClip(slot);
      }}
      {...(testId === undefined ? {} : { testId })}
    />
  );
}
