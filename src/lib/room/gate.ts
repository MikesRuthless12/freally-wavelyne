/**
 * ⛔⛔ **THE NOISE GATE** — TASK-109, FR-C06, and the one thing the webview does
 * not give.
 *
 * ▶ `getUserMedia`'s `noiseSuppression` **attenuates** a fan. It does not
 * **silence** it below a threshold, and it cannot: it is trained to preserve
 * speech through noise, which is the opposite job. ⚠ A producer in a room with
 * an air conditioner wants their channel to go *quiet* between sentences, and
 * that is a gate.
 *
 * # ⛔⛔ WHY THE DECISION IS PURE AND HYSTERETIC
 *
 * ▶ [`gateDecision`] takes numbers and returns a boolean. It touches no
 * `AudioContext`, so the rule can be driven in jsdom with a negative control
 * instead of only being heard.
 *
 * ⛔ **Two thresholds, not one.** A single threshold makes a voice sitting
 * exactly at it **chatter** — open, closed, open, closed, several times a
 * second, which is far more distracting than the noise it removes. ⚠ The gate
 * opens at the higher level and closes at the lower one, so a signal in between
 * keeps whatever state it already had.
 *
 * # ⚠ OFF BY DEFAULT, AND THAT IS A RECORDED UNCERTAINTY
 *
 * ⛔ **Whether inserting a WebAudio graph between the microphone and the sender
 * defeats the engine's echo canceller is UNPROVEN.** The canceller is wired to
 * the capture path; a processed track is a different track. ▶ It may be fine, it
 * may cost the AEC entirely, and **this can only be answered by listening** —
 * see `Live-To-Do.md`. So the gate ships off, a producer turns it on knowingly,
 * and nothing about echo cancellation is claimed while it is on.
 */

/** ⛔ Where the gate opens, in dBFS. Above this, a voice is a voice. */
export const OPEN_DB = -45;

/**
 * ⛔ Where it closes. ⚠ **Below [`OPEN_DB`], and the distance is the hysteresis.**
 * Six decibels is about the difference between a spoken word's tail and a room's
 * own noise floor.
 */
export const CLOSE_DB = -51;

/** ⚠ Seconds. Fast enough not to clip a word's start. */
export const ATTACK_SECONDS = 0.01;

/** ⚠ Slower, so a gap between words does not sound like a dropout. */
export const RELEASE_SECONDS = 0.25;

/**
 * ⛔ **The analysis window, matched to the tick below.**
 *
 * ⚠ 512 samples at 48 kHz is **10.7 ms**, which is one tick's worth. ▶ The first
 * draft used 1024 — a 21 ms window polled every 10 ms, so **half of every frame
 * was samples already measured on the previous tick**, and the loop was twice
 * the length for no extra information.
 */
const METER_FFT = 512;

/**
 * ⚠ **10 ms, because that is [`ATTACK_SECONDS`].** A decision slower than the
 * attack would clip the start of a word; one faster measures the same samples
 * twice.
 */
const TICK_MS = 10;

/**
 * ⛔⛔ **SHOULD THE GATE BE OPEN?** — pure, and the whole rule.
 *
 * ⚠ **`isOpen` is an input, not state held here.** The decision depends on where
 * it already is: that is what hysteresis means, and a function that read its own
 * previous answer from a module variable could not be tested at a boundary.
 *
 * ⛔ `openDb` **must** be above `closeDb`. Passing them the other way round
 * describes a gate that is open and closed at once; it is refused rather than
 * quietly reinterpreted.
 */
export function gateDecision(
  rmsDb: number,
  isOpen: boolean,
  openDb: number = OPEN_DB,
  closeDb: number = CLOSE_DB,
): boolean {
  if (!(openDb > closeDb)) {
    // ⚠ Not a throw: this runs per analysis frame, and a bad constant must not
    // take the room down. Falling back to "open" keeps a voice audible, which is
    // the safe direction — a silenced producer cannot tell anybody they are
    // silenced.
    return true;
  }
  if (isOpen) return rmsDb > closeDb;
  return rmsDb > openDb;
}

/** ⛔ Root-mean-square of a frame, in dBFS. ⚠ Silence is `-Infinity`, not `NaN`. */
export function rmsDb(frame: Float32Array): number {
  if (frame.length === 0) return Number.NEGATIVE_INFINITY;
  let sum = 0;
  // ⚠ Indexed rather than `for…of`: this runs 100 times a second on the thread
  // that draws the arrangement, and the iterator protocol is measurably more
  // work per sample for no gain on a `Float32Array`.
  for (let i = 0; i < frame.length; i += 1) {
    const sample = frame[i] as number;
    sum += sample * sample;
  }
  const rms = Math.sqrt(sum / frame.length);
  // ⚠ `20 * log10(0)` is `-Infinity`, which is the honest answer for digital
  // silence and compares correctly against every threshold.
  return rms === 0 ? Number.NEGATIVE_INFINITY : 20 * Math.log10(rms);
}

