#!/usr/bin/env node
/**
 * § F-30 — the verified-free credits page, and the licence gate behind it.
 *
 * Walks `Cargo.lock` (via `cargo metadata`) and `package-lock.json`, reads every
 * dependency's licence, and emits two generated files:
 *
 *   · `src/assets/credits.generated.json` — what Settings → Credits renders
 *   · `THIRD-PARTY-NOTICES.md`            — what `LICENSE` points at
 *
 * ⛔ **Never edited by hand.** The in-app credits page is the evidence behind
 * "100 % free forever, no AI", and it *will* get quoted back at us. Generating
 * it from the actual dependency graph is what stops it drifting from what is
 * actually linked — a hand-maintained list is a list that is wrong by the
 * second release.
 *
 * ⛔ **"Unknown" is a failure, not a warning.** A dependency whose licence
 * cannot be read is exactly how a copyleft crate gets in wearing no label.
 *
 * ⛔ **Copyleft is denied here by name.** `cargo deny` denies it by omission —
 * v2 removed `licenses.deny` and made the allowlist exhaustive — which is
 * correct but silent, and it never sees the npm tree at all. This script says
 * it out loud, over both halves of the product. See `deny.toml`.
 *
 * Flags:
 *   `--check`  verify the generated files match a fresh generation (the drift
 *              gate, same shape as the ts-rs bindings check) and do not write.
 *   `--for <dir> --name <product> --source <repo@tag> --out <file>`
 *              ⛔ a BUNDLED PLUGIN's notices, not Wavelyne's — TASK-361B (owner,
 *              2026-10-30: *"generate MIDI Master's notices here, this once"*).
 *              The same gate over `<dir>`'s `Cargo.lock` and `package-lock.json`,
 *              written as ONE notices file to `<file>`, and nothing of
 *              Wavelyne's own: neither generated file is touched, and
 *              Wavelyne's SDK, data and artwork rows and its two category
 *              guards (which are about Wavelyne's graph) are left out. With
 *              `--check`, `<file>` is compared instead of written.
 *              ⛔ **Whose allowlist**: the plugin's own `deny.toml` at that tag —
 *              its licence decisions are its own, and its own CI held its
 *              graph to them — with **this** script's copyleft denials
 *              (`DENIED_PREFIXES`) over it, because Wavelyne's installer is
 *              what carries it. ▶ Found the first time it ran (2026-10-30):
 *              MIDI Master's `webpki-roots` is CDLA-Permissive-2.0, which its
 *              `deny.toml` allows and Wavelyne's allows for `webpki-root-certs`
 *              alone.
 */

import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';

import { ROOT, cargoGraph, npmLockPackages } from './lib/files.mjs';
import { repositoryOnlySection, uncredited, vanished } from './lib/repository-only.mjs';
const CREDITS_JSON = join(ROOT, 'src', 'assets', 'credits.generated.json');
const NOTICES_MD = join(ROOT, 'THIRD-PARTY-NOTICES.md');

const CHECK_ONLY = process.argv.includes('--check');

/**
 * ⛔ **`--for`: the bundled plugin whose notices are wanted, or `undefined`
 * for Wavelyne's own.** Every one of its four values is required: a notices
 * file that does not say whose it is and where it came from discharges nothing.
 *
 * @returns {{ tree: string, name: string, source: string, out: string } | undefined}
 */
function pluginFlags() {
  const value = (flag) => {
    const at = process.argv.indexOf(flag);
    const given = at === -1 ? undefined : process.argv[at + 1];
    return given === undefined || given.startsWith('--') ? undefined : given;
  };
  if (!process.argv.includes('--for')) return undefined;
  const flags = {
    tree: value('--for'),
    name: value('--name'),
    source: value('--source'),
    out: value('--out'),
  };
  const missing = Object.entries(flags).filter(([, given]) => given === undefined);
  if (missing.length > 0) {
    process.stderr.write(
      `\n⛔ --for needs --for <dir> --name <product> --source <repo@tag> --out <file>; ` +
        `${missing.map(([key]) => key).join(', ')} not given.\n`,
    );
    process.exit(1);
  }
  return { ...flags, tree: resolve(flags.tree), out: resolve(flags.out) };
}

const PLUGIN = pluginFlags();

// ─────────────────────────────────────────────────────────────────────────────

/**
 * ⛔ **`deny.toml` is the single source of the allowlist**, parsed here rather
 * than copied.
 *
 * The two files genuinely need two *readers* — `cargo deny` cannot see
 * `package-lock.json`, and this script cannot read a crate's licence *file* —
 * but that is an argument for two readers, not two lists. When they were two
 * lists they drifted immediately: seven identifiers were allowed here and
 * absent there, so a crate under `0BSD` passed the fast gate on every
 * `ci:local` run and failed the slow one at the phase gate.
 *
 * ⚠ Read once, into `DENY_TOML`, and both parsers below take the text — the
 * allowlist was re-read and re-parsed once per `NPM_ONLY` entry.
 *
 * ⚠ With `--for`, the bundled plugin's own (see the header); `DENIED_PREFIXES`
 * still refuses every copyleft licence over it.
 */
const DENY_TOML = readFileSync(join(PLUGIN?.tree ?? ROOT, 'deny.toml'), 'utf8');

function allowedFromDenyToml(toml) {
  const block = /\[licenses\][\s\S]*?\nallow = \[([\s\S]*?)\n\]/.exec(toml);
  if (block === null) {
    throw new Error('deny.toml has no [licenses] allow list — this gate cannot run without it');
  }
  const names = [...block[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]);
  if (names.length < 5) {
    throw new Error(`only ${names.length} licences parsed from deny.toml — the parser is broken`);
  }
  return names;
}

/**
 * Licences that appear only in the npm tree, which `cargo deny` never sees and
 * which therefore have no business in `deny.toml`.
 *
 * ⚠ Every entry needs a reason, exactly like the denylist's allowlist. These
 * are all permissive or public-domain; none carries an obligation a closed
 * binary cannot meet.
 */
