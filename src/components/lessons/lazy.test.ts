/**
 * ⛔⛔ **THE LESSONS PANEL LOADS WHEN IT IS FIRST SHOWN, NEVER AT COLD START** — Phase M5,
 * TASK-401 (owner, 2026-11-04: a panel of its own, *hidden by default*), as the Sheets panel's
 * (`components/sheets/lazy.test.ts`).
 *
 * The panel is hidden by default, so its whole subtree — the course map, the day player, the reader
 * bar, the listening dialog, the history, the classics, the stores they read and its stylesheets —
 * comes through **one `import()`** in `regionContent.tsx` when the Lessons region is first drawn.
 */

import { resolve } from 'node:path';

import { describe, expect, it } from 'vitest';

import { staticGraph } from '../../sheets/test/graph';

const ROOT = resolve(__dirname, '..', '..', '..');

/** The panel's own modules: none of them may load with the window. */
const PANEL = [
  'src/components/lessons/LessonsPanel.tsx',
  'src/components/lessons/CourseMap.tsx',
  'src/components/lessons/LessonDay.tsx',
  'src/components/lessons/ReadAloud.tsx',
  'src/components/lessons/ShowMe.tsx',
  'src/components/lessons/MakeStep.tsx',
  'src/components/lessons/History.tsx',
  'src/components/lessons/Classics.tsx',
  'src/components/lessons/DrumLesson.tsx',
  'src/components/lessons/listen/ListenDialog.tsx',
  'src/score/state/lessons.ts',
  'src/score/state/listen.ts',
  'src/score/state/classics.ts',
  'src/lessons/readAloud.ts',
  'src/styles/lessons.css',
];

describe('⛔⛔ the Lessons panel at cold start (TASK-401)', () => {
  // ⚠ Each graph walked once, as the test file is collected (the Sheets' lesson at M4's close).
  const main = staticGraph(ROOT, 'src/main.tsx');
  const regions = staticGraph(ROOT, 'src/components/layout/regionContent.tsx');
  const panel = staticGraph(ROOT, 'src/components/lessons/LessonsPanel.tsx');

  it('walks the whole application from main.tsx (the control)', () => {
    expect(main.unresolved).toEqual([]);
    expect(main.files).toContain('src/components/layout/regionContent.tsx');
  });

  it('⛔ is never in what main.tsx reaches statically', () => {
    expect([...main.files].filter((file) => PANEL.includes(file))).toEqual([]);
  });

  it('⛔ is loaded by the region that draws it, through one import()', () => {
    expect([...regions.lazy]).toContain('src/components/lessons/LessonsPanel.tsx');
    // The panel itself reaches every piece of it (anti-vacuity: the list is the panel's).
    for (const file of PANEL) expect(panel.files, file).toContain(file);
  });
});
