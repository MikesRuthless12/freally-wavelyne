/**
 * The take being recorded, drawn as it arrives.
 *
 * ⛔ **Owner's requirement, 2026-08-26, asked for four times:** *"it should
 * record my audio waveform in real-time, not lag behind"*, *"I want to see what
 * my vocal levels are as I am recording"*, *"draw my waveform as I am singing
 * not after I am done recording"*. A clip that appears at Stop is the difference
 * between watching a take and waiting for one.
 *
 * ⛔ **It is the engine's own measured peak, not a guess and not a re-read of
 * the file.** The meter snapshot already carries every channel's peak at frame
 * rate, drained from an accumulator — so the loudest thing that happened between
 * two frames is in it even if a frame was skipped. This appends the armed
 * channel's reading to a rolling envelope and nothing else: no second
 * measurement, no interpolation, no invented shape. ⚠ Re-scanning the
 * part-written `.wav` was the obvious alternative and it is wrong twice over —
 * a whole-file read per frame, racing the writer that is still appending to it.
 *
 * ⚠ **This is a 60 Hz envelope, and that is an honest thing to say about it.**
 * Each column is one frame — about 16 ms of audio — which is what a level meter
 * is, and it is coarser than the buckets `peaks::scan` produces when the take
 * closes. The finished clip redraws from the real scan, at the real resolution.
 * ⛔ The version that carries `peaks::PEAK_FRAMES` buckets out of the recorder's
 * own drain worker needs the meter snapshot to grow a field — layout version 3,
 * shared with the metronome's beat and the count-in's countdown — and that is
 * the right long-term shape. This is not a placeholder for it: it is the level
 * readout a producer asked to see, and it is true.
 *
 * ⛔ **Bounded, always.** A two-hour take at 60 Hz is 432 000 columns; a growing
 * array behind a canvas that redraws every frame is a session that gets slower
 * the longer you sing. The envelope keeps the most recent {@link MAX_COLUMNS}
 * and drops the front, which is exactly what the drawn clip can show.
 */

/**
 * How many columns the envelope holds.
 *
 * ⚠ Wider than any clip can be drawn — a canvas is under 4 000 device pixels
 * across, and the clip is a fraction of it — so the tail is always longer than
 * what is on screen while staying a fixed cost.
 */
export const MAX_COLUMNS = 4096;

/** One column: the peak that arrived in one frame. */
export interface Column {
  /** The peak, `0`–`1`. ⚠ One number: the envelope is symmetric about zero. */
  readonly peak: number;
}

let columns: Column[] = [];

/**
 * Appends this frame's reading.
 *
 * ⛔ **The caller resets it when a take begins** — see `state/transport.ts`.
 * This used to key on the take's file path, which the recorder only reports
 * once a take has *finished*: on the very first take of a session there was no
 * path yet, the collection never started, and the waveform drew only after Stop.
 * The second take worked, because by then a path existed. Owner's report,
 * 2026-08-27, and an exact description of that bug.
 */
export function pushTakePeak(peak: number): void {
  // ⚠ Clamped, because a clipped channel reports past unity and the drawn
  // envelope must stay inside the clip it is drawn in.
  columns.push({ peak: Math.min(1, Math.max(0, peak)) });
  if (columns.length > MAX_COLUMNS) columns = columns.slice(-MAX_COLUMNS);
}

/**
 * The envelope so far.
 *
 * ⚠ **Read, never subscribed to.** It changes sixty times a second and the only
 * thing that draws it is the canvas's own frame loop — a store subscription
 * would re-render the whole arrangement subtree at frame rate for a value React
 * does not render. Same rule as the playhead; see `state/meters.ts`.
 */
export function takeEnvelope(): readonly Column[] {
  return columns;
}

/** Forgets the envelope. ⚠ Called when a take closes and by the tests. */
export function clearTakeEnvelope(): void {
  columns = [];
}
