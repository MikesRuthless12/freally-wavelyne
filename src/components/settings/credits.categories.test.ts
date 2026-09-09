/**
 * ⛔ **§ F-30's six categories, checked against the file that is actually
 * committed** — *"Never omit a category — Rust crates, npm packages, the VST3
 * SDK, codecs, icon sets, and the owner-supplied artwork all appear."*
 *
 * ⚠ **This is half a gate on its own, deliberately.** It reads
 * `credits.generated.json` from the tree and asks nothing of `cargo`, so it
 * stays in the watch-mode unit suite. What makes reading a checked-in artefact
 * meaningful is the other half: `node scripts/check-licences.mjs --check`,
 * `ci:local`'s `licences` gate, proves in the same run that this file matches a
 * fresh walk of both lockfiles. Neither is sufficient alone — the drift gate
 * cannot say what a category *is*, and this test cannot say the file is
 * current.
 *
 * ⚠ **It is not `credits_generated.test.ts`.** § F-30 names that file; TASK-012
 * recorded, and this task keeps, the decision not to write it: a vitest that
 * shells out to `cargo metadata` would put a Rust toolchain in the front-end
 * unit suite and add seconds to every watch run, to re-ask a question `--check`
 * already answers in the place that has cargo. What was missing was never the
 * drift check — it was that nothing anywhere knew what the six categories were.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { CREDIT_KINDS, CREDIT_KIND_LABEL } from './creditKinds';

interface Entry {
  readonly kind: string;
  readonly name: string;
  readonly licence: string;
  readonly authors?: readonly string[];
  readonly dev?: boolean;
}

const credits = JSON.parse(
  readFileSync(join(__dirname, '..', '..', 'assets', 'credits.generated.json'), 'utf8'),
) as { counts: { total: number }; entries: Entry[] };

const english = JSON.parse(
  readFileSync(join(__dirname, '..', '..', 'i18n', 'locales', 'en.json'), 'utf8'),
) as { settings: Record<string, string> };

describe('the generated credits', () => {
  it('carries every one of § F-30 six categories, and nothing the page cannot name', () => {
    // ⛔ Set equality in BOTH directions. "Every declared kind has entries"
    // alone would pass a file that also carried a seventh kind the page has no
    // heading for; "every kind in the file is declared" alone would pass a file
    // that had quietly lost the codecs.
    const present = [...new Set(credits.entries.map((entry) => entry.kind))].sort();
    expect(present).toEqual([...CREDIT_KINDS].sort());
  });

  it('has at least one component under each category', () => {
    const empty = CREDIT_KINDS.filter(
      (kind) => !credits.entries.some((entry) => entry.kind === kind),
    );
    expect(empty).toEqual([]);
  });

  it('names the plug-in SDK and its author, which no lockfile does', () => {
    // ⛔ `docs/legal/vst3-sdk.md` § 5 says the MIT notice is discharged in this
    // file. It was not: the graph carries the binding crate, and neither the
    // SDK's name nor its holder appeared anywhere in either generated file.
    const sdk = credits.entries.find((entry) => entry.name === 'VST 3 Plug-In SDK');
    expect(sdk?.kind).toBe('sdk');
    expect(sdk?.licence).toBe('MIT');
    expect(sdk?.authors?.[0] ?? '').toContain('Steinberg Media Technologies GmbH');
  });

  it('separates what ships from what only builds', () => {
    // ⛔ A declared number is not a measurement: this counts the entries rather
    // than reading `counts`. The page's headline is computed the same way, and
    // the whole defect was that it counted the build tools too.
    const shipped = credits.entries.filter((entry) => entry.dev !== true).length;
    expect(shipped).toBeGreaterThan(0);
    expect(shipped).toBeLessThan(credits.entries.length);
  });

  it('has a translated heading for every category the page can render', () => {
    // ⚠ `t(CREDIT_KIND_LABEL[kind])` is a variable key, so `locales.test.ts`'s
    // literal-key scan cannot see these six. It checks parity across all
    // eighteen catalogues, so English is enough to check here.
    const missing = CREDIT_KINDS.filter(
      (kind) => english.settings[CREDIT_KIND_LABEL[kind].replace('settings.', '')] === undefined,
    );
    expect(missing).toEqual([]);
  });
});
