#!/usr/bin/env node
/**
 * ⛔ **A release's stock controls, frozen** — what `wavelyne-dsp`'s
 * `every_control_that_moved_since_the_release_has_a_row` (`src/widened.rs`)
 * holds today's registry to.
 *
 * ▶ 2026-11-15: twenty-four controls had widened since v0.17.0 and were found
 * by a hand scan, after the fact. A lane on a control is a FRACTION OF ITS
 * TRAVEL, so a control whose range, taper or choices move without a
 * `WIDENED` row plays every old project's automation somewhere else. The
 * frozen file is the release as it shipped; the test is what makes a missing
 * row a red build instead of a scan somebody remembers to run.
 *
 * Usage: `node scripts/freeze-control-specs.mjs <tag>` — e.g. `v0.17.0`.
 * Re-freeze at a release, once its `WIDENED` rows are in: every control the
 * release has then becomes the one a later change is measured against.
 *
 * How: the tag's tree is checked out into a temporary folder (a temporary
 * index, so this checkout's own index and worktrees are never touched); one
 * test is added to that copy of `wavelyne-dsp` which writes every
 * `registry::ALL` device's `params` as JSON; it is run (`cargo`, or the
 * wrapper `CARGO_WRAPPER` names: `scripts/lib/cargo.mjs`); every device id is
 * read through TODAY's `renamed.rs`, so the file names each device by the id
 * the registry has now; and the file is written.
 *
 * ⚠ **The compiler reads the registry, not a pattern.** The registry builds
 * its lists with helper functions, macros and constants of other modules, and a
 * text scan that skipped one of them would number every control after it wrong.
 *
 * ⚠ **No labels.** A control's name and its choices' labels move no lane, and
 * some were renamed since for good reason; the file keeps what decides travel
 * (id, unit, ends, taper, how many choices) and the default and decimals a
 * `WIDENED` row's old spec needs.
 */

import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { runCargo } from './lib/cargo.mjs';
import { ROOT } from './lib/files.mjs';

/** The frozen file, read by `crates/wavelyne-dsp/src/widened.rs`'s tests. */
const FROZEN = join(ROOT, 'crates', 'wavelyne-dsp', 'data', 'released-control-specs.json');

const DUMP_TEST = `//! Added by \`scripts/freeze-control-specs.mjs\` to a temporary copy of a release.
#[test]
fn freeze_control_specs() {
    let out = std::env::var("FREEZE_CONTROL_SPECS_OUT").expect("FREEZE_CONTROL_SPECS_OUT");
    let devices: Vec<serde_json::Value> = wavelyne_dsp::registry::ALL
        .iter()
        .map(|spec| serde_json::json!({ "typeId": spec.type_id, "params": spec.params }))
        .collect();
    std::fs::write(out, serde_json::to_string(&devices).expect("json")).expect("written");
}
`;

/** Today's `RENAMED` table: an old device id to the id it has now. */
function renamedTable() {
  const source = readFileSync(join(ROOT, 'crates', 'wavelyne-dsp', 'src', 'renamed.rs'), 'utf8');
  const table = new Map(
    [...source.matchAll(/^\s*\("([a-z0-9_]+)", "([a-z0-9_]+)"\),$/gm)].map(([, was, now]) => [
      was,
      now,
    ]),
  );
  if (table.size < 50) throw new Error(`renamed.rs: only ${table.size} rows read`);
  return table;
}

/** One control as the frozen file keeps it: what decides travel, and a row's old spec. */
const frozenControl = (param) => ({
  id: param.id,
  unit: param.unit,
  min: param.min,
  max: param.max,
  default: param.default,
  taper: param.taper,
  decimals: param.decimals,
  choices: param.choices.length,
});

/**
 * The file's text: one device's header per line pair, one control per line, so
 * a re-freeze's diff names each control that moved.
 */
