# Packaging, signing, and the one key that cannot be replaced

⛔ **This directory holds no secrets and `packaging/secrets/` is `.gitignore`d.**
`*.key` and `*minisign*` are ignored on top of that, so the private half of the
updater key is protected by three separate rules rather than by anybody
remembering.

---

## ⛔⛔ THE UPDATER SIGNING KEY — READ THIS BEFORE THE FIRST RELEASE

The auto-updater (TASK-128, build spec § F-32) only installs an artifact whose
**MiniSign** signature verifies against the public key baked into the
application. That means:

> ⛔ **If the private key is lost, no installation of Freally Wavelyne that is
> already out in the world can ever be updated again.** Not by a new key, not by
> a patch — the old public key is compiled into every copy already installed.
> The only remedy is asking every producer to download and install by hand.

### What exists right now

| | |
|---|---|
| **Public key** | In `src-tauri/tauri.conf.json` under `plugins.updater.pubkey`. It is meant to be public and it is committed. |
| **Private key** | `packaging/secrets/wavelyne-updater.key` — generated 2026-09-11, **untracked**, and it exists on **one machine**. |
| **Passphrase** | None. The protection is the secret store, which is how a key used unattended by CI has to work. |
| **Fingerprint** | The key's own id is in the first line of `packaging/secrets/wavelyne-updater.key.pub` — use it to tell two keys apart, never the filename. |

### ⛔⛔ OWNER'S DECISION, 2026-09-15: THE KEY STAYS ON THIS MACHINE

**It is NOT going into GitHub as `TAURI_SIGNING_PRIVATE_KEY`.**

▶ **What that buys:** the private half exists in exactly two places — this
machine and the owner's backup — and nothing on GitHub can be made to print it.
A repository secret is not readable through the UI, but it *is* readable by any
workflow that runs, which means by any change to a workflow file.

⛔ **What it costs, and it is a real cost:** a release that carries updater
artifacts can no longer be built by CI. It is built **here**, with
`npm run release:local`, and the artifacts are uploaded to the release
afterwards. ⚠ `release.yml` no longer builds anything: it finishes a draft
that `release:upload` staged. ⛔ **And for `v1.0.0`, Actions stay off
altogether** (owner, 2026-10-09) — `docs/runbooks/release.md` replays its
build steps only: ⛔ **no installer is ever public** (owner, 2026-10-09:
*"and i am doing LemonSqueezy, i do not want installers to be public at all"*) — downloads come through Polar.

⚠ **Verified 2026-09-15 rather than assumed:** the repository has **zero**
secrets (`gh api …/actions/secrets`), the key is ignored by **two** rules
(`.gitignore` lines 83 and 86), `git log --all -- packaging/secrets/*` is empty
so it has **never** been committed, and the public key in
`src-tauri/tauri.conf.json` is byte-identical to `wavelyne-updater.key.pub`.
▶ `scripts/secrets-stay-local.test.mjs` is the gate, and it asks **git** rather
than reading `.gitignore` and reasoning about it.

### ⛔ The one thing the owner still has to do

1. **Back the private key up somewhere that is not this machine.** A password
   manager entry holding the file's contents is enough. ⚠ Do it before the first
   release, not after — the first release is what makes the key irreplaceable.
   ✅ **The owner confirmed it is backed up, 2026-10-09.**

### ⚠ Two findings of the 2026-10-09 security review — the owner's to decide

- **SEC-1 (fixed in the gates, a choice left):** until that day `npm run
  ci:linux` copied `packaging/secrets/` into its Docker volume
  `wavelyne-ci-linux-work` on every run. The recipe now excludes and removes
  it, and lays an empty tmpfs over it so nothing in the container can read it.
  The copy is still in the volume until the next run (or `docker volume rm
  wavelyne-ci-linux-work`). It never left this machine. ▶ **Rotating the key
  is cheapest before the first public release** — no installed build trusts it
  yet — and costs the four steps below after it.
- **SEC-2 (open):** the key has **no passphrase** and lives **inside the
  repository folder**, and `release:local` puts it in the environment of the
  whole `tauri build` — every build script and bundler plugin can read it. The
  passphrase-free choice was made for unattended CI, which no longer signs
  anything. ▶ The hardening: move the key outside the repository with a
  passphrase, build without updater artifacts, then sign the installers in a
  separate `tauri signer sign` step so only that process ever holds it.

⚠ **`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` is set to an empty string, not left
unset**, by `scripts/release-local.mjs`. The key has no passphrase, and Tauri
**prompts interactively** when the variable is absent — which hangs a scripted
build for ever with no output saying why.

### ✅ Building the signed release, here

```
npm run release:local
```

