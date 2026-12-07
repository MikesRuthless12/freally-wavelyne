/**
 * ⛔⛔ **THE READER BAR, SWEPT** — Phase M5, TASK-404 (the app leg's `@lessons.read-aloud`: *"the
 * reader bar swept; speech itself a `Live-To-Do.md` row"*). Every control reaches the web view's
 * `speechSynthesis` or the lessons' store:
 *
 * - the switch, off until turned on, kept with the progress (`lessons_read_aloud_set`);
 * - ⏯ reads from the word and pauses holding it; ⏹ goes back to the start, nothing lit;
 * - ⏪ and ⏩ jump a sentence on a click (pointer or keyboard) and run the highlight while held;
 * - the pace (0.5×–2×) and the voice (the computer's own English voices) — spoken with;
 * - the reading clock; Space and Shift+→ inside the panel;
 * - ⛔ no voice anywhere: the bar says no voice is installed.
 */

import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import type { CourseView } from '../../score/lib/bridge-types';
import type * as IpcModule from '../../score/lib/ipc';
import { resetLessonsForTest, useLessons } from '../../score/state/lessons';
import { ReadAloud } from './ReadAloud';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock('../../score/lib/ipc', async (importOriginal) => ({
  ...(await importOriginal<typeof IpcModule>()),
  invoke,
}));

const TEXT = 'Sit tall. Let your hands rest on your lap! Now find the two black keys? Good.';

interface Spoken {
  text: string;
  rate: number;
  voice: { name: string } | null;
}

let spoken: Spoken[];
let speech: {
  getVoices: () => unknown[];
  speak: ReturnType<typeof vi.fn>;
  cancel: ReturnType<typeof vi.fn>;
  onvoiceschanged: null;
};

/** The web view's voices: two English and one French. */
const VOICES = [
  { voiceURI: 'en-1', name: 'Alice', lang: 'en-GB' },
  { voiceURI: 'en-2', name: 'Bob', lang: 'en-US' },
  { voiceURI: 'fr-1', name: 'Céline', lang: 'fr-FR' },
];

