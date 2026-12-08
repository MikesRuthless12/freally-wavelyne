#!/usr/bin/env node
/**
 * ⛔⛔ **WAVELYNE WAVETABLE'S FACTORY LIBRARY** (TASK-673; `build-prompts-guide.md` § F-44,
 * § F-48) — written here, in code, from musical intent, and through the preset gate.
 *
 * ▶ The owner's bar: as many presets as the reference (626, a floor), every category, the
 * macros filled, sources per THE FLAGSHIP STANDARD rule 5 — and every family of MIDI Master's
 * library covered, each base type by at least one preset (the most reached-for by two or
 * three), at least as good as the library's own instrument.
 *
 * - **Sources.** Every oscillator is a factory table made in code, a sub, a noise colour made
 *   in code, or one of MIDI Master's library instruments (pinned, `shared-v31`) rendered into
 *   a multisample by its id — never an outside wavetable, sample or preset.
 * - **Names are ours**, held to the clean-room list here (`check-clean-room.mjs`'s matcher)
 *   and again by `the_clean_room.rs`.
 * - **Level-matched**: each preset's output level is set from its own measured loudness
 *   (`wavetable/levels.json`, written by `library_tests.rs`' `measure_the_library`) to the
 *   instrument window's −18 LUFS, a limiter taking at most 5 dB off its loudest moment where
 *   it needs one (never squashed: the test holds 6). A percussion hit the measurement proves a
 *   one-shot (40 dB down within half a second, its key held) is tagged `percussive` and set by
 *   its sample peak to −3 dBFS instead — the gate proves the tag again.
 *
 * Writes `crates/wavelyne-dsp/presets/wavetable.toml` and `wavetable/manifest.json` (each
 * preset's family, base type and playing range, read by `library_tests.rs`).
 *
 * Usage: `node scripts/presets/wavetable-library.mjs [--check | --level]` — `--level` moves each
 * preset's level (and limiter) by its last measurement; without it the last decisions stand.
 */

import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { DENYLIST, hitsIn, matchersOf } from '../check-clean-room.mjs';
import { CONTROLS } from './wavetable/patch.mjs';
import { allPresets } from './wavetable/sounds/index.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, '..', '..');
const OUT = join(ROOT, 'crates', 'wavelyne-dsp', 'presets', 'wavetable.toml');
const MANIFEST = join(HERE, 'wavetable', 'manifest.json');
const LEVELS = join(HERE, 'wavetable', 'levels.json');
const LEVELLING = join(HERE, 'wavetable', 'levelling.json');

/** The library pin every library-sourced preset names. */
export const LIBRARY_TAG = 'in-tree'; // wavelyne_dsp::factory::LIBRARY_IN_TREE
/** Where an instrument's presets are measured to (`gate::INSTRUMENT_LUFS`). */
const TARGET_LUFS = -18;
/** Where a one-shot's sample peak is set (`gate::PERCUSSIVE_PEAK_DB`), dBFS. */
const TARGET_PEAK_DB = -3;
/**
 * How far a hit must fall, its key held, to be tagged a one-shot — the gate's
 * `ONE_SHOT_FALL_DB` (40) with a margin: the gate proves the tag again on the same render.
 */
const ONE_SHOT_FALL = 40.5;
/** The highest sample a preset may reach after levelling (under the gate's 0.999). */
const PEAK_CEILING = 0.89;

/** A TOML string. */
const q = (s) => JSON.stringify(s);

/** A number as TOML writes it. */
function num(v) {
  if (Number.isInteger(v)) return `${v}.0`;
  return String(Math.round(v * 1e4) / 1e4);
}

/** How far under the target a preset may sit before it is given a limiter rather than level. */
const LIMIT_BELOW = TARGET_LUFS - 2;
/**
 * ⛔ The most a limiter may take off a preset's loudest moment, dB — under `library_tests`'
 * `MOST_LIMITING_DB` (6) by a margin: commercial-grade sound is never squashed into its window.
 */
const MOST_LIMITING = 5.0;
/** The limiter's ceiling, dBFS (the hosted limiter's own default). */
const CEILING_DB = -1;

const round1 = (v) => Math.round(v * 10) / 10;

