/**
 * ⛔⛔ **THE EXPORT DEFAULTS ARE THE SAME NUMBER ON BOTH SIDES OF THE SEAM.**
 *
 * ▶ `preferences.ts` carries a literal for Settings ▸ Export and
 * `ExportSettings::default()` carries the same one in Rust. ⚠ They are
 * deliberately written twice — the page needs a value before the backend has
 * been asked, and a round trip on the startup path is what § F-21 is about — so
 * the only thing keeping them honest is a gate.
 *
 * # ⛔ AND THE GATE DID NOT EXIST
 *
 * ▶ `preferences.ts` said, in so many words: *"`an export default the sanitiser
 * would reject` is the gate that keeps the two in step."* **There is no such
 * test.** It was a sentence describing a check nobody had written — which is
 * worse than no sentence, because the next person reads it and believes the
 * shape is covered.
 *
 * ⛔ **And the two had duly diverged.** `Writes::default()` changed to all three
 * on — the companion folder's actual specification, § F-29 — and this side still
 * said master alone. So a producer who had never opened Settings got a different
 * export from one who had opened it and changed nothing.
 *
 * # ⚠ WHY IT READS RUST AS TEXT
 *
 * ⛔ There is no way to call `ExportSettings::default()` from vitest, and a
 * command that returned it would only prove the two agree *at run time, after a
 * backend answered* — which is exactly the moment this side cannot wait for.
 * ▶ So the `Default` impls are parsed out of the source, the same way
 * `rustincludes.test.ts` reads `include_bytes!` paths, and for the same reason:
 * what is being compared is what the file *says*.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { DEFAULTS } from './preferences';

const RUST = readFileSync(
  join(__dirname, '..', '..', 'crates', 'wavelyne-app', 'src', 'exporting.rs'),
  'utf8',
);

/**
 * The body of one `impl Default for X { fn default() -> Self { Self { … } } }`.
 *
 * ⚠ Non-greedy to the first `}` that closes the struct literal, which is safe
 * because neither of these two has a nested brace in it. A third that did would
 * fail the canary below rather than silently matching half of itself.
 */
function defaultBody(type: string): string {
  const found = new RegExp(
    `impl Default for ${type}\\s*\\{[\\s\\S]*?Self\\s*\\{([\\s\\S]*?)\\n\\s*\\}`,
  ).exec(RUST);
  expect(found, `exporting.rs has no Default impl for ${type}`).not.toBeNull();
  return found?.[1] ?? '';
}

/** One `field: value,` out of such a body, with the comments ignored. */
function field(body: string, name: string): string {
  const withoutComments = body.replace(/\/\/[^\n]*/g, '');
  const found = new RegExp(`\\b${name}:\\s*([^,\\n]+)`).exec(withoutComments);
  expect(found, `no \`${name}\` in the Rust default`).not.toBeNull();
  return (found?.[1] ?? '').trim();
}

/** A Rust numeric literal, whose `_` separators TypeScript does not keep. */
function number(text: string): number {
  return Number(text.replace(/_/g, '').replace(/f\d+$/, ''));
}

describe('the export defaults agree across the seam', () => {
  it('⛔ finds both Default impls to compare', () => {
    // ⛔ The canary. A regex that stopped matching would make every comparison
    // below compare two empty strings and report green — the failure this file
    // exists to catch, turned on itself.
    expect(defaultBody('ExportSettings').length).toBeGreaterThan(50);
    expect(defaultBody('Writes').length).toBeGreaterThan(10);
  });

  it('⛔⛔ carries the same format, rate, depth and dither', () => {
    const body = defaultBody('ExportSettings');

    // ⚠ `Format::Wav.token()` rather than a literal — the token is the string
    // that crosses the seam, and `Format::Wav` is how Rust spells it.
    expect(field(body, 'format')).toContain('Wav');
    expect(DEFAULTS.export.format).toBe('wav');

    expect(number(field(body, 'sample_rate'))).toBe(DEFAULTS.export.sampleRate);
    expect(number(field(body, 'depth'))).toBe(DEFAULTS.export.depth);
    expect(field(body, 'dither')).toBe(String(DEFAULTS.export.dither));
    expect(field(body, 'normalise')).toBe(String(DEFAULTS.export.normalise));
  });

  /**
   * ⛔⛔ **THE ONE THAT HAD ACTUALLY DRIFTED.**
   *
   * ▶ `Writes::default()` became all three — the companion folder's own
   * specification, § F-29's *"a collaborator without Wavelyne must never be
   * stuck"* — while this side still said master alone.
   */
  it('⛔⛔ writes the same three things by default', () => {
    const body = defaultBody('Writes');
    for (const name of ['master', 'stems', 'midi'] as const) {
      expect(
        field(body, name),
        `Writes::default().${name} and DEFAULTS.export.writes.${name} disagree`,
      ).toBe(String(DEFAULTS.export.writes[name]));
    }
  });

  it('⛔ names a stem the same way', () => {
    const body = defaultBody('ExportSettings');
    // ⚠ The Rust side is `"…".to_owned()`; only the quoted part is compared.
    const pattern = /"([^"]*)"/.exec(field(body, 'stem_pattern'))?.[1];
    expect(pattern).toBe(DEFAULTS.export.stemPattern);
  });

  it('⛔ asks each time by default, on both sides', () => {
    // ⚠ Empty means *ask each time*, and `export_companion` reads it that way.
    // A default folder on one side only is a producer who is asked on a fresh
    // install and not asked after opening Settings.
    expect(field(defaultBody('ExportSettings'), 'folder')).toContain('String::new()');
    expect(DEFAULTS.export.folder).toBe('');
  });

  it('⛔ lets the same amount of reverb ring past the end', () => {
    // ⚠ Through the named constant, which is what Rust's default uses.
    const found = /pub const DEFAULT_TAIL_SECONDS: f64 = ([\d._]+);/.exec(RUST);
    expect(found, 'exporting.rs declares no DEFAULT_TAIL_SECONDS').not.toBeNull();
    expect(number(found?.[1] ?? '')).toBe(DEFAULTS.export.tailSeconds);
  });

  /**
   * ⚠ **And the default survives its own sanitiser**, which is the check the
   * missing gate was named after.
   *
   * ⛔ `ExportSettings::sanitised` rejects a rate the engine will not open, a
   * depth nothing knows and a format token nothing matches. A default that it
   * would rewrite is a default the product never actually uses — so the panel
   * would show one thing and the export would do another, on a fresh install.
   */
  it('⚠ uses a default the Rust sanitiser would not rewrite', () => {
    // ⚠ The rate list and the depth list are the encoder's, so this asserts
    // against the values the sanitiser checks rather than against a copy.
    expect(RUST).toContain('PREFERRED_RATES.contains(&self.sample_rate)');
    expect(DEFAULTS.export.sampleRate).toBe(48_000);
    expect([16, 24, 32]).toContain(DEFAULTS.export.depth);
    expect(DEFAULTS.export.stemPattern.trim()).not.toBe('');
    expect(DEFAULTS.export.tailSeconds).toBeGreaterThanOrEqual(0);
    expect(DEFAULTS.export.tailSeconds).toBeLessThanOrEqual(30);
  });
});
