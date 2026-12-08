#!/usr/bin/env node
/**
 * ⛔⛔ **THE PROMO CLIPS** (TASK-679B; the owner, 2026-11-14: *"ensure that you
 * create a demo video like Freally MIDI Master just got done doing for
 * Wavelyne"*). MIDI Master's `scripts/promo.mjs` carries his words of
 * 2026-10-12: *"a promo story or 2 that has a dark trap beat like the one you did
 * for 'Freally Flipcopy' that showcases my product … no sound coming from my
 * vst3/standalone in the promo story, just the mouse cursor showing where it is
 * going"*.
 *
 *   npm run promo                        film the promo stories, then beat, mux and GIF each
 *   npm run promo -- --reuse             beat, mux and GIF the takes already filmed
 *   npm run promo -- --out <dir>         also copy each clip and GIF there
 *   npm run promo -- --dry-run           say every step it would take, run nothing
 *   npm run promo -- --audible           film even when the app's sound could not be muted
 *
 * 1. **Filmed**: `showcase/promo-*.tour.ts`, by `scripts/showcase.mjs` in the
 *    real release window — maximised, on a scratch profile, silent — the drawn
 *    hand, the title and end cards drawn in the page, each take with a `.json`
 *    of its length and its marks: `drop`, the press the beat drops on, and
 *    `end`, the end card.
 * 2. **The beat**: its score from the marks (`scripts/lib/promo-score.mjs`),
 *    then written from code by Blender's Python (`scripts/promo-beat.py`).
 * 3. **The clip**: the take and the beat muxed by Blender's video sequencer and
 *    its own FFmpeg (`scripts/promo-mux.py`): VP9 + Opus 192k in a WebM, 1920 × 1080,
 *    30 fps, on a `#0b0e0b` ground, to `target/showcase/promo/promo-*.webm` (royalty-free;
 *    H.264 + AAC until 2026-12-07, c5 of M12–M14's legal check).
 * 4. **The GIF**: twelve seconds from two before the drop, 960 wide at 15 fps
 *    (`scripts/gif-frames.py`, then `scripts/gif-write.mjs`; MIDI Master's tools
 *    of 2026-11-14).
 *
 * ⛔ **Each story is 45–60 s** (TASK-679B): a take outside that is said, its
 * clip still made so it can be looked at, and the run ends red.
 *
 * Blender is a build tool and never ships: `BLENDER`, else the newest under
 * `Program Files\Blender Foundation`, else Steam's, else the Microsoft Store's
 * `blender-launcher.exe`, which forwards no output — so success is the file.
 */
import { spawnSync } from 'node:child_process';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { join, relative } from 'node:path';
import { pathToFileURL } from 'node:url';

import { ROOT } from './lib/files.mjs';
import { promoScore, scoreSaid } from './lib/promo-score.mjs';
import { gifWindow, promoLengthProblem, readPromoTake } from './lib/showcase-take.mjs';
import {
  VIDEOS,
  SHOWCASE,
  exeSaid,
  numbered,
  takeName,
  tourFiles,
  tourSteps,
} from './showcase.mjs';

/** Where the beats, clips and GIFs are made. */
export const WORK = join(SHOWCASE, 'promo');
/** The GIF: its width and frame rate (MIDI Master's, 2026-11-14). */
export const GIF = Object.freeze({ width: 960, fps: 15 });

const script = (name) => join(ROOT, 'scripts', name);
const BLENDER_ARGS = ['-b', '--factory-startup', '--python'];

/** Where Blender is, by the rule in this file's header. */
export function findBlender(env = process.env) {
  if (env.BLENDER) return env.BLENDER;
  const newestUnder = (dir) => {
    if (!existsSync(dir)) return null;
    const found = readdirSync(dir)
      .filter((name) => /^Blender \d/.test(name) && existsSync(join(dir, name, 'blender.exe')))
      .sort((a, b) => a.localeCompare(b, 'en', { numeric: true }));
    return found.length ? join(dir, found.at(-1), 'blender.exe') : null;
  };
  const installed = [
    newestUnder(join(env.ProgramFiles ?? 'C:\\Program Files', 'Blender Foundation')),
    join(
      env['ProgramFiles(x86)'] ?? 'C:\\Program Files (x86)',
      'Steam',
      'steamapps',
      'common',
      'Blender',
      'blender.exe',
    ),
  ].find((path) => path && existsSync(path));
  if (installed) return installed;
  // a Store app's alias is a reparse point `existsSync` reports missing, though it runs
  const apps = join(env.LOCALAPPDATA ?? '', 'Microsoft', 'WindowsApps');
  if (existsSync(apps) && readdirSync(apps).includes('blender-launcher.exe'))
    return join(apps, 'blender-launcher.exe');
  return 'blender';
}

