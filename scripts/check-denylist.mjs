#!/usr/bin/env node
/**
 * The charter gate: **no AI, no telemetry, and no HTTP client outside
 * `ronin-link`.**
 *
 * ⛔ Charter rules 2 and 3 are the two claims Ronin will be judged on, and they
 * are the two a README cannot defend. "It contains no AI" and "it does not
 * phone home" are properties of the dependency graph, and this script is what
 * makes them properties rather than promises.
 *
 * It fails the build on:
 *   1. any ML or inference runtime, in either lockfile;
 *   2. any model file extension anywhere in the tree;
 *   3. any analytics, telemetry or crash-reporting SDK;
 *   4. any HTTP client reachable from a Ronin crate other than `ronin-link`.
 *
 * ⚠ (4) is a graph question, not a name question. It cuts the allowlisted
 * carriers out of the dependency graph and then asks what is still reachable —
 * so `reqwest`, which Tauri links for its own asset protocol, does not read as
 * Ronin making an HTTP request, while `reqwest` added to `ronin-audio` does.
 *
 * ⛔ Every allowlist entry carries a reason, and a second pass fails when an
 * entry outlives the dependency it excuses. An allowlist nobody prunes stops
 * being an allowlist and becomes a hole.
 *
 * Exit code 0 = clean. Anything else = the build stops.
 */

import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join, relative } from 'node:path';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

// ─────────────────────────────────────────────────────────────────────────────
// The denylists
// ─────────────────────────────────────────────────────────────────────────────

/**
 * ⛔ Charter rule 2: no model, no inference, no training, no "smart" anything,
 * ever. Matched as prefixes against crate and package names.
 *
 * ⚠ This list is deliberately broad. A false positive costs a conversation; a
 * false negative costs the one claim the product is built on.
 */
const ML_RUNTIMES = [
  'onnx',
  'ort', // the ONNX Runtime binding, which does not say "onnx" in its name
  'tract',
  'candle',
  'torch',
  'tch', // libtorch bindings, same trick as `ort`
  'tensorflow',
  'tflite',
  'llama',
  'ggml',
  'llm',
  'openai',
  'whisper',
  'burn-',
  'rten',
  'transformers',
  'huggingface',
  'hf-hub',
  'tokenizers',
  'safetensors',
  'openvino',
  'mediapipe',
  'coreml',
  '@tensorflow/',
  '@xenova/',
  '@huggingface/',
  'onnxruntime',
];

/**
 * ⛔ Charter rule 3: no telemetry, no analytics, no crash reporting. Not
 * "off by default" — absent.
 */
const TELEMETRY = [
  'sentry',
  '@sentry/',
  'posthog',
  'mixpanel',
  'amplitude',
  '@amplitude/',
  'segment-analytics',
  '@segment/',
  'analytics-node',
  'hotjar',
  'logrocket',
  'bugsnag',
  '@bugsnag/',
  'rollbar',
  'appcenter',
  'applicationinsights',
  'datadog',
  '@datadog/',
  'newrelic',
  'matomo',
  'plausible-tracker',
  'fathom-client',
  'umami',
  'firebase',
  'google-analytics',
  'ga-lite',
  'opentelemetry',
  '@opentelemetry/',
  'crashpad',
  'breakpad',
  'minidumper',
  'crash-handler',
];

/**
 * HTTP **clients** — things that can originate a request.
 *
 * ⚠ `http`, `http-body` and `httparse` are deliberately absent: they are types
 * and parsers, not clients, and Tauri's own IPC uses them without a socket
 * being involved. A denylist that cannot tell a header struct from a socket
 * fails on everything and gets switched off.
 */
const HTTP_CLIENTS = [
  'reqwest',
  'hyper',
  'hyper-util',
  'ureq',
  'isahc',
  'curl',
  'curl-sys',
  'attohttpc',
  'surf',
  'minreq',
  'awc',
  'http-client',
  'axios',
  'node-fetch',
  'got',
  'superagent',
  'undici',
  'ky',
  'phin',
  'needle',
];

/** ⛔ A model file in the tree is a model, whatever the dependency graph says. */
const MODEL_FILE_EXTENSIONS = [
  '.onnx',
  '.gguf',
  '.ggml',
  '.safetensors',
  '.pt',
  '.pth',
  '.tflite',
  '.pb',
  '.h5',
  '.bin.index.json',
];

/** The one crate permitted to reach the network. */
const NETWORK_CRATE = 'ronin-link';

// ─────────────────────────────────────────────────────────────────────────────
// The allowlist
// ─────────────────────────────────────────────────────────────────────────────

/**
 * ⛔ Every entry needs a reason a stranger can evaluate, and every entry is
 * checked for staleness below. "It was already there" is not a reason.
 *
 * `carrier` entries are different in kind from the rest: they do not say "this
 * dependency is fine", they say "reaching a denied crate *through this one* is
 * not Ronin's doing". The graph is re-checked with carriers cut out, so a
 * denied crate that is only reachable through a carrier passes and the same
 * crate added to a Ronin crate directly does not.
 */
