/**
 * ⛔⛔ **THE PHONE'S MIXER, RUN** — the gains MixSir's page (`crates/wavelyne-link/src/page.rs`)
 * gives its strips, executed rather than string-matched.
 *
 * ▶ The sidecar sends the mix (the song as rendered, the producer's master chain and all) AND a
 * stem per track — and the build spec says the mix *is* the stems at unity
 * (`docs/build-mixsir-prompts.md` § 7). So the two are alternatives: heard together, the song
 * plays twice over itself, six decibels hot and into the limiter, and every stem's knob moves a
 * copy that the mix underneath drowns. ⚠ The page's own script is read out of the Rust string and
 * run here on plain objects standing in for its Web Audio nodes.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const PAGE = readFileSync(
  join(__dirname, '..', '..', 'crates', 'wavelyne-link', 'src', 'page.rs'),
  'utf8',
);

/** One top-level function of the page's script, by name (`async ` for an async one): `''` when it has none. */
function source(name: string, prefix: '' | 'async ' = ''): string {
  const start = PAGE.indexOf(`\n${prefix}function ${name}(`);
  if (start < 0) return '';
  const end = PAGE.indexOf('\n}\n', start);
  return PAGE.slice(start, end + 2);
}

interface Strip {
  name: string;
  mix: boolean;
  gainDb: number;
  pan: number;
  muted: boolean;
  soloed: boolean;
  gain: { gain: { value: number } };
}

function strip(name: string, mix = false): Strip {
  return {
    name,
    mix,
    gainDb: 0,
    pan: 0,
    muted: false,
    soloed: false,
    gain: { gain: { value: -1 } },
  };
}

/** The page's `applyGains` (and whatever it calls), run over `parts`; each strip's gain after. */
function gains(parts: Strip[]): Record<string, number> {
  // eslint-disable-next-line @typescript-eslint/no-implied-eval -- the page's own script, read from the repo
  const run = new Function(
    'parts',
    `${source('heard')}\n${source('applyGains')}\napplyGains();`,
  ) as (parts: Strip[]) => void;
  run(parts);
  return Object.fromEntries(parts.map((p) => [p.name, Number(p.gain.gain.value.toFixed(3))]));
}

/** The parts the page's download of strip `index` renders (`rendered`), by name. */
function renders(parts: Strip[], index: number): string[] {
  // eslint-disable-next-line @typescript-eslint/no-implied-eval -- the page's own script, read from the repo
  const run = new Function(
    'parts',
    'index',
    `${source('heard')}
${source('rendered')}
return rendered(index).map((p) => p.name);`,
  ) as (parts: Strip[], index: number) => string[];
  return run(parts, index);
}

function song(): Strip[] {
  return [strip('Mix', true), strip('Drums'), strip('Bass'), strip('Keys')];
}

describe('⛔ MixSir: the mix and its stems are never heard together', () => {
  it('⛔ Play, untouched, is the mix alone — never the song doubled under its own stems', () => {
    expect(gains(song())).toEqual({ Mix: 1, Drums: 0, Bass: 0, Keys: 0 });
  });

  it('⛔ a stem touched is the stems balanced, the mix silent — so every knob is heard', () => {
    const muted = song();
    muted[1]!.muted = true;
    expect(gains(muted)).toEqual({ Mix: 0, Drums: 0, Bass: 1, Keys: 1 });

    const soloed = song();
    soloed[2]!.soloed = true;
    expect(gains(soloed)).toEqual({ Mix: 0, Drums: 0, Bass: 1, Keys: 0 });

    const turned = song();
    turned[3]!.gainDb = -6;
    expect(gains(turned)).toEqual({ Mix: 0, Drums: 1, Bass: 1, Keys: 0.501 });

    const panned = song();
    panned[1]!.pan = -0.5;
    expect(gains(panned)).toEqual({ Mix: 0, Drums: 1, Bass: 1, Keys: 1 });
  });

  it('the mix muted is the stems at unity; the mix soloed is the mix alone', () => {
    const muted = song();
    muted[0]!.muted = true;
    expect(gains(muted)).toEqual({ Mix: 0, Drums: 1, Bass: 1, Keys: 1 });

    const soloed = song();
    soloed[0]!.soloed = true;
    soloed[1]!.soloed = true;
    expect(gains(soloed)).toEqual({ Mix: 1, Drums: 0, Bass: 0, Keys: 0 });

    const quieter = song();
    quieter[0]!.gainDb = -6;
    expect(gains(quieter)).toEqual({ Mix: 0.501, Drums: 0, Bass: 0, Keys: 0 });
  });

  it('⚠ solo still wins over mute among the stems, as it does in the host', () => {
    const both = song();
    both[1]!.soloed = true;
    both[1]!.muted = true;
    both[2]!.muted = true;
    expect(gains(both)).toEqual({ Mix: 0, Drums: 1, Bass: 0, Keys: 0 });
  });

  it('⚠ a pan move re-weighs what is heard, as a gain move does', () => {
    const pan = PAGE.slice(PAGE.indexOf("knob('Pan'"), PAGE.indexOf('// ⚠ SAY WHAT THE FILE IS'));
    expect(pan).toContain('applyGains()');
  });
});

/** The page's `door()`, run with `answer` standing in for `/door`; whether the row is hidden after. */
async function doorAfter(answer: () => Promise<unknown>): Promise<boolean> {
  const row = { hidden: true };
  // eslint-disable-next-line @typescript-eslint/no-implied-eval -- the page's own script, read from the repo
  const run = new Function('ask', 'generateRow', `${source('door', 'async ')}\nreturn door();`) as (
    ask: (path: string) => Promise<{ json: () => Promise<unknown> }>,
    row: { hidden: boolean },
  ) => Promise<void>;
  const asked: string[] = [];
  await run((path) => {
    asked.push(path);
    return Promise.resolve({ json: answer });
  }, row);
  expect(asked).toEqual(['/door']);
  return row.hidden;
}

describe("⛔ MixSir: the phone's Generate shows only while MIDI Master has the door (TASK-617)", () => {
  it('⛔ shown on a yes, and on nothing else', async () => {
    expect(await doorAfter(() => Promise.resolve({ generate: true }))).toBe(false);
    expect(await doorAfter(() => Promise.resolve({ generate: false }))).toBe(true);
    expect(await doorAfter(() => Promise.resolve({ generate: 'true' }))).toBe(true);
    expect(await doorAfter(() => Promise.resolve({}))).toBe(true);
  });

  it('⚠ hidden again the moment the desk stops answering', async () => {
    expect(await doorAfter(() => Promise.reject(new Error('refused')))).toBe(true);
  });
});

/**
 * ⛔ Gemini's review (2026-12-01), B-12: the Mix strip's download rendered the mix as it came, with
 * every stem's fader, pan, mute and solo on the phone left out of it, while what the phone played
 * was the stems.
 */
describe('⛔ MixSir: a download is what the phone was playing', () => {
  it('⛔ the Mix, with a stem touched, is the stems that play, each through its own knob', () => {
    const touched = song();
    touched[1]!.muted = true;
    touched[2]!.gainDb = -6;
    expect(renders(touched, 0)).toEqual(['Bass', 'Keys']);
  });

  it('the Mix untouched is the mix, and a stem is itself', () => {
    expect(renders(song(), 0)).toEqual(['Mix']);
    expect(renders(song(), 2)).toEqual(['Bass']);
  });
});
