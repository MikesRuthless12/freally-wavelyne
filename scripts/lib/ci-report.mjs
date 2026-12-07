/**
 * ⛔⛔ **EVERY GATE SAID AS IT FINISHES, AND ONE LAST LINE WITH THE COUNT AND
 * THE MINUTES** — TASK-336, the fleet's rule *Every CI run reported gate by
 * gate* (owner, 2026-10-24: *"let me know when each gate passes and how long
 * the next gate will take before you start it if it takes over 30 seconds"*).
 *
 * ▶ `~/.claude/ci-gates.mjs` turns a run's log into the owner's report (each
 * gate as it finishes, *N of M green*, the minutes against the last run's), and
 * it reads three shapes from here:
 *
 *     ▶ Cargo test …                    a gate has started: `watch` names it
 *     ▶ Cargo test … pass (311.5s)      a gate has finished
 *     ci:local: 23 of 26 gates green · 0 red · 3 skipped · 14.2 min
 *                                       the run's last line: `watch` stops at
 *                                       it, `report` takes the minutes from it
 *     ci:local: 0 of 0 gates green · 0 red · 0 skipped · 0.0 min — no gate ran: …
 *                                       the same, for a run that stopped before
 *                                       its first gate (`noGateLine`)
 *
 * ⚠ Until TASK-336 the runner printed `▶ title` when a gate started and its
 * table only at the end, so the watcher saw nothing for the length of the run;
 * and its last line (`N passed · N failed · N not run · Ns`) was none of the
 * summary shapes, so `watch` never said DONE and `report` had no minutes.
 *
 * ⛔ **Counted once, though printed twice.** The table under the run stays, and
 * its rows (`  ok    Cargo test   311.5s`) are a shape ci-gates.mjs reads too.
 * It keeps the FIRST line it sees for a name, so a gate is counted once only
 * because the live line and the row carry the same title, character for
 * character: both are written from `gate.title`, here. A skipped gate's row has
 * no time and matches nothing; its live line (`skip (0.0s)`) is what counts it,
 * so M includes the skipped ones and the report names them.
 * `scripts/ci-report.test.mjs` runs the real parser over these lines where
 * this machine has it.
 *
 * Plumbing only, like `ci-plan.mjs`: the runner decides what passed.
 */

import { StringDecoder } from 'node:string_decoder';

/** What each state is called: on its live line (`word`), and in the table under the run (`mark`). */
const LABEL = {
  passed: { word: 'pass', mark: '  ok  ' },
  failed: { word: 'FAIL', mark: ' FAIL ' },
  skipped: { word: 'skip', mark: ' skip ' },
};

/** A gate's time, as both of its lines print it: `311.5s`. */
const secondsText = (seconds) => `${seconds.toFixed(1)}s`;

/**
 * ⚠ **The label the gates' own summary carries inside `ci:linux`'s container.**
 * Not `ci:local:`, which is a summary shape: the watcher would say DONE there,
 * minutes before the leg is over, and the leg's minutes would leave out the
 * image, the sync and `npm ci`. `ci-linux.mjs` reads this line and prints the
 * leg's own `ci:linux:` line last.
 */
export const IN_THE_CONTAINER = 'the container';

/**
 * The label a run's summary carries: `ci:local`, or {@link IN_THE_CONTAINER}
 * when `ci-linux.mjs` started it (it passes `WAVELYNE_CI_LEG=container`).
 *
 * @param {NodeJS.ProcessEnv} env
 */
export const legOf = (env) => (env.WAVELYNE_CI_LEG === 'container' ? IN_THE_CONTAINER : 'ci:local');

/**
 * The line printed when a gate starts.
 *
 * @param {string} title
 */
export const startLine = (title) => `▶ ${title} …`;

/**
 * ⛔ The line printed the moment a gate finishes, passed, red or skipped.
 *
 * @param {{ title: string, state: string, seconds?: number, note?: string }} result
 */
export function gateLine({ title, state, seconds, note }) {
  const label = LABEL[state];
  if (label === undefined) throw new Error(`⛔ ${title} is "${state}", which no gate can be`);
  const time = secondsText(seconds ?? 0);
  return `▶ ${title} … ${label.word} (${time})${note === undefined ? '' : ` — ${note}`}`;
}

/**
 * One row of the table under the run.
 *
 * @param {{ title: string, state: string, seconds?: number, note?: string }} result
 * @param {number} width the longest title's length, so the times line up
 */
export function tableRow({ title, state, seconds, note }, width) {
  const time = seconds === undefined ? '' : secondsText(seconds);
  return `${LABEL[state]?.mark}  ${title.padEnd(width)}  ${time.padStart(7)}${note === undefined ? '' : `  ${note}`}`;
}

