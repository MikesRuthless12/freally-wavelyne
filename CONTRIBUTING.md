# Contributing to Freally Wavelyne

Freally Wavelyne is **proprietary and All Rights Reserved**, and its source is
published for transparency, evaluation and contribution. Contributions are
welcome under the terms in [`LICENSE`](LICENSE) — please read that first,
especially the CONTRIBUTIONS paragraph, because submitting a pull request grants
the Owner a licence to use your work.

## What is most useful

1. **Bug reports.** Use the in-app reporter (Settings → General, or the dialog
   that appears after a crash) — it fills in your OS, version, audio device and
   buffer size for you. Nothing is sent unless you press send.
2. **Translations.** All 18 locale catalogs live in `src/i18n/locales/`. A fix to
   a clumsy string in your language is one of the most valuable things you can
   send.
3. **Host and hardware reports.** "This plugin does not load in Wavelyne on Fedora"
   is something CI cannot discover.
4. **Documentation fixes.**

## What to check before opening a pull request

```bash
npm run ci:local          # all fifteen gates, with CI's own environment
```

Everything must be green. In particular:

- **`cargo fmt --all --check`** and **`cargo clippy -- -D warnings`**.
- **The licence gate.** ⛔ A new dependency must be MIT, Apache-2.0, BSD, ISC,
  MPL-2.0 or equivalent. **GPL and LGPL are refused** and `cargo deny` will fail
  the build — this is a legal constraint of a proprietary product, not a
  preference.
- **The denylist gate.** ⛔ No AI or ML runtime, no model file, no analytics SDK,
  and no HTTP client outside the collaboration crate.
- **The locale gate.** A new string goes in **all 18** catalogs with identical
  keys and placeholders.
- **The token gate.** No hard-coded colour, spacing or radius — use the custom
  properties. Both themes must pass contrast.
- **A new test must have been watched failing.** Break what it guards, confirm
  red, restore, confirm green. A test that has never been red has never been
  tested.

## What will be declined

- A dependency under a copyleft licence.
- Anything that adds a machine-learning model, an inference runtime, or a feature
  described as AI.
- Anything that makes a network request the user did not initiate — telemetry,
  analytics, a background update check, a crash report that sends itself.
- Anything that requires a server, an account, or a paid service to work.
- A feature that only works on one operating system, unless it is inherently
  platform-specific and degrades honestly on the others.
- Anything that copies interface art, icons, presets or sample content from
  another product.

## Your contribution must be your own

By submitting, you confirm your work is original, that you have the right to
submit it, and that it contains no code, audio, MIDI or data copied from a
commercial product, recording or sample pack.
