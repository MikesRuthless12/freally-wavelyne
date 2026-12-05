import { execFileSync } from 'node:child_process';
import { readdirSync } from 'node:fs';
import { dirname, join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

import { strayReferenceAudio } from './lib/reference-audio.mjs';

/**
 * ⛔⛔ The legal register's *tuning constants* flag (the owner, 2026-12-04, late): the
 * reference recordings MIDI Master's tuning constants are measured against are downloaded
 * outside this tree and never committed. See `scripts/lib/reference-audio.mjs`. Brought
 * from Freally MIDI Master with its crates (TASK-1340.9).
 */

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

/** What is in the tree: tracked, and untracked but not ignored. */
function treePaths() {
  try {
    const listed = execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard'], {
      cwd: ROOT,
      encoding: 'utf8',
      maxBuffer: 64 * 1024 * 1024,
    });
    return listed.split('\n').filter(Boolean);
  } catch {
    // ⚠ A copy of the tree with no git (the Linux runner's container): walk it,
    // leaving out what the build writes.
    const skip = new Set(['node_modules', 'target', '.git', 'dist', '.venv', '.claude']);
    const found = [];
    const walk = (dir) => {
      for (const entry of readdirSync(dir, { withFileTypes: true })) {
        if (skip.has(entry.name)) continue;
        const path = join(dir, entry.name);
        if (entry.isDirectory()) walk(path);
        else found.push(relative(ROOT, path).split(sep).join('/'));
      }
    };
    walk(ROOT);
    return found;
  }
}

describe('reference recordings', () => {
  it('names a reference library file, or audio of no one we know, as a stray', () => {
    expect(
      strayReferenceAudio([
        'references/SalamanderGrandPianoV3/A0v8.flac',
        'tools/vcsl/Idiophones/Tubular Bells/bell_C4.wav',
        'e-gmd-v1.0.0/drummer1/session1/1_funk_80_beat_4-4_1.wav',
        'measure/123456__someone__808 kick.wav',
        'measure/salamander.sfz',
        'notes/kick.wav',
        'src-tauri/assets/kits/trap-default/kick.wav',
        'public/ui/sfx/ui/open.wav',
        'docs/legal-review.md',
        'crates/midi-master/synth/tests/reference_piano.rs',
      ]),
    ).toEqual([
      'references/SalamanderGrandPianoV3/A0v8.flac',
      'tools/vcsl/Idiophones/Tubular Bells/bell_C4.wav',
      'e-gmd-v1.0.0/drummer1/session1/1_funk_80_beat_4-4_1.wav',
      'measure/123456__someone__808 kick.wav',
      'measure/salamander.sfz',
      'notes/kick.wav',
    ]);
  });

  it('⛔ finds none in this tree', () => {
    const paths = treePaths();
    expect(paths.length, 'the tree was read').toBeGreaterThan(100);
    expect(strayReferenceAudio(paths)).toEqual([]);
  });
});
