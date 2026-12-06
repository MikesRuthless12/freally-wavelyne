#!/usr/bin/env node
/**
 * The charter gate: **no AI, no telemetry, and no HTTP client outside
 * `wavelyne-link`.**
 *
 * ⛔ Charter rules 2 and 3 are the two claims Wavelyne will be judged on, and they
 * are the two a README cannot defend. "It contains no AI" and "it does not
 * phone home" are properties of the dependency graph, and this script is what
 * makes them properties rather than promises.
 *
 * It fails the build on:
 *   1. any ML or inference runtime, in either lockfile;
 *   2. any model file extension anywhere in the tree;
 *   3. any analytics, telemetry or crash-reporting SDK;
 *   4. any HTTP client reachable from a Wavelyne crate other than `wavelyne-link`.
 *
 * ⚠ (4) is a graph question, not a name question. It cuts the allowlisted
 * carriers out of the dependency graph and then asks what is still reachable —
 * so `reqwest`, which Tauri links for its own asset protocol, does not read as
 * Wavelyne making an HTTP request, while `reqwest` added to `wavelyne-audio` does.
 *
 * ⛔ Every allowlist entry carries a reason, and a second pass fails when an
 * entry outlives the dependency it excuses. An allowlist nobody prunes stops
 * being an allowlist and becomes a hole.
 *
 * Exit code 0 = clean. Anything else = the build stops.
 */

import { statSync } from 'node:fs';

import { ROOT, cargoGraph, cargoLockNames, npmLockPackages, repoPath, walk } from './lib/files.mjs';
import { reportByCategory } from './lib/gate.mjs';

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
const HTTP_CLIENTS = new Set([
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
]);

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
const NETWORK_CRATE = 'wavelyne-link';

// ─────────────────────────────────────────────────────────────────────────────
// The allowlist
// ─────────────────────────────────────────────────────────────────────────────

/**
 * ⛔ Every entry needs a reason a stranger can evaluate, and every entry is
 * checked for staleness below. "It was already there" is not a reason.
 *
 * `carrier` entries are different in kind from the rest: they do not say "this
 * dependency is fine", they say "reaching **this named package** through that
 * one is not Wavelyne's doing".
 *
 * ⛔ **The carrier cuts ONE EDGE, not the whole subtree.** Removing the carrier
 * node entirely was the first attempt and it is a hole: everything Tauri
 * depends on would become invisible, so the day Tauri picks up `ureq` — or
 * somebody enables `tauri-plugin-http` — it passes silently, with no entry, no
 * reason and no staleness check. Cutting `tauri → reqwest` leaves the rest of
 * Tauri's subtree in the graph, so a *different* client under Tauri still
 * fails and still has to be argued for here by name.
 */
