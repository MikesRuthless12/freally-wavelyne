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

### ⛔ Three things the owner has to do, once

1. **Back the private key up somewhere that is not this machine.** A password
   manager entry holding the file's contents is enough. ⚠ Do it before the first
   release, not after — the first release is what makes the key irreplaceable.
2. **Add it to GitHub as the repository secret `TAURI_SIGNING_PRIVATE_KEY`**,
   with the file's **whole contents** as the value (both lines). The release
   workflow reads exactly that name.
   ```
   gh secret set TAURI_SIGNING_PRIVATE_KEY < packaging/secrets/wavelyne-updater.key
   ```
3. **Leave `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` unset**, or set it to an empty
   string. The key has no passphrase; a workflow that passes a wrong one fails
   with a signing error that does not say which of the two is wrong.

### ⚠ Why local builds do not need any of this

`bundle.createUpdaterArtifacts` is **`false`** in the committed
`src-tauri/tauri.conf.json`, on purpose: with it `true`, `npm run tauri:build`
fails on every machine that does not hold the private key — which is every
machine except the release runner, **including a contributor following
`README.md`'s *Building from source***, the only way to run this product before
`v1.0.0`.

The release workflow turns it on with a config overlay instead:

```
npm run tauri build -- --config src-tauri/tauri.updater.conf.json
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

| File | A person installs it | The updater installs it |
|---|---|---|
| `*_x64-setup.exe` (NSIS) | ✅ | ⛔ — it uses the `.nsis.zip` beside it |
| `*_x64-setup.nsis.zip` | — | ✅ **Windows** |
| `*_x64_en-US.msi` | ✅ | ⛔ |
| `*.dmg` | ✅ | ⛔ — it uses the `.app.tar.gz` |
| `*.app.tar.gz` | — | ✅ **macOS, both architectures** |
| `*.AppImage` | ✅ | ✅ **Linux** |
| `*.deb` | ✅ | ⛔ — a package manager owns it |
| `latest.json` | — | ⛔ **without this, nothing updates and nothing says so** |

⛔ **macOS is built `--target universal-apple-darwin`**, and that is load-bearing
rather than a preference: a `.app.tar.gz` carries no architecture in its name, so
`latest.json` serves both `darwin-aarch64` and `darwin-x86_64` from the one file.
An Apple-silicon-only build offered to an Intel Mac downloads, verifies,
installs, and will not launch.
`scripts/build-updater-manifest.test.mjs` holds that decision in an assertion.
