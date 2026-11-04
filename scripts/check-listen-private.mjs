#!/usr/bin/env node
/**
 * ⛔⛔ **LISTENING SAVES NO AUDIO** — TASK-405 (PRD FR-115; Freally Handscore's FR-165 and its
 * `scripts/check-listen-private.mjs`, ported).
 *
 * Live listening analyses the input on this computer, only while the light is on, and writes
 * no sound anywhere. This fails the build when:
 *
 *   1. listening's code — the detectors (`crates/wavelyne-score/src/listen/**`), the engine's
 *      tap (`crates/wavelyne-audio/src/listentap.rs`) and the bridge's listening
 *      (`crates/wavelyne-app/src/score/listen/**`) — reaches for a file (`std::fs`, `File::`),
 *      a sound file (`wav`), an encoder (`freally_encode`, `flacenc`) or a take
 *      (`TakeWriter`, `TakeSession`);
 *   2. the bridge's listening names any file but its own numbers, `listen.json`;
 *   3. the lessons' or the listening page opens the browser's own microphone or records it
 *      (`getUserMedia`, `MediaRecorder`, `createMediaStreamSource`) — under `src/score/`, or
 *      in any page file whose path says `listen` or `lesson`. ⚠ Not the whole of `src/`, as
 *      Handscore's did: the room's voice and video (`src/lib/room/`) open the microphone with
 *      the producer's consent, and that is the room's own rule.
 *
 * Comments are read past: a sentence saying what is never done is not the doing of it.
 *
 * Usage: node scripts/check-listen-private.mjs [root]
 */

import { existsSync, readFileSync } from 'node:fs';
import { basename, join, relative } from 'node:path';
import { argv, exit } from 'node:process';

import { ROOT, walk } from './lib/files.mjs';
import { isMain } from './lib/playbook.mjs';

/** What listening's Rust may never reach for. */
const KEEPING = [
  // ⚠ And inside a grouped import (`use std::{io, fs};`, one level of nesting read through) —
  // 425.2: that reached the file system past the plain `std::fs`.
  [/\bstd\s*::\s*(?:fs\b|\{(?:[^{}]|\{[^{}]*\})*?\bfs\b)/, 'the file system (`std::fs`)'],
  [/\bFile\s*::/, 'a file (`File::`)'],
  // `wav`, `.wav`, `Wav…`, `WAV` — never "wave" or "waveform".
  [/\b(?:wav|Wav|WAV)(?![a-z])/, 'a sound file (`wav`)'],
  [/\b(?:freally_encode|flacenc)\b/, 'an encoder'],
  [/\b(?:TakeWriter|TakeSession)\b/, 'a take (`TakeWriter`)'],
];
/** The one file the bridge's listening keeps: numbers and names. */
const KEPT = 'listen.json';
/** A file's name in a Rust string: data, text or sound. */
const FILE_NAME = /"([^"\s]*\.(?:json|txt|csv|bin|raw|pcm|wave?|aiff?|flac|ogg|mp3|m4a|caf))"/gi;
/** The browser's own microphone, and recording it. */
const MICROPHONE = [
  [/\bgetUserMedia\b/, 'opens the browser’s microphone (`getUserMedia`)'],
  [/\bMediaRecorder\b/, 'records (`MediaRecorder`)'],
  [/\bcreateMediaStreamSource\b/, 'plays a microphone into the page (`createMediaStreamSource`)'],
];

const posix = (path) => path.replaceAll('\\', '/');

/**
 * ⚠ **Comments read past, strings kept**: `//` and `/* … *\/` outside a string are dropped (a
 * `//` inside `"http://…"` is not a comment). `rust`: `'` is a char literal or a lifetime,
 * never a string; otherwise (TypeScript) it opens one.
 */