const ALLOWLIST = [
  {
    name: 'reqwest',
    category: 'http-client',
    carrier: 'tauri',
    reason:
      'Tauri 2 links reqwest into every app for its own asset protocol and updater machinery — it is not optional and it is not reachable from any Ronin crate. ⛔ Ronin enables no HTTP plugin and no updater endpoint before v1.0.0b, and the packet-capture row in Live-To-Do.md is what proves the socket stays shut. If this ever appears outside the `tauri` subtree, that is the real finding.',
  },
  {
    name: 'hyper',
    category: 'http-client',
    carrier: 'tauri',
    reason: 'Reached only through reqwest, which is reached only through tauri. Same reasoning.',
  },
  {
    name: 'hyper-util',
    category: 'http-client',
    carrier: 'tauri',
    reason: 'Reached only through reqwest, which is reached only through tauri. Same reasoning.',
  },
];

// ─────────────────────────────────────────────────────────────────────────────

const problems = [];
const notes = [];

function fail(category, detail) {
  problems.push({ category, detail });
}

/**
 * Family matching, for the ML and telemetry lists.
 *
 * ⚠ Prefixes on purpose: those two are *families* — `@sentry/browser`,
 * `@sentry/react` and `sentry-cli` are all the same decision — and a new member
 * appearing under an existing prefix should be caught without an edit here.
 */
function matchesFamily(name, list) {
  const lower = name.toLowerCase();
  return list.find((prefix) => lower === prefix || lower.startsWith(prefix));
}

/**
 * Exact matching, for the HTTP clients.
 *
 * ⛔ NOT a prefix match, and this is the difference between a gate and a
 * nuisance: `undici-types` is TypeScript type declarations shipped with
 * `@types/node`. It contains no code, opens no socket, and starts with
 * "undici" — so a prefix match fails the build on a `.d.ts` file and the gate
 * gets switched off within a week. Clients have exact, known names.
 */
function matchesClient(name) {
  const lower = name.toLowerCase();
  return HTTP_CLIENTS.find((client) => lower === client);
}

/** The allowlist entry for a package, if there is one. */
function allowedFor(name, category) {
  return ALLOWLIST.find((entry) => entry.name === name && entry.category === category);
}

// ── 1 + 3: names in the two lockfiles ───────────────────────────────────────

/** Crate names in `Cargo.lock`. */
function cargoPackages() {
  const lock = readFileSync(join(ROOT, 'Cargo.lock'), 'utf8');
  return [...lock.matchAll(/^name = "([^"]+)"$/gm)].map((m) => m[1]);
}

/** Package names in `package-lock.json`, deduplicated. */
function npmPackages() {
  const lock = JSON.parse(readFileSync(join(ROOT, 'package-lock.json'), 'utf8'));
  const names = new Set();
  for (const path of Object.keys(lock.packages ?? {})) {
    if (path === '') continue;
    // "node_modules/a/node_modules/@scope/b" → "@scope/b"
    const index = path.lastIndexOf('node_modules/');
    names.add(index === -1 ? path : path.slice(index + 'node_modules/'.length));
  }
  return [...names];
}

const cargoNames = cargoPackages();
const npmNames = npmPackages();
const allNames = [
  ...cargoNames.map((name) => ({ name, where: 'Cargo.lock' })),
  ...npmNames.map((name) => ({ name, where: 'package-lock.json' })),
];

for (const { name, where } of allNames) {
  const ml = matchesFamily(name, ML_RUNTIMES);
  if (ml !== undefined && allowedFor(name, 'ai') === undefined) {
    fail('ai', `${where}: "${name}" matches the ML/inference denylist ("${ml}")`);
  }
  const telemetry = matchesFamily(name, TELEMETRY);
  if (telemetry !== undefined && allowedFor(name, 'telemetry') === undefined) {
    fail('telemetry', `${where}: "${name}" matches the telemetry denylist ("${telemetry}")`);
  }
}

// ── 2: model files anywhere in the tree ─────────────────────────────────────

const SKIP_DIRS = new Set([
  'node_modules',
  'target',
  'dist',
  '.git',
  'playwright-report',
  'test-results',
]);

function walk(dir, out = []) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (SKIP_DIRS.has(entry.name)) continue;
    const path = join(dir, entry.name);
    if (entry.isDirectory()) walk(path, out);
    else out.push(path);
  }
  return out;
}

for (const path of walk(ROOT)) {
  const lower = path.toLowerCase();
  const extension = MODEL_FILE_EXTENSIONS.find((ext) => lower.endsWith(ext));
  if (extension !== undefined) {
    const size = statSync(path).size;
    fail('ai', `${relative(ROOT, path)}: a model file (${extension}, ${size} bytes)`);
  }
}

