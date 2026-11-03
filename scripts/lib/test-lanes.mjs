/**
 * ⛔ **How `cargo-test-parallel.mjs` fills its lanes**: the cores it sizes them from, and the
 * order the binaries start in. Pure, because that script runs CI at import time;
 * `scripts/test-lanes.test.mjs` drives these.
 *
 * ▶ The owner, 2026-11-03: *"optimize my ci:local and ci:linux for speed without doing any
 * sharding if that hurts it in any way"*. Neither changes what runs: every binary, every test,
 * one invocation.
 */

/**
 * ⚠ **The cores this run may use, not the machine's.** `os.cpus()` counts every core even when
 * the run is pinned to half of them (the owner's *"Half the CPU, low priority"*), and a
 * container's `--cpus` quota is invisible to any count inside it. Sized from either, the lanes ran
 * two or more threads per core they had: the oversubscription `cargo-test-parallel.mjs`' four-lane
 * note warns of. So: `WAVELYNE_CI_CORES` where the leg states it (`ci:linux` passes its quota),
 * else `available` (`os.availableParallelism()`, which follows the process's affinity).
 *
 * @param {Record<string, string | undefined>} env
 * @param {number} available
 */
export function coresToUse(env, available) {
  const stated = Number(env.WAVELYNE_CI_CORES);
  if (Number.isInteger(stated) && stated > 0) return stated;
  return available > 0 ? available : 4;
}

/**
 * ⚠ **The threads a heavy binary may take: half the cores** (`WAVELYNE_TEST_LANES`, read by
 * `wavelyne_dsp::testing::in_parallel`). Measured 2026-11-03 on half the CPU (16 threads):
 * the machine sat at 8–24 % through `cargo test`, because nearly every binary is single-threaded
 * and only a handful (the factory sounds, Secretarium's instruments, the amps) fan out. Half the
 * cores lets two of those run side by side and fill the machine, with the light lanes beside them
 * a little over it: about 20 threads on 16, against the 500 on 32 that once made the suite slower
 * than serial. ⚠ Cores divided by lanes, as before, gave the 445-second factory binary four
 * threads under the cap: the gate's longest binary made longer.
 *
 * @param {number} cores
 */
export function threadsPerBinary(cores) {
  return Math.max(2, Math.floor(cores / 2));
}

/**
 * ⛔ **At most two heavy binaries at once**: each takes half the cores ([`threadsPerBinary`]),
 * so two fill the machine. ▶ 2026-11-03, `ci:local`'s second run on six lanes: longest-first
 * started the six heaviest together (the factory sounds, Secretarium's instruments, the amps,
 * `wavelyne_app`, `wavelyne_project`, `wavelyne_dsp`), each fanning out across 8 to 16
 * threads. `wavelyne_app` went from 45 s to 166 s, and its real plugin scan missed its 30 s.
 */
export const HEAVY_AT_ONCE = 2;

/** A binary is heavy when its last run took this long or longer (it fans out across cores). */
const HEAVY_MS = 30_000;

/**
 * Is `name` heavy, by its last run's time? ⚠ A binary with no record is light: it starts first
 * ([`longestFirst`]) and is nearly always a new, small one.
 *
 * @param {string} name
 * @param {Readonly<Record<string, number>>} times
 */
export function isHeavy(name, times) {
  return typeof times[name] === 'number' && times[name] >= HEAVY_MS;
}

/**
 * ⛔ **Which binary a free lane takes**: the first in `queue` it may run, its index, or −1 to wait
 * for a heavy slot. A heavy one is passed over for the next light one while [`HEAVY_AT_ONCE`]
 * heavy ones run, so the light lanes keep moving and the heavy ones never pile up.
 *
 * @template T
 * @param {readonly T[]} queue the binaries not yet started, longest first
 * @param {(unit: T) => boolean} heavy
 * @param {number} heavyRunning
 */
export function nextToRun(queue, heavy, heavyRunning) {
  if (heavyRunning < HEAVY_AT_ONCE) return queue.length > 0 ? 0 : -1;
  return queue.findIndex((unit) => !heavy(unit));
}

/**
 * ⛔ **Did a test run alone (`--ignored --exact <name>`) run, once, and pass?** libtest answers a
 * filter that matches nothing with a green *0 passed*, so a renamed test would drop out of the
 * run in silence; only *1 passed, 0 failed* is a pass.
 *
 * @param {string} output the binary's whole output
 */
export function ranOneTest(output) {
  return /test result: ok\. 1 passed; 0 failed;/.test(output);
}

/**
 * ⚠ **The longest binaries start first** (longest-processing-time first). The lanes take the next
 * binary when one is free, in cargo's build order, so a seven-minute binary built late started
 * late and the gate's wall time was its whole length past everything else. Started first, it
 * runs while the short ones fill the other lanes.
 *
 * ⚠ A binary the record does not know starts first of all, since it could be the longest; ties
 * keep cargo's order, so two runs on the same record start the same way.
 *
 * @param {readonly string[]} names the binaries' target names, in cargo's order
 * @param {Readonly<Record<string, number>>} times each name's last run, in milliseconds
 * @returns {string[]}
 */
export function longestFirst(names, times) {
  const known = (name) => typeof times[name] === 'number' && Number.isFinite(times[name]);
  return names
    .map((name, at) => ({ name, at, ms: known(name) ? times[name] : Infinity }))
    .sort((a, b) => b.ms - a.ms || a.at - b.at)
    .map(({ name }) => name);
}