/**
 * @typedef {object} Step
 * @property {string} say what it does, in a sentence
 * @property {string} [command] a program to run …
 * @property {string[]} [args]
 * @property {string} [made] … judged by this file (or folder of frames) being new
 * @property {() => void} [act] or something done here
 */

/**
 * ⛔ **Every step one promo take goes through**, in order — what `--dry-run`
 * prints and what the run runs, from the one list.
 *
 * @param {string} name the take, `promo-…`
 * @param {{ seconds: number, drop: number, end: number | null } | null} take its
 *   marks, or `null` for a take not filmed yet (a dry run before filming)
 * @param {{ blender: string, out?: string | null }} options
 * @returns {Step[]}
 */
export function clipSteps(name, take, { blender, out = null }) {
  const webm = join(VIDEOS, `${name}.webm`);
  const score = join(WORK, `${name}-score.json`);
  const beat = join(WORK, `${name}-beat.wav`);
  const clip = join(WORK, `${name}.webm`);
  const frames = join(WORK, `${name}-gif`);
  const gif = join(WORK, `${name}.gif`);
  const window = take === null ? null : gifWindow(take);
  const blenderRun = (file, args, made) => ({
    command: blender,
    args: [...BLENDER_ARGS, script(file), '--', ...args],
    made,
  });
  return [
    {
      say:
        take === null
          ? "the beat's score, from the take's marks"
          : `the beat's score: ${scoreSaid(promoScore(take))}`,
      act: () => {
        if (take === null) throw new Error(`${name}: no take to score`);
        writeFileSync(score, `${JSON.stringify(promoScore(take))}\n`);
      },
      made: score,
    },
    {
      say: "the beat, written from code by Blender's Python",
      ...blenderRun('promo-beat.py', ['--score', score, '--out', beat], beat),
    },
    {
      say: 'the take and the beat muxed: VP9 + Opus 192k in a WebM, 1920 × 1080, 30 fps, on #0b0e0b',
      ...blenderRun('promo-mux.py', ['--video', webm, '--audio', beat, '--out', clip], clip),
    },
    {
      say:
        window === null
          ? `the GIF's frames: 12 s from two before the drop, ${GIF.width} wide, ${GIF.fps} fps`
          : `the GIF's frames: ${window.seconds.toFixed(2)} s from ${window.start.toFixed(2)} s, ` +
            `${GIF.width} wide, ${GIF.fps} fps`,
      ...blenderRun(
        'gif-frames.py',
        [
          clip,
          frames,
          window === null ? '<12>' : window.seconds.toFixed(3),
          String(GIF.width),
          String(GIF.fps),
          'BMP',
          window === null ? '<drop − 2 s>' : window.start.toFixed(3),
        ],
        frames,
      ),
    },
    {
      say: 'the GIF written',
      command: process.execPath,
      args: [script('gif-write.mjs'), frames, gif, String(GIF.fps)],
      made: gif,
    },
    ...(out === null
      ? []
      : [
          {
            say: `the clip and its GIF copied to ${out}`,
            act: () => {
              mkdirSync(out, { recursive: true });
              copyFileSync(clip, join(out, `${name}.webm`));
              copyFileSync(gif, join(out, `${name}.gif`));
            },
          },
        ]),
  ];
}

/** A step's command as a line, its paths from the repository's root. */
export function commandLine(step) {
  const short = (arg) => {
    const rel = relative(ROOT, arg);
    const shown = !rel.startsWith('..') && rel !== '' && arg.includes(ROOT) ? rel : arg;
    const slashed = shown.replaceAll('\\', '/');
    return /\s/.test(slashed) ? `"${slashed}"` : slashed;
  };
  const program = step.command === process.execPath ? 'node' : short(step.command ?? '');
  return [program, ...(step.args ?? []).map(short)].join(' ');
}

/** When a file or a folder of frames was last made, or 0. */
function madeAt(path) {
  if (!existsSync(path)) return 0;
  if (!statSync(path).isDirectory()) return statSync(path).mtimeMs;
  const frames = readdirSync(path).filter((name) => /\.bmp$/i.test(name));
  return frames.length === 0 ? 0 : Math.max(...frames.map((f) => statSync(join(path, f)).mtimeMs));
}

