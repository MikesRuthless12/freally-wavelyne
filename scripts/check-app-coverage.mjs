#!/usr/bin/env node
/**
 * ⛔⛔ **`e2e/app/coverage.json` HOLDS EVERY FEATURE, IN ITS SHAPE** — TASK-319A
 * (owner, 2026-10-28: *"i want every closeout to add the features that were
 * added to "coverage.json" so that way when we get to v2.0.0 and v3.0.0 it
 * will have them all as features to be tested"*).
 *
 * ▶ The list is what Phase MR's app leg drives, one short tagged test per
 * entry. It was started in M1 with every feature Wavelyne has, Phase 0 on, in
 * Freally Handscore's shape (`id`, `name`, `specs`, `tasks`), and every
 * closeout's step 5a adds its phase's. This holds the shape now:
 *
 *   - every id unique and `<area>.<feature>`: lower-case words joined by
 *     hyphens, the area one of {@link AREAS};
 *   - every entry named, with at least one task (`TASK-NNN`, or an owner's
 *     register item such as `OWNER-B5`) and, where the private roadmap is in the
 *     tree, a task the roadmap has;
 *   - `specs` a list of `e2e/app/*.spec.ts` names (empty until Phase MR);
 *   - where the private roadmap is in the tree, every `@<area>.<feature>` a
 *     TICKED task of PART M names is in the list, so a closeout cannot tick a
 *     task that names a feature and leave the feature off.
 *
 * ⚠ **The roadmap is `.gitignore`d**, so on CI and in the Linux container the
 * last two are skipped, and the run says so, as `check-docs-site.mjs` does.
 *
 * ⛔ **Not yet: "every feature has its spec".** That is Phase MR's (TASK-320),
 * when the app leg exists. Until then every `specs` is empty, and the rule
 * would fail every entry on a gap nobody can close yet.
 *
 * Usage: node scripts/check-app-coverage.mjs
 */

import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { exit } from 'node:process';

import { ROOT } from './lib/files.mjs';
import { isMain } from './lib/playbook.mjs';

/**
 * ⛔ **The areas the app leg is written by** — TASK-321 to TASK-334, in their
 * order. PART M adds its own as its phases build them, here, in the change that
 * adds the area's first feature: its tasks already name `stage`, `sheets`,
 * `lessons`, `export`, `master`, `browser` and more (TASK-334A). ⚠ A typo'd
 * area (`arange.timeline`) is a feature the leg would never find, which is why
 * the list is closed.
 */
export const AREAS = [
  'arrange',
  'clips',
  'editors',
  'record',
  'audioedit',
  'mixer',
  'instruments',
  'devices',
  'host',
  'explorer',
  'project',
  'room',
  'shell',
  'perf',
  // ⚠ Phase M2 (2026-10-29): exports with hosted plugins, drags out, the bundled
  // plugins in the browser, Handscore's intake and its score seam, and the three
  // hosted plugins, each named as its task's Verify names it.
  'export',
  'drag',
  'browser',
  'import',
  'score',
  'generate',
  'copy',
  'vocal',
  // ⚠ Phase M3 (2026-10-30): Handscore's stage, live keys and hardware MIDI,
  // and the drum machine.
  'stage',
  'live',
  'drums',
  // ⚠ TASK-387B (2026-10-31): the Pattern Rack the way FL Studio's works — its
  // rows' parts, its steps and *Place pattern*, named as its Verify names them.
  'patterns',
  // ⚠ Phase M4, TASK-395 (2026-11-02): one lyrics feature, the Lyric Lane its
  // home — the lane, the dictionary, the producer's own words, rhymes, the flow.
  'lyrics',
  // ⚠ Phase M4, TASK-398B (2026-11-02): the owner's panel layout — the first run,
  // panels in windows of their own, the rack above the arrangement, the
  // editor's window — and TASK-390's Sheets panel, the sheets' first feature.
  'layout',
  'sheets',
  // ⚠ Phase M4, TASK-393A (2026-11-02): the track lock — a track's own state,
  // drawn by its header, its strip and its sheet chip alike.
  'tracks',
  // ⚠ Phase M5, TASK-401 to TASK-408 (2026-11-04): the lessons — each course a
  // feature of its own, the making steps' tools, Show me, the grade, history
  // and the portfolio — and the classics and the passages, each named as its
  // task's Verify names it.
  'lessons',
  'classics',
  'passages',
  // ⚠ Phase M5, TASK-405 (2026-11-04): live listening through Wavelyne's
  // input — the input, the tuner, a lesson heard, the Monitor switch.
  'listen',
  // ⚠ Phase M6, TASK-417 to TASK-419 (2026-11-04): the Final check window — a
  // master for each destination, the car and phone checks, *hear it as*, the
  // Loudness Staircase and the Spec Gate, each named as its Verify names it.
  'master',
  // ⚠ Phase M7, TASK-437 (2026-11-04): MixSir — the mix on a phone from a QR,
  // named as its Verify names it (`@mixsir.pair`).
  'mixsir',
  // ⚠ Phases M7 to M10, TASK-488.5a (2026-11-08): THE LAYOUT PASS's components and its
  // disabled sweep (`@kit.components`, `@kit.disabled`), and clip launch with scenes
  // (`@launch.clips` …), each named as its task's Verify names it.
  'kit',
  'launch',
];

