/**
 * ⛔⛔ **THE READER BAR** — Phase M5, TASK-404 (Handscore's PRD FR-101–102, its owner instructions
 * 38, 39, 42, 74): a switch, off until the learner turns it on and remembered; then, left to
 * right, ⏪ Rewind, ⏯ Play/Pause, ⏹ Stop, ⏩ Fast-forward, the pace, the voice and the reading
 * clock.
 *
 * Pause holds the lit word and the clock; Play reads on from that word. Stop goes back to the
 * start with nothing lit. Held, ⏪ and ⏩ run the highlight back or ahead with the voice silent —
 * 2×, 4×, then 8× the pace the longer they are held — and the reading goes on from the word
 * reached when they are let go; a click jumps a sentence. Space, Shift+← and Shift+→ do the same
 * from the keyboard.
 *
 * ▶ Carried from Handscore's `src/components/Lessons/ReadAloud.tsx` at `7949472`. Wavelyne's:
 *
 * - ⛔ **The voices are the computer's own** (charter rule 2: no voice model ships) — the web
 *   view's `speechSynthesis`, or on Linux the bridge's `tts_speak`; **where none speaks, the bar
 *   says no voice is installed** (`lessonsPanel.noVoices`) rather than reading in silence.
 * - ⚠ **The keys answer only inside the Lessons panel.** Handscore's page was all lesson while a
 *   lesson was open, so its Space was Read Aloud's everywhere; here Space is the transport's, so
 *   Read Aloud takes it only while the focus is in the panel.
 * - The hardware set's keys, slider and rendered switch (`controls/Toggle`).
 */

import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import {
  CLICK_MS,
  clampPace,
  readingClock,
  scrubTo,
  sentenceJump,
  stop,
  voices,
} from '../../lessons/readAloud';
import { clockTime } from '../../lessons/time';
import { isTyping } from '../../lib/shortcuts';
import { readOn, useLessons } from '../../score/state/lessons';
import { Toggle } from '../controls/Toggle';
import { Range } from '../hardware/Range';
import { cancelFrame, requestFrame } from '../../lib/frameClock';

/** ⛔ The lessons are written in English until the merged beta (owner, 2026-11-04). */
const LESSON_LANG = 'en';

/** A drag of the pace reads on at the new one once it has settled this long. */
const REREAD_AFTER_MS = 250;

/** The panel the reader's keys answer in. */
const PANEL = '[data-lessons-panel]';

interface Hold {
  dir: -1 | 1;
  from: number;
  since: number;
  raf: number;
  wasReading: boolean;
}

const OFF = { on: false, voice: null, pace: 1 } as const;