const NPM_ONLY = {
  'MIT-0': 'MIT with the attribution clause removed. Strictly more permissive than MIT.',
  '0BSD': 'BSD with the attribution clause removed. Public-domain-equivalent.',
  'BlueOak-1.0.0':
    'A plain-language permissive licence; no copyleft, no attribution requirement in binaries.',
  'CC-BY-4.0': 'Attribution only. Used by documentation and data files, never by code that links.',
  'Python-2.0': 'The PSF licence. Permissive, and reached only through build tooling.',
  WTFPL: 'A public-domain dedication with a rude name. Permissive.',
  // ⛔ Fonts only (owner, 2026-11-02, TASK-390, PRD Q9): the Bravura music font
  // inside VexFlow, named as a DATA row below. ⚠ A code package under OFL
  // would pass here too, so a new one is a question for the owner, not a row.
  'OFL-1.1':
    'The SIL Open Font License 1.1, accepted for fonts only: bundling and embedding are allowed, ' +
    'in free or sold software, and the font is never sold on its own.',
  // ⛔ The owner, 2026-12-04: Wavelyne is AGPL-3.0-only, with a closed-source commercial licence
  // on request. ⚠ A third party's AGPL package would pass here too, so a new one is a question
  // for the owner, not a row.
  'AGPL-3.0-only':
    "Wavelyne's own crates, the front-end package and its own art (since 2026-12-04). Not third party.",
  // ⚠ The owner's own crates from Freally MIDI Master, at the shared tag before it switches to
  // AGPL-3.0-only in its own session. Not third party.
  'LicenseRef-AllRightsReserved':
    "The owner's own shared crates from Freally MIDI Master, before their AGPL-3.0 tag. Not third party.",
};

const ALLOWED_BY_DENY = allowedFromDenyToml(DENY_TOML);
const ALLOWED = new Set([...ALLOWED_BY_DENY, ...Object.keys(NPM_ONLY)]);

/**
 * ⛔⛔ **`deny.toml`'s PER-CRATE exceptions, which this gate must honour too.**
 *
 * ▶ `cargo deny` supports two ways to permit a licence: `licenses.allow`, which
 * is global, and `licenses.exceptions`, which names one crate. This gate read
 * only the first — so a licence correctly scoped to one crate over there was
 * reported as forbidden over here, and the only way to make both green was to
 * widen the global allowlist. ⚠ That is the gate arguing the project into the
 * *less* precise of two tools, which is exactly backwards.
 *
 * ⚠ Parsed rather than imported because this file reads `deny.toml` as text
 * already (see `DENY_TOML`) and a TOML parser would be a dependency for two
 * lines.
 *
 * @returns {Map<string, Set<string>>} crate name → the licences it alone may use
 */
function exceptionsFromDenyToml(toml) {
  const block = /\nexceptions = \[([\s\S]*?)\]\s*\n/.exec(toml);
  const out = new Map();
  if (block === null) return out;
  for (const entry of block[1].matchAll(/\{([^}]*)\}/g)) {
    const crate = /crate\s*=\s*"([^"]+)"/.exec(entry[1])?.[1];
    if (crate === undefined) continue;
    const allowed = [...entry[1].matchAll(/"([^"]+)"/g)]
      .map((match) => match[1])
      .filter((name) => name !== crate);
    out.set(crate, new Set(allowed));
  }
  return out;
}

const EXCEPTIONS = exceptionsFromDenyToml(DENY_TOML);

/**
 * ⛔ Denied by name, with the reason. Matched against every identifier in a
 * licence expression, so `GPL-3.0-or-later` and `(MIT OR GPL-2.0)` both trip.
 */
const DENIED_PREFIXES = [
  // ⛔ Since 2026-12-04 Wavelyne is AGPL-3.0-only (the owner), so copyleft is no longer the
  // problem; a licence the AGPL-3.0 cannot be combined with is. GPL-3.0 combines under § 13 of
  // both, and LGPL and GPL-2.0-or-later convert upward; GPL-1.0 and GPL-2.0 *only* do not.
  [/^GPL-1\.0/, 'GPL-1.0 cannot be combined with the AGPL-3.0'],
  [/^GPL-2\.0(-only)?$/, 'GPL-2.0 only cannot be combined with the AGPL-3.0'],
  ['SSPL-', 'not copyleft in the usual sense, and just as unusable'],
  [
    'CC-BY-NC',
    'non-commercial — Wavelyne’s users may release commercially, and a NC dependency makes that a lie',
  ],
  ['CC-BY-SA', 'share-alike'],
  ['BUSL-', 'source-available with a commercial-use restriction'],
  ['Elastic-', 'source-available with a commercial-use restriction'],
];

// ⚠ Identifiers are split out of the expression rather than substring-searched, so a rule never
// matches inside `Apache-2.0 WITH GPL-3.0-linking-exception`.

const problems = [];
const fail = (detail) => problems.push(detail);

/**
 * Evaluates a licence expression.
 *
 * ⛔ **`AND` and `OR` are not the same thing, and treating them the same is how
 * a copyleft dependency walks through this gate.** `MIT OR GPL-3.0` is a
 * choice — we take MIT and we are done. `MIT AND GPL-3.0` is a conjunction:
 * **both** apply, and the GPL half applies whatever we would prefer. An earlier
 * version split on both operators and passed as soon as *one* part was allowed,
 * so `MIT AND GPL-3.0` came back `{ ok: true, taken: 'MIT' }`.
 *
 * ⚠ Conjunctions are already in this graph: `(MIT OR Apache-2.0) AND
 * Unicode-3.0`, `Apache-2.0 AND MIT`, and `ring`'s own `Apache-2.0 AND ISC`.
 *
 * The grammar handled is the one crates.io and npm actually use: `OR`, `AND`,
 * one level of parentheses, `WITH` exceptions, and Cargo's pre-SPDX `/` — which
 * means OR and is still everywhere.
 */

/** One licence identifier, or a `WITH` exception attached to one. */
function isAllowed(identifier) {
  return ALLOWED.has(identifier.trim());
}

function deniedReason(identifier) {
  const part = identifier.trim();
  const denied = DENIED_PREFIXES.find(([rule]) =>
    rule instanceof RegExp ? rule.test(part) : part.startsWith(rule),
  );
  return denied === undefined ? null : `${part} — ${denied[1]}`;
}

/**
 * Splits on the *lowest-precedence* operator present, outside parentheses.
 * SPDX binds `AND` tighter than `OR`, so `OR` is split first.
 */
