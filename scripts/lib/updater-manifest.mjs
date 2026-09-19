/**
 * ⛔⛔ **`latest.json` — THE FILE THAT DECIDES WHETHER AN INSTALLED WAVELYNE CAN
 * EVER BE UPDATED AGAIN. TASK-129, § F-32.**
 *
 * ▶ § F-32, in its own words: *"⛔ **If either the `.sig` or `latest.json` is
 * missing the updater silently does nothing** — which reads to a user as 'no
 * update available', the worst possible failure."*
 *
 * ⚠ **That is what shapes every refusal in this file.** There is no "warn and
 * carry on" anywhere in it. A release that ships a `.zip` with no `.sig` beside
 * it does not produce a manifest with a hole in it — it produces **no manifest
 * and a non-zero exit**, because a half-built `latest.json` is worse than none:
 * an absent file fails the release, and a present one with a missing platform
 * fails silently on the machines of everybody running that platform, months
 * later, with nothing anywhere to notice.
 *
 * ## ⚠ The logic is here and the I/O is in the script beside it
 *
 * Everything in this module is a pure function over plain values, so
 * `build-updater-manifest.test.mjs` drives the real decisions rather than a
 * directory of fixture files — and so the same decisions can be re-run by
 * `verify-downloads` against what a release actually published.
 */

/**
 * ⛔ **The updatable artifact per platform, and nothing else.**
 *
 * ⚠ **A release carries far more files than these.** The MSI, the NSIS `.exe`
 * and the `.deb` are what a *person* downloads and installs by hand; the
 * updater can only replace a running installation from the specific archive
 * Tauri produces for it. Putting an `.msi` in the manifest would hand the
 * updater a file it cannot install, which fails on the producer's machine
 * rather than here.
 *
 * ⚠ Order matters within a platform: the first match wins. Windows can produce
 * both an NSIS and an MSI updater archive, and NSIS is the one
 * `installMode: "passive"` in `tauri.conf.json` describes.
 */
export const UPDATABLE = Object.freeze({
  'windows-x86_64': ['.nsis.zip', '.msi.zip'],
  'darwin-x86_64': ['.app.tar.gz'],
  'darwin-aarch64': ['.app.tar.gz'],
  'linux-x86_64': ['.AppImage.tar.gz', '.AppImage'],
});

/**
 * ⛔ **Which platforms a release is REQUIRED to carry.**
 *
 * ⚠ This is deliberately not "whatever was in the folder". A release that
 * silently lost its macOS job would otherwise publish a manifest that is
 * perfectly valid and leaves every Mac in the world unable to update, with a
 * green tick on the release. ▶ Tauri looks up the running machine's key
 * **exactly**, so a key that is absent is not a fallback to another one — it is
 * "there is no update", for ever, on that platform.
 */
export const REQUIRED_PLATFORMS = Object.freeze([
  'windows-x86_64',
  // ⛔⛔ **BOTH MACS, FROM ONE FILE, AND THAT IS ONLY CORRECT BECAUSE THE MAC
  // BUILD IS UNIVERSAL.**
  //
  // ▶ A `.app.tar.gz` does not say which architecture it holds, so these two
  // keys are served by the same artifact — which is right for
  // `--target universal-apple-darwin` and **wrong**, silently, for anything
  // else: an Apple-silicon-only build offered to an Intel Mac downloads,
  // verifies, installs and will not launch.
  //
  // ⚠ **So the release workflow builds macOS universal**, and this comment is
  // the other half of that decision. ⛔ If the Mac build ever stops being
  // universal, `artifactFor` has to learn to tell the two apart *before* this
  // list is touched — dropping a key here would leave half of all Macs quietly
  // un-updatable instead.
  'darwin-aarch64',
  'darwin-x86_64',
  'linux-x86_64',
]);

/**
 * Picks the updatable artifact for one platform out of a flat file listing.
 *
 * @param {readonly {name: string, size: number}[]} files every file in the release
 * @param {string} platform one of {@link REQUIRED_PLATFORMS}
 * @returns {{name: string, size: number} | undefined}
 */
export function artifactFor(files, platform) {
  const suffixes = UPDATABLE[platform];
  if (suffixes === undefined) return undefined;
  for (const suffix of suffixes) {
    // ⚠ `.AppImage` is a suffix of nothing else, but `.zip` would match
    // `.msi.zip` **and** `.nsis.zip` — so the suffixes are the full compound
    // extension and the match is an exact `endsWith`, never a substring.
    const found = files.find((file) => file.name.endsWith(suffix) && !file.name.endsWith('.sig'));
    if (found !== undefined) return found;
  }
  return undefined;
}