export function ReadAloud({ text }: { text: string }) {
  const { t } = useTranslation();
  const word = useLessons((s) => s.word);
  const setWord = useLessons((s) => s.setWord);
  const reader = useLessons((s) => s.reader);
  const setReader = useLessons((s) => s.setReader);
  const voiceless = useLessons((s) => s.voiceless);
  // Kept with the progress by the bridge: one learner's choice (Handscore's instruction 74).
  const prefs = useLessons((s) => s.course?.readAloud) ?? OFF;
  const setPrefs = useLessons((s) => s.setReadAloud);
  const [installed, setInstalled] = useState<SpeechSynthesisVoice[] | null>(null);
  const hold = useRef<Hold | null>(null);
  const reread = useRef<number | null>(null);
  const pace = clampPace(prefs.pace);

  useEffect(() => {
    let live = true;
    void voices().then((list) => {
      if (live) setInstalled(list);
    });
    return () => {
      live = false;
    };
  }, []);

  const play = useCallback(
    (from: number, at = pace) => {
      readOn(text, from, at);
    },
    [pace, text],
  );
  const pause = useCallback(() => {
    stop();
    setReader('paused');
  }, [setReader]);
  const halt = useCallback(() => {
    stop();
    setReader('stopped');
    setWord(0);
  }, [setReader, setWord]);
  // Read from the state, so the keys' listeners outlast every word.
  const toggle = useCallback(() => {
    const { reader: now, word: at } = useLessons.getState();
    if (now === 'reading') pause();
    else play(at);
  }, [pause, play]);

  const startHold = useCallback(
    (dir: -1 | 1) => {
      if (hold.current) return;
      const wasReading = useLessons.getState().reader === 'reading';
      stop();
      const h: Hold = {
        dir,
        from: useLessons.getState().word,
        since: performance.now(),
        raf: 0,
        wasReading,
      };
      const tick = () => {
        if (hold.current !== h) return;
        const held = performance.now() - h.since;
        if (held >= CLICK_MS) {
          setReader('scrubbing');
          setWord(scrubTo(text, h.from, dir, held, pace));
        }
        h.raf = requestFrame(tick);
      };
      h.raf = requestFrame(tick);
      hold.current = h;
    },
    [pace, setReader, setWord, text],
  );
  /** The word a jump or a scrub reached: read on from it if it was reading, else held there. */
  const land = useCallback(
    (at: number, wasReading: boolean) => {
      setWord(at);
      if (wasReading && at < text.length) play(at);
      else setReader(at > 0 && at < text.length ? 'paused' : 'stopped');
    },
    [play, setReader, setWord, text],
  );
  const endHold = useCallback(() => {
    const h = hold.current;
    if (!h) return;
    hold.current = null;
    cancelFrame(h.raf);
    const held = performance.now() - h.since;
    land(
      held < CLICK_MS
        ? sentenceJump(text, h.from, h.dir)
        : scrubTo(text, h.from, h.dir, held, pace),
      h.wasReading,
    );
  }, [land, pace, text]);

  /** A sentence back or on, at once — a click from the keyboard. */
  const jump = useCallback(
    (dir: -1 | 1) => {
      const { reader: now, word: from } = useLessons.getState();
      stop();
      land(sentenceJump(text, from, dir), now === 'reading');
    },
    [land, text],
  );

  // Space, Shift+← and Shift+→ while Read Aloud is on — ⚠ inside the Lessons panel only.
  useEffect(() => {
    if (!prefs.on) return;
    const inPanel = (target: EventTarget | null) =>
      target instanceof Element && target.closest(PANEL) !== null;
    const down = (e: KeyboardEvent) => {
      if (!inPanel(e.target) || isTyping(e.target)) return;
      if (e.key === ' ' && !e.shiftKey && !e.ctrlKey && !e.metaKey && !e.altKey) {
        // Show me's Space is the transport's: it plays and pauses its preview.
        if (useLessons.getState().preview) return;
        // ⚠ A key's own Space presses the key, never reads.
        if (e.target instanceof HTMLButtonElement) return;
        e.preventDefault();
        e.stopImmediatePropagation();
        if (!e.repeat) toggle();
      } else if (e.shiftKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
        e.preventDefault();
        e.stopImmediatePropagation();
        startHold(e.key === 'ArrowLeft' ? -1 : 1);
      }
    };
    const up = (e: KeyboardEvent) => {
      if (e.key === 'ArrowLeft' || e.key === 'ArrowRight' || e.key === 'Shift') endHold();
    };
    window.addEventListener('keydown', down, true);
    window.addEventListener('keyup', up, true);
    return () => {
      window.removeEventListener('keydown', down, true);
      window.removeEventListener('keyup', up, true);
      // Switched off or gone mid-hold: the scrub stops with it.
      if (hold.current) cancelFrame(hold.current.raf);
      hold.current = null;
      if (reread.current !== null) window.clearTimeout(reread.current);
    };
  }, [endHold, prefs.on, startHold, toggle]);

  // A new text (the next step, another Day) silences the voice; the word it lands on is the
  // state's (Continue's word stays lit).
  useEffect(
    () => () => {
      stop();
    },
    [text],
  );

  const list = installed ?? [];
  const fitting = list.filter((v) => v.lang.toLowerCase().startsWith(LESSON_LANG));
  const listed = fitting.length ? fitting : list;
  const clock = readingClock(text, reader === 'stopped' ? 0 : word, pace);

  return (
    <div className="wavelyne-lessons-reader" data-testid="read-aloud-bar" data-reader={reader}>
      <Toggle
        label={t('score:readAloud.label')}
        checked={prefs.on}
        onChange={(on) => {
          // Off: nothing speaks and nothing is lit.
          if (!on) halt();
          setPrefs({ ...prefs, on });
        }}
        testId="read-aloud"
      />
      {prefs.on && (
        <>
          {/* ⚠ The transport's own keys (`wavelyne-transport-button`): the reader bar is a
              transport for the words, and four command keys a column wide would stack. */}
          <div
            className="wavelyne-transport-buttons"
            role="group"
            aria-label={t('score:readAloud.label')}
          >
            <button
              type="button"
              className="wavelyne-transport-button"
              data-testid="read-rewind"
              aria-label={t('score:readAloud.rewind')}
              title={t('score:readAloud.rewind')}
              onPointerDown={(e) => {
                if (e.button === 0) startHold(-1);
              }}
              onPointerUp={endHold}
              onPointerLeave={endHold}
              onClick={(e) => {
                // ⚠ From the keyboard (no pointer): a sentence back.
                if (e.detail === 0) jump(-1);
              }}
            >
              ⏪
            </button>
            <button
              type="button"
              className="wavelyne-transport-button"
              data-testid="read-play"
              aria-pressed={reader === 'reading'}
              aria-label={
                reader === 'reading' ? t('score:readAloud.pause') : t('score:readAloud.play')
              }
              title={reader === 'reading' ? t('score:readAloud.pause') : t('score:readAloud.play')}
              onClick={toggle}
            >
              ⏯
            </button>
            <button
              type="button"
              className="wavelyne-transport-button"
              data-testid="read-stop"
              aria-label={t('score:readAloud.stop')}
              title={t('score:readAloud.stop')}
              onClick={halt}
            >
              ⏹
            </button>
            <button
              type="button"
              className="wavelyne-transport-button"
              data-testid="read-forward"
              aria-label={t('score:readAloud.forward')}
              title={t('score:readAloud.forward')}
              onPointerDown={(e) => {
                if (e.button === 0) startHold(1);
              }}
              onPointerUp={endHold}
              onPointerLeave={endHold}
              onClick={(e) => {
                // ⚠ From the keyboard (no pointer): a sentence on.
                if (e.detail === 0) jump(1);
              }}
            >
              ⏩
            </button>
          </div>
          <label className="wavelyne-lessons-pace">
            <span data-testid="read-pace">
              {t('score:readAloud.pace', { pace: pace.toFixed(2) })}
            </span>
            <Range
              min={0.5}
              max={2}
              step={0.05}
              value={pace}
              aria-label={t('score:readAloud.pace', { pace: pace.toFixed(2) })}
              data-testid="read-pace-range"
              onChange={(e) => {
                const next = clampPace(Number(e.target.value));
                setPrefs({ ...prefs, pace: next });
                // A voice cannot change pace mid-sentence: read on from here at the new one,
                // once the drag settles.
                if (reader !== 'reading') return;
                if (reread.current !== null) window.clearTimeout(reread.current);
                reread.current = window.setTimeout(() => {
                  reread.current = null;
                  play(useLessons.getState().word, next);
                }, REREAD_AFTER_MS);
              }}
            />
          </label>
          {list.length > 0 && (
            <select
              className="wavelyne-select"
              aria-label={t('score:readAloud.voice')}
              data-testid="read-voice"
              value={prefs.voice ?? ''}
              onChange={(e) => {
                setPrefs({ ...prefs, voice: e.target.value || null });
              }}
            >
              <option value="">{t('score:readAloud.defaultVoice')}</option>
              {listed.map((v) => (
                <option key={v.voiceURI} value={v.voiceURI}>
                  {v.name}
                </option>
              ))}
            </select>
          )}
          {list.length > 0 && fitting.length === 0 && (
            <span className="wavelyne-lessons-note" role="note">
              {t('score:readAloud.noVoice')}
            </span>
          )}
          {/* ⛔ No voice anywhere (none in the web view, the bridge's speech refused): said. */}
          {installed !== null && list.length === 0 && voiceless && (
            <span className="wavelyne-lessons-note" role="note" data-testid="read-no-voices">
              {t('lessonsPanel.noVoices')}
            </span>
          )}
          <span className="wavelyne-lessons-reader-clock" data-testid="read-clock">
            {t('score:readAloud.clock', {
              gone: clockTime(clock.gone * 1000),
              left: clockTime(clock.left * 1000),
            })}
          </span>
        </>
      )}
    </div>
  );
}
