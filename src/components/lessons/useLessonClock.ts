/**
 * ⛔ **The lesson clocks' counting** — Phase M5, TASK-407: while a Day is open, the page counts its
 * time (`ActivityClock`) and hands the seconds to the bridge, which keeps them with the progress;
 * `Clocks` shows them. ▶ Carried from Handscore's `src/components/Lessons/useLessonClock.ts` at
 * `7949472` — ⚠ Handscore's `handscore:note` event did not come: a key, a click or the pointer
 * is the activity here.
 */

import { useEffect } from 'react';

import type { Clocks } from '../../bindings/score';
import { ActivityClock, SEND_EVERY_MS, localDay } from '../../lessons/lessonClock';
import { invoke } from '../../score/lib/ipc';
import { useLessons } from '../../score/state/lessons';

/** Count the open Day's time: in view, and within two minutes of a key or a click. */
export function useLessonClock(): void {
  const day = useLessons((s) => s.day?.day ?? null);
  const course = useLessons((s) => s.day?.course ?? null);
  const setClocks = useLessons((s) => s.setClocks);

  useEffect(() => {
    if (day === null || course === null) return;
    const c = new ActivityClock(performance.now());
    c.setVisible(document.visibilityState === 'visible', performance.now());
    const active = () => {
      c.activity(performance.now());
    };
    const send = () => {
      const seconds = c.take(performance.now());
      if (seconds <= 0) return;
      // The bridge adds them up and answers with the clocks as it keeps them.
      void invoke<Clocks>('lessons_clock_add', {
        course,
        day,
        seconds,
        today: localDay(new Date()),
      })
        .then(setClocks)
        .catch(() => {});
    };
    const shown = () => {
      const visible = document.visibilityState === 'visible';
      c.setVisible(visible, performance.now());
      // Hidden, the time counted so far is handed over now (the window may be closing).
      if (!visible) send();
    };
    window.addEventListener('keydown', active, true);
    window.addEventListener('pointerdown', active, true);
    document.addEventListener('visibilitychange', shown);
    const timer = window.setInterval(send, SEND_EVERY_MS);
    return () => {
      send();
      window.clearInterval(timer);
      window.removeEventListener('keydown', active, true);
      window.removeEventListener('pointerdown', active, true);
      document.removeEventListener('visibilitychange', shown);
    };
  }, [setClocks, day, course]);
}
