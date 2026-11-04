/**
 * ⛔⛔ **AUDIO ↔ MIDI ON ONE CLIP** — TASK-099A, the page's half.
 *
 * ▶ **Owner, 2026-09-03:** *"i just need to do audio to midi and midi to audio
 * that contains an instrument within the arrangement view when the audio/midi
 * clip is right clicked."*
 *
 * ⛔⛔ **THE PROGRESS RIDES THE METER SNAPSHOT, NOT A TAURI EVENT.** `app.emit`
 * needs `core:event:allow-listen` on the webview and this product grants no
 * capabilities at all — see the closing note in `lib/backend.ts`, where a
 * `listenBackend`/`emitBackend` pair was written, wired, unit-tested green and
 * did **nothing whatsoever** in the shipped application. Four bytes at frame
 * rate on the channel that already works beats an event that never arrives.
 *
 * ⚠ **The bar is determinate**, which TASK-099A requires in as many words: *"one
 * undo step for the whole conversion, and determinate progress."* A producer
 * watching a spinner cannot tell a slow conversion from a stuck one.
 */

import { create } from 'zustand';

import type { Converted } from '../bindings/Converted';
import type { Step } from '../bindings/Step';
import { callBackendResult } from '../lib/backend';
import {
  CONVERT_HEARING,
  CONVERT_NONE,
  CONVERT_READING,
  CONVERT_RENDERING,
  CONVERT_SHIFTING,
  CONVERT_STRETCHING,
  CONVERT_WRITING,
} from '../lib/meterBridge';
import type { MeterSnapshot } from '../lib/meterBridge';

import { projectChanged } from './arrangement';
import { onSnapshot } from './meters';

/** What the arrangement knows about a conversion. */
interface ConvertStore {
  /**
   * ⛔ **Which step is running**, or `null` when none is.
   *
   * ⚠ **Set from the command that was pressed and then refined by the
   * snapshot.** Which step a conversion opens with is not a guess — reading is
   * the first thing `clip_to_midi` does — and a bar that stays empty for the
   * half-second before the first snapshot arrives reads as a button that did
   * nothing.
   */
  readonly step: Step | null;
  /** ⛔ How far through that step is, `0…1`. ⚠ Always the published figure. */
  readonly progress: number;
  /** What the last finished conversion had to say. ⚠ Cleared by [[dismiss]]. */
  readonly result: Converted | null;
  /** ⛔ Why the last one did not happen. ⚠ A sentence from the seam. */
  readonly error: string | null;
}

export const useConvert = create<ConvertStore>(() => ({
  step: null,
  progress: 0,
  result: null,
  error: null,
}));

/** Which step a wire code is, or `null` for *not converting*. */
function stepOf(code: number): Step | null {
  switch (code) {
    case CONVERT_READING:
      return 'reading';
    case CONVERT_HEARING:
      return 'hearing';
    case CONVERT_RENDERING:
      return 'rendering';
    case CONVERT_WRITING:
      return 'writing';
    // ⛔ A clip's rendition — TASK-412's pitch move, TASK-413's stretch.
    case CONVERT_SHIFTING:
      return 'shifting';
    case CONVERT_STRETCHING:
      return 'stretching';
    default:
      return null;
  }
}

/**
 * ⛔ **One snapshot's worth of conversion progress.**
 *
 * ⚠ Exported so a test can drive the exact path the poller drives — a test that
 * wrote the store directly would assert about a subscription that may no longer
 * exist, which is the class of defect this project keeps finding.
 */
export function absorb(snapshot: MeterSnapshot): void {
  const { convertState, convertPermille } = snapshot.signals;

  if (convertState === CONVERT_NONE) {
    // ⛔⛔ **A SNAPSHOT THAT PREDATES THE ENGINE'S FIRST WRITE IS NOT AN END.**
    //
    // ▶ **Found by `/code-review`.** `run` sets the opening step the instant the
    // menu item is pressed, and the poller keeps calling this at frame rate —
    // so until the command reached its first `publish_converting`, every
    // snapshot still said `NONE` and cleared it again. The bar appeared,
    // blanked, and reappeared: the exact flicker the acknowledgement exists to
    // prevent.
    //
    // ⚠ **So only the ENGINE may end what the engine started.** `armed` is set
    // by the first frame that carries a real step, and nothing clears the bar
    // before that.
    if (armed && useConvert.getState().step !== null) {
      armed = false;
      useConvert.setState({ step: null, progress: 0 });
    }
    return;
  }

  armed = true;
  const step = stepOf(convertState);
  const progress = convertPermille / 1000;
  // ⚠ **Only when it changed.** This runs at frame rate and a permille figure
  // moves a handful of times a second; an unconditional `setState` is sixty
  // store writes and sixty listener sweeps a second for the same two numbers.
  // ▶ The rule `state/drop.ts` already follows on this channel.
  const held = useConvert.getState();
  if (held.step !== step || held.progress !== progress) {
    useConvert.setState({ step, progress });
  }
}

/**
 * ⛔ **Whether the ENGINE has said it is converting yet.**
 *
 * ⚠ Module-local, because it is about this window's view of one conversion and
 * nothing renders it. See [[absorb]] for what it is for.
 */