/**
 * ⛔ **How each preset is levelled**: its output level, and for a sound whose peaks would stop
 * it reaching the window (a drum, a pluck, an arp) a limiter at the end of its master rack with
 * the gain that brings it there — decided from the last measurement of the last decision
 * (`levels.json` measured with `levelling.json`), so each pass lands closer.
 *
 * @returns {{ level: number, limit: number | null }}
 */
function decide(entry, previous, measured) {
  const was = previous ?? { level: entry.patch.get('level'), limit: null };
  if (!measured || !Number.isFinite(measured.lufs)) return was;
  // ⛔ A hit the measurement proves a one-shot is matched by its peak, unlimited: its own level
  // puts its loudest sample at the target (the gate proves the tag again).
  if (entry.family === 'Percussion' && measured.fall >= ONE_SHOT_FALL) {
    const open =
      was.limit !== null && Number.isFinite(measured.input)
        ? measured.input + measured.level
        : 20 * Math.log10(Math.max(measured.peak, 1e-9));
    const level = round1(Math.max(-48, Math.min(12, measured.level + TARGET_PEAK_DB - open)));
    return { level, limit: null, percussive: true };
  }
  const off = TARGET_LUFS - measured.lufs;
  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
  // ⛔ The peak that reaches (or would reach) a limiter, before its gain, in dB: measured with
  // the limiter switched off where there is one, else the render's own peak under its level.
  const input =
    was.limit !== null && Number.isFinite(measured.input)
      ? measured.input
      : 20 * Math.log10(Math.max(measured.peak, 1e-9)) - measured.level;
  // The most gain a limiter may add before it takes more than MOST_LIMITING off that peak.
  const mostGain = MOST_LIMITING + CEILING_DB - input;
  // A sound too hot to leave its limiter even unlifted is levelled down instead, the limiter gone.
  const levelOnly = () => ({
    level: round1(clamp(CEILING_DB - 0.1 - input, -48, 12)),
    limit: null,
  });
  // A limiter at no gain whose ceiling sits `reduction` dB under the peak reaching it, the
  // output level lifting the limited peak back to just under the ceiling.
  const lowered = (reduction) => {
    const ceiling = round1(clamp(input - reduction, -24, 0));
    return { level: round1(clamp(CEILING_DB - 0.1 - ceiling, -48, 12)), limit: 0, ceiling };
  };
  if (was.limit === null) {
    const headroom = measured.peak > 0 ? 20 * Math.log10(PEAK_CEILING / measured.peak) : 24;
    const wanted = measured.level + Math.min(off, headroom);
    // ⚠ The output level stops at +12 dB: a sound that needs more is lifted by the limiter, but
    // never further than MOST_LIMITING into it — short of that, it sits where its peaks allow.
    const reach = measured.lufs + headroom;
    // ⚠ A sound already hot inside the synth (a library hit rendered loud) needs no lift into
    // a limiter: its ceiling comes down to it instead, the reduction capped all the same, and the
    // output level brings the peak back to the top.
    if (reach < LIMIT_BELOW && mostGain < 1 && input <= MOST_LIMITING) {
      return lowered(clamp(TARGET_LUFS - reach + 1, 1, MOST_LIMITING));
    }
    if ((reach >= LIMIT_BELOW && wanted <= 12) || mostGain < 1) {
      return { level: round1(clamp(wanted, -48, 12)), limit: null };
    }
    const before = measured.lufs - measured.level;
    return { level: 0, limit: round1(clamp(Math.min(TARGET_LUFS - before + 1, mostGain), 1, 24)) };
  }
  if (was.ceiling !== undefined) {
    return lowered(clamp((measured.limiting ?? 0) + off, 0, MOST_LIMITING));
  }
  if (mostGain < 0) return levelOnly();
  // ⚠ Gain the limiter no longer needs comes off the output level instead.
  const gain = Math.min(was.limit + off + Math.min(0, was.level), mostGain);
  const limit = round1(clamp(gain, 0, 24));
  const level = gain < 0 ? round1(Math.max(-48, gain)) : measured.peak > 0.95 ? -0.5 : 0;
  return { level, limit };
}