/**
 * `<area>.<feature>`, each part lower-case words joined by hyphens — ⚠ and any further
 * `.<part>`s, worded alike (TASK-373: `@stage.piano.grand`, one feature of four pianos), as the
 * roadmap's `NAMED` below already reads them.
 */
const ID = /^([a-z][a-z0-9]*)\.([a-z0-9]+(?:-[a-z0-9]+)*(?:\.[a-z0-9]+(?:-[a-z0-9]+)*)*)$/;

/** A roadmap task (`TASK-319A`, and since TASK-1320 four digits: `TASK-1343`) or an owner's
 *  register item (`OWNER-B5`, `OWNER-B2b`). */
const TASK_ID = String.raw`TASK-\d{3,4}[A-Z]?|OWNER-[A-Z]\d+[a-z]?`;
const TASK = new RegExp(`^(?:${TASK_ID})$`);

/** Every task id the roadmap writes, as a whole word (`TASK-045`, never `TASK-045A`'s first part). */
const ROADMAP_TASK = new RegExp(`(?<![\\w-])(?:${TASK_ID})(?![\\w-])`, 'g');

/** A spec of the app leg, by its file name in `e2e/app/`. */
const SPEC = /^[a-z0-9][a-z0-9-]*\.spec\.ts$/;

/**
 * ⚠ **Fewer than this is a list that was not read, or was emptied.** The list
 * only grows (a closeout adds; a feature taken out of the app is a decision,
 * and lowering this is where it is written down).
 */
const FLOOR = 200;

/**
 * `@<area>.<feature>` as the roadmap writes a feature, and nothing else that
 * starts with `@`: not `@arrange.*` (an area), not a mail address, not a
 * package (`@tauri-apps/api`).
 */
const NAMED = /(?<![\w@./-])@([a-z][a-z0-9-]*(?:\.[a-z0-9][a-z0-9-]*)+)/g;

/**
 * The ticked tasks of PART M and every feature each names. A task's text is its
 * own line and the indented lines under it, to the blank line that ends it.
 *
 * @returns {{ tasks: { task: string, named: string[] }[], found: boolean }}
 */
