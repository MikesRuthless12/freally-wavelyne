/**
 * ⛔⛔ **VOICE — THE HALF THAT NEEDS NO BROWSER** — TASK-109, FR-C06.
 *
 * ▶ `prd.md` § 2.5: ~32 kbps mono at 48 kHz, which is transparent for speech.
 * ⛔ **Voice is never the thing the app disables to save bandwidth**, and the
 * interface must not imply it should be.
 *
 * # ⚠ WHY THIS FILE EXISTS SEPARATELY FROM THE COMPONENT
 *
 * Everything here is a **pure function over data** — constraints, an SDP
 * rewrite, an error mapping, an arithmetic budget. ▶ That means it can be driven
 * in jsdom, with negative controls, instead of only through a browser nobody's
 * CI has. ⚠ The parts that genuinely need a `MediaStream` live in the component
 * and in `state/room.ts`, where the one `track` listener already is.
 *
 * # ⛔⛔ WHAT THE WEBVIEW GIVES, AND THE ONE THING IT DOES NOT
 *
 * ▶ Owner's decision, 2026-09-09: the media rides the webview's own WebRTC
 * stack. ✅ That hands over echo cancellation, noise suppression and automatic
 * gain control for free, through `getUserMedia` constraints — the `aec3` crate
 * is **not** being added and the long entry arguing for it in the roadmap
 * survives as a record of reasoning, not as an instruction.
 *
 * ⛔⛔ **AND IT COSTS THE EVIDENCE.** The canceller is inside the webview where
 * no Rust test can reach it, so **echo cancellation ships with no automated gate
 * at all**. ⚠ What *is* gateable is that the constraints were **asked for and
 * granted** — [`grantedFrom`] reads `getSettings()`, which is what the engine
 * actually gave rather than what we requested. That is a real observable and a
 * smaller claim than the roadmap used to make, and saying so is the point.
 */

/**
 * ⛔ **THE BITRATE, AND IT IS A CEILING RATHER THAN A TARGET.**
 *
 * ⚠ 32 kbps mono Opus is transparent for speech — `prd.md` § 2.5. ▶ Four peers
 * in a mesh is three of these out and three in; see [`roomBudget`].
 */
export const VOICE_BITRATE = 32_000;

/** ⚠ Opus's own rate. 48 kHz is what the codec runs at natively. */
export const VOICE_SAMPLE_RATE = 48_000;

/**
 * ⛔⛔ **WHAT TO ASK `getUserMedia` FOR.**
 *
 * ⚠ **`echoCancellation`, `noiseSuppression` and `autoGainControl` are the whole
 * reason the `aec3` crate is not in this product.** Asking for them is asking
 * the webview to run the same WebRTC audio pipeline it already contains.
 *
 * ⛔ **`channelCount: 1` is not a preference.** Stereo doubles the bitrate to
 * carry a second channel of the same voice, and § 2.5's budget is written for
 * mono. ▶ It is requested here **and** pinned in the SDP by [`boundOpus`],
 * because a constraint is a request and the codec line is the contract.
 *
 * ⚠ `video: false` explicitly rather than omitted: an omitted key and `false`
 * are the same to the spec, but a reader of this file should not have to know
 * that to be sure the microphone button does not turn on a camera.
 */
export function voiceConstraints(deviceId?: string): MediaStreamConstraints {
  return {
    audio: {
      echoCancellation: true,
      noiseSuppression: true,
      autoGainControl: true,
      channelCount: 1,
      sampleRate: VOICE_SAMPLE_RATE,
      ...(deviceId === undefined ? {} : { deviceId: { exact: deviceId } }),
    },
    video: false,
  };
}