function installSpeech(voices: unknown[] = VOICES) {
  spoken = [];
  speech = {
    getVoices: () => voices,
    onvoiceschanged: null,
    speak: vi.fn((u: Spoken) => {
      spoken.push({ text: u.text, rate: u.rate, voice: u.voice });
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
}

const course = (on: boolean): CourseView => ({
  course: 'piano',
  courses: [],
  sections: [],
  days: [],
  passed: [],
  place: null,
  placeText: '',
  clocks: { perDay: {}, total: 0, daysPractised: [] },
  readAloud: { on, voice: null, pace: 1 },
});

beforeEach(() => {
  installSpeech();
  invoke.mockResolvedValue(null);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  invoke.mockReset();
  resetLessonsForTest();
});

/** The bar over `TEXT`, Read Aloud on or off, inside the Lessons panel as the app mounts it. */
async function bar(on = true) {
  useLessons.setState({ open: true, course: course(on) });
  render(
    <div data-lessons-panel="">
      <ReadAloud text={TEXT} />
    </div>,
  );
  // The voices load as the bar comes up.
  await act(async () => {});
}

const reader = () => useLessons.getState().reader;
const word = () => useLessons.getState().word;

describe('⛔⛔ the reader bar, swept (TASK-404)', () => {
  it('is off until turned on, and kept with the progress once turned', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    await bar(false);
    // ⛔ The hardware set's rendered switch, named by its words (`controls/Toggle`).
    expect(screen.getByRole('switch', { name: 'Read Aloud' })).toBe(
      screen.getByTestId('read-aloud'),
    );
    expect(screen.getByTestId('read-aloud').getAttribute('aria-checked')).toBe('false');
    expect(screen.queryByTestId('read-play')).toBeNull();
    fireEvent.click(screen.getByTestId('read-aloud'));
    expect(screen.getByTestId('read-aloud').getAttribute('aria-checked')).toBe('true');
    await act(async () => {
      await vi.advanceTimersByTimeAsync(300);
    });
    expect(invoke).toHaveBeenCalledWith('lessons_read_aloud_set', {
      on: true,
      voice: null,
      pace: 1,
    });
    for (const id of [
      'read-rewind',
      'read-play',
      'read-stop',
      'read-forward',
      'read-pace-range',
      'read-voice',
      'read-clock',
    ])
      expect(screen.getByTestId(id), id).toBeTruthy();
  });

  it('⏯ reads the text from the word through the computer’s own voice, and pauses holding it', async () => {
    await bar();
    act(() => useLessons.setState({ word: 10, reader: 'paused' }));
    await act(async () => {
      fireEvent.click(screen.getByTestId('read-play'));
      await Promise.resolve();
    });
    await waitFor(() => expect(spoken).toHaveLength(1));
    expect(spoken[0]?.text).toBe(TEXT.slice(10));
    expect(reader()).toBe('reading');
    expect(screen.getByTestId('read-play').getAttribute('aria-pressed')).toBe('true');
    fireEvent.click(screen.getByTestId('read-play'));
    expect(speech.cancel).toHaveBeenCalled();
    expect(reader()).toBe('paused');
    expect(word()).toBe(10);
  });

  it('⏹ goes back to the start with nothing lit', async () => {
    await bar();
    act(() => useLessons.setState({ word: 43, reader: 'paused' }));
    fireEvent.click(screen.getByTestId('read-stop'));
    expect(reader()).toBe('stopped');
    expect(word()).toBe(0);
  });

  it('⏩ and ⏪ jump a sentence on a click — the pointer’s, and the keyboard’s', async () => {
    await bar();
    const forward = screen.getByTestId('read-forward');
    fireEvent.pointerDown(forward, { button: 0 });
    fireEvent.pointerUp(forward);
    expect(word()).toBe(10);
    expect(reader()).toBe('paused');
    // A click from the keyboard: no pointer, the browser's `detail` 0.
    fireEvent.click(forward, { detail: 0 });
    expect(word()).toBe(43);
    const rewind = screen.getByTestId('read-rewind');
    fireEvent.pointerDown(rewind, { button: 0 });
    fireEvent.pointerUp(rewind);
    expect(word()).toBe(10);
    fireEvent.click(rewind, { detail: 0 });
    expect(word()).toBe(0);
  });

  it('⏩ held runs the highlight ahead with the voice silent', async () => {
    let now = 0;
    vi.spyOn(performance, 'now').mockImplementation(() => now);
    const frames: FrameRequestCallback[] = [];
    vi.stubGlobal('requestAnimationFrame', (f: FrameRequestCallback) => frames.push(f));
    vi.stubGlobal('cancelAnimationFrame', () => {});
    await bar();
    const forward = screen.getByTestId('read-forward');
    fireEvent.pointerDown(forward, { button: 0 });
    now = 1000;
    act(() => {
      frames.splice(0).forEach((f) => f(now));
    });
    expect(reader()).toBe('scrubbing');
    expect(word()).toBeGreaterThan(20);
    fireEvent.pointerUp(forward);
    expect(spoken).toHaveLength(0);
    expect(reader()).toBe('paused');
  });

  it('sets the pace from half to double, kept and spoken with', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    await bar();
    fireEvent.change(screen.getByTestId('read-pace-range'), { target: { value: '1.5' } });
    expect(screen.getByTestId('read-pace').textContent).toBe('Pace 1.50×');
    await act(async () => {
      await vi.advanceTimersByTimeAsync(300);
    });
    expect(invoke).toHaveBeenLastCalledWith('lessons_read_aloud_set', {
      on: true,
      voice: null,
      pace: 1.5,
    });
    vi.useRealTimers();
    await act(async () => {
      fireEvent.click(screen.getByTestId('read-play'));
      await Promise.resolve();
    });
    await waitFor(() => expect(spoken).toHaveLength(1));
    expect(spoken[0]?.rate).toBe(1.5);
  });

  it('offers the computer’s English voices, and speaks in the one chosen', async () => {
    await bar();
    const voices = screen.getByTestId<HTMLSelectElement>('read-voice');
    expect([...voices.options].map((o) => o.textContent)).toEqual([
      "The system's voice",
      'Alice',
      'Bob',
    ]);
    fireEvent.change(voices, { target: { value: 'en-2' } });
    expect(useLessons.getState().course?.readAloud.voice).toBe('en-2');
    await act(async () => {
      fireEvent.click(screen.getByTestId('read-play'));
      await Promise.resolve();
    });
    await waitFor(() => expect(spoken).toHaveLength(1));
    expect(spoken[0]?.voice?.name).toBe('Bob');
  });

  it('says when no voice speaks this language, and still offers the rest', async () => {
    installSpeech([{ voiceURI: 'fr-1', name: 'Céline', lang: 'fr-FR' }]);
    await bar();
    expect(screen.getByRole('note').textContent).toContain('No voice for this language');
  });

  it('keeps the reading clock: the time gone and the time left at the pace', async () => {
    await bar();
    expect(screen.getByTestId('read-clock').textContent).toBe('0:00 read · 0:05 left');
  });

  it('answers Space and Shift+→ inside the panel — and leaves Space alone outside it', async () => {
    await bar();
    const panel = screen.getByTestId('read-aloud-bar');
    await act(async () => {
      fireEvent.keyDown(panel, { key: ' ' });
      await Promise.resolve();
    });
    expect(reader()).toBe('reading');
    await act(async () => {
      fireEvent.keyDown(panel, { key: ' ' });
      await Promise.resolve();
    });
    expect(reader()).toBe('paused');
    fireEvent.keyDown(panel, { key: 'ArrowRight', shiftKey: true });
    fireEvent.keyUp(panel, { key: 'ArrowRight', shiftKey: true });
    expect(word()).toBe(10);
    // Outside the Lessons panel, Space is the transport's.
    fireEvent.keyDown(document.body, { key: ' ' });
    expect(reader()).toBe('paused');
  });

  it('⛔ with no voice anywhere — none in the web view, the bridge’s speech refused — says so', async () => {
    vi.stubGlobal('speechSynthesis', undefined);
    const { BridgeRefusal } = await import('../../score/lib/ipc');
    invoke.mockImplementation((command: string) =>
      command === 'tts_speak'
        ? Promise.reject(new BridgeRefusal({ key: 'bridge.unknownCommand' }))
        : Promise.resolve(null),
    );
    await bar();
    expect(screen.queryByTestId('read-voice')).toBeNull();
    expect(screen.queryByTestId('read-no-voices')).toBeNull();
    await act(async () => {
      fireEvent.click(screen.getByTestId('read-play'));
      await Promise.resolve();
    });
    await waitFor(() => expect(screen.getByTestId('read-no-voices')).toBeTruthy());
    expect(screen.getByTestId('read-no-voices').textContent).toContain('No voice is installed');
    expect(invoke).toHaveBeenCalledWith('tts_speak', { text: TEXT, rate: 1 });
    expect(reader()).toBe('stopped');
  });
});