export function stripComments(text, rust = false) {
  let out = '';
  let quote = null;
  for (let at = 0; at < text.length; at += 1) {
    const c = text[at];
    if (quote === null && rust && c === "'") {
      // A char literal (`'"'`, `'\n'`) kept whole; a lifetime is one character.
      const long = text[at + 1] === '\\' ? 4 : 3;
      if (text[at + long - 1] === "'") {
        out += text.slice(at, at + long);
        at += long - 1;
        continue;
      }
      out += c;
      continue;
    }
    if (quote !== null) {
      out += c;
      if (c === '\\') {
        out += text[at + 1] ?? '';
        at += 1;
      } else if (c === quote) {
        quote = null;
      }
      continue;
    }
    if (c === '/' && text[at + 1] === '/') {
      const end = text.indexOf('\n', at);
      if (end === -1) break;
      at = end - 1;
      continue;
    }
    if (c === '/' && text[at + 1] === '*') {
      const end = text.indexOf('*/', at + 2);
      if (end === -1) break;
      at = end + 1;
      continue;
    }
    // ⚠ A Rust lifetime (`'a`) is not a quote: only `"` opens a string in Rust; `'` and `` ` ``
    // open one in TypeScript.
    if (c === '"' || (!rust && (c === "'" || c === '`'))) quote = c;
    out += c;
  }
  return out;
}

/** Listening's Rust files under `root`, and which of them are the bridge's. */
function listening(root) {
  const files = [];
  const add = (dir, bridge) => {
    if (!existsSync(dir)) return;
    for (const file of walk(dir, { match: /\.rs$/ })) files.push({ file, bridge });
  };
  add(join(root, 'crates', 'wavelyne-score', 'src', 'listen'), false);
  add(join(root, 'crates', 'wavelyne-app', 'src', 'score', 'listen'), true);
  const tap = join(root, 'crates', 'wavelyne-audio', 'src', 'listentap.rs');
  if (existsSync(tap)) files.push({ file: tap, bridge: false });
  return files;
}

/** Whether a page file is the lessons' or listening's. */
const isListeningPage = (path) =>
  path.startsWith('src/score/') || /listen|lesson/i.test(path.slice('src/'.length));

/**
 * Every finding under `root`.
 *
 * @param {string} root
 * @returns {string[]}
 */
export function check(root) {
  const findings = [];
  for (const { file, bridge } of listening(root)) {
    const path = posix(relative(root, file));
    const code = stripComments(readFileSync(file, 'utf8'), true);
    for (const [pattern, what] of KEEPING) {
      if (pattern.test(code)) findings.push(`${path}: listening reaches for ${what}`);
    }
    if (bridge) {
      for (const [, name] of code.matchAll(FILE_NAME)) {
        if (basename(name) !== KEPT) {
          findings.push(`${path}: names "${name}" — listening keeps only ${KEPT}`);
        }
      }
    }
  }
  const src = join(root, 'src');
  if (existsSync(src)) {
    for (const file of walk(src, { match: /\.(?:ts|tsx|js|jsx|mjs)$/ })) {
      const path = posix(relative(root, file));
      if (!isListeningPage(path)) continue;
      const code = stripComments(readFileSync(file, 'utf8'));
      for (const [pattern, what] of MICROPHONE) {
        if (pattern.test(code)) findings.push(`${path}: the page ${what}`);
      }
    }
  }
  return findings.sort();
}

/** How many listening files were read under `root`. */
export function counted(root) {
  return listening(root).length;
}

if (isMain(import.meta.url)) {
  const root = argv[2] ?? ROOT;
  const read = counted(root);
  if (read === 0) {
    console.error(`check-listen-private: no listening code found under ${root}`);
    exit(2);
  }
  const findings = check(root);
  if (findings.length > 0) {
    console.error(
      '⛔ check-listen-private: nothing heard may be kept, and the page never listens:',
    );
    for (const finding of findings) console.error(`  - ${finding}`);
    exit(1);
  }
  console.log(
    `check-listen-private: ${read} listening files keep nothing but ${KEPT}; ` +
      'the lessons’ page opens no microphone',
  );
}
