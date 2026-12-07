/**
 * ⛔⛔ **READ ALOUD** — Phase M5, TASK-404 (Handscore's PRD FR-101–102; its owner instructions 38,
 * 39, 74, 107): a lesson's text spoken by the computer's own voices, each word lit as it is
 * spoken — only while it is reading. A switch, off until the learner turns it on, remembered.
 *
 * ▶ Carried from Freally Handscore's `src/lessons/readAloud.ts` at `7949472`. Its arithmetic is
 * unchanged; what changed is marked where it is.
 *
 * **The voices** — ⛔ charter rule 2, *no AI/ML model*: **no voice model ships**. The web view's
 * own `speechSynthesis` speaks — Windows' SAPI and OneCore voices in WebView2, macOS's system
 * voices in WKWebView. On Linux, where WebKitGTK has none, the bridge is asked to run the user's
 * own `spd-say` or `espeak-ng` (`tts_speak`, Handscore's `plugin/src/speech.rs`: never bundled,
 * they are GPL). ⛔ **And where neither speaks**, the reading ends at once and says so
 * ([`Reading.onNoVoice`]): the reader bar tells the learner no voice is installed rather than
 * lighting words in silence as if it were reading.
 *
 * **The highlight**: where the engine sends word boundaries (Windows), the lit word is the one it
 * says; elsewhere a timer at the pace's characters per second moves it, so it still keeps step.
 */

import { invoke } from '../score/lib/ipc';
import { cancelFrame, requestFrame } from '../lib/frameClock';

/** At a rate of 1.0 a voice says about this many characters a second. */
export const BASELINE_CPS = 14;
export const PACE_MIN = 0.5;
export const PACE_MAX = 2;
/** ⛔ The language the lesson text is written in, and read in when no voice is chosen. */
const LESSON_LANG = 'en';

/** The pace the learner set, held to its range. */
export function clampPace(pace: number): number {
  return Math.min(PACE_MAX, Math.max(PACE_MIN, Number.isFinite(pace) ? pace : 1));
}

/** The words of a text: [start, end) character ranges, for the highlight. */
export function words(text: string): [number, number][] {
  const out: [number, number][] = [];
  const re = /\S+/g;
  for (let m = re.exec(text); m; m = re.exec(text)) out.push([m.index, m.index + m[0].length]);
  return out;
}

/** The word holding character `at` (or the last one before it). */
export function wordAt(text: string, at: number): [number, number] | null {
  const all = words(text);
  let found: [number, number] | null = null;
  for (const w of all) {
    if (w[0] <= at) found = w;
    else break;
  }
  return found;
}

/** Whether this web view has speech synthesis at all (WebKitGTK has none). */
function synthesis(): SpeechSynthesis | null {
  if (typeof window === 'undefined') return null;
  return (window as { speechSynthesis?: SpeechSynthesis | undefined }).speechSynthesis ?? null;
}

/** The installed voices, once they have loaded (an empty list: none in this web view). */
export function voices(): Promise<SpeechSynthesisVoice[]> {
  const speech = synthesis();
  if (speech === null) return Promise.resolve([]);
  const now = speech.getVoices();
  if (now.length) return Promise.resolve(now);
  return new Promise((resolve) => {
    let done = false;
    const finish = () => {
      if (done) return;
      done = true;
      speech.onvoiceschanged = null;
      resolve(speech.getVoices());
    };
    speech.onvoiceschanged = finish;
    window.setTimeout(finish, 500);
  });
}

export interface Reading {
  /** Where to start (a character offset; Continue's word). */
  from: number;
  pace: number;
  voice: string | null;
  /** The character offset of the word being spoken. */
  onWord: (at: number) => void;
  onEnd: () => void;
  /**
   * ⛔ **Wavelyne's**: no voice anywhere — none in the web view, and the bridge's speech refused
   * (no `spd-say` or `espeak-ng` on Linux). Called before `onEnd`.
   */
  onNoVoice?: () => void;
}

interface Session {
  raf: number;
  timer: number;
  /** Linux: when the user's engine should have finished (it sends no end event). */
  endTimer: number;
  boundary: boolean;
  native: boolean;
  /** The word lit last (the timer tells only a new one). */
  at: number;
}

let current: Session | null = null;

function teardown(): void {
  if (!current) return;
  if (current.raf) cancelFrame(current.raf);
  if (current.timer) window.clearTimeout(current.timer);
  if (current.endTimer) window.clearTimeout(current.endTimer);
  if (current.native) void invoke('tts_stop').catch(() => {});
  current = null;
}

/** Stop reading; nothing stays lit. */
export function stop(): void {
  synthesis()?.cancel();
  teardown();
}