function main() {
  const check = process.argv.includes('--check');
  const relevel = process.argv.includes('--level');
  const levels = existsSync(LEVELS) ? JSON.parse(readFileSync(LEVELS, 'utf8')) : {};
  const decided = existsSync(LEVELLING) ? JSON.parse(readFileSync(LEVELLING, 'utf8')) : {};
  const marks = JSON.parse(readFileSync(DENYLIST, 'utf8')).marks;
  const matchers = matchersOf(marks);
  const entries = allPresets();

  const names = new Set();
  const problems = [];
  for (const e of entries) {
    if (names.has(e.name)) problems.push(`${e.name}: named twice`);
    names.add(e.name);
    const hits = hitsIn(matchers, 'name', 'preset', e.name);
    if (hits.length > 0)
      problems.push(`${e.name}: carries ${hits.map((h) => h.mark ?? h).join(', ')}`);
    if (!/^[A-Za-z0-9][A-Za-z0-9 '&.-]*$/.test(e.name)) problems.push(`${e.name}: odd characters`);
    // ⛔ Every macro moves something audible: a knob on nothing is not a macro filled.
    e.patch.finalize();
    for (const dead of e.patch.deadMacroRoutes()) problems.push(`${e.name}: ${dead}`);
  }
  if (problems.length > 0) {
    console.error(problems.join('\n'));
    process.exit(1);
  }

  const lines = [
    "# ⛔ Wavelyne Wavetable's factory library (TASK-673; the gate: TASK-604, crate::factory::gate).",
    '# ⚠ Written by scripts/presets/wavetable-library.mjs — edit the recipes there, then run it.',
    '[library]',
    'device = "wavetable"',
    'category = "instrument"',
    '',
  ];
  const manifest = [];
  const decisions = {};
  for (const e of entries) {
    const p = e.patch;
    const decision = relevel
      ? decide(e, decided[e.name], levels[e.name])
      : (decided[e.name] ?? decide(e, null, null));
    decisions[e.name] = decision;
    if (decision.limit !== null) {
      p.fx(0, 'limiter', {
        ceiling: decision.ceiling ?? CEILING_DB,
        gain: decision.limit,
        lookahead: 0.5,
        release: 80,
      });
    }
    p.level(decision.level);
    const t = e.tags;
    const list = (xs) => `[${xs.map(q).join(', ')}]`;
    lines.push('[[preset]]');
    lines.push(`name = ${q(e.name)}`);
    lines.push(
      `tags = { type = ${list(t.type)}, genre = ${list(t.genre)}, character = ${list(t.character)} }`,
    );
    lines.push(
      `macros = [${p.macroList.map((m) => `{ label = ${q(m.label)}, param = ${q(m.param)} }`).join(', ')}]`,
    );
    lines.push(
      `provenance = ${q(p.usesLibrary() ? `midi-master-library@${LIBRARY_TAG}` : 'code:wavetable-library')}`,
    );
    if (decision.percussive) lines.push('category = "percussive"');
    const state = p.state();
    if (state) lines.push(`state = ${q(state)}`);
    lines.push('[preset.set]');
    for (const [id, value] of p.changed()) lines.push(`${id} = ${num(value)}`);
    lines.push('');
    manifest.push({
      name: e.name,
      family: e.family,
      base: e.base,
      range: e.range,
      library: p.oscSamples.filter(Boolean).map((o) => o.instrument),
    });
  }
  const toml = lines.join('\n');
  const json = `${JSON.stringify(manifest, null, 1)}\n`;
  if (check) {
    const same = existsSync(OUT) && readFileSync(OUT, 'utf8') === toml;
    if (!same) {
      console.error('wavetable.toml is not what the recipes write: run the generator');
      process.exit(1);
    }
    return;
  }
  writeFileSync(OUT, toml);
  writeFileSync(MANIFEST, json);
  writeFileSync(LEVELLING, `${JSON.stringify(decisions, null, 1)}\n`);
  const families = {};
  for (const m of manifest) families[m.family] = (families[m.family] ?? 0) + 1;
  console.log(`${manifest.length} presets`, families);
  console.log(`controls.json: ${CONTROLS.params.length} controls`);
}

main();
