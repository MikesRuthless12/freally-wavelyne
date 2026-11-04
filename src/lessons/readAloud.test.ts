/**
 * ⛔ Read Aloud's arithmetic and its voices (TASK-404) — the first six carried from Freally
 * Handscore's `src/lessons/readAloud.test.ts` at `7949472`, unchanged; then Wavelyne's: the web
 * view's voice speaks the rest of the text, Linux's falls to the bridge's speech, and with neither
 * the reading ends and says no voice is installed.
 */

import { afterEach, describe, expect, it, vi } from 'vitest';

import {
  BASELINE_CPS,
  VoiceRate,
  clampPace,
  read,
  readingClock,
  scrubSpeed,
  scrubTo,
  sentenceJump,
  sentenceStarts,
  stop,
  wordAt,
} from './readAloud';
import type * as IpcModule from '../score/lib/ipc';

vi.mock('../score/lib/ipc', async (actual) => ({
  ...(await actual<typeof IpcModule>()),
  invoke: vi.fn(),
}));
const { invoke, BridgeRefusal } = await import('../score/lib/ipc');

const TEXT = 'Sit tall. Let your hands rest on your lap! Now find the two black keys? Good.';

describe('Read Aloud (TASK-404)', () => {
  it('holds the pace from half speed to double', () => {
    expect(clampPace(0.1)).toBe(0.5);
    expect(clampPace(3)).toBe(2);
    expect(clampPace(Number.NaN)).toBe(1);
    expect(clampPace(1.25)).toBe(1.25);
  });

  it('lights the word that holds a character', () => {
    expect(wordAt(TEXT, 0)).toEqual([0, 3]);
    expect(wordAt(TEXT, 5)).toEqual([4, 9]);
    // Between words: the one before.
    expect(wordAt(TEXT, 9)).toEqual([4, 9]);
  });

  it('times the reading gone and left at the pace, and both move when the pace does', () => {
    const text = 'x'.repeat(140);
    expect(readingClock(text, 0, 1, 14)).toEqual({ gone: 0, left: 10 });
    expect(readingClock(text, 70, 1, 14)).toEqual({ gone: 5, left: 5 });
    // Twice the pace: half the time left.
    expect(readingClock(text, 70, 2, 14)).toEqual({ gone: 2.5, left: 2.5 });
    expect(readingClock(text, 500, 1, 14)).toEqual({ gone: 10, left: 0 });
  });

  it('learns the voice’s own rate from its word boundaries', () => {
    const rate = new VoiceRate();
    expect(rate.cps).toBe(BASELINE_CPS);
    // Too little said to judge.
    rate.learn(20, 1, 1);
    expect(rate.cps).toBe(BASELINE_CPS);
    // 180 characters in 10 s at 1.5×: 12 a second at 1.0.
    rate.learn(180, 10, 1.5);
    expect(rate.cps).toBeCloseTo(12);
  });

  it('runs a held ⏩ at 2×, then 4×, then 8× the pace', () => {
    expect(scrubSpeed(0)).toBe(2);
    expect(scrubSpeed(999)).toBe(2);
    expect(scrubSpeed(1500)).toBe(4);
    expect(scrubSpeed(5000)).toBe(8);
    const text = 'x'.repeat(1000);
    // 14 cps × 2 for a second = 28 characters.
    expect(scrubTo(text, 0, 1, 1000, 1, 14)).toBe(28);
    // Then 4× for a second: 56 more.
    expect(scrubTo(text, 0, 1, 2000, 1, 14)).toBe(84);
    // Then 8×: 112 a second.
    expect(scrubTo(text, 0, 1, 3000, 1, 14)).toBe(196);
    // ⏪ runs back, and stops at the start.
    expect(scrubTo(text, 100, -1, 1000, 1, 14)).toBe(72);
    expect(scrubTo(text, 10, -1, 3000, 1, 14)).toBe(0);
    // At half the pace, half as far.
    expect(scrubTo(text, 0, 1, 1000, 0.5, 14)).toBe(14);
  });

  it('jumps a sentence on a click', () => {
    expect(sentenceStarts(TEXT)).toEqual([0, 10, 43, 72]);
    expect(sentenceJump(TEXT, 0, 1)).toBe(10);
    expect(sentenceJump(TEXT, 12, 1)).toBe(43);
    expect(sentenceJump(TEXT, 75, 1)).toBe(TEXT.length);
    // Back: to this sentence's start, or the one before when already there.
    expect(sentenceJump(TEXT, 50, -1)).toBe(43);
    expect(sentenceJump(TEXT, 43, -1)).toBe(10);
    expect(sentenceJump(TEXT, 3, -1)).toBe(0);
  });
});