/** Read `text` from `reading.from`. */
export async function read(text: string, reading: Reading): Promise<void> {
  stop();
  const from = Math.max(0, Math.min(text.length, reading.from));
  const rest = text.slice(from);
  if (!rest.trim()) {
    reading.onEnd();
    return;
  }
  const pace = clampPace(reading.pace);
  const session: Session = {
    raf: 0,
    timer: 0,
    endTimer: 0,
    boundary: false,
    native: false,
    at: from,
  };
  current = session;
  const list = await voices();
  if (current !== session) return;
  const say = (at: number) => {
    session.at = at;
    reading.onWord(at);
  };
  const finish = () => {
    if (current !== session) return;
    teardown();
    reading.onEnd();
  };
  // The pace timer: the whole remaining text at `pace` × the baseline, a word at a time.
  const spans = words(text);
  const timed = (delay: number) => {
    session.timer = window.setTimeout(() => {
      const t0 = performance.now();
      const tick = () => {
        if (current !== session || session.boundary) return;
        const off = from + BASELINE_CPS * pace * ((performance.now() - t0) / 1000);
        const at = Math.min(text.length - 1, Math.floor(off));
        let start = at;
        for (const w of spans) {
          if (w[0] > at) break;
          start = w[0];
        }
        if (start !== session.at) say(start);
        if (off < text.length) session.raf = requestFrame(tick);
      };
      session.raf = requestFrame(tick);
    }, delay);
  };
  const speech = synthesis();
  if (list.length && speech !== null) {
    const u = new SpeechSynthesisUtterance(rest);
    u.rate = pace;
    const voice = list.find((v) => v.voiceURI === reading.voice) ?? null;
    if (voice) {
      u.voice = voice;
      u.lang = voice.lang;
    } else {
      // ⛔ 425.2 (BR10): no voice chosen is an English one, never the system's own — a German
      // system's default voice read the English lesson text in German. The lesson text is
      // English until the merged beta (owner, 2026-11-04).
      u.lang = LESSON_LANG;
    }
    const started = performance.now();
    u.onboundary = (e) => {
      if (current !== session) return;
      session.boundary = true;
      if (session.raf) cancelFrame(session.raf);
      const at = from + e.charIndex;
      rate.learn(at - from, (performance.now() - started) / 1000, pace);
      say(at);
    };
    u.onend = finish;
    u.onerror = finish;
    // Boundaries, where the engine sends them, take over from the timer.
    timed(400);
    speech.speak(u);
    return;
  }
  // Linux: the user's own speech engine through the bridge; no boundaries, no end event.
  session.native = true;
  try {
    await invoke('tts_speak', { text: rest, rate: pace });
  } catch {
    // ⛔ No voice anywhere: said, not read in silence.
    session.native = false;
    if (current === session) reading.onNoVoice?.();
    finish();
    return;
  }
  if (current !== session) return;
  timed(0);
  session.endTimer = window.setTimeout(finish, (rest.length / (BASELINE_CPS * pace)) * 1000 + 300);
}

/**
 * The voice's own pace, learned from its word boundaries as it reads (characters a second at a
 * rate of 1.0), so the reading clock's estimate sharpens. Until a voice has said enough to judge,
 * the baseline.
 */
export class VoiceRate {
  private chars = 0;
  private seconds = 0;

  /** `chars` said in `seconds` at `pace`. */
  learn(chars: number, seconds: number, pace: number): void {
    if (chars <= 0 || seconds <= 0.25) return;
    // The latest reading's whole run so far: replace, never add, its own earlier samples.
    this.chars = chars;
    this.seconds = seconds * pace;
  }

  /** Characters a second at a rate of 1.0. */
  get cps(): number {
    return this.chars >= 40 ? this.chars / this.seconds : BASELINE_CPS;
  }
}

/** The one voice rate the clock reads. */
export const rate = new VoiceRate();

/**
 * The reading clock (Handscore's owner instruction 42): the reading time gone and the time left
 * for this text at the current pace, in seconds — the characters read and the characters to come
 * over the voice's rate × the pace. Both move the moment the pace does.
 */
export function readingClock(
  text: string,
  at: number,
  pace: number,
  cps = rate.cps,
): { gone: number; left: number } {
  const speed = cps * clampPace(pace);
  const read = Math.max(0, Math.min(text.length, at));
  return { gone: read / speed, left: (text.length - read) / speed };
}

/** A held ⏪ or ⏩'s speeds, × the pace: 2× for its first second, 4× for its next, then 8×. */
const SCRUB: readonly (readonly [ms: number, times: number])[] = [
  [1000, 2],
  [1000, 4],
  [Infinity, 8],
];

/** How fast a held ⏪ or ⏩ runs the highlight after `heldMs`, × the pace. */
export function scrubSpeed(heldMs: number): number {
  let left = heldMs;
  for (const [ms, times] of SCRUB) {
    if (left < ms) return times;
    left -= ms;
  }
  return 8;
}

/** A press shorter than this is a click (a sentence's jump), not a hold. */
export const CLICK_MS = 250;

/**
 * Where a held ⏪ (`dir` −1) or ⏩ (+1) has run the highlight after `heldMs`, from `from`: the
 * characters the voice would say at `scrubSpeed` × the pace, added up over the hold. Kept inside
 * the text.
 */
export function scrubTo(
  text: string,
  from: number,
  dir: -1 | 1,
  heldMs: number,
  pace: number,
  cps = rate.cps,
): number {
  const perMs = (cps * clampPace(pace)) / 1000;
  let chars = 0;
  let left = heldMs;
  for (const [ms, times] of SCRUB) {
    const part = Math.min(left, ms);
    chars += perMs * part * times;
    left -= part;
  }
  return Math.max(0, Math.min(text.length, Math.round(from + dir * chars)));
}

/** The sentences' starts: the text's start, and each character after a full stop, ? or ! and space. */
export function sentenceStarts(text: string): number[] {
  const out = [0];
  const re = /[.!?…]["'”’)]*\s+(?=\S)/g;
  for (let m = re.exec(text); m; m = re.exec(text)) out.push(m.index + m[0].length);
  return out;
}

/**
 * A click on ⏩ goes to the next sentence's start; on ⏪ to this sentence's start, or the one
 * before when already at (or just past) it — as a music player's back button does.
 */
export function sentenceJump(text: string, at: number, dir: -1 | 1): number {
  const starts = sentenceStarts(text);
  if (dir > 0) return starts.find((s) => s > at) ?? text.length;
  const here = [...starts].reverse().find((s) => s <= at) ?? 0;
  if (at - here > 2) return here;
  return [...starts].reverse().find((s) => s < here) ?? 0;
}