/**
 * ⛔⛔ **BUILDS THE MANIFEST, OR REFUSES WITH EVERY REASON AT ONCE.**
 *
 * ⚠ **Every problem, not the first.** A release is expensive to re-run, and
 * "the Windows signature is missing" followed twenty minutes later by "and so
 * is the Linux one" is two failed releases for one cause.
 *
 * @param {object} input
 * @param {string} input.version the version being released, without a leading `v`
 * @param {string} input.notes the changelog shown before an update is installed
 * @param {string} input.pubDate an ISO 8601 instant
 * @param {(name: string) => string} input.baseUrl where a named file will be downloadable from
 * @param {readonly {name: string, size: number}[]} input.files every file in the release
 * @param {(name: string) => string | undefined} input.signatureOf reads the `.sig` beside a file
 * @param {readonly string[]} [input.platforms] the platforms this release covers — see below
 * @returns {{manifest?: object, problems: string[]}}
 */
export function buildManifest({
  version,
  notes,
  pubDate,
  baseUrl,
  files,
  signatureOf,
  platforms: covering = REQUIRED_PLATFORMS,
}) {
  const problems = [];

  // ⛔⛔ **A RELEASE MAY COVER FEWER PLATFORMS, AND IT MUST SAY SO OUT LOUD.**
  //
  // ▶ `REQUIRED_PLATFORMS` records why every platform in the list is
  // mandatory, and ends: *"a shorter list is the honest way to drop one."* This
  // is that shorter list, and it is a per-release DECISION rather than a
  // property of the folder — "whatever happened to be built" is exactly the
  // silent hole that note is about.
  //
  // ⛔ **This became load-bearing on 2026-09-17.** The release workflow stopped
  // building on three runners: the owner signs locally on Windows and uploads a
  // draft, so a `.app.tar.gz` and an `.AppImage.tar.gz` **cannot exist**. The
  // manifest step demanded all four and exited 1 on every run, so the draft
  // could never be finished at all.
  //
  // ⚠ Every name has to be one of the real ones. A typo would narrow the set
  // to nothing and produce an empty, perfectly valid manifest.
  const unknown = covering.filter((platform) => !REQUIRED_PLATFORMS.includes(platform));
  if (unknown.length > 0) {
    problems.push(
      `⛔ not a platform this updater knows: ${unknown.join(', ')}. ` +
        `The names are exactly ${REQUIRED_PLATFORMS.join(', ')}.`,
    );
  }
  if (covering.length === 0) {
    problems.push(
      '⛔⛔ THIS RELEASE COVERS NO PLATFORMS. The manifest would be valid, ' +
        'downloadable and useless: every installation on earth would be told "no update ' +
        'available" for ever, with a green tick on the release.',
    );
  }

  if (typeof version !== 'string' || version.trim() === '') {
    problems.push('⛔ no version was given, and an updater compares versions');
  }
  // ⚠ A leading `v` is the tag, not the version. `1.0.0b` vs `v1.0.0b` is a
  // comparison that never says "newer", so every installation stays put.
  if (typeof version === 'string' && version.startsWith('v')) {
    problems.push(
      `⛔ the version is "${version}" — that is the TAG. The manifest wants the bare version, ` +
        "because the updater compares it against the running build's `Cargo.toml` version, " +
        'which has no `v`. With one, no installation is ever offered an update.',
    );
  }
  if (typeof pubDate !== 'string' || Number.isNaN(Date.parse(pubDate))) {
    problems.push(`⛔ the publication date is not an instant this can parse: ${String(pubDate)}`);
  }

  const platforms = {};
  // ⚠ **Known names only.** A misspelt one is already a problem above, and
  // walking it here reads `UPDATABLE[undefined]` and throws — a refusal that
  // arrives as a stack trace instead of the sentence it was written to say.
  for (const platform of covering.filter((name) => REQUIRED_PLATFORMS.includes(name))) {
    const artifact = artifactFor(files, platform);

    // ⚠ **No "optional platform" branch, because there is no optional
    // platform.** There was one for about ten minutes and it was a hole: a
    // release whose macOS job silently did not run would have published a
    // perfectly valid manifest that no Mac could ever use. Every platform in
    // the list is required, and a shorter list is the honest way to drop one.
    if (artifact === undefined) {
      problems.push(
        `⛔⛔ NO UPDATABLE ARTIFACT FOR ${platform}. Expected a file ending in ` +
          `${UPDATABLE[platform].join(' or ')}. Everybody on that platform would be told ` +
          '"no update available" for ever, with nothing anywhere reporting it.',
      );
      continue;
    }

    const signature = signatureOf(`${artifact.name}.sig`);
    if (typeof signature !== 'string' || signature.trim() === '') {
      problems.push(
        `⛔⛔ ${artifact.name} HAS NO SIGNATURE BESIDE IT (${artifact.name}.sig). ` +
          'An unsigned artifact is refused by the updater at install time — which reads to ' +
          'a producer as the update being broken, after they already downloaded it.',
      );
      continue;
    }

    platforms[platform] = {
      signature: signature.trim(),
      url: baseUrl(artifact.name),
      // ⚠ **Read from the file, never declared by hand.** `UpdateOffer` shows
      // this number to a producer before they agree to the download, and
      // `wavelyne_app::update::declared_size` is what reads it back out.
      size: artifact.size,
    };
  }

  if (problems.length > 0) return { problems };

  return {
    // ⛔ Key order is Tauri's own. It is not significant to the parser and it is
    // significant to a human diffing two releases.
    manifest: { version, notes, pub_date: pubDate, platforms },
    problems: [],
  };
}