const ALLOWLIST = [
  {
    name: 'reqwest',
    category: 'http-client',
    carrier: 'tauri',
    reason:
      'Tauri 2 links reqwest into every app for its own asset protocol — it is not optional and no Wavelyne crate calls it. ⚠ Until TASK-128 this was the whole story; the updater below is now the second carrier and it is a DELIBERATE exception rather than an incidental one. If reqwest ever appears under a third carrier, that is the real finding.',
  },
  {
    // ⛔⛔ **THE ONE DELIBERATE EXCEPTION TO CHARTER RULE 3 — TASK-128, § F-32.**
    //
    // ▶ This entry is different in kind from the `tauri` ones above it. Those
    // say *"Tauri links this and we never call it"*. This one says **"Wavelyne
    // calls it, on purpose, and here is everything that bounds it"** — so it is
    // written out in full rather than pointing at another entry.
    name: 'reqwest',
    category: 'http-client',
    carrier: 'tauri-plugin-updater',
    reason:
      'THE AUTO-UPDATER, and the only outbound connection the application shell makes — roadmap TASK-128, build spec § F-32, owner-sanctioned. ⛔ What bounds it: ONE endpoint, HTTPS only, pinned by a test in wavelyne_app::update; the request is a GET for a static latest.json and carries nothing about the user, the machine or the project; it happens only when the producer presses Check for updates, or at launch when updateCheckAtLaunch is true in the stored document — which Rust READS rather than being told, so a tampered front end cannot open the socket; the plugin JS bridge is ungranted, so the page can reach it only through update_check and update_install; and every artifact is MiniSign-verified before it is installed. ⚠ If a SECOND endpoint, a non-HTTPS one, or a check with no user action appears, this entry is the lie and the gate is right to be re-read.',
  },
  {
    // ⛔⛔ **THE SECOND DELIBERATE EXCEPTION TO CHARTER RULE 3 — TASK-868, by the owner's answer
    // of 2026-11-14 (TASK-800 (j)) and of 2026-11-16 (*"Opt-in download + files"*).**
    //
    // ▶ Like the updater's entry above it, this one says **"Wavelyne calls it, on purpose, and
    // here is everything that bounds it"**. It is also the door TASK-872's Downloads uses: one
    // crate, so the whole surface is read in one sitting.
    name: 'reqwest',
    category: 'http-client',
    carrier: 'wavelyne-fetch',
    reason:
      'A FILE THE PRODUCER ASKED FOR — roadmap TASK-868 (the correction curve of a headphone model from the open AutoEq project), owner-sanctioned. ⛔ What bounds it: the hosts are a constant in wavelyne-fetch (raw.githubusercontent.com), checked from the parsed address before a socket exists, HTTPS only, no port, name, query or fragment, and no redirect is followed; the body is capped while it arrives and the request times out; the address is never named by the page — wavelyne_app::headphones::model_url answers one only for a model on the bundled list, at one pinned commit; and nothing is fetched unless the STORED preference headphoneDownloads is literally true (wavelyne_app::headphones::may_fetch), off by default. The request is a GET for a static text file and carries nothing about the user, the machine or the project. The same reqwest the updater links (rustls, no OpenSSL): no package is added to the graph. ⛔ Since 2026-12-05 the app links it nowhere: headphone curves come only from the producer’s own file (the owner’s choice; Sonarworks US 10,021,484 B2), and TASK-872’s Downloads became links. The crate is kept, with its tests.',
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
function isClient(name) {
  return HTTP_CLIENTS.has(name.toLowerCase());
}

/** The allowlist entry for a package, if there is one. */
function allowedFor(name, category) {
  return ALLOWLIST.find((entry) => entry.name === name && entry.category === category);
}

// ── 1 + 3: names in the two lockfiles ───────────────────────────────────────

const cargoNames = cargoLockNames();
const npmNames = [...new Set(npmLockPackages().map((entry) => entry.name))];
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

// ⚠ This walk deliberately includes files `.gitignore` excludes. A model blob
// is a model blob whether or not it would be committed, and "it is only in my
// working tree" is not a defence anybody outside would accept.
for (const path of walk(ROOT)) {
  const lower = path.toLowerCase();
  const extension = MODEL_FILE_EXTENSIONS.find((ext) => lower.endsWith(ext));
  if (extension !== undefined) {
    const size = statSync(path).size;
    fail('ai', `${repoPath(path)}: a model file (${extension}, ${size} bytes)`);
  }
}

// ── 4: HTTP clients, as a graph question ────────────────────────────────────

const metadata = cargoGraph();
const nameOf = new Map(metadata.packages.map((p) => [p.id, p.name]));

/**
 * The resolve graph with each allowlisted `carrier → name` edge removed.
 *
 * ⛔ One edge per entry. See the ALLOWLIST comment: cutting the carrier node
 * would hide everything beneath it, and "everything beneath Tauri" is most of
 * the graph.
 */
const cutEdges = new Set(
  ALLOWLIST.filter((entry) => entry.carrier !== undefined).map(
    (entry) => `${entry.carrier}\u0000${entry.name}`,
  ),
);

const edges = new Map(
  metadata.resolve.nodes.map((node) => {
    const from = nameOf.get(node.id);
    return [
      node.id,
      node.deps
        .map((dep) => dep.pkg)
        .filter((id) => !cutEdges.has(`${from}\u0000${nameOf.get(id)}`)),
    ];
  }),
);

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
    if (name === undefined || !isClient(name)) continue;
    fail(
      'network',
      `${memberName} can reach the HTTP client "${name}" — only ${NETWORK_CRATE} may. ` +
        'If this is a new dependency, it is in the wrong crate. If something else now pulls it in, ' +
        'that needs its own allowlist entry naming the carrier and the reason.',
    );
  }
}

// npm side: the front end must not carry a client of its own either.
for (const name of npmNames) {
  if (isClient(name) && allowedFor(name, 'http-client') === undefined) {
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
  network: '⛔ CHARTER RULE 3 — no HTTP client outside wavelyne-link',
  'stale-allowlist': '⛔ THE ALLOWLIST HAS AN ENTRY THAT OUTLIVED ITS REASON',
};

if (problems.length === 0) {
  process.stdout.write(
    `denylist: clean — ${cargoNames.length} crates, ${npmNames.length} npm packages, ` +
      `${workspaceMembers.size} workspace members checked\n`,
  );
  process.exit(0);
}

reportByCategory('denylist', CATEGORY_TITLES, problems);
process.exit(1);
