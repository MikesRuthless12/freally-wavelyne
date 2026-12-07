/**
 * § F-30's six categories, on the TypeScript side of the generated file.
 *
 * ⛔ *"Never omit a category — Rust crates, npm packages, the VST3 SDK, codecs,
 * icon sets, and the owner-supplied artwork all appear."* The generator
 * (`scripts/check-licences.mjs`) owns the same six ids and refuses to write
 * when one of them has no components; this file is how the **page** knows what
 * to call them.
 *
 * ⛔ **[[CREDIT_KIND_LABEL]] is a `Record` over a closed union on purpose.**
 * A seventh category cannot be added to [[CreditKind]] without `tsc` demanding
 * a heading for it, which turns "never omit a category" from a rule somebody
 * has to remember into a compile error. ⚠ It cannot make the *generated file*
 * type-check — JSON has no types — so `credits.categories.test.ts` covers the
 * other direction: a kind that reaches the JSON and is absent from this union
 * fails there.
 */

/** The six ids, in the order they render. */
export const CREDIT_KINDS = ['sdk', 'codec', 'crate', 'iconset', 'npm', 'asset'] as const;

/** One of § F-30's six categories. */
export type CreditKind = (typeof CREDIT_KINDS)[number];

/** The translation key that names each category on the credits page. */
export const CREDIT_KIND_LABEL: Record<CreditKind, string> = {
  sdk: 'settings.creditsKindSdk',
  codec: 'settings.creditsKindCodec',
  crate: 'settings.creditsKindCrate',
  iconset: 'settings.creditsKindIconset',
  npm: 'settings.creditsKindNpm',
  asset: 'settings.creditsKindAsset',
};

/**
 * Whether a `kind` read out of the generated JSON is one this build knows.
 *
 * ⚠ The answer is allowed to be **no**. A kind the union has never heard of is
 * rendered under its own raw id rather than dropped — dropping is exactly what
 * the generator's old `['crate', 'npm', 'asset']` literal did to the notices
 * file, silently, with every gate green.
 */
export function isCreditKind(kind: string): kind is CreditKind {
  return (CREDIT_KINDS as readonly string[]).includes(kind);
}