/** Runs one step; a step is judged by what it made, because Blender's launcher may print nothing. */
function run(step) {
  console.log(`promo: ${step.say}`);
  if (step.made && step.made.endsWith('-gif')) {
    rmSync(step.made, { recursive: true, force: true });
    mkdirSync(step.made, { recursive: true });
  }
  const before = step.made ? madeAt(step.made) : 0;
  if (step.act) step.act();
  if (step.command) spawnSync(step.command, step.args ?? [], { cwd: ROOT, stdio: 'inherit' });
  if (step.made && madeAt(step.made) <= before) {
    throw new Error(`${commandLine(step) || step.say} made no ${step.made}`);
  }
}

async function main() {
  const argv = process.argv.slice(2);
  const option = (name) => {
    const at = argv.indexOf(`--${name}`);
    return at >= 0 ? argv[at + 1] : undefined;
  };
  const dryRun = argv.includes('--dry-run');
  const reuse = argv.includes('--reuse');
  const audible = argv.includes('--audible');
  const out = option('out') ?? null;
  const blender = findBlender();
  const promos = tourFiles(readdirSync(join(ROOT, 'showcase')), ['promo-']);

  if (dryRun) {
    const { shippedExe } = await import('./lib/shipped-app.mjs');
    const exe = shippedExe();
    console.log('promo --dry-run: nothing is run\n');
    console.log(`Blender: ${blender}${existsSync(blender) ? '' : '  ⚠ not found: set BLENDER'}`);
    console.log(exeSaid(exe));
    console.log(`the promo stories: ${promos.join(', ')}`);
    if (reuse) {
      console.log('\n1. filming: skipped (--reuse): the takes already in target/showcase/videos');
    } else {
      console.log(`\n1. filming: node scripts/showcase.mjs promo-${audible ? ' --audible' : ''}`);
      for (const tour of promos) {
        console.log(`\n   ${tour}`);
        for (const line of numbered(tourSteps(tour, { exe, audible }), '     ')) console.log(line);
      }
      console.log("\n   then: the owner's folders compared");
    }
    console.log('\n2–4. each take: its beat, its clip and its GIF');
    for (const tour of promos) {
      const name = takeName(tour);
      const marks = join(VIDEOS, `${name}.json`);
      const take =
        reuse && existsSync(marks)
          ? readPromoTake(JSON.parse(readFileSync(marks, 'utf8')), name)
          : null;
      console.log(
        `\n   ${name}${take === null ? ' (its marks come from the take)' : `: ${take.seconds.toFixed(2)} s`}`,
      );
      if (take !== null) {
        const problem = promoLengthProblem(name, take.seconds);
        if (problem !== null) console.log(`     ⚠ ${problem}`);
      }
      clipSteps(name, take, { blender, out }).forEach((step, i) => {
        console.log(`     ${i + 1}. ${step.say}`);
        if (step.command) console.log(`        ${commandLine(step)}`);
      });
    }
    console.log(`\nthe clips: ${WORK}${out === null ? '' : `, and copied to ${out}`}`);
    return;
  }

  if (!reuse) {
    const film = spawnSync(
      process.execPath,
      [script('showcase.mjs'), 'promo-', ...(audible ? ['--audible'] : [])],
      { cwd: ROOT, stdio: 'inherit' },
    );
    if (film.status !== 0) {
      console.error('promo: the promo stories did not all film clean (see above)');
      process.exit(1);
    }
  }

  mkdirSync(WORK, { recursive: true });
  const filmed = existsSync(VIDEOS)
    ? readdirSync(VIDEOS).filter((name) => /^promo-.*\.json$/.test(name))
    : [];
  if (filmed.length === 0) {
    console.error(`promo: no promo take in ${VIDEOS}: run without --reuse`);
    process.exit(1);
  }
  const missing = promos.map(takeName).filter((name) => !filmed.includes(`${name}.json`));
  let red = missing.length;
  for (const name of missing) console.error(`⛔ promo: ${name} has no take`);

  for (const marks of filmed) {
    const name = marks.replace(/\.json$/, '');
    const take = readPromoTake(JSON.parse(readFileSync(join(VIDEOS, marks), 'utf8')), name);
    console.log(
      `\npromo: ${name}: ${take.seconds.toFixed(2)} s, the drop at ${take.drop.toFixed(2)} s`,
    );
    const problem = promoLengthProblem(name, take.seconds);
    if (problem !== null) {
      console.error(`⛔ promo: ${problem}`);
      red += 1;
    }
    try {
      for (const step of clipSteps(name, take, { blender, out })) run(step);
      console.log(`promo: ${join(WORK, `${name}.webm`)}`);
    } catch (error) {
      console.error(`⛔ promo: ${name}: ${error instanceof Error ? error.message : String(error)}`);
      red += 1;
    }
  }
  process.exit(red === 0 ? 0 : 1);
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  await main();
}