function splitTop(expression, operators) {
  const parts = [];
  let depth = 0;
  let current = '';
  const tokens = expression.split(/(\s+|\(|\))/);
  for (const token of tokens) {
    if (token === '(') depth += 1;
    if (token === ')') depth -= 1;
    if (depth === 0 && operators.includes(token.trim().toUpperCase()) && token.trim() !== '') {
      parts.push(current);
      current = '';
      continue;
    }
    current += token;
  }
  parts.push(current);
  return parts.map((part) => part.trim()).filter((part) => part !== '');
}

/** Strips one layer of wrapping parentheses, if the whole expression is wrapped. */
function unwrap(expression) {
  const trimmed = expression.trim();
  if (!trimmed.startsWith('(') || !trimmed.endsWith(')')) return trimmed;
  let depth = 0;
  for (let i = 0; i < trimmed.length; i += 1) {
    if (trimmed[i] === '(') depth += 1;
    else if (trimmed[i] === ')') {
      depth -= 1;
      if (depth === 0 && i !== trimmed.length - 1) return trimmed; // "(a) AND (b)"
    }
  }
  return trimmed.slice(1, -1).trim();
}

/**
 * @param {string} expression the SPDX expression
 * @param {string} [name] the crate, so `deny.toml`'s per-crate exceptions apply
 * @returns `{ ok: true, taken }` where `taken` names the licence we rely on, or
 *          `{ ok: false, reason }`.
 */
function evaluate(expression, name) {
  if (expression === undefined || expression === null || String(expression).trim() === '') {
    return { ok: false, reason: 'no licence could be read at all' };
  }
  const result = evaluateNode(String(expression));
  if (result.ok) return result;

  // ⛔ **The exception is consulted LAST and is scoped to one crate.** A licence
  // that is fine for `webpki-root-certs` is not thereby fine for anything else,
  // which is the whole reason it is an exception rather than an allowlist line.
  const only = name === undefined ? undefined : EXCEPTIONS.get(name);
  if (only !== undefined) {
    const leaf = String(expression).replace(/\s+/g, ' ').trim();
    // ⛔⛔ **AND IT CAN NEVER REACH A DENIED LICENCE.**
    //
    // ▶ `deny.toml` states why this script exists at all: cargo-deny's silence
    // over a copyleft crate is the dangerous failure, so the explicit denial
    // "lives now in `check-licences.mjs`". ⚠ The exception branch was consulted
    // *after* `evaluateNode` failed — and `evaluateNode` is where
    // `DENIED_PREFIXES` lives — so `exceptions = [{ crate = "x", allow =
    // ["GPL-3.0"] }]` made this gate answer `{ ok: true }` for a GPL crate, and
    // cargo-deny would have accepted the same line. One config edit reopened the
    // route this file was written to close, with no message anywhere.
    //
    // ⛔ An exception may waive an *unrecognised* licence. It may not waive a
    // refused one; that is a conversation, not a config entry.
    const refused = deniedReason(leaf);
    if (refused !== null) {
      return {
        ok: false,
        reason:
          `${refused}. ⛔⛔ deny.toml lists an exception for "${String(name)}" allowing ` +
          `"${leaf}", and an exception CANNOT waive a denied licence — see DENIED_PREFIXES. ` +
          'Remove the crate or remove the exception.',
      };
    }
    if (only.has(leaf)) {
      return { ok: true, taken: leaf };
    }
  }
  return { ok: false, reason: result.reason };
}

function evaluateNode(expression) {
  const node = unwrap(expression);

  // OR first — lowest precedence. `/` is Cargo's old spelling of OR.
  const alternatives = splitTop(node, ['OR']).flatMap((part) =>
    part.includes('/') && !part.includes('(') ? part.split('/') : [part],
  );
  if (alternatives.length > 1) {
    const satisfied = alternatives.map((alt) => evaluateNode(alt)).filter((r) => r.ok);
    if (satisfied.length > 0) return satisfied[0];
    // ⚠ Every branch of an OR is unusable — report the copyleft one if there is
    // one, because that is the informative half of the message.
    for (const alt of alternatives) {
      const reason = deniedReason(alt);
      if (reason !== null) return { ok: false, reason };
    }
    return { ok: false, reason: `no branch of "${node}" is on the allowlist` };
  }

  // AND next — **every** term must be acceptable.
  const conjuncts = splitTop(node, ['AND']);
  if (conjuncts.length > 1) {
    const results = conjuncts.map((term) => evaluateNode(term));
    const failed = results.find((r) => !r.ok);
    if (failed !== undefined) {
      return {
        ok: false,
        reason: `${failed.reason} (in the conjunction "${node}" — every term of an AND applies)`,
      };
    }
    // The obligations co-apply, so the notices record all of them.
    return { ok: true, taken: results.map((r) => r.taken).join(' AND ') };
  }

  // A leaf: possibly `Apache-2.0 WITH LLVM-exception`.
  const leaf = node.replace(/\s+/g, ' ').trim();
  // ⛔⛔ **The denial is asked FIRST, and an allowlist cannot answer it.** ▶
  // 369.2 (D-3): the allowlist was read first, so with `--for` — whose
  // allowlist is the bundled plugin's own `deny.toml` — a plugin that allowed
  // `GPL-3.0` carried a GPL-3.0 package into Wavelyne's installer, every gate
  // green. The header promises the denials sit on top; now they do.
  const reason = deniedReason(leaf);
  if (reason !== null) return { ok: false, reason };
  if (isAllowed(leaf)) return { ok: true, taken: leaf };
  const withBase = /^(.+?)\s+WITH\s+/i.exec(leaf);
  if (withBase !== null && isAllowed(withBase[1])) return { ok: true, taken: leaf };
  return { ok: false, reason: `"${leaf}" is not on the allowlist` };
}

// ── § F-30's six categories ─────────────────────────────────────────────────

/**
 * ⛔ **The six categories § F-30 requires, declared once and used everywhere.**
 *
 * *"Never omit a category — Rust crates, npm packages, the VST3 SDK, codecs,
 * icon sets, and the owner-supplied artwork all appear."* Until this list
 * existed the graph carried exactly **three** kinds — `crate`, `npm`, `asset` —
 * so three of the six were present only as indistinguishable rows in a
 * 926-line list, and the credits page never rendered `kind` at all. The
 * requirement was unmet in a way nothing could see: the components *were*
 * there, and no reader could tell.
 *
 * ⛔ **The notices tables are built from this list**, not from a literal
 * `['crate', 'npm', 'asset']` written beside it. That literal was the trap — a
 * new kind that nobody thought to add to it would have dropped every entry
 * carrying it out of `THIRD-PARTY-NOTICES.md` in silence, with every gate
 * green. The coverage guard below refuses to write when the grouped rows and
 * the credits disagree, so that drop cannot happen quietly.
 *
 * ⚠ The order is the order they render in, in both files: the SDK and the
 * codecs first because they are the components a reader comes here doubting,
 * then the bulk, then the owner's own artwork.
 */