function frozenText(tag, widenedVersion, devices) {
  const lines = [
    '{',
    `  "about": ${JSON.stringify(
      `Every stock device's controls as ${tag} shipped them, written by scripts/freeze-control-specs.mjs ` +
        "from the tag (device ids read through today's renamed.rs; no labels). Held against today's " +
        "registry by wavelyne-dsp's widened.rs: a control that moved needs a WIDENED row past " +
        "widenedVersion, the table's version at the tag. Never edit by hand.",
    )},`,
    `  "tag": ${JSON.stringify(tag)},`,
    `  "widenedVersion": ${widenedVersion},`,
    '  "devices": [',
  ];
  devices.forEach((device, at) => {
    lines.push(`    {"typeId": ${JSON.stringify(device.typeId)}, "params": [`);
    device.params.forEach((param, i) => {
      const comma = i < device.params.length - 1 ? ',' : '';
      lines.push(`      ${JSON.stringify(frozenControl(param))}${comma}`);
    });
    lines.push(`    ]}${at < devices.length - 1 ? ',' : ''}`);
  });
  lines.push('  ]', '}', '');
  return lines.join('\n');
}

function main() {
  const tag = process.argv[2];
  if (!tag) {
    process.stderr.write('usage: node scripts/freeze-control-specs.mjs <tag>   (e.g. v0.17.0)\n');
    process.exit(2);
  }
  // ⚠ The same folder for the same tag every time: cargo's fingerprints hold a path, so a second
  // freeze into a kept `CARGO_TARGET_DIR` rebuilds nothing.
  const scratch = join(tmpdir(), `wavelyne-freeze-${tag}`);
  rmSync(scratch, { recursive: true, force: true });
  try {
    const tree = join(scratch, 'tree');
    const index = join(scratch, 'index');
    const git = (args) =>
      execFileSync('git', args, {
        cwd: ROOT,
        env: { ...process.env, GIT_INDEX_FILE: index },
        stdio: ['ignore', 'pipe', 'inherit'],
      });
    git(['read-tree', `${tag}^{tree}`]);
    git(['checkout-index', '--all', `--prefix=${tree.replaceAll('\\', '/')}/`]);
    writeFileSync(
      join(tree, 'crates', 'wavelyne-dsp', 'tests', 'freeze_control_specs.rs'),
      DUMP_TEST,
    );
    const out = join(scratch, 'specs.json');
    const run = runCargo(['test', '-p', 'wavelyne-dsp', '--test', 'freeze_control_specs'], {
      cwd: tree,
      env: { ...process.env, FREEZE_CONTROL_SPECS_OUT: out },
      stdio: 'inherit',
    });
    if (run.status !== 0) {
      process.stderr.write(`\n⛔ the dump test at ${tag} did not pass; nothing was written.\n`);
      process.exitCode = 1;
      return;
    }
    // ⚠ The lane table's version as the tag shipped it (0 before the table existed): a row past
    // it is a change since the tag.
    const table = join(tree, 'crates', 'wavelyne-dsp', 'src', 'widened.rs');
    const widenedVersion = existsSync(table)
      ? Number(/pub const VERSION: u32 = (\d+);/.exec(readFileSync(table, 'utf8'))?.[1] ?? NaN)
      : 0;
    if (!Number.isInteger(widenedVersion)) throw new Error(`${table}: no VERSION read`);
    const renamed = renamedTable();
    const devices = JSON.parse(readFileSync(out, 'utf8')).map((device) => ({
      typeId: renamed.get(device.typeId) ?? device.typeId,
      params: device.params,
    }));
    const ids = devices.map((device) => device.typeId);
    const twice = ids.filter((id, at) => ids.indexOf(id) !== at);
    if (twice.length > 0) throw new Error(`two devices read as one id: ${twice.join(', ')}`);
    mkdirSync(join(FROZEN, '..'), { recursive: true });
    writeFileSync(FROZEN, frozenText(tag, widenedVersion, devices));
    const controls = devices.reduce((sum, device) => sum + device.params.length, 0);
    process.stdout.write(
      `froze ${devices.length} devices, ${controls} controls, as ${tag} shipped them\n`,
    );
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

main();