/** A stand-in for the web view's `speechSynthesis`, with `voices` installed. */
function installSpeech(voices: { voiceURI: string; name: string; lang: string }[]) {
  const spoken: { text: string; rate: number; voice: unknown; lang: string }[] = [];
  const speech = {
    getVoices: () => voices,
    onvoiceschanged: null,
    speak: vi.fn((u: { text: string; rate: number; voice: unknown; lang: string }) => {
      spoken.push({ text: u.text, rate: u.rate, voice: u.voice, lang: u.lang });
    }),
    cancel: vi.fn(),
  };
  class Utterance {
    text: string;
    rate = 1;
    voice: unknown = null;
    lang = '';
    onboundary: unknown = null;
    onend: unknown = null;
    onerror: unknown = null;
    constructor(text: string) {
      this.text = text;
    }
  }
  vi.stubGlobal('speechSynthesis', speech);
  vi.stubGlobal('SpeechSynthesisUtterance', Utterance);
  return { speech, spoken };
}

describe('⛔ the voices: the computer’s own, never a model shipped (TASK-404)', () => {
  afterEach(() => {
    stop();
    vi.unstubAllGlobals();
    vi.mocked(invoke).mockReset();
  });

  it('speaks the rest of the text from the word, at the pace, in the voice chosen', async () => {
    const { spoken } = installSpeech([
      { voiceURI: 'en-1', name: 'Alice', lang: 'en-GB' },
      { voiceURI: 'en-2', name: 'Bob', lang: 'en-US' },
    ]);
    await read(TEXT, {
      from: 10,
      pace: 1.5,
      voice: 'en-2',
      onWord: () => {},
      onEnd: () => {},
    });
    expect(spoken).toHaveLength(1);
    expect(spoken[0]?.text).toBe(TEXT.slice(10));
    expect(spoken[0]?.rate).toBe(1.5);
    expect((spoken[0]?.voice as { name: string } | null)?.name).toBe('Bob');
    // ⚠ A voice chosen speaks in its own language.
    expect(spoken[0]?.lang).toBe('en-US');
    // ⛔ The web view spoke: the bridge was never asked.
    expect(invoke).not.toHaveBeenCalledWith('tts_speak', expect.anything());
  });

  it('⛔ with no voice chosen, reads the lesson in English — never in the system’s own language', async () => {
    // ▶ 425.2 (BR10): the utterance named no language, so on a German or a Japanese system the
    // default voice read the English lesson text in its own accent and rules. The lesson text is
    // English (owner, 2026-11-04): the engine is asked for an English voice.
    const { spoken } = installSpeech([
      { voiceURI: 'de-1', name: 'Hedda', lang: 'de-DE' },
      { voiceURI: 'en-1', name: 'Alice', lang: 'en-GB' },
    ]);
    await read(TEXT, { from: 0, pace: 1, voice: null, onWord: () => {}, onEnd: () => {} });
    expect(spoken).toHaveLength(1);
    expect(spoken[0]?.voice).toBeNull();
    expect(spoken[0]?.lang).toBe('en');
    stop();
    // ⚠ A voice kept that this machine no longer has is no voice chosen.
    await read(TEXT, { from: 0, pace: 1, voice: 'gone', onWord: () => {}, onEnd: () => {} });
    expect(spoken[1]?.lang).toBe('en');
  });

  it('asks the bridge’s speech where the web view has no voice (Linux)', async () => {
    vi.stubGlobal('speechSynthesis', undefined);
    vi.mocked(invoke).mockResolvedValue(null);
    const noVoice = vi.fn();
    await read(TEXT, {
      from: 0,
      pace: 1,
      voice: null,
      onWord: () => {},
      onEnd: () => {},
      onNoVoice: noVoice,
    });
    expect(invoke).toHaveBeenCalledWith('tts_speak', { text: TEXT, rate: 1 });
    expect(noVoice).not.toHaveBeenCalled();
  });

  it('⛔ with no voice anywhere, ends at once and says so — never lights words in silence', async () => {
    vi.stubGlobal('speechSynthesis', undefined);
    vi.mocked(invoke).mockRejectedValue(new BridgeRefusal({ key: 'bridge.unavailable' }));
    const order: string[] = [];
    await read(TEXT, {
      from: 0,
      pace: 1,
      voice: null,
      onWord: () => order.push('word'),
      onEnd: () => order.push('end'),
      onNoVoice: () => order.push('no voice'),
    });
    expect(order).toEqual(['no voice', 'end']);
  });
});
