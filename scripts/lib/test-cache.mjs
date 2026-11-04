/**
 * ⛔⛔ **A GOLDEN BINARY'S LAST GREEN RESULT, KEPT — AND NEVER A RED MADE GREEN.**
 *
 * ▶ The owner, 2026-11-04 (TASK-400C, *"both"* of the two CI speed-ups offered at M4's close):
 * `cargo-test-parallel.mjs` re-ran `the_factory_sounds_the_same` on every `ci:local` (410 s at
 * M4's close, the gate's longest binary) to hash the same renders against the same goldens.
 * Its result is a pure function of two things: the test executable and the golden files it
 * reads. So a binary on [`CACHEABLE`] whose executable, goldens and platform are byte for byte
 * those of its **last passing run** is reported *cached pass* and not run; anything else runs.
 * The pattern of `scripts/lib/oneshots-stamp.mjs` (the one-shots bake), for test binaries.
 *
 * ## ⛔ Why it cannot turn a red into a green
 *
 * - **Only a passing run writes a binary's stamp**, and a failing run deletes it ([`nextStamps`]).
 * - **The key is everything the result depends on**: the executable's SHA-256 (cargo rebuilds
 *   it when any code it links changes: the test, the crates under it, the shared tag), every
 *   golden file's SHA-256 (a folder is every file in it, so a golden added or removed is a
 *   change), and the platform: the OS, the CPU and the **maths library** the renders call
 *   (`f32::sin`, `powf` … are the UCRT's on Windows and glibc's on Linux, the reason
 *   `the_factory_sounds_the_same` keeps a golden per platform). Any difference misses.
 * - **Only the list is ever cached**, each entry chosen because its result reads nothing else:
 *   no clock (a wall-clock bound is a fact about the machine's load), no other file, no network,
 *   no randomness. A binary not on the list always runs ([`cacheable`]).
 * - **Re-recording always runs**: an entry's `bypass` names the variables that bless or update
 *   its goldens, and any of them set runs it. `WAVELYNE_TEST_CACHE=off` runs everything.
 *
 * Pure, so `scripts/test-cache.test.mjs` can drive it; `cargo-test-parallel.mjs` does the
 * hashing.
 */

/**
 * @typedef {{
 *   binary: string,
 *   goldens: readonly string[],
 *   bypass: readonly string[],
 * }} Cacheable
 */

/**
 * ⛔ **The binaries whose result is a pure function of the executable and its goldens.** Each
 * read for what it depends on (2026-11-04): its golden files (paths from the repository root;
 * a folder means every file under it), and the variables that re-record them.
 *
 * ⚠ Looked at and **left off**, each for a clock: `golden_plans` (its plan must take under
 * 400 ms), `listen_fixtures` and `the_amps_measured` (each times its DSP). ⚠ And
 * `every_secretarium_instrument_plays` and `guitar_sweep` read nothing but their binary, but
 * they are a sweep and a listen, not a golden or a hash: the owner's word covered the golden
 * binaries, so they still run.
 *
 * @type {readonly Cacheable[]}
 */
export const CACHEABLE = [
  {
    // Every factory preset's note, chord and release hashed against this platform's goldens
    // (TASK-312). ⚠ The goldens are per platform: the whole folder is the key.
    binary: 'the_factory_sounds_the_same',
    goldens: ['crates/wavelyne-dsp/tests/the_factory_sounds_the_same'],
    bypass: ['WAVELYNE_BLESS_FACTORY_SOUNDS'],
  },
  {
    // Every variant's patch and render against the library's own, to the bit (TASK-361I): both
    // sides are compiled into the executable, so it has no golden file.
    binary: 'a_variant_sounds_as_the_library_makes_it',
    goldens: [],
    bypass: [],
  },
  {
    // The lyrics' page fixtures, written by the engine and compared with the file.
    binary: 'golden_lyrics',
    goldens: ['crates/wavelyne-score/tests/page/lyrics-fixtures.json'],
    bypass: ['UPDATE_GOLDENS'],
  },
  {
    // The scales' page fixtures, the same way.
    binary: 'golden_scales',
    goldens: ['crates/wavelyne-score/tests/page/ipc-scales.json'],
    bypass: ['UPDATE_GOLDENS'],
  },
];

/** The variable that turns the cache off: `0`, `off`, `false` or `no`. */
export const CACHE_SWITCH = 'WAVELYNE_TEST_CACHE';

/**
 * Is the cache on for this run?
 *
 * @param {Record<string, string | undefined>} env
 */
export function cacheOn(env) {
  const said = env[CACHE_SWITCH]?.trim().toLowerCase();
  return !['0', 'off', 'false', 'no'].includes(said ?? '');
}

/**
 * ⛔ **The list's entry for `name`, when this run may serve it from the cache**: on the list,
 * the cache on, and none of its re-recording variables set. `undefined` means it runs.
 *
 * @param {string} name a test binary's target name (`the_factory_sounds_the_same`)
 * @param {Record<string, string | undefined>} env
 * @param {readonly Cacheable[]} [list]
 * @returns {Cacheable | undefined}
 */