const CREDIT_KINDS = [
  { id: 'sdk', title: 'Plug-in SDKs' },
  { id: 'codec', title: 'Audio codecs' },
  { id: 'crate', title: 'Rust crates' },
  { id: 'iconset', title: 'Icon sets' },
  { id: 'npm', title: 'npm packages' },
  { id: 'asset', title: 'Artwork and assets' },
];

/**
 * ⛔ **A component is RE-LABELLED, never listed twice.**
 *
 * The codecs and the icon set are ordinary entries in the two lockfiles; what
 * was missing is that a reader could not tell which rows they were. The fix is
 * to change the `kind` of the row that is already there — appending a second
 * row would put the same component on the page twice, and a duplicate on the
 * page that *is* the evidence behind "100 % free forever" is precisely the kind
 * of thing that gets quoted back at us.
 *
 * ⚠ Keyed `<kind>:<name>`, so a crate and an npm package of the same name
 * cannot collide. Every key must match something in the graph — `the
 * re-label matches nothing` below fails the build when a component named here
 * leaves the tree, on the same argument `check-denylist.mjs` makes about its
 * own allowlist: an exemption whose subject is gone is a lie nobody notices.
 */
const RELABELLED = new Map([
  ['crate:vst3', 'sdk'],
  ['crate:com-scrape-types', 'sdk'],
  ['crate:flacenc', 'codec'],
  ['crate:opus-pure', 'codec'],
  ['crate:rusty_mp3', 'codec'],
  ['crate:rusty_vorbis', 'codec'],
  ['npm:lucide-react', 'iconset'],
]);

/** Every `<kind>:<name>` key in [[RELABELLED]] that actually matched a dependency. */
const relabelsUsed = new Set();

function categorise(dependency) {
  const key = `${dependency.kind}:${dependency.name}`;
  const kind = RELABELLED.get(key);
  if (kind === undefined) return dependency;
  relabelsUsed.add(key);
  return { ...dependency, kind };
}

// ── The Rust half ───────────────────────────────────────────────────────────

function rustDependencies() {
  // ⚠ With `--for`, the bundled plugin's tree, `--locked` so its own
  // `Cargo.lock` is read and never re-resolved — through `cargoGraph`, whose
  // flag set is the one both gates share.
  const metadata = cargoGraph(
    PLUGIN === undefined ? undefined : { root: PLUGIN.tree, locked: true },
  );
  const members = new Set(metadata.workspace_members);
  const shipped = shippedCrates(metadata);
  return metadata.packages
    .filter((p) => !members.has(p.id))
    .map((p) => ({
      kind: 'crate',
      name: p.name,
      version: p.version,
      licence: p.license ?? (p.license_file != null ? 'LicenseRef-file' : undefined),
      authors: p.authors ?? [],
      url: p.repository ?? `https://crates.io/crates/${p.name}`,
      ...(shipped.has(p.id) ? {} : { dev: true }),
    }));
}

/**
 * ⛔⛔ **THE CRATES WHAT SHIPS REACHES** — C4 (488.2): every package the workspace's members
 * reach through normal and build edges (`cargo tree -e normal,build --target all`'s graph), so
 * a crate only a dev-dependency brings in — a test's QR reader and the seven crates under it —
 * is marked *(build only)* and never counted in what ships, as the npm half's `dev` is. ⚠ Build
 * dependencies count as shipped, on the side of naming too much: their output is compiled in.
 * ⛔ A graph with no resolve is a failure, never "everything ships" in silence.
 *
 * @returns {Set<string>} the package ids reached
 */
function shippedCrates(metadata) {
  const shipped = new Set();
  if (metadata.resolve === null || metadata.resolve === undefined) {
    fail('cargo metadata answered no resolve graph, so what ships cannot be told from the rest');
    return shipped;
  }
  const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
  const stack = [...metadata.workspace_members];
  while (stack.length > 0) {
    const id = stack.pop();
    if (shipped.has(id)) continue;
    shipped.add(id);
    for (const dep of nodes.get(id)?.deps ?? []) {
      // ⚠ An edge with no kinds named is cargo's older shape: a normal one.
      const kinds = dep.dep_kinds ?? [{ kind: null }];
      if (kinds.some((each) => each.kind !== 'dev')) stack.push(dep.pkg);
    }
  }
  return shipped;
}

// ── The npm half ────────────────────────────────────────────────────────────

function npmDependencies() {
  // ⚠ With `--for`, the bundled plugin's own `package-lock.json`.
  return npmLockPackages(PLUGIN?.tree).map((entry) => ({ kind: 'npm', authors: [], ...entry }));
}

// ── The owner-supplied half ─────────────────────────────────────────────────

/**
 * ⛔ § F-30: never omit a category. The artwork and the in-house assets are as
 * much a part of "what is this made of" as the crates are, and they are the
 * part a generated list would miss.
 */