/**
 * ⛔ **Reads a manifest back and says whether it could actually update anybody.**
 *
 * ▶ This is what `verify-downloads` runs against a **published** release rather
 * than against a build directory — § F-32: *"`verify-downloads.yml` fails the
 * release if either is absent."*
 *
 * ⚠ It is deliberately a different question from `buildManifest`'s. That one
 * asks "can I write this?"; this one asks "given what is on the releases page,
 * would a running Wavelyne be able to use it?" — and the second has caught
 * things the first cannot, because publishing is a separate step that can drop
 * a file.
 *
 * @param {unknown} manifest the parsed `latest.json`
 * @param {readonly string[]} published every asset name on the release
 * @returns {string[]} every problem, empty when it is sound
 */
export function verifyManifest(manifest, published, expected = REQUIRED_PLATFORMS) {
  const problems = [];
  if (typeof manifest !== 'object' || manifest === null) {
    return ['⛔⛔ latest.json is missing or is not an object. No installation can ever update.'];
  }

  const doc = /** @type {Record<string, unknown>} */ (manifest);
  if (typeof doc.version !== 'string' || doc.version === '') {
    problems.push('⛔ latest.json has no version');
  }
  if (typeof doc.version === 'string' && doc.version.startsWith('v')) {
    problems.push(`⛔ latest.json's version carries the tag's "v": ${doc.version}`);
  }
  if (typeof doc.pub_date !== 'string' || Number.isNaN(Date.parse(doc.pub_date))) {
    problems.push('⛔ latest.json has no readable pub_date');
  }

  const platforms = doc.platforms;
  if (typeof platforms !== 'object' || platforms === null) {
    problems.push('⛔⛔ latest.json declares no platforms at all');
    return problems;
  }

  // ⛔⛔ **THE PLATFORMS THIS RELEASE SAID IT COVERS**, which defaults to all
  // four. ▶ A release built on one machine can legitimately cover one
  // platform — see `buildManifest` — and verifying it against the full list
  // would fail every such release for the three it never claimed.
  // ⚠ The expectation is still passed IN rather than read off the manifest:
  // checking a document against itself is not a check.
  for (const platform of expected.filter((name) => REQUIRED_PLATFORMS.includes(name))) {
    const entry = /** @type {Record<string, unknown>} */ (platforms)[platform];
    if (entry === undefined) {
      problems.push(
        `⛔⛔ latest.json does not describe ${platform}. Every installation on that platform ` +
          'silently reports "no update available".',
      );
      continue;
    }
    const record = /** @type {Record<string, unknown>} */ (entry);
    if (typeof record.signature !== 'string' || record.signature.trim() === '') {
      problems.push(`⛔⛔ ${platform} has no signature in latest.json`);
    }
    if (typeof record.url !== 'string' || !record.url.startsWith('https://')) {
      problems.push(
        `⛔ ${platform}'s url is not HTTPS: ${String(record.url)} — § F-32 forbids falling ` +
          'back to plain HTTP, and the updater refuses one.',
      );
    }
    // ⛔ The URL has to point at something that is actually on the release.
    // ⚠ This is the check that catches a publish step which uploaded the
    // manifest and then failed uploading an installer — the exact failure that
    // looks to every user like "no update available".
    //
    // ⛔⛔ **AN EMPTY `published` MEANS "DO NOT CROSS-CHECK", AND BOTH CHECKS
    // BELOW MUST HONOUR IT.** Only the second one did. So
    // `--verify --manifest latest.json`, with no `--assets` — a mode
    // `build-updater-manifest.mjs` documents and a human reaches for — reported
    // *"the manifest points at a file that does not exist"* for all four
    // platforms over a perfectly sound manifest, and exited 1.
    //
    // ⚠ That is the § F-32 catastrophe's own wording used as a false alarm,
    // which is worse than a missing check: the one message that must always mean
    // something meant nothing four times out of four, on the run a person does
    // by hand before a release.
    if (typeof record.url === 'string' && published.length > 0) {
      const name = decodeURIComponent(record.url.split('/').pop() ?? '');
      if (name !== '' && !published.includes(name)) {
        problems.push(
          `⛔⛔ ${platform}'s url names "${name}", which is NOT among the published assets. ` +
            'The manifest points at a file that does not exist.',
        );
      }
      if (name !== '' && !published.includes(`${name}.sig`)) {
        problems.push(
          `⛔ the release does not carry ${name}.sig. The signature is embedded in ` +
            'latest.json so an update would still install, but the release is not reproducible ' +
            'and the next one built from these assets would have nothing to copy.',
        );
      }
    }
  }
  return problems;
}