export function cacheable(name, env, list = CACHEABLE) {
  if (!cacheOn(env)) return undefined;
  const entry = list.find((one) => one.binary === name);
  if (entry === undefined) return undefined;
  return entry.bypass.some((variable) => env[variable] !== undefined) ? undefined : entry;
}

/**
 * @typedef {{
 *   exe: string,
 *   goldens: Record<string, string | null>,
 *   platform: string,
 * }} Key
 */

/**
 * A binary's key: its executable's SHA-256, each golden file's (`null` for one that is not
 * there), and the platform it ran on ([`platformKey`]).
 *
 * @param {string} exe
 * @param {ReadonlyMap<string, string | null>} goldens each golden file's path and SHA-256
 * @param {string} platform
 * @returns {Key}
 */
export function keyOf(exe, goldens, platform) {
  return {
    exe,
    goldens: Object.fromEntries([...goldens].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))),
    platform,
  };
}

/**
 * ⚠ **The platform a result is true on**: the OS, the CPU and the maths library the renders
 * call, by its SHA-256 (`null` when none was found, which still keys the OS and its release).
 *
 * @param {{ platform: string, arch: string, release: string, mathLibrary: string | null }} on
 */
export function platformKey({ platform, arch, release, mathLibrary }) {
  return `${platform}-${arch} ${release} libm:${mathLibrary ?? 'unknown'}`;
}

/**
 * Where the platform's maths library is, in the order to look: the UCRT on Windows, glibc's
 * `libm` on Linux. ⚠ macOS keeps its system libraries in the dyld cache, off the disk, so it
 * has none to hash, and its key is the OS and its release.
 *
 * @param {string} platform `process.platform`
 * @param {Record<string, string | undefined>} env
 * @returns {string[]}
 */
export function mathLibraryCandidates(platform, env) {
  if (platform === 'win32') {
    return [`${env.SystemRoot ?? env.windir ?? 'C:\\Windows'}\\System32\\ucrtbase.dll`];
  }
  if (platform === 'linux') {
    return ['x86_64-linux-gnu', 'aarch64-linux-gnu']
      .flatMap((triple) => [`/lib/${triple}/libm.so.6`, `/usr/lib/${triple}/libm.so.6`])
      .concat(['/lib64/libm.so.6', '/usr/lib64/libm.so.6', '/lib/libm.so.6', '/usr/lib/libm.so.6']);
  }
  return [];
}

/**
 * ⛔ **Is `name`'s last passing run this one, to the byte?** Its stamp's executable, platform
 * and every golden the same, and no golden added or gone.
 *
 * @param {unknown} stamps the stamps as read back, or `undefined` when there are none
 * @param {string} name
 * @param {Key} key this run's
 */
export function cachedPass(stamps, name, key) {
  if (typeof stamps !== 'object' || stamps === null || Array.isArray(stamps)) return false;
  const stamp = /** @type {Record<string, unknown>} */ (stamps)[name];
  if (typeof stamp !== 'object' || stamp === null) return false;
  const { exe, goldens, platform } = /** @type {Partial<Key>} */ (stamp);
  // ⚠ `exe` equal to this run's is a string already; an empty one is no executable's.
  if (exe !== key.exe || exe === '' || platform !== key.platform) return false;
  if (typeof goldens !== 'object' || goldens === null || Array.isArray(goldens)) return false;
  const was = Object.entries(goldens);
  const now = Object.entries(key.goldens);
  if (was.length !== now.length) return false;
  return now.every(([path, hash]) => Object.hasOwn(goldens, path) && goldens[path] === hash);
}

/**
 * ⛔ **The stamps after a run**: a binary that ran and passed is stamped with this run's key; one
 * that ran and failed loses its stamp; one that did not run (served from the cache) keeps the
 * one it had. ⚠ So a failure never leaves a pass behind to be served. ⛔ And only the list is
 * ever stamped: a name off it is dropped, whatever ran or was there before.
 *
 * @param {unknown} stamps as read back
 * @param {readonly { name: string, key: Key, passed: boolean }[]} ran the binaries that ran
 *   this time with a key
 * @param {readonly Cacheable[]} [list]
 * @returns {Record<string, Key>}
 */
export function nextStamps(stamps, ran, list = CACHEABLE) {
  const listed = (name) => list.some((one) => one.binary === name);
  /** @type {Record<string, Key>} */
  const next = {};
  if (typeof stamps === 'object' && stamps !== null && !Array.isArray(stamps)) {
    for (const [name, key] of Object.entries(stamps)) {
      if (listed(name)) next[name] = /** @type {Key} */ (key);
    }
  }
  for (const { name, key, passed } of ran) {
    if (passed && listed(name)) next[name] = key;
    else delete next[name];
  }
  return next;
}