const OWNER_ASSETS = [
  {
    kind: 'asset',
    name: 'Freally Wavelyne application icon',
    version: '1',
    licence: 'AGPL-3.0-only',
    authors: ['Mike Weaver'],
    url: 'images/icon-main.png',
    note:
      'Owner-supplied, generated with ChatGPT: Freally Handscore’s icon, ' +
      'Wavelyne’s since 2026-11-17. Usable commercially; copyright ' +
      'ownership is unlikely and trademark is the protection that applies. ' +
      'See ATTRIBUTION.md.',
  },
  {
    kind: 'asset',
    name: 'Freally Wavelyne splash animation',
    version: '1',
    licence: 'AGPL-3.0-only',
    authors: ['Mike Weaver'],
    url: 'images/freally-logo-gif.gif',
    note: 'Owner-supplied, generated with ChatGPT. See ATTRIBUTION.md.',
  },
  // ⚠ The status strip's mark is no entry of its own since 2026-11-17: it is drawn from the
  // application icon above (`scripts/lib/status-logo.mjs`).
  // ⛔ Phase M3 (TASK-371): Freally Handscore's stage came with its own art, in
  // no lockfile — so named here, where § F-30 says it must be.
  {
    kind: 'asset',
    name: 'The stage’s instrument and hand models',
    version: '1',
    licence: 'AGPL-3.0-only',
    authors: ['Mike Weaver'],
    url: 'public/models/manifest.json',
    note:
      'The glTF models of public/models/ (each named with its sha256 in its manifest.json) — the ' +
      'pianos and the other keyboards (the synth among them), the guitars and basses, the pick, ' +
      'the music stand, the pad controller, the drum kit, the hands and the other families’ ' +
      'instruments — made in Freally Handscore by its own Blender scripts (its art/blender/), ' +
      'every shape and texture computed there: no scan, photo, model or texture borrowed, no ' +
      'maker’s logo or trade dress. Carried byte for byte from Handscore. See ATTRIBUTION.md.',
  },
  {
    kind: 'asset',
    name: 'The stage’s studio light',
    version: '1',
    licence: 'AGPL-3.0-only',
    authors: ['Mike Weaver'],
    url: 'public/env/manifest.json',
    note:
      'Two environment maps, one a theme (public/env/studio_dark.hdr, studio_light.hdr): a room ' +
      'and its softboxes rendered by Freally Handscore’s own Blender script (art/blender/studio.py). ' +
      'No borrowed HDRI. See ATTRIBUTION.md.',
  },
  {
    kind: 'asset',
    name: 'Freally Wavelyne panel glyphs and wordmark',
    version: '1',
    licence: 'AGPL-3.0-only',
    authors: ['Mike Weaver'],
    url: 'src/components/glyphs/geometry.ts',
    note:
      'Drawn by arithmetic from the design tokens — the panel glyphs in ' +
      'src/components/glyphs, and the fallback mark in scripts/generate-icon.mjs. ' +
      'Nothing traced, no icon-pack glyph, no font.',
  },
];

/**
 * ⛔ **The plug-in SDK, which is in no lockfile and must still be named.**
 *
 * `docs/legal/vst3-sdk.md` § 5 records that the MIT notice is discharged in
 * `THIRD-PARTY-NOTICES.md` and in `credits.generated.json` *"because they are
 * in the graph"*. ⚠ **They were not.** What the graph carries is the binding
 * crate — `vst3 0.3.0 | MIT OR Apache-2.0` — and a reader of either generated
 * file found neither the SDK's name nor the notice its licence asks for. The
 * legal doc described a state of affairs that did not exist, and § F-30 names
 * the VST3 SDK as one of the six categories that must appear. Both are fixed
 * by the row below and by re-labelling the two binding crates `sdk`.
 *
 * ⚠ **The version is the SDK revision the binding was generated from**, not a
 * crates.io version: `vst3 0.3.0`'s own `SDKVersionString` is `"VST 3.8.0"`,
 * which is the chain of custody `docs/legal/vst3-sdk.md` § 2 walks and pins.
 * Wavelyne vendors no SDK source and takes no trademark grant — see § 4 of that
 * file, which is why nothing here is a logo and nothing is a product name.
 */
const PLUGIN_SDKS = [
  {
    kind: 'sdk',
    name: 'VST 3 Plug-In SDK',
    version: '3.8.0',
    licence: 'MIT',
    authors: ['Steinberg Media Technologies GmbH'],
    url: 'docs/legal/vst3-sdk.md',
    note:
      'Copyright (c) 2025, Steinberg Media Technologies GmbH — reproduced here because the MIT ' +
      'licence asks for exactly that and nothing more. Wavelyne ships no SDK source: the interfaces ' +
      'reach this binary through the pre-generated bindings inside the vst3 crate, revision ' +
      'v3.8.0_build_66. Read from the licence file itself and recorded in docs/legal/vst3-sdk.md.',
  },
];

/**
 * ⛔ **Third-party data compiled into a crate, which no lockfile names.**
 *
 * ▶ Phase M1 (TASK-315): `wavelyne-score` (Freally Handscore's core) compiles
 * in the Carnegie Mellon Pronouncing Dictionary — the lyric tools' syllables,
 * stresses and rhymes. Its licence is the two-clause BSD, with CMU's own
 * acknowledgement paragraph, and its second clause asks that a binary carry the
 * notice: this row, and the licence's full text beside the data it covers.
 *
 * ⚠ **Listed as an asset**, one of § F-30's six categories (data compiled into
 * the binary is an asset), so the credits page names it with no seventh
 * category and no new label in 18 languages.
 */