// ── 4: HTTP clients, as a graph question ────────────────────────────────────

/**
 * The resolved dependency graph, from `cargo metadata`.
 *
 * ⚠ **No `--filter-platform`, deliberately.** Unfiltered is cargo's *widest*
 * view — every target, not the host's — which is what this gate needs: a crate
 * linked only on Linux is still linked, and a gate that answered a different
 * question on each of the three CI runners would be worse than no gate.
 * ⚠ `--all-features` for the same reason: behind a feature flag is still in.
 */
function cargoGraph() {
  const raw = execFileSync('cargo', ['metadata', '--format-version', '1', '--all-features'], {
    cwd: ROOT,
    encoding: 'utf8',
    maxBuffer: 256 * 1024 * 1024,
  });
  return JSON.parse(raw);
}

const metadata = cargoGraph();

const nameOf = new Map(metadata.packages.map((p) => [p.id, p.name]));
const carriers = new Set(
  ALLOWLIST.filter((entry) => entry.carrier !== undefined).map((entry) => entry.carrier),
);

/** id → [id], with the allowlisted carriers cut out of the graph entirely. */
const edges = new Map();
for (const node of metadata.resolve.nodes) {
  if (carriers.has(nameOf.get(node.id))) {
    edges.set(node.id, []); // a carrier is a leaf: nothing beyond it is ours
    continue;
  }
  edges.set(
    node.id,
    node.deps.map((d) => d.pkg),
  );
}

const workspaceMembers = new Set(metadata.workspace_members);

/** Every package reachable from `start`, excluding `start` itself. */
function reachable(start) {
  const seen = new Set();
  const stack = [...(edges.get(start) ?? [])];
  while (stack.length > 0) {
    const id = stack.pop();
    if (seen.has(id)) continue;
    seen.add(id);
    stack.push(...(edges.get(id) ?? []));
  }
  return seen;
}

for (const memberId of workspaceMembers) {
  const memberName = nameOf.get(memberId);
  if (memberName === NETWORK_CRATE) continue;
  for (const id of reachable(memberId)) {
    const name = nameOf.get(id);
    if (name === undefined) continue;
    if (matchesClient(name) === undefined) continue;
    fail(
      'network',
      `${memberName} can reach the HTTP client "${name}" — only ${NETWORK_CRATE} may. ` +
        'If this is a new dependency, it is in the wrong crate; if it is a new carrier, it needs an allowlist entry with a reason.',
    );
  }
}

// npm side: the front end must not carry a client of its own either.
for (const name of npmNames) {
  const client = matchesClient(name);
  if (client !== undefined && allowedFor(name, 'http-client') === undefined) {
    fail('network', `package-lock.json: "${name}" is an HTTP client in the front-end tree`);
  }
}

// ── The allowlist's own gate ────────────────────────────────────────────────

const presentNames = new Set([...cargoNames, ...npmNames]);
for (const entry of ALLOWLIST) {
  if (!presentNames.has(entry.name)) {
    fail(
      'stale-allowlist',
      `the allowlist still excuses "${entry.name}", which is no longer a dependency. ` +
        'Delete the entry — an exemption that outlives its dependency silently covers the next thing that takes the name.',
    );
  }
  if (entry.carrier !== undefined && !presentNames.has(entry.carrier)) {
    fail(
      'stale-allowlist',
      `the allowlist names "${entry.carrier}" as the carrier for "${entry.name}", and it is no longer a dependency.`,
    );
  }
  if (entry.reason === undefined || entry.reason.length < 60) {
    fail('stale-allowlist', `the allowlist entry for "${entry.name}" has no usable reason.`);
  }
}

// ── Report ──────────────────────────────────────────────────────────────────

const CATEGORY_TITLES = {
  ai: '⛔ CHARTER RULE 2 — no AI, none',
  telemetry: '⛔ CHARTER RULE 3 — nothing phones home',
  network: '⛔ CHARTER RULE 3 — no HTTP client outside ronin-link',
  'stale-allowlist': '⛔ THE ALLOWLIST HAS AN ENTRY THAT OUTLIVED ITS REASON',
};

for (const note of notes) process.stdout.write(`  note: ${note}\n`);

if (problems.length === 0) {
  process.stdout.write(
    `denylist: clean — ${cargoNames.length} crates, ${npmNames.length} npm packages, ` +
      `${workspaceMembers.size} workspace members checked\n`,
  );
  process.exit(0);
}

process.stderr.write('\n');
for (const category of Object.keys(CATEGORY_TITLES)) {
  const found = problems.filter((p) => p.category === category);
  if (found.length === 0) continue;
  process.stderr.write(`${CATEGORY_TITLES[category]}\n`);
  for (const problem of found) process.stderr.write(`  · ${problem.detail}\n`);
  process.stderr.write('\n');
}
process.stderr.write(`denylist: ${problems.length} problem(s). The build stops here.\n`);
process.exit(1);
