/**
 * ⛔ **Listening saves no audio** — `check-listen-private.mjs` (TASK-405; Handscore's gate,
 * ported). Each rule watched failing on a small planted tree: listening's code keeps no sound
 * and names no file but `listen.json`; the lessons' page never opens the browser's microphone —
 * while the room's voice, which does with consent, is left to its own rule.
 */

import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { afterEach, describe, expect, it } from 'vitest';

import { check, counted, stripComments } from './check-listen-private.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const roots = [];

/** A clean tree — the detectors, the tap, the bridge keeping `listen.json`, the page — plus `extra`. */
function tree(extra = {}) {
  const root = mkdtempSync(join(tmpdir(), 'listen-private-'));
  roots.push(root);
  const files = {
    'crates/wavelyne-score/src/listen/mod.rs':
      "/// Never written as a WAV, never kept with std::fs.\npub fn feed<'a>(wave: &'a [f32]) -> usize { wave.len() }",
    'crates/wavelyne-score/src/listen/pitch.rs': "pub fn waveform_period() { let _q = '\"'; }",
    'crates/wavelyne-audio/src/listentap.rs': 'pub struct ListenTap; // never a TakeWriter',
    'crates/wavelyne-app/src/score/listen/settings.rs':
      'pub const FILE: &str = "listen.json";\nconst FAILED: &str = "listen.failed";',
    'crates/wavelyne-app/src/score/listen/mod.rs': 'pub struct Listening;',
    // Not listening's: free to use files.
    'crates/wavelyne-audio/src/record.rs': 'use std::fs; fn wav() { TakeWriter::create(); }',
    'src/score/state/listen.ts': "export const ask = () => invoke('listen_status');",
    'src/score/components/Listen/PrivacyNote.tsx':
      '// Never getUserMedia: Wavelyne hears, the page does not.\nexport const x = "http://a";',
    // The room's voice opens the microphone with consent: its own rule, not this one's.
    'src/lib/room/voice.ts': 'navigator.mediaDevices.getUserMedia({ audio: true });',
    ...extra,
  };
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return root;
}

afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

describe('check-listen-private', () => {
  it('passes listening that keeps nothing, and words about what is never done', () => {
    const root = tree();
    expect(check(root)).toEqual([]);
    expect(counted(root)).toBe(5);
  });

  it('refuses a file, a sound file, an encoder or a take in listening’s code', () => {
    const findings = check(
      tree({
        'crates/wavelyne-score/src/listen/onsets.rs':
          'fn keep() { std::fs::write("take", b"").ok(); }',
        'crates/wavelyne-app/src/score/listen/worker.rs':
          'fn keep() { let _ = File::create("x"); }',
        'crates/wavelyne-audio/src/listentap.rs': 'fn keep() { crate::wav::encode(); }',
        'crates/wavelyne-score/src/listen/drums.rs': 'fn keep() { flacenc::encode(); }',
        'crates/wavelyne-app/src/score/listen/mod.rs': 'fn keep() { TakeSession::start(); }',
      }),
    ).join('\n');
    expect(findings).toMatch(/listen\/onsets\.rs: listening reaches for the file system/);
    expect(findings).toMatch(/listen\/worker\.rs: listening reaches for a file/);
    expect(findings).toMatch(/listentap\.rs: listening reaches for a sound file/);
    expect(findings).toMatch(/listen\/drums\.rs: listening reaches for an encoder/);
    expect(findings).toMatch(/score\/listen\/mod\.rs: listening reaches for a take/);
  });

  // ⛔ 425.2 (A-R): `std::fs` named inside a grouped import is the same reach for a file.
  it('refuses the file system reached through a grouped import', () => {
    const findings = check(
      tree({
        'crates/wavelyne-score/src/listen/onsets.rs':
          'use std::{collections::BTreeMap, fs};\nfn keep() { fs::write("take", b"").ok(); }',
        'crates/wavelyne-app/src/score/listen/worker.rs':
          'use std::{\n    io,\n    fs::write as kept,\n};\nfn keep() { kept("x", b"").ok(); }',
      }),
    ).join('\n');
    expect(findings).toMatch(/listen\/onsets\.rs: listening reaches for the file system/);
    expect(findings).toMatch(/listen\/worker\.rs: listening reaches for the file system/);
  });

  it('lets the bridge keep listen.json and nothing else', () => {
    const findings = check(
      tree({
        'crates/wavelyne-app/src/score/listen/settings.rs':
          'const FILE: &str = "listen.json";\nconst TAKE: &str = "last-take.wav";\nconst LOG: &str = "heard.txt";',
      }),
    ).join('\n');
    expect(findings).toMatch(/names "last-take\.wav"/);
    expect(findings).toMatch(/names "heard\.txt"/);
    expect(findings).not.toMatch(/names "listen\.json"/);
  });

  it('refuses the lessons’ page opening or recording the browser’s microphone', () => {
    const findings = check(
      tree({
        'src/score/lib/mic.ts': 'navigator.mediaDevices.getUserMedia({ audio: true });',
        'src/components/lessons/Take.tsx': 'new MediaRecorder(stream);',
        'src/state/listenScope.ts': 'context.createMediaStreamSource(stream);',
      }),
    );
    expect(findings).toEqual([
      expect.stringContaining('src/components/lessons/Take.tsx: the page records'),
      expect.stringContaining('src/score/lib/mic.ts: the page opens the browser’s microphone'),
      expect.stringContaining('src/state/listenScope.ts: the page plays a microphone'),
    ]);
  });

  it('reads past comments and keeps strings, a char literal and a lifetime', () => {
    expect(stripComments('let a = "http://x"; // std::fs\n/* File:: */ b', true)).toBe(
      'let a = "http://x"; \n b',
    );
    expect(stripComments("fn f<'a>(q: char) { q == '\"' } // wav", true)).toBe(
      "fn f<'a>(q: char) { q == '\"' } ",
    );
    expect(stripComments("const u = 'http://y'; // getUserMedia")).toBe("const u = 'http://y'; ");
  });

  it('passes the tree as it stands', () => {
    expect(check(ROOT)).toEqual([]);
  });
});