const DATA = [
  // ⛔ TASK-LEGAL1 (2026-12-04): MIDI Master's `engine` crate, linked here, compiles in
  // `engine/data/humanize/groove.json` — statistics measured from the Groove MIDI Dataset, CC BY
  // 4.0 — and Wavelyne's notices did not credit it. CC BY asks for the credit, the licence and
  // what was changed, wherever the work goes.
  {
    kind: 'asset',
    name: 'Groove MIDI Dataset (statistics derived from it)',
    version: '1.0.0',
    licence: 'CC-BY-4.0',
    authors: ['Jon Gillick', 'Adam Roberts', 'Jesse Engel', 'Douglas Eck', 'David Bamman'],
    url: 'https://magenta.tensorflow.org/datasets/groove',
    note:
      'Google LLC / Magenta; Gillick, Roberts, Engel, Eck and Bamman, "Learning to Groove with ' +
      'Inverse Sequence Transformations", ICML 2019; licensed CC BY 4.0 ' +
      '(https://creativecommons.org/licenses/by/4.0/). Freally MIDI Master’s engine (linked ' +
      'here) carries medians and percentiles measured over it (engine/data/humanize/groove.json): ' +
      'notes mapped onto its own lane names, deviations measured against a 16th-note grid and ' +
      'centred on each performance’s median, reduced to one row per lane per style. No ' +
      'performance, phrase, bar or note of the dataset is reproduced.',
  },
  // ⛔ TASK-LEGAL1 (2026-12-04): the 271 lesson starts (crates/wavelyne-score/data/lesson-starts)
  // were generated once by MIDI Master's engine at shared-v28 from its genre style models, whose
  // distributions were measured from these CC BY 4.0 corpora (MIDI Master's ATTRIBUTION.md; its
  // session confirmed it, 2026-12-04). No note of any corpus is in a start.
  {
    kind: 'asset',
    name: 'The lesson starts (statistics from E-GMD, WaivOps and PDMX)',
    version: 'shared-v28',
    licence: 'CC-BY-4.0',
    authors: ['Google LLC / Magenta', 'WaivOps (Patchbanks)', 'Phillip Long et al.'],
    url: 'crates/wavelyne-score/data/lesson-starts/index.json',
    note:
      'The 271 starting songs and loops the lessons open were generated by Freally MIDI ' +
      'Master’s engine from its genre style models, whose drum and chord distributions were ' +
      'measured from: the Expanded Groove MIDI Dataset (E-GMD), Google LLC / Magenta, ' +
      'https://magenta.withgoogle.com/datasets/e-gmd; WaivOps, a crowdsourced project managed by ' +
      'Patchbanks, https://www.patchbanks.com/waivops/; and PDMX, Phillip Long et al., "PDMX: A ' +
      'Large-Scale Public Domain MusicXML Dataset for Symbolic Music Processing" ' +
      '(arXiv:2409.10831), https://zenodo.org/records/15571083. Each is licensed CC BY 4.0 ' +
      '(https://creativecommons.org/licenses/by/4.0/). Changed: reduced to genre-level ' +
      'distributions; no performance, loop, score or note of any corpus is reproduced.',
  },
  {
    kind: 'asset',
    name: 'CMU Pronouncing Dictionary (cmudict)',
    // ⚠ The edition its licence names: Handscore's packer recorded no release number.
    version: '1993-2015',
    licence: 'BSD-2-Clause',
    authors: ['Carnegie Mellon University'],
    url: 'crates/wavelyne-score/data/lyrics/CMUDICT-LICENSE',
    note:
      'Copyright (C) 1993-2015 Carnegie Mellon University. All rights reserved. Modified: lower ' +
      'case, the first pronunciation of each word only, each phoneme packed to one character ' +
      '(crates/wavelyne-score/data/lyrics/cmudict.txt), compiled into the lyric tools. The ' +
      "licence's full text, its conditions and its disclaimer are in CMUDICT-LICENSE beside it.",
  },
  // ⛔ Phase M4 (TASK-395): the Lyric Lane's dictionary, Handscore's `en.dic`
  // byte for byte, bundled as data no lockfile names.
  {
    kind: 'asset',
    name: 'Android Open Source Project keyboard word list (LatinIME en_wordlist.combined)',
    version: 'as packed in src/lyrics/dictionary/en.dic',
    licence: 'Apache-2.0',
    authors: ['The Android Open Source Project'],
    url: 'src/lyrics/dictionary/en.json',
    note:
      'Copyright (C) The Android Open Source Project. The Lyric Lane’s words and how often each ' +
      'is written. Modified: words with digits, spaces, hyphens or full stops and words it marks ' +
      'not a word left out, and the list repacked. See ATTRIBUTION.md.',
  },
  {
    kind: 'asset',
    name: 'word-list (Sindre Sorhus; its words by Loren Brichter)',
    version: 'as packed in src/lyrics/dictionary/en.dic',
    licence: 'MIT',
    authors: ['Sindre Sorhus', 'Loren Brichter'],
    url: 'https://github.com/sindresorhus/word-list',
    note:
      'The words that count as spelled right in the Lyric Lane. The package is MIT; its words are ' +
      'dedicated to the public domain (CC0 1.0). See ATTRIBUTION.md.',
  },
  // ⛔ Phase M4 (TASK-391): VexFlow's npm licence is MIT, and the music font
  // it embeds is not — so the font is named here, where no lockfile names it.
  {
    kind: 'asset',
    name: 'Bravura music font (inside VexFlow)',
    version: 'vexflow 4.2.5',
    licence: 'OFL-1.1',
    authors: ['Steinberg Media Technologies GmbH'],
    url: 'docs/legal/sil-ofl-1.1.md',
    note:
      'Copyright (C) 2015, Steinberg Media Technologies GmbH. The notes, clefs, rests and marks on ' +
      'the sheets, carried inside VexFlow (its Bravura-only entry) as glyph outlines. SIL Open Font ' +
      'License 1.1, accepted for fonts only (TASK-390); its full text is in sil-ofl-1.1.md.',
  },
  {
    kind: 'asset',
    name: 'Petaluma Script text font (inside VexFlow)',
    version: 'vexflow 4.2.5',
    licence: 'OFL-1.1',
    authors: ['Steinberg Media Technologies GmbH'],
    url: 'docs/legal/sil-ofl-1.1.md',
    note:
      'Copyright (C) 2018, Steinberg Media Technologies GmbH. VexFlow’s handwritten-style text, ' +
      'loaded with every VexFlow entry. SIL Open Font License 1.1, accepted for fonts only ' +
      '(TASK-390); its full text is in sil-ofl-1.1.md.',
  },
  {
    kind: 'asset',
    name: 'Roboto Slab text font (inside VexFlow)',
    version: 'vexflow 4.2.5',
    licence: 'Apache-2.0',
    authors: ['The Roboto Slab Project Authors'],
    url: 'docs/legal/sil-ofl-1.1.md',
    note:
      'Copyright (C) 2018, The Roboto Slab Project Authors. VexFlow’s serif text, loaded with ' +
      'every VexFlow entry, as glyph outlines.',
  },
  // ⛔ 2026-12-05 (the owner's whole-codebase check): the headphone dialog's model list,
  // compiled in, named by no lockfile — found uncredited, credited here.
  {
    kind: 'asset',
    name: 'AutoEq headphone model names',
    version: 'commit 7ae0f56d53074872b028649617a22bbb4232feb7',
    licence: 'MIT',
    authors: ['Jaakko Pasanen'],
    url: 'https://github.com/jaakkopasanen/AutoEq',
    note:
      'Copyright (c) 2018-2022 Jaakko Pasanen, MIT License. The names of the 522 over-ear ' +
      'headphone models the headphone correction dialog offers ' +
      '(crates/wavelyne-app/data/headphones-autoeq.txt), listed from that commit’s results: names ' +
      'only, no measurement is in this repository or the app. A model’s curve is fetched from ' +
      'that commit only when the producer asks for it and has allowed it. Headphone names are ' +
      'their makers’ trademarks, used only to say which headphone a curve is for.',
  },
];