/**
 * ⛔⛔ **THE SDP REWRITE, AND IT IS THE ONLY REAL CODEC CEILING.**
 *
 * ⚠ **`setParameters().maxBitrate` is a bandwidth-estimator hint, NOT an Opus
 * encoder setting.** It tells the congestion controller what it may spend; it
 * does not tell the encoder what to produce. ▶ The only route to a genuine
 * ceiling is the `a=fmtp:` line for the Opus payload, which is a contract
 * written into the offer itself.
 *
 * ⛔ Both are used, and they are not redundant: the fmtp line bounds the
 * encoder, `applyCap` bounds the sender. Dropping either leaves a hole.
 *
 * ⚠ **Only the Opus payload's line is touched**, found by reading `a=rtpmap`
 * rather than by assuming payload 111. The number is negotiated and a build that
 * hard-coded it would silently rewrite somebody else's codec.
 *
 * ⚠ Every parameter, and why:
 *
 * | `maxaveragebitrate` | the ceiling itself |
 * | `stereo=0` / `sprop-stereo=0` | mono in both directions, matching the constraint |
 * | `usedtx=1` | discontinuous transmission — silence costs almost nothing, which is most of a session |
 * | `useinbandfec=1` | forward error correction, so one lost packet is not a dropout |
 */
export function boundOpus(sdp: string, bitrate: number = VOICE_BITRATE): string {
  const wanted = `maxaveragebitrate=${bitrate};stereo=0;sprop-stereo=0;usedtx=1;useinbandfec=1`;

  // ⛔ The payload number is negotiated. Read it, never assume it.
  const payloads = [...sdp.matchAll(/^a=rtpmap:(\d+)\s+opus\/\d+(?:\/\d+)?/gim)].map((m) => m[1]);
  if (payloads.length === 0) return sdp;

  const lines = sdp.split(/\r\n|\n/);
  const out: string[] = [];
  const written = new Set<string>();

  for (const line of lines) {
    const fmtp = /^a=fmtp:(\d+)\s+(.*)$/.exec(line);
    if (fmtp !== null && fmtp[1] !== undefined && payloads.includes(fmtp[1])) {
      // ⚠ **Merged, not replaced.** The engine puts real parameters on this line
      // — `minptime`, `sprop-maxcapturerate` — and throwing them away to write
      // ours would be a rewrite pretending to be an edit.
      const kept = (fmtp[2] ?? '')
        .split(';')
        .map((part) => part.trim())
        .filter(
          (part) =>
            part !== '' &&
            !/^(maxaveragebitrate|stereo|sprop-stereo|usedtx|useinbandfec)=/i.test(part),
        );
      out.push(`a=fmtp:${fmtp[1]} ${[...kept, wanted].join(';')}`);
      written.add(fmtp[1]);
      continue;
    }
    out.push(line);
  }

  // ⚠ **A payload with no `a=fmtp:` line at all gets one.** Some engines omit it
  // entirely, and a rewrite that only ever edits would silently do nothing there.
  const missing = payloads.filter((payload) => payload !== undefined && !written.has(payload));
  if (missing.length > 0) {
    const grown: string[] = [];
    for (const line of out) {
      grown.push(line);
      const rtpmap = /^a=rtpmap:(\d+)\s+opus\//i.exec(line);
      if (rtpmap?.[1] !== undefined && missing.includes(rtpmap[1])) {
        grown.push(`a=fmtp:${rtpmap[1]} ${wanted}`);
      }
    }
    // ⛔ SDP is CRLF by RFC 4566, and the input's own ending is preserved.
    return grown.join(sdp.includes('\r\n') ? '\r\n' : '\n');
  }

  return out.join(sdp.includes('\r\n') ? '\r\n' : '\n');
}

/** ⛔ What the engine ACTUALLY gave, as opposed to what was asked for. */
export interface VoiceGranted {
  readonly echoCancellation: boolean;
  readonly noiseSuppression: boolean;
  readonly autoGainControl: boolean;
  readonly channelCount: number | null;
  readonly sampleRate: number | null;
}