/**
 * @typedef {{ green: number, total: number, redIds: string[], skipped: number, reason?: string }} Counts
 *   `reason`: why a run stopped before its first gate ({@link noGateLine}), said after the minutes
 */

/**
 * The run's count. M (`total`) is every gate the run reached, skipped ones
 * included (they are said, never dropped), and the red are named by id, which
 * is what `--only=` takes to re-run them by themselves.
 *
 * @param {readonly { id: string, state: string }[]} results
 * @returns {Counts}
 */
export const countsOf = (results) => ({
  green: results.filter((r) => r.state === 'passed').length,
  total: results.length,
  redIds: results.filter((r) => r.state === 'failed').map((r) => r.id),
  skipped: results.filter((r) => r.state === 'skipped').length,
});

/**
 * ⛔ **The run's last line: the count and the minutes.**
 *
 * @param {string} leg `ci:local`, `ci:linux` or {@link IN_THE_CONTAINER}
 * @param {Counts} counts
 * @param {number} seconds the whole run's
 */
export function summaryLine(leg, { green, total, redIds, skipped, reason }, seconds) {
  return (
    `${leg}: ${green} of ${total} gates green · ${redIds.length} red` +
    `${redIds.length === 0 ? '' : ` (${redIds.join(', ')})`} · ` +
    `${skipped} skipped · ${(seconds / 60).toFixed(1)} min` +
    `${reason === undefined ? '' : ` — ${reason}`}`
  );
}

/**
 * ⛔⛔ **THE LAST LINE OF A RUN THAT STOPPED BEFORE ITS FIRST GATE.**
 * `ci-gates.mjs watch` waits for a summary line, and a runner that refused to
 * start (the version pre-flight, an `--only` id that names no gate) used to
 * exit on a `⛔` to stderr and nothing else: the watcher polled a finished log
 * forever, and `report` had no minutes. ▶ So it ends the way every run does:
 * 0 of 0, and why. ⚠ 0 of 0, never 0 of M: no gate ran, so none is red.
 *
 * @param {string} leg as {@link summaryLine} takes it
 * @param {string} reason a few words; the whole refusal is on stderr above it
 * @param {number} seconds
 */
export const noGateLine = (leg, reason, seconds) =>
  summaryLine(leg, { ...countsOf([]), reason: `no gate ran: ${reason}` }, seconds);

/**
 * The last `limit` characters a stream wrote, kept as it writes them: what
 * `ci-linux.mjs` reads the container's summary line from once it exits.
 *
 * ⛔⛔ **Decoded across the chunks, never one chunk at a time.** A pipe cuts
 * wherever its buffer ends, and the summary carries four `·`, two bytes each.
 * A `·` cut in half and each half decoded alone is two U+FFFD, the line no
 * longer matches, and the leg says *"no gate reported"* over a run whose gates
 * all reported. ▶ The `StringDecoder` holds a character's first byte until its
 * second arrives; `end()` gives back whatever is still held.
 *
 * @param {number} [limit]
 * @returns {{ push: (chunk: Buffer | string) => void, end: () => string }}
 */
export function streamTail(limit = 65_536) {
  const decoder = new StringDecoder('utf8');
  let tail = '';
  const keep = (text) => {
    tail = (tail + text).slice(-limit);
  };
  return {
    push: (chunk) => keep(decoder.write(chunk)),
    end() {
      keep(decoder.end());
      return tail;
    },
  };
}

const SUMMARY =
  /^(.+?): (\d+) of (\d+) gates green · (\d+) red(?: \(([^)]*)\))? · (\d+) skipped · (\d+(?:\.\d+)?) min(?: — (.+))?$/;

/**
 * The last summary line in `text`, read back: what `ci-linux.mjs` learns from
 * the container's run. `undefined` when there is none: a container that died
 * before its gates reported has no count, and none is made up for it.
 *
 * @param {string} text
 * @returns {(Counts & { leg: string, minutes: number }) | undefined}
 */
export function summaryFrom(text) {
  // ⚠ Without the colours FORCE_COLOR asks for.
  // eslint-disable-next-line no-control-regex -- ESC is what is being removed
  const plain = String(text).replace(/\x1b\[[0-9;]*m/g, '');
  const lines = plain.split(/\r?\n/);
  for (let at = lines.length - 1; at >= 0; at -= 1) {
    const match = SUMMARY.exec(lines[at].trim());
    if (match === null) continue;
    const [, leg, green, total, , redIds, skipped, minutes, reason] = match;
    return {
      leg,
      green: Number(green),
      total: Number(total),
      redIds: redIds === undefined ? [] : redIds.split(', '),
      skipped: Number(skipped),
      minutes: Number(minutes),
      // ⚠ Carried, so `ci:linux`'s own last line says why the container's run stopped.
      ...(reason === undefined ? {} : { reason }),
    };
  }
  return undefined;
}
