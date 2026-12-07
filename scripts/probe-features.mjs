#!/usr/bin/env node
/**
 * ⛔⛔ **THE FEATURE PROBES, RUN** — every release-app check of `scripts/probe-features/`, one
 * after another, each on the binary a user runs, over CDP (`scripts/lib/probe-features.mjs` has
 * the list and why it exists: the owner, 2026-11-16).
 *
 * # ⛔ BUILD THE RELEASE APP FIRST
 *
 * It never builds it. Each probe starts `target/release/freally-wavelyne.exe` on a scratch
 * profile under `<out>`, refuses to while an Wavelyne is open, opens the real audio device with
 * the master turned down, and ends the app it started.
 *
 * Usage: node scripts/probe-features.mjs <out> [--only=<id,…>] [--list]
 *
 * - `<out>`: where each probe's scratch profile and photographs go (`target/probe-runs/features`
 *   launches fastest: the repo is excluded from Defender's scan);
 * - `--only` runs the probes of those `e2e/app/coverage.json` ids (a prefix runs everything under
 *   it: `mixer`, `arrange`);
 * - `--list` prints the probes and what each proves, and runs nothing.
 *
 * ⚠ `mixer-headphone-correction.mjs` makes ONE real download (a model's correction curve, from
 * the open AutoEq project): it is the feature, and it is the only thing any of them sends.
 */

import { resolve } from 'node:path';

import { FEATURE_PROBES, runFeatureProbes } from './lib/probe-features.mjs';
import { selected } from './lib/probe-sweep.mjs';

const args = process.argv.slice(2);
const list = args.includes('--list');
const onlyArg = args.find((arg) => arg.startsWith('--only='));
const only =
  onlyArg === undefined
    ? null
    : onlyArg
        .slice('--only='.length)
        .split(',')
        .map((each) => each.trim().replace(/^@/, ''))
        .filter(Boolean);
const outs = args.filter((arg) => !arg.startsWith('--'));
const unknown = args.filter((arg) => arg.startsWith('--') && arg !== '--list' && arg !== onlyArg);
if (unknown.length > 0 || outs.length > 1 || (outs.length === 0 && !list)) {
  console.error('usage: node scripts/probe-features.mjs <out> [--only=<id,…>] [--list]');
  process.exit(2);
}
const wanted = (ids) => selected(only, ids);

if (list) {
  const chosen = FEATURE_PROBES.filter((probe) => wanted(probe.ids));
  for (const probe of chosen) {
    console.log(
      `${probe.ids.join(', ')}  ·  ${probe.file}  ·  ${probe.task}  ·  ${
        probe.ran === null ? 'never yet run on a release build' : `last green ${probe.ran}`
      }\n    ${probe.what}`,
    );
  }
  console.log(`${chosen.length} probe(s)`);
  process.exit(0);
}

const started = Date.now();
const checks = runFeatureProbes({
  out: resolve(outs[0]),
  wanted,
  say: (line) => console.log(`\n${line}`),
});
for (const check of checks) {
  console.log(
    `${check.ok ? 'PASS' : 'FAIL'}  ${check.name}${check.why === '' ? '' : `  — ${check.why}`}`,
  );
}
const failed = checks.filter((check) => !check.ok);
console.log(
  `\n${checks.length - failed.length} of ${checks.length} passed  ·  ${Math.round((Date.now() - started) / 60_000)} min`,
);
for (const check of failed) console.log(`  FAIL ${check.name}`);
process.exit(checks.length > 0 && failed.length === 0 ? 0 : 1);