// ─────────────────────────────────────────────────────────────────────────────

// ⚠ Wavelyne's own SDK, data and artwork rows are Wavelyne's: a bundled
// plugin's notices carry its two lockfiles and nothing of this repository's.
const dependencies = [
  ...rustDependencies(),
  ...npmDependencies(),
  ...(PLUGIN === undefined ? [...PLUGIN_SDKS, ...DATA, ...OWNER_ASSETS] : []),
].map(categorise);

for (const [licence, reason] of Object.entries(NPM_ONLY)) {
  // ⛔ An extra that is now in deny.toml is a duplicate, and a duplicate is the
  // drift this gate was rewritten to remove. ⚠ Wavelyne's own two lists only:
  // a bundled plugin's `deny.toml` (`--for`) is not this list's to tidy.
  if (PLUGIN === undefined && ALLOWED_BY_DENY.includes(licence)) {
    fail(
      `NPM_ONLY still lists "${licence}", which deny.toml now allows too. Delete the entry — ` +
        'the whole point of parsing deny.toml is that the list exists once.',
    );
  }
  if (reason.length < 30) fail(`the NPM_ONLY entry for "${licence}" has no usable reason.`);
}

if (dependencies.length < 50) {
  fail(
    `only ${dependencies.length} dependencies were found — the graph walk is broken, ` +
      'and an empty list would pass every check below',
  );
}

const credits = [];
for (const dependency of dependencies) {
  const verdict = evaluate(dependency.licence, dependency.name);
  if (!verdict.ok) {
    fail(`${dependency.kind} ${dependency.name}@${dependency.version}: ${verdict.reason}`);
    continue;
  }
  credits.push({
    kind: dependency.kind,
    name: dependency.name,
    version: dependency.version,
    licence: dependency.licence,
    taken: verdict.taken,
    authors: dependency.authors,
    url: dependency.url,
    ...(dependency.note !== undefined ? { note: dependency.note } : {}),
    ...(dependency.dev === true ? { dev: true } : {}),
  });
}

// ⚠ Sorted by the **declared** category order rather than alphabetically by
// `kind`, so the JSON, the page and the notices file all read in the same
// order and a diff of the generated file is about what changed rather than
// about where a name happens to fall in the alphabet.
const kindOrder = new Map(CREDIT_KINDS.map(({ id }, index) => [id, index]));
credits.sort(
  (a, b) =>
    (kindOrder.get(a.kind) ?? CREDIT_KINDS.length) -
      (kindOrder.get(b.kind) ?? CREDIT_KINDS.length) || a.name.localeCompare(b.name),
);

// ── ⛔ The two guards that make an omitted category a build failure ──────────
// ⚠ Both are about Wavelyne's graph and § F-30's page, so a bundled plugin's
// notices (`--for`) are held to neither.

for (const key of PLUGIN === undefined ? RELABELLED.keys() : []) {
  if (!relabelsUsed.has(key)) {
    fail(
      `the re-label for "${key}" matches nothing in the graph — the component has left the tree. ` +
        'Delete the entry, or find what replaced it: a category kept alive by a name that is no ' +
        'longer there is a category that is silently empty.',
    );
  }
}

// ⛔ Other people's files in the repository that no lockfile names (`.claude/`'s guidance and
// skills): each credited, or the notices are not written (owner, 2026-12-05: *Licensed and credited*).
for (const file of PLUGIN === undefined ? uncredited(ROOT) : []) {
  fail(
    `${file} is someone else's file in the repository and no entry of scripts/lib/repository-only.mjs ` +
      'credits it. Find its source and licence and add it there, or keep it out of the repository.',
  );
}
for (const path of PLUGIN === undefined ? vanished(ROOT) : []) {
  fail(`${path} is credited in scripts/lib/repository-only.mjs but is no longer there.`);
}

for (const { id } of PLUGIN === undefined ? CREDIT_KINDS : []) {
  if (!credits.some((entry) => entry.kind === id)) {
    fail(
      `§ F-30 category "${id}" has no components. "Never omit a category" is a rule, so this is a ` +
        'failure rather than an empty heading nobody notices.',
    );
  }
}

// ── The two generated files ─────────────────────────────────────────────────

const summary = {};
for (const entry of credits) summary[entry.taken] = (summary[entry.taken] ?? 0) + 1;

/**
 * ⛔ **What SHIPS and what only builds are two numbers, not one.**
 *
 * 360 of these entries are `dev: true` — Babel, ESLint, Playwright, the whole
 * tool-chain — and none of them is inside the installed application. The
 * notices file already marked them per row; the headline still counted them,
 * and so did the credits page. A number that overstates what ships is the
 * worst defect this page can carry, because this page exists to be quoted.
 */
const shipped = credits.filter((entry) => entry.dev !== true).length;
const buildOnly = credits.length - shipped;

const groups = CREDIT_KINDS.map(({ id, title }) => ({
  title,
  entries: credits.filter((entry) => entry.kind === id),
}));

// ⛔ **Every credit reaches a table, or nothing is written.** This is the guard
// the old literal `['crate', 'npm', 'asset']` needed and did not have: a kind
// missing from `CREDIT_KINDS` silently vanished from the notices file while the
// JSON, the page and every gate stayed green.
const rows = groups.reduce((total, group) => total + group.entries.length, 0);
if (rows !== credits.length) {
  const orphaned = [...new Set(credits.map((entry) => entry.kind))].filter(
    (kind) => !kindOrder.has(kind),
  );
  fail(
    `the notices tables would carry ${rows} of ${credits.length} components — ` +
      `${orphaned.join(', ')} is not in CREDIT_KINDS, so those rows would be dropped in silence.`,
  );
}

const creditsJson = `${JSON.stringify(
  {
    // ⛔ GENERATED. Run `npm run check:licences`. Editing this by hand makes the
    // in-app credits page disagree with what is actually linked, which is the
    // one thing § F-30 exists to prevent.
    generatedBy: 'scripts/check-licences.mjs',
    counts: { total: credits.length, byLicence: summary },
    entries: credits,
  },
  null,
  2,
)}\n`;