/**
 * ⛔⛔ **THE ONLY HONEST EVIDENCE THIS PRODUCT CAN OFFER ABOUT ECHO
 * CANCELLATION.**
 *
 * ▶ The canceller lives inside the webview. No Rust test and no Playwright
 * assertion can measure how much echo it removes — the roadmap's 34.5 / 7.5 /
 * 27.0 dB table is **Freally MIDI Master's recorded finding, not Wavelyne's
 * acceptance criterion**, and the `aec3` allocator requirement is **abandoned
 * rather than met**.
 *
 * ⚠ `getSettings()` reports what the engine applied. A track whose
 * `echoCancellation` comes back `false` is a track that will echo, and that is a
 * fact this product can both check and show — which is a smaller claim than
 * *"echo is cancelled"* and the largest true one available.
 */
export function grantedFrom(track: MediaStreamTrack): VoiceGranted {
  const settings = track.getSettings();
  return {
    echoCancellation: settings.echoCancellation === true,
    noiseSuppression: settings.noiseSuppression === true,
    autoGainControl: settings.autoGainControl === true,
    channelCount: settings.channelCount ?? null,
    sampleRate: settings.sampleRate ?? null,
  };
}

/**
 * ⛔ **Every way asking for a microphone can fail, named.**
 *
 * ⚠ **Named rather than folded into one message**, for the same reason
 * `diagnose.ts` names its nine causes: *"no spinner-forever state"*. Each of
 * these sends a producer somewhere different, and *"could not start voice"*
 * sends them nowhere.
 */
export type VoiceProblem =
  /** ⛔ The producer, or the OS, said no. ▶ Recoverable by asking again. */
  | 'refused'
  /** ⚠ No microphone on this machine at all. */
  | 'noDevice'
  /** ⛔ Something else holds it exclusively — a DAW, a call. */
  | 'inUse'
  /** ⚠ The constraints could not be met by any device present. */
  | 'unsupported'
  /**
   * ⛔⛔ **`navigator.mediaDevices` was not there.** ▶ Outside a secure context
   * — see `src/lib/room/media.ts`. On an installed macOS or Linux build this is
   * the packaging, not the machine, and it must not read as *"no microphone"*.
   */
  | 'unavailable'
  /** ⚠ Something the browser did not name. */
  | 'unknown';

/**
 * Maps a `getUserMedia` rejection onto a cause.
 *
 * ⚠ **By `DOMException.name`, never by message text.** Messages are localised
 * and engine-specific; the names are in the specification.
 */
export function problemFor(error: unknown): VoiceProblem {
  if (typeof error === 'object' && error !== null && 'name' in error) {
    switch ((error as { name: string }).name) {
      case 'NotAllowedError':
      case 'SecurityError':
        return 'refused';
      case 'NotFoundError':
      case 'OverconstrainedError':
        // ⚠ `OverconstrainedError` with no device present is the same story to a
        // producer: nothing here can do it.
        return 'noDevice';
      case 'NotReadableError':
      case 'AbortError':
        return 'inUse';
      case 'TypeError':
        // ▶ What `getUserMedia` on an `undefined` `mediaDevices` throws.
        return 'unavailable';
      default:
        return 'unknown';
    }
  }
  return 'unknown';
}

/**
 * ⛔ **WHAT A ROOM COSTS, AS ARITHMETIC RATHER THAN A CLAIM** — `prd.md` § 2.5.
 *
 * ▶ A full mesh with `peers` **other** people means sending one stream to each
 * and receiving one from each. ⚠ **One number, in bits per second, and it is
 * BOTH directions** — up and down are equal by construction here, so returning
 * them as a pair was two names for one value.
 *
 * ▶ Computed rather than a table entry somebody has to remember to update: this
 * project's *"a declared number is not a measurement"* rule applied to a figure
 * that really is arithmetic.
 */
export function roomBudget(peers: number, bitrate: number = VOICE_BITRATE): number {
  const others = Math.max(0, Math.trunc(peers));
  return others * bitrate;
}