/**
 * ⛔⛔ **A LEVEL, MEASURED WITHOUT BEING IN THE WAY.**
 *
 * ⚠ **This is the shape the microphone meter uses when the gate is OFF**, which
 * is the default. ▶ It is critical that it is a **tap** rather than a stage:
 * whether putting a WebAudio graph between the microphone and the sender defeats
 * the engine's echo canceller is **unproven**, so a meter that sat in the send
 * path would make that unanswered question apply to every producer instead of
 * only the ones who turned gating on.
 */
export interface MicMeter {
  /** ⚠ dBFS. `-Infinity` for digital silence, never `NaN`. */
  readonly level: () => number;
  /** Tears the graph down. ⚠ Does **not** stop the microphone track it was given. */
  readonly stop: () => void;
}

/** What [`attachGate`] hands back — a meter that is also a send path. */
export interface GatedMic extends MicMeter {
  /** ⛔ The track to `replaceTrack` onto the voice transceiver. */
  readonly track: MediaStreamTrack;
  /** ⛔ Whether the gate is open right now. Drawn beside the meter. */
  readonly open: () => boolean;
}

/**
 * ⛔ **Measure the microphone WITHOUT touching what is sent.**
 *
 * ⚠ `source.connect(analyser)` and **nothing after it** — an `AnalyserNode` with
 * no onward connection still receives, so this observes the signal without
 * becoming part of it. ▶ The track on the wire remains the one `getUserMedia`
 * handed over, untouched, which is what keeps the engine's own echo canceller
 * the only thing in the path.
 *
 * ⚠ **Measured when asked, not on a timer.** Nothing here decides anything —
 * there is no gate to open — and the one reader polls on an animation frame. A
 * 100 Hz timer measured every window whether or not anything drew it, for as long
 * as the microphone was open.
 */
export function attachMeter(context: AudioContext, microphone: MediaStream): MicMeter {
  const source = context.createMediaStreamSource(microphone);
  const analyser = context.createAnalyser();
  analyser.fftSize = METER_FFT;
  source.connect(analyser);

  const frame = new Float32Array(analyser.fftSize);

  return {
    level: () => {
      analyser.getFloatTimeDomainData(frame);
      return rmsDb(frame);
    },
    stop: () => {
      source.disconnect();
      analyser.disconnect();
    },
  };
}

/**
 * ⛔ **Builds the graph and returns the gated track.**
 *
 * `source → analyser → gain → destination`, and the destination's track is what
 * goes on the wire.
 *
 * ⚠ **The smoothing is scheduled on the AudioContext's own clock** through
 * `setTargetAtTime`, so it is sample-accurate even though the decision is polled
 * on a timer. ▶ Ramping the gain from JavaScript per frame would put audible
 * steps in a producer's voice at whatever rate the event loop happened to run.
 *
 * ⛔ **Push-to-talk closes this too**, through [`GatedMic`]'s caller: the two are
 * one gain node rather than two, because two gains in series is two places for a
 * voice to be silenced and only one of them ever gets debugged.
 */
export function attachGate(
  context: AudioContext,
  microphone: MediaStream,
  options: { openDb?: number; closeDb?: number } = {},
): GatedMic {
  const source = context.createMediaStreamSource(microphone);
  const analyser = context.createAnalyser();
  analyser.fftSize = METER_FFT;
  const gain = context.createGain();
  // ⛔⛔ **SHUT AT CONSTRUCTION.** ▶ `createGain()` defaults to 1, and `decide`
  // only schedules a ramp when the decision CHANGES — so on a quiet input the
  // branch never ran and the gate reported itself closed while passing an air
  // conditioner to every peer at full level. ⚠ It only began attenuating after
  // the producer spoke once and stopped.
  gain.gain.value = 0;
  const destination = context.createMediaStreamDestination();

  source.connect(analyser);
  analyser.connect(gain);
  gain.connect(destination);

  const frame = new Float32Array(analyser.fftSize);
  let open = false;
  let level = Number.NEGATIVE_INFINITY;

  const decide = () => {
    analyser.getFloatTimeDomainData(frame);
    level = rmsDb(frame);
    const next = gateDecision(level, open, options.openDb ?? OPEN_DB, options.closeDb ?? CLOSE_DB);
    if (next !== open) {
      open = next;
      gain.gain.setTargetAtTime(
        open ? 1 : 0,
        context.currentTime,
        open ? ATTACK_SECONDS : RELEASE_SECONDS,
      );
    }
  };

  // ⚠ A timer rather than a `ScriptProcessorNode` (deprecated) or an
  // `AudioWorklet` (a second file to ship and load): the decision only has to be
  // as fast as the attack, and 10 ms is faster than a syllable.
  const ticking = setInterval(decide, TICK_MS);

  return {
    track: destination.stream.getAudioTracks()[0] as MediaStreamTrack,
    level: () => level,
    open: () => open,
    stop: () => {
      clearInterval(ticking);
      source.disconnect();
      analyser.disconnect();
      gain.disconnect();
      // ⚠ **The destination's own track too.** `releaseMic` closes the context
      // and it dies with it, but `setNoiseGate(false)` rebuilds the graph with
      // the context still open — and the orphaned track would leak.
      for (const track of destination.stream.getTracks()) track.stop();
    },
  };
}