/**
 * ⚠ What the notices say about themselves: Wavelyne's, or — `--for` — a
 * bundled plugin's, which says whose it is, where it was generated from, and
 * by whom, because its own repository is not where it was written.
 */
const noticesIntro =
  PLUGIN === undefined
    ? `# Third-party notices

⛔ **Generated by \`scripts/check-licences.mjs\`. Do not edit.**
Run \`npm run check:licences\` to regenerate; \`npm run ci:local\` fails if this
file and the dependency graph disagree.

Freally Wavelyne is free software under the GNU AGPL, version 3 only (\`LICENSE\`),
with a closed-source commercial licence on request. It incorporates the components
below. **Every one of them is free of charge and permissively licensed** — that is a
build gate (\`deny.toml\` and this script), not a promise, so a closed edition carries
no one else's copyleft. A licence the AGPL cannot be combined with is denied outright,
and a dependency whose licence cannot be read is a build failure rather than a warning.

Each component remains governed by its own licence, and nothing in Freally
Wavelyne's licence restricts any right you have under theirs.

**${shipped} components ship inside Freally Wavelyne.** A further ${buildOnly} are build
tooling — marked *(build only)* below — and never reach the installed
application. ${credits.length} in total.`
    : `# Third-party notices — ${PLUGIN.name}

⛔ **Generated by Freally Wavelyne's \`scripts/check-licences.mjs\` from
${PLUGIN.source} — its \`Cargo.lock\` and \`package-lock.json\`. Do not edit.**
${PLUGIN.name} carries no notices file of its own at that tag, so Freally
Wavelyne, whose installer carries ${PLUGIN.name}, generated this one, and
\`bundled-plugins.lock\` pins it by hash.

${PLUGIN.name} incorporates the components below. **Every one of them is free of
charge and permissively licensed** — each was read against ${PLUGIN.name}'s own
\`deny.toml\` at that tag, under Freally Wavelyne's denials. A licence the AGPL
cannot be combined with is denied outright, and a dependency whose licence cannot
be read is a build failure rather than a warning.

Each component remains governed by its own licence, and nothing in
${PLUGIN.name}'s licence restricts any right you have under theirs.

**${shipped} components are in ${PLUGIN.name}'s dependency graph.** A further ${buildOnly}
are build tooling — marked *(build only)* below — and never reach the installed
plugin. ${credits.length} in total.`;

const noticesMd = `${noticesIntro}

${Object.entries(summary)
  .sort(([a], [b]) => a.localeCompare(b))
  .map(([licence, count]) => `${licence}: ${count}`)
  .join(' · ')}

${groups
  .map(({ title, entries }) => {
    if (entries.length === 0) return '';
    const notes = entries.filter((entry) => entry.note !== undefined);
    return [
      `## ${title} (${entries.length})`,
      '',
      '| Component | Version | Licence |',
      '|---|---|---|',
      ...entries.map(
        (entry) =>
          `| ${entry.name}${entry.dev === true ? ' *(build only)*' : ''} | ${entry.version} | ${entry.licence} |`,
      ),
      '',
      // ⚠ The notes carry the reproduced notices — the one condition a
      // permissive licence attaches. A table of identifiers discharges
      // nothing; this is where the text that was promised actually is.
      ...(notes.length === 0 ? [] : [...notes.map((e) => `- **${e.name}** — ${e.note}`), '']),
    ].join('\n');
  })
  .filter((section) => section !== '')
  .join('\n')}${PLUGIN === undefined ? `\n${repositoryOnlySection()}` : ''}`;

// ── Report ──────────────────────────────────────────────────────────────────

if (problems.length > 0) {
  process.stderr.write('\n⛔ LICENCES\n');
  for (const problem of problems) process.stderr.write(`  · ${problem}\n`);
  process.stderr.write(
    `\nlicences: ${problems.length} problem(s). The build stops here.\n` +
      'A licence that cannot be read is a failure, not a warning — see deny.toml.\n',
  );
  process.exit(1);
}

/**
 * Why `path` does not hold `expected`, line endings aside — or `null` when it
 * does. ⚠ The one comparison `--check` makes, for Wavelyne's two files and
 * for a bundled plugin's one alike.
 */
function driftOf(path, expected) {
  let actual;
  try {
    actual = readFileSync(path, 'utf8');
  } catch {
    return `${path} does not exist`;
  }
  return actual.replace(/\r\n/g, '\n') === expected ? null : `${path} is out of date`;
}

// ⛔ `--for`: the plugin's one file, and never either of Wavelyne's.
if (PLUGIN !== undefined) {
  if (CHECK_ONLY) {
    if (driftOf(PLUGIN.out, noticesMd) !== null) {
      process.stderr.write(
        `\n⛔ ${PLUGIN.out} is not what ${PLUGIN.source} generates — ${credits.length} components\n`,
      );
      process.exit(1);
    }
    process.stdout.write(
      `licences: ${PLUGIN.name}'s notices are what ${PLUGIN.source} generates — ${credits.length} components\n`,
    );
    process.exit(0);
  }
  mkdirSync(dirname(PLUGIN.out), { recursive: true });
  writeFileSync(PLUGIN.out, noticesMd, 'utf8');
  process.stdout.write(
    `licences: clean — ${PLUGIN.name}'s ${credits.length} components written to ${PLUGIN.out}\n`,
  );
  process.exit(0);
}

if (CHECK_ONLY) {
  const drift = [driftOf(CREDITS_JSON, creditsJson), driftOf(NOTICES_MD, noticesMd)].filter(
    (item) => item !== null,
  );

  if (drift.length > 0) {
    process.stderr.write('\n⛔ THE CREDITS ARE OUT OF DATE\n');
    for (const item of drift) process.stderr.write(`  · ${item}\n`);
    process.stderr.write('\nRun `npm run check:licences` and commit the result.\n');
    process.exit(1);
  }
  process.stdout.write(`licences: clean and up to date — ${credits.length} components\n`);
  process.exit(0);
}

mkdirSync(dirname(CREDITS_JSON), { recursive: true });
writeFileSync(CREDITS_JSON, creditsJson, 'utf8');
writeFileSync(NOTICES_MD, noticesMd, 'utf8');
process.stdout.write(
  `licences: clean — ${credits.length} components written to ` +
    'src/assets/credits.generated.json and THIRD-PARTY-NOTICES.md\n',
);