let armed = false;

/**
 * ⚠ **Puts the module back to how it starts.**
 *
 * ⛔ **`armed` is module state and a test that does not clear it is a test
 * carrying the previous one's conversion.** That is not hypothetical: the gate
 * for the opening flicker passed alone and failed in the file, because the test
 * before it had left the engine armed. ▶ The same reset `state/drop.ts` and
 * `state/seam.ts` both expose, for the same reason.
 */
export function resetConvertForTest(): void {
  armed = false;
  useConvert.setState({ step: null, progress: 0, result: null, error: null });
}

/** ⛔ **Connects this window's bar to the engine.** Returns a disconnect. */
export function watchConverting(): () => void {
  return onSnapshot(absorb);
}

/** ⚠ The producer has read the answer. */
export function dismiss(): void {
  useConvert.setState({ result: null, error: null });
}

/**
 * ⛔⛔ **AN AUDIO CLIP BECOMES A MIDI CLIP BESIDE IT.**
 *
 * `onto` is a MIDI track to put it on, or `undefined` for **a new track of its
 * own** — which arrives inside the same gesture, so the whole conversion is one
 * press of undo. See `wavelyne_project::convert::Beside`.
 */
export async function clipToMidi(clip: string, onto?: string): Promise<void> {
  await run('clip_to_midi', 'reading', { clip, onto: onto ?? null });
}

/**
 * ⛔⛔ **A MIDI CLIP BECOMES AN AUDIO CLIP BESIDE IT**, through whatever is in
 * the track's instrument slot and the audio effects after it.
 */
export async function clipToAudio(clip: string, onto?: string): Promise<void> {
  await run('clip_to_audio', 'rendering', { clip, onto: onto ?? null });
}

/**
 * ⛔⛔ **EVERY SELECTED MIDI CLIP BECOMES AUDIO, IN ONE PRESS** — OWNER-D3.
 *
 * ▶ **Owner, 2026-09-16:** *"can i have a button or something to automatically
 * change all midi clips that are selected into audio files all at once and only
 * change them back to their original midi clips with 'Undo'"*.
 *
 * ⛔ **This REPLACES the notes; `clipToAudio` puts the audio beside them.** ▶
 * The words were *"change them INTO audio files"*, and *"only change them back
 * with Undo"* says the MIDI is meant to be gone until then. ⚠ Two verbs, and the
 * right-click *Convert* keeps the older, gentler one.
 *
 * ⛔ **One operation for the whole selection**, so one press of undo brings
 * every original back — see `clips_to_audio`.
 */
export async function bounceToAudio(clips: readonly string[]): Promise<void> {
  await run('clips_to_audio', 'rendering', { clips: [...clips] });
}

/**
 * ⛔⛔ **THE SHARED HALF OF ALL THREE DIRECTIONS.**
 *
 * ⚠ **It takes the arguments as an object rather than a `clip` and an `onto`.**
 * ▶ `bounceToAudio` began as a copy of this function, and the two had **already
 * drifted** before either shipped: one cleared `result` on a refusal and the
 * other did not. The arm/disarm protocol below has its own long note about a
 * real flicker defect, and a protocol worth that note is worth having once.
 */
async function run(command: string, opens: Step, args: Record<string, unknown>): Promise<void> {
  // ⚠ **The press is acknowledged by the page; the figure is the engine's.**
  // Build Philosophy § 5 — a readout that predicts is wrong every time the work
  // is slower than the guess, and this one never claims a percentage it was not
  // told.
  // ⚠ **Disarmed with it.** The next `NONE` frame is the one that predates
  // the engine's first write, not the end of this conversion — see [[absorb]].
  armed = false;
  useConvert.setState({ step: opens, progress: 0, result: null, error: null });

  const { value, error } = await callBackendResult<Converted>(command, args);

  // ⚠ The command has answered, so whatever the snapshot says next is about
  // a conversion that is over.
  armed = true;

  if (value === undefined) {
    // ⚠ **`error` may be undefined outside Tauri**, where there is no backend
    // at all. The bar goes away either way; a bar left running because a
    // refusal arrived without text is the worst of both.
    // ⚠ `result: null` as well, so a refusal cannot leave the PREVIOUS
    // conversion's answer on screen beside the new failure.
    useConvert.setState({ step: null, progress: 0, error: error ?? null, result: null });
    return;
  }

  // ⛔ **The seam is absorbed here**, so one round trip lights Undo, marks the
  // project unsaved and redraws the arrangement — the defect Phase Gate 4 found
  // fourteen times was a command that changed the project and told nobody.
  //
  // ⛔⛔ **And the clip window, which is a separate read.** The seam brought the
  // new track's header, but not the clip on it, so the conversion's result sat
  // undrawn until something else refetched (found in the release window over
  // CDP, 2026-10-28). ⛔ **And the open editors follow** (`/code-review`, the
  // same day): a bounce REPLACES the clips it rendered, and an open roll went on
  // drawing one the project no longer had. `projectChanged` is all three, the
  // way `edit()` does it.
  await projectChanged(value.seam);
  useConvert.setState({ step: null, progress: 0, result: value, error: null });
}