function tickedPartM(roadmap) {
  const lines = roadmap.split(/\r?\n/);
  const start = lines.findIndex((line) => /^# PART M\b/.test(line));
  if (start === -1) return { tasks: [], found: false };
  const end = lines.findIndex((line, at) => at > start && /^# PART /.test(line));
  const part = lines.slice(start, end === -1 ? lines.length : end);
  const tasks = [];
  let open = null;
  for (const line of part) {
    const head = /^- \[(.)\] \*\*(TASK-\d{3}[A-Z]?)\*\*/.exec(line);
    if (head !== null) {
      open = head[1] === 'x' ? { task: head[2], text: [line] } : null;
      if (open !== null) tasks.push(open);
      continue;
    }
    if (open !== null && /^\s+\S/.test(line)) open.text.push(line);
    else open = null;
  }
  return {
    found: part.some((line) => /^- \[.\] \*\*TASK-/.test(line)),
    tasks: tasks.map(({ task, text }) => ({
      task,
      named: [...new Set([...text.join('\n').matchAll(NAMED)].map((match) => match[1]))],
    })),
  };
}

/**
 * ⛔ Every problem the list has, read from `root`.
 *
 * @param {string} root the repository root
 * @returns {{ problems: string[], notes: string[], count: number, areas: number }}
 */
export function problemsOf(root) {
  const problems = [];
  const notes = [];
  let coverage;
  try {
    coverage = JSON.parse(readFileSync(join(root, 'e2e', 'app', 'coverage.json'), 'utf8'));
  } catch (error) {
    problems.push(
      `e2e/app/coverage.json could not be read: ${error instanceof Error ? error.message : error}`,
    );
    return { problems, notes, count: 0, areas: 0 };
  }
  const features = Array.isArray(coverage?.features) ? coverage.features : [];
  if (features.length < FLOOR) {
    problems.push(
      `e2e/app/coverage.json lists only ${features.length} features (at least ${FLOOR}): ` +
        'it was not read, or features were taken out',
    );
  }

  const roadmapPath = join(root, 'docs', 'product-roadmap.md');
  const roadmap = existsSync(roadmapPath) ? readFileSync(roadmapPath, 'utf8') : undefined;
  const roadmapTasks =
    roadmap === undefined ? undefined : new Set(roadmap.match(ROADMAP_TASK) ?? []);

  const seen = new Set();
  const areas = new Set();
  for (const feature of features) {
    const id = typeof feature?.id === 'string' ? feature.id : JSON.stringify(feature?.id);
    if (seen.has(id)) problems.push(`${id}: the id is used twice`);
    seen.add(id);
    const shape = ID.exec(id);
    if (shape === null) {
      problems.push(`${id}: not <area>.<feature> (lower-case words joined by hyphens)`);
    } else if (!AREAS.includes(shape[1])) {
      problems.push(
        `${id}: "${shape[1]}" is no area of the app leg (a new one goes in AREAS in ` +
          'scripts/check-app-coverage.mjs)',
      );
    }
    if (shape !== null) areas.add(shape[1]);
    if (typeof feature?.name !== 'string' || feature.name.trim() === '') {
      problems.push(`${id}: no name`);
    }
    const tasks = Array.isArray(feature?.tasks) ? feature.tasks : [];
    if (tasks.length === 0) problems.push(`${id}: no task built it (tasks is empty)`);
    for (const task of tasks) {
      if (typeof task !== 'string' || !TASK.test(task)) {
        problems.push(`${id}: ${JSON.stringify(task)} is not a task id`);
      } else if (roadmapTasks !== undefined && !roadmapTasks.has(task)) {
        problems.push(`${id}: ${task} is in no task of the roadmap`);
      }
    }
    if (!Array.isArray(feature?.specs) || !feature.specs.every((spec) => SPEC.test(spec))) {
      problems.push(`${id}: specs is not a list of e2e/app/*.spec.ts names`);
    }
  }

  if (roadmap === undefined) {
    notes.push(
      '⚠ the private roadmap is not in this checkout (expected on CI), so the tasks were not ' +
        "looked up and the ticked PART M tasks' features were not checked",
    );
  } else {
    const { tasks, found } = tickedPartM(roadmap);
    if (!found) {
      problems.push(
        'the private roadmap is present but its PART M (a "# PART M" heading and its tasks) ' +
          'could not be found',
      );
    }
    for (const { task, named } of tasks) {
      for (const id of named) {
        if (!seen.has(id)) {
          problems.push(`${task} is ticked and names @${id}, which coverage.json does not list`);
        }
      }
    }
    const named = tasks.reduce((sum, { named: ids }) => sum + ids.length, 0);
    notes.push(`${tasks.length} ticked PART M task(s) name ${named} feature(s), every one listed`);
  }
  return { problems, notes, count: features.length, areas: areas.size };
}

if (isMain(import.meta.url)) {
  const { problems, notes, count, areas } = problemsOf(ROOT);
  if (problems.length > 0) {
    console.error('\n⛔ e2e/app/coverage.json');
    for (const problem of problems) console.error(`  · ${problem}`);
    console.error(`\napp coverage: ${problems.length} problem(s). The build stops here.`);
    exit(1);
  }
  console.log(`app coverage: ${count} features in ${areas} areas, each named, each with its task`);
  for (const note of notes) console.log(`  ${note}`);
}
