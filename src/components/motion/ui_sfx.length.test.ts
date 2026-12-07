import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { braceBody, declarationsIn, readTokensCss, stripComments } from '../../styles/tokens.parse';

import { MOVES, rowOf, SAMPLE_RATE, type MoveId, type SoundId } from './motion';

/**
 * ⛔ **Each interface sound is exactly as long as its move** (owner,
 * 2026-09-30, for every Freally app: *"ensure that the sound lasts as long as
 * the panel hiding/showing does"*). Freally Flipcopy's test, with Wavelyne's
 * folders: every shipped WAV is held to its row of `motion.json` within 5 ms —
 * so a duration changed in the table alone, without the playbook making the
 * sound again, is red here.
 */
const DIR = join(__dirname, '..', '..', '..', 'public', 'ui', 'sfx', 'ui');
const TOLERANCE_MS = 5;

/** A PCM WAV's sample rate and length in frames, read from its own chunks. */
function wavLength(bytes: Buffer): { rate: number; frames: number } {
  expect(bytes.toString('ascii', 0, 4)).toBe('RIFF');
  expect(bytes.toString('ascii', 8, 12)).toBe('WAVE');
  let at = 12;
  let rate = 0;
  let blockAlign = 0;
  while (at + 8 <= bytes.length) {
    const id = bytes.toString('ascii', at, at + 4);
    const size = bytes.readUInt32LE(at + 4);
    if (id === 'fmt ') {
      rate = bytes.readUInt32LE(at + 12);
      blockAlign = bytes.readUInt16LE(at + 20);
    } else if (id === 'data') {
      return { rate, frames: size / blockAlign };
    }
    at += 8 + size + (size & 1);
  }
  throw new Error('no data chunk');
}

const IDS: SoundId[] = [...(Object.keys(MOVES) as MoveId[]), 'still'];

describe('the interface sounds are as long as their moves', () => {
  it.each(IDS)('%s', (id) => {
    const row = rowOf(id);
    const { rate, frames } = wavLength(readFileSync(join(DIR, row.sound)));
    expect(rate).toBe(SAMPLE_RATE);
    const ms = (frames * 1000) / rate;
    expect(Math.abs(ms - row.ms)).toBeLessThanOrEqual(TOLERANCE_MS);
  });

  it('every shipped sound is a row of the table, and every row has one', () => {
    const shipped = readdirSync(DIR)
      .filter((name) => name.endsWith('.wav'))
      .sort();
    expect(shipped).toEqual(IDS.map((id) => rowOf(id).sound).sort());
  });
});

/**
 * ⛔ **The moves read the same rows**: the stylesheet's duration for each move
 * Wavelyne makes — a dialog opened and closed, a docked panel shown and
 * hidden — is the table's, so the sound and the move end together. Under
 * reduced motion every one is zero: there is no move, and the tick plays
 * instead.
 *
 * ⚠ **The duration, not the curve.** Wavelyne's moves are the cut (§ F-22),
 * whose blade runs on `--ease-blade` — its signature — so only the time comes
 * from the family's table. Pop-out and pop-in have no move in this window at
 * all: a native window opens and closes, so they have no token.
 */
describe('the moves are as long as the table says', () => {
  const TOKENS: Record<string, MoveId> = {
    '--duration-modal-open': 'modal.open',
    '--duration-modal-close': 'modal.close',
    '--duration-panel-show': 'panel.show',
    '--duration-panel-hide': 'panel.hide',
  };
  const css = readTokensCss();
  const base = declarationsIn(css, ':root', false);
  const source = stripComments(css);
  const start = source.search(/@media\s*\(\s*prefers-reduced-motion\s*:\s*reduce\s*\)\s*\{/);
  const reduced = braceBody(source, source.indexOf('{', start))?.text ?? '';

  it.each(Object.entries(TOKENS))('%s is %s', (token, id) => {
    expect(base.get(token)).toBe(`${MOVES[id].ms}ms`);
    expect(reduced).toMatch(new RegExp(`${token}\\s*:\\s*0ms\\s*;`));
  });

  it('the cut uses them: a dialog and a panel each way', () => {
    const motion = stripComments(
      readFileSync(join(__dirname, '..', '..', 'styles', 'motion.css'), 'utf8'),
    );
    for (const [kind, way, token] of [
      ['modal', 'in', '--duration-modal-open'],
      ['modal', 'out', '--duration-modal-close'],
      ['panel', 'in', '--duration-panel-show'],
      ['panel', 'out', '--duration-panel-hide'],
    ] as const) {
      const rule = new RegExp(
        `\\.wavelyne-cut\\[data-${kind}-cut='true'\\]\\[data-cut='${way}'\\]\\s*\\{\\s*animation-duration:\\s*var\\(${token}\\);`,
      );
      expect(motion, `${kind} ${way}`).toMatch(rule);
    }
  });
});
