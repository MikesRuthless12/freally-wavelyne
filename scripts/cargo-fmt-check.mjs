#!/usr/bin/env node
/**
 * ⛔⛔ **`cargo fmt --check`, ONE PACKAGE AT A TIME** — the `fmt` gate (425.4, 2026-11-04).
 *
 * ▶ `cargo fmt --all --check` hands rustfmt every target root of the whole workspace on ONE
 * command line. Phases M5 and M6 took the workspace past three hundred targets (the app crate's
 * integration tests alone are a hundred), and on Windows that command line passed the 32 767
 * characters a process may be given: the gate died with *"The filename or extension is too long.
 * (os error 206)"* before it had read a file — red for a reason that says nothing about the code.
 * ⚠ One `cargo fmt -p <package> --check` per workspace member keeps each line a package's worth;
 * the files checked and the rules are the same (`rustfmt.toml`), and any package unformatted
 * fails the gate, naming it.
 *
 * Usage: `node scripts/cargo-fmt-check.mjs` (exit 0 clean, 1 when any package needs `cargo fmt`).
 */
import { execFileSync, spawnSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';

/** The workspace's own packages, by name (`cargo metadata --no-deps`). */
export function packagesOf(metadata) {
  const members = new Set(metadata.workspace_members);
  return metadata.packages
    .filter((each) => members.has(each.id))
    .map((each) => each.name)
    .sort();
}

function main() {
  const metadata = JSON.parse(
    execFileSync('cargo', ['metadata', '--no-deps', '--format-version', '1'], {
      encoding: 'utf8',
      maxBuffer: 64 * 1024 * 1024,
    }),
  );
  const packages = packagesOf(metadata);
  const unformatted = [];
  for (const name of packages) {
    const run = spawnSync('cargo', ['fmt', '-p', name, '--check'], { stdio: 'inherit' });
    if (run.status !== 0) unformatted.push(name);
  }
  if (unformatted.length > 0) {
    console.error(
      `\ncargo fmt: ${unformatted.length} package(s) need formatting: ${unformatted.join(', ')}`,
    );
    process.exit(1);
  }
  console.log(`cargo fmt: all ${packages.length} packages formatted`);
}

const isMain = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href;
if (isMain) main();