⛔ It refuses before compiling anything if the key is missing, and refuses if
the public key in `tauri.conf.json` is not the one the private key belongs to —
a build signed with the wrong key produces artifacts that look perfect and that
no installed copy will ever accept. ⚠ The key is read into a variable, put in
the child's environment, and never printed, logged or written anywhere; the child
inherits stdio so nothing buffers its output.

### ⚠ Why local builds do not need any of this

`bundle.createUpdaterArtifacts` is **`false`** in the committed
`src-tauri/tauri.conf.json`, on purpose: with it `true`, `npm run tauri:build`
fails on every machine that does not hold the private key — which is every
machine except the release runner, **including a contributor following
`README.md`'s *Building from source***, the only way to run this product before
`v1.0.0`.

The release build turns it on with a config overlay instead. `npm run
release:local` does this for you, and chooses the installers from the version —
by hand it is:

```
npm run tauri build -- --config src-tauri/tauri.updater.conf.json --bundles "$(node scripts/tauri-bundles.mjs)"
```

⛔ `src-tauri/tests/updater_signature.rs` fails if that flag is ever flipped to
`true` in the committed config, so this cannot be undone by accident.

### ⚠ If the key ever has to be rotated

There is a way through and it is slow, so it is written down before it is
needed:

1. Generate the new key and add the new public key to `tauri.conf.json`.
2. Release a build signed with the **old** key that carries the new public key.
3. Wait until that build is what people are running.
4. Only then start signing with the new key.

⛔ Skipping step 2 strands every installation older than the switch. There is no
step that recovers them.

---

## The release artifacts, and which of them the updater can use

⛔ **This is Tauri v2's layout.** `src-tauri/tauri.updater.conf.json` sets
`createUpdaterArtifacts: true`, and v2 answers that by **signing the installers
themselves** — `bundle/nsis/` holds `*-setup.exe` and `*-setup.exe.sig` and
nothing else. The `.nsis.zip` / `.msi.zip` / `.AppImage.tar.gz` archives this
table used to list are v1's, written only under `"v1Compatible"`; with them in
the table no manifest could ever have been built from a real release.
`scripts/build-updater-manifest.test.mjs` reads the overlay and fails if the two
ever disagree again.

| File | A person installs it | The updater installs it |
|---|---|---|
| `*_x64-setup.exe` (NSIS) + `.sig` | ✅ | ✅ **Windows** — preferred |
| `*_x64_en-US.msi` + `.sig` | ✅ | ✅ Windows, only when there is no NSIS build. ⚠ A pre-release (`1.0.0-rc`) cannot build an MSI at all — see below |
| `*.dmg` | ✅ | ⛔ — it uses the `.app.tar.gz` |
| `*_universal.app.tar.gz` + `.sig` | — | ✅ **macOS, both architectures** — ⚠ see the naming note below |
| `*.AppImage` + `.sig` | ✅ | ✅ **Linux** |
| `*.deb` | ✅ | ⛔ — a package manager owns it |
| `latest.json` | — | ⛔ **without this, nothing updates and nothing says so** |

⛔⛔ **Every asset's name carries its version as `_<version>_`, and that is
matched as a whole token.** `target/` is never emptied between builds, so the
RC's installer is still there at `1.0.0` final. `release:upload` takes only
files whose name carries `_1.0.0_` — not `_1.0.0-rc_`, not `_11.0.0_` — and
`latest.json` refuses a platform with **more than one** candidate at the version
rather than picking one by listing order. ⚠ **The macOS tarball is the
exception Tauri makes:** it writes `Freally Wavelyne.app.tar.gz` with no version
in it. Stage it (and its `.sig`) as `Freally Wavelyne_<version>_universal.app.tar.gz`
before uploading, or the manifest builder will say it found nothing for macOS.

⛔ **Which installers are built depends on the version.** MSI refuses a
non-numeric pre-release (*"optional pre-release identifier in app version must
be numeric-only"*), and `msi` comes first in `bundle.targets`, so it used to
abort the bundling step before NSIS was attempted. `npm run release:local` and
CI's `release` job both ask `scripts/tauri-bundles.mjs`: NSIS only while the
version carries a suffix (`1.0.0-rc`, `1.0.0-b`), MSI and NSIS again at `1.0.0`.
⚠ Pass `--bundles` the same way if you ever build the overlay by hand — the
overlay's own `targets` is overridden by it.

⛔ **macOS is built `--target universal-apple-darwin`**, and that is load-bearing
rather than a preference: a `.app.tar.gz` carries no architecture in its name, so
`latest.json` serves both `darwin-aarch64` and `darwin-x86_64` from the one file.
An Apple-silicon-only build offered to an Intel Mac downloads, verifies,
installs, and will not launch.
`scripts/build-updater-manifest.test.mjs` holds that decision in an assertion.
