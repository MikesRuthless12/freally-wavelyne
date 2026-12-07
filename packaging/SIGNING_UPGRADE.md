# Code signing — what ships today, and the paid upgrade path

⛔ **Roadmap Q8 (`prd.md` §15), decided for `v1.0.0` on 2026-10-09:** Freally
Wavelyne ships **unsigned on Windows**. The installers are **not** code-signed
by a certificate authority, so Windows SmartScreen warns on first run. This
follows Freally File Manager's position: every certificate authority worth
trusting charges real money, and Wavelyne is free for now (a trial and a
paid version through Polar come later — owner, 2026-10-09). ⚠ A paid
build is the natural moment to buy signing. This file is the exact upgrade path, so that turning paid signing on
is a **configuration change, not a rewrite**.

⚠ **Code signing and updater signing are two different things.** The updater
signature (minisign, below) is free, already on, and is what stops a tampered
update from installing. Code signing only changes what Windows and macOS say
the first time a person runs the installer.

---

## What ships in `v1.0.0`

| Platform | Artifacts | Code signing | Updater signature | What a person sees |
|---|---|---|---|---|
| **Windows x64** | MSI + NSIS `-setup.exe` | None | ✅ minisign `.sig` beside each installer, verified against the public key compiled into every build | SmartScreen: *"Windows protected your PC"* → **More info** → **Run anyway** |
| **macOS** | — | — | — | Not in `v1.0.0` (owner, 2026-10-09: no macOS build runner). Build from source meanwhile |
| **Linux** | — | — | — | Not in `v1.0.0` (owner, 2026-10-09). Build from source meanwhile |

Every release also carries `SHA256SUMS.txt`, and the release notes list the
SHA-256 of every installer, so a download can be checked without trusting the
page it came from:

```powershell
Get-FileHash ".\Freally Wavelyne_1.0.0_x64-setup.exe" -Algorithm SHA256
```

### The SmartScreen click-through, exactly

1. Run the installer. Windows shows **"Windows protected your PC"**.
2. Click **More info**.
3. Check that the publisher line says *Unknown publisher* and the file name is
   the one you downloaded, then click **Run anyway**.

SmartScreen builds reputation per file hash; a widely downloaded release stops
warning on its own over time, and every new release starts again.

---

## How the release is signed today

⛔ **Owner's decision, 2026-09-15: the updater's private key never leaves this
machine.** So nothing in GitHub Actions signs anything. The release is built and
signed here:

```sh
npm run release:local     # builds MSI + NSIS and signs both for the updater
npm run release:upload    # stages them as a DRAFT release — never reads the key
```

`docs/runbooks/release.md` is the whole procedure, including building
`latest.json` and `SHA256SUMS.txt` locally and the one deliberate publish step.

---

## Upgrade path — Windows

### Option A — Azure Trusted Signing (about $10 / month, recommended)

Microsoft's cheapest route to SmartScreen trust: no hardware token, the
certificate lives in Azure and signs over an API.

1. Create an Azure subscription and a **Trusted Signing** account with a
   certificate profile (identity validation takes a few days).
2. Install the Trusted Signing client tools on the build machine and sign in
   (`az login`).
3. Give Tauri a sign command — `bundle.windows.signCommand` in
   `src-tauri/tauri.conf.json` — that calls `signtool` with the Trusted Signing
   dlib and a metadata JSON naming the account and profile. Tauri runs it on
   every binary it bundles (the app, both sidecars, the MSI and the NSIS
   installer) **before** the updater signature is made, so the two signatures
   stack correctly.
4. Cut the next release with `npm run release:local` as usual.

No code changes. The updater key and its signatures are unaffected.

### Option B — an EV code-signing certificate (about $300+ / year)

Same wiring through `bundle.windows.certificateThumbprint` (the certificate in
the machine's store) or a `signCommand`. Not recommended: Option A is cheaper,
has no USB token, and earns the same trust.

## Upgrade path — macOS (when a macOS build exists)

**Ad-hoc signing is free** and is the first step: `bundle.macOS.signingIdentity`
set to `"-"`, which Gatekeeper answers with *right-click → Open* on first launch.

**Notarization needs the Apple Developer Program ($99 / year):**

1. Enrol, create a *Developer ID Application* certificate, export it as `.p12`.
2. Create an app-specific password at appleid.apple.com.
3. On the macOS build machine, provide `APPLE_CERTIFICATE`,
   `APPLE_CERTIFICATE_PASSWORD`, `APPLE_ID`, `APPLE_PASSWORD` and `APPLE_TEAM_ID`
   to `tauri build`, and set `bundle.macOS.signingIdentity` to the Developer ID
   (e.g. `"Developer ID Application: Name (TEAMID1234)"`).

A notarized bundle opens without the first-launch prompt.

## Upgrade path — Linux (when Linux builds exist)

Linux needs no paid signing. Publish a **detached GPG signature** beside each
AppImage and `.deb`:

1. `gpg --full-generate-key` on the build machine (a release-only key).
2. `gpg --armor --detach-sign <artifact>` for each artifact.
3. Publish the public key on the docs site and in the README.

---

## Updater signing — already on, free, and the one that matters most

Every installer is signed with the minisign key in
`packaging/secrets/wavelyne-updater.key`; the public half is compiled into every
build (`src-tauri/tauri.conf.json` → `plugins.updater.pubkey`). An update whose
signature does not verify is refused by the installed app.

⛔ **If that private key is lost, no installation already in the world can ever
be updated again.** It is backed up off this machine (owner, 2026-10-09).
`packaging/README.md` has the rotation procedure, which has to be started
*before* it is needed.

---

## Checklist for turning paid signing on

- [ ] Choose Azure Trusted Signing (A) or an EV certificate (B) for Windows.
- [ ] Add the sign command or thumbprint to `src-tauri/tauri.conf.json`.
- [ ] Build one release and confirm SmartScreen does not warn on a clean machine.
- [ ] Remove the SmartScreen click-through from the README and the release notes.
- [ ] macOS: enrol in the Apple Developer Program when a macOS build exists.
