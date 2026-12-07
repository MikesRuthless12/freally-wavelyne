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
 * ⛔ **The updatable artifact per platform, and nothing else — in TAURI v2's
 * layout.**
 *
 * ⛔⛔ **This table said `.nsis.zip` / `.msi.zip` / `.AppImage.tar.gz` until
 * 2026-09-24, and no manifest could ever have been built from a real release.**
 * ▶ Those are Tauri **v1**'s updater bundles, which v2 writes only under
 * `createUpdaterArtifacts: "v1Compatible"`. `src-tauri/tauri.updater.conf.json`
 * says `true`, and v2 answers `true` by **signing the installers themselves**:
 * `bundle/nsis/` holds `*-setup.exe` and `*-setup.exe.sig` and nothing else,
 * `bundle/msi/` the same for `.msi`, `bundle/appimage/` an `.AppImage` and its
 * `.sig`. The macOS bundle is the one that is still an archive, `.app.tar.gz`.
 * ⚠ `build-updater-manifest.test.mjs` reads the overlay and fails if it stops
 * saying `true`, so this table and that flag cannot drift apart again.
 *
 * ⚠ **A release still carries files the updater never uses.** The `.dmg` and
 * the `.deb` are what a *person* installs by hand; putting one in the manifest
 * would hand the updater a file it cannot install, which fails on the
 * producer's machine rather than here.
 *
 * ⚠ **Order matters within a platform: the first suffix with a match wins.**
 * NSIS before MSI, because NSIS is the installer `installMode: "passive"` in
 * `tauri.conf.json` describes — and because a pre-release cannot build an MSI
 * at all, so preferring NSIS keeps an RC and its final on the same installer.
 */
export const UPDATABLE = Object.freeze({
  'windows-x86_64': ['-setup.exe', '.msi'],
  'darwin-x86_64': ['.app.tar.gz'],
  'darwin-aarch64': ['.app.tar.gz'],
  'linux-x86_64': ['.AppImage'],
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
 * ⛔⛔ **DOES THIS FILE NAME BELONG TO EXACTLY THIS VERSION?**
 *
 * ▶ Tauri puts the version between two underscores in every name it writes:
 * `Freally Wavelyne_1.0.0-rc_x64-setup.exe`, `…_1.0.0_x64_en-US.msi`,
 * `freally-wavelyne_1.0.0_amd64.AppImage`. So the version is matched as the
 * whole token `_<version>_` — a plain substring test, with no regex to escape.
 *
 * ⛔ **It replaced a squash-and-`includes`**, in `release-upload.mjs`, that
 * deleted `-`, `_` and spaces from both sides first. `1.0.0` then "matched"
 * `1.0.0-rc`, `1.0.0-rc.2`, `1.0.0-b` and `11.0.0`, and `1.0.1` matched
 * `1.0.10` — so the upload at `1.0.0` final would have swept the RC's
 * installers onto the release page beside it. The underscores are what make
 * `1.0.0` stop short of `-rc` and `11.0.0` start too early.
 *
 * ⚠ **The macOS tarball is the exception, and it is refused rather than
 * guessed about.** Tauri writes `Freally Wavelyne.app.tar.gz` with no version
 * at all, so it is staged under a versioned name before upload — see
 * `packaging/README.md`. An unversioned one is a file nothing can date.
 *
 * @param {string} name a bare file name
 * @param {string} version a semver, without a leading `v`
 */
export function carriesVersion(name, version) {
  if (typeof version !== 'string' || version === '') return false;
  return String(name).includes(`_${version}_`);
}

/**
 * ⛔ **The platforms a published `latest.json` is verified against.**
 *
 * ▶ Every key the manifest describes, plus `windows-x86_64` as a floor. ⚠ The
 * floor is the point: a manifest that lost its Windows entry must not be able
 * to verify itself as "a release that never covered Windows". And an unknown
 * key is KEPT, so that the verify refuses it by name instead of skipping it.
 *
 * ⛔ Why not the release's own `--platforms`? Because that was a dispatch input
 * to a workflow that has finished; `verify-downloads.yml` runs later, on a
 * release event, and what survives on the page is the manifest.
 *
 * @param {unknown} manifest the parsed `latest.json`
 * @returns {string[]}
 */
export function declaredPlatforms(manifest) {
  const floor = ['windows-x86_64'];
  const platforms =
    typeof manifest === 'object' && manifest !== null
      ? /** @type {Record<string, unknown>} */ (manifest).platforms
      : undefined;
  if (typeof platforms !== 'object' || platforms === null) return floor;
  return [...floor, ...Object.keys(platforms).filter((key) => !floor.includes(key))];
}

/**
 * ⛔⛔ **THE CHANGELOG SECTION FOR EXACTLY THIS VERSION — THE NOTES A PRODUCER
 * READS BEFORE AGREEING TO INSTALL.**
 *
 * ▶ It was `awk '$0 ~ "^## \\[?" v "\\]?"'` inside `release.yml`: a PREFIX
 * match, with the version's dots as regex wildcards and both brackets
 * optional. So `1.0.0` took the `## [1.0.0-rc]` section (the RC's notes shown
 * for the final), `1.0.1` took `## [1.0.10]`, and a version with no section at
 * all only printed a warning and published empty notes — which § F-32 requires
 * a producer to be shown.
 *
 * ⚠ **The heading is compared as text, not as a pattern:** the line is exactly
 * `## [<version>]`, or that followed by a space and anything (the Keep a
 * Changelog date — `## [1.0.0] — 2026-10-15`). There is nothing to escape
 * because nothing is a regex.
 *
 * ⛔ **Every refusal is a problem, and the caller fails on any.** No section,
 * an empty section, and a version with two sections are all releases whose
 * notes nobody chose.
 *
 * @param {string} changelog the whole of `CHANGELOG.md`
 * @param {string} version a semver, without a leading `v`
 * @returns {{ notes: string, problems: string[] }}
 */
export function releaseNotes(changelog, version) {
  const heading = `## [${version}]`;
  const lines = String(changelog).split(/\r?\n/);
  const starts = [];
  lines.forEach((line, index) => {
    const text = line.trimEnd();
    if (text === heading || text.startsWith(`${heading} `)) starts.push(index);
  });

  if (starts.length === 0) {
    return {
      notes: '',
      problems: [
        `⛔⛔ CHANGELOG.md has no "${heading}" section. The notes are what a producer reads ` +
          'before agreeing to install, and this release would ship without any. Rename ' +
          '"## [Unreleased]" to it (with the date) before releasing.',
      ],
    };
  }
  if (starts.length > 1) {
    return {
      notes: '',
      problems: [
        `⛔ CHANGELOG.md has "${heading}" more than once (lines ${starts.map((at) => at + 1).join(', ')}). ` +
          'Which one a producer is shown must not be decided by which comes first.',
      ],
    };
  }

  const out = [];
  for (const line of lines.slice(starts[0] + 1)) {
    // ⚠ The next level-2 heading ends the section; `###` does not start with
    // `## ` and so stays inside it, which is where the subsections belong.
    if (line.startsWith('## ')) break;
    out.push(line);
  }
  const notes = out.join('\n').trim();
  if (notes === '') {
    return {
      notes,
      problems: [
        `⛔⛔ CHANGELOG.md's "${heading}" section is empty. A producer would be shown nothing.`,
      ],
    };
  }
  return { notes, problems: [] };
}

/**
 * ⛔⛔ **Picks THE updatable artifact for one platform AT ONE VERSION — or
 * refuses.**
 *
 * ▶ It used to take the first file with the right suffix, in `readdir` order,
 * with no version in the question. `target/` is never emptied between builds,
 * so at `1.0.0` final the RC's `-setup.exe` sat beside the final's — and
 * whichever the filesystem listed first went into `latest.json`. ⚠ Pointing
 * `"version": "1.0.0"` at the RC is not a loud failure: it downloads,
 * verifies, installs the RC, and offers "1.0.0" again on the next launch, for
 * ever.
 *
 * ⛔ **Exactly one or a refusal.** Two candidates at one version and one suffix
 * — an arm64 build beside the x64 one, the same file staged twice, a leftover
 * from before a rename — is a folder nobody can reason about, and choosing by
 * listing order is the defect this replaced. It THROWS, and `buildManifest`
 * turns the throw into one more problem in its list.
 *
 * @param {readonly {name: string, size: number}[]} files every file in the release
 * @param {string} platform one of {@link REQUIRED_PLATFORMS}
 * @param {string} version the version being released — required
 * @returns {{name: string, size: number} | undefined}
 */
export function artifactFor(files, platform, version) {
  if (typeof version !== 'string' || version.trim() === '') {
    throw new TypeError(
      `artifactFor(${platform}) was not told the version. A pick without one is the ` +
        'readdir-order pick that could put an RC in a final manifest.',
    );
  }
  const suffixes = UPDATABLE[platform];
  if (suffixes === undefined) return undefined;
  for (const suffix of suffixes) {
    // ⚠ The suffixes are whole compound extensions matched with `endsWith`:
    // `-setup.exe` is not a suffix of `-setup.exe.sig`, and `.AppImage` is not
    // one of the v1 `.AppImage.tar.gz`.
    const candidates = files.filter(
      (file) => file.name.endsWith(suffix) && carriesVersion(file.name, version),
    );
    if (candidates.length > 1) {
      throw new Error(
        `⛔⛔ MORE THAN ONE ${platform} ARTIFACT AT ${version}: ` +
          `${candidates.map((file) => file.name).join(', ')}. Choosing one by listing order is ` +
          'how a manifest points at the wrong build. Remove all but the one this release is.',
      );
    }
    if (candidates.length === 1) return candidates[0];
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
  // draft, so a `.app.tar.gz` and an `.AppImage` **cannot exist**. The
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
  // ⚠ A leading `v` is the tag, not the version. `1.0.0-rc.1` vs `v1.0.0-rc.1` is a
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
  // ⚠ **And only with a version**, which `artifactFor` now requires: without
  // one there is nothing to pick BY, and the missing version is already the
  // problem reported above.
  const pickable = typeof version === 'string' && version.trim() !== '';
  for (const platform of covering.filter((name) => pickable && REQUIRED_PLATFORMS.includes(name))) {
    let artifact;
    try {
      artifact = artifactFor(files, platform, version);
    } catch (error) {
      // ⛔ Two candidates is a refusal, and it joins the list rather than
      // ending it — every problem at once, per this function's contract.
      problems.push(error instanceof Error ? error.message : String(error));
      continue;
    }

    // ⚠ **No "optional platform" branch, because there is no optional
    // platform.** There was one for about ten minutes and it was a hole: a
    // release whose macOS job silently did not run would have published a
    // perfectly valid manifest that no Mac could ever use. Every platform in
    // the list is required, and a shorter list is the honest way to drop one.
    if (artifact === undefined) {
      // ⚠ Name what WAS there at another version. "Nothing found" beside a
      // folder full of installers sends the reader looking for a path problem;
      // "only 1.0.0-rc was found" says the build that was asked for never ran.
      const elsewhere = files
        .filter(
          (file) =>
            UPDATABLE[platform].some((suffix) => file.name.endsWith(suffix)) &&
            !carriesVersion(file.name, version),
        )
        .map((file) => file.name);
      problems.push(
        `⛔⛔ NO UPDATABLE ARTIFACT FOR ${platform} AT ${version}. Expected a file ending in ` +
          `${UPDATABLE[platform].join(' or ')} whose name carries _${version}_. Everybody on ` +
          'that platform would be told "no update available" for ever, with nothing anywhere ' +
          'reporting it.' +
          (elsewhere.length > 0 ? ` ⚠ Found only other versions: ${elsewhere.join(', ')}.` : ''),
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
  // ⚠ The expectation is passed IN. `verify-downloads.yml` derives it from the
  // manifest's own keys through `declaredPlatforms`, which is only a check
  // because of the Windows floor there and the refusal just below.
  //
  // ⛔ **An unknown name is refused, not filtered.** It was filtered silently,
  // so a manifest key like `windows-x86-64` passed straight through a verify
  // that had been told to expect it — a platform Tauri will never look up.
  const strangers = expected.filter((name) => !REQUIRED_PLATFORMS.includes(name));
  if (strangers.length > 0) {
    problems.push(
      `⛔ not a platform this updater knows: ${strangers.join(', ')}. ` +
        `The names are exactly ${REQUIRED_PLATFORMS.join(', ')}.`,
    );
  }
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
    const name =
      typeof record.url === 'string' ? decodeURIComponent(record.url.split('/').pop() ?? '') : '';

    // ⛔⛔ **THE FILE IS OF THE VERSION THE MANIFEST ANNOUNCES.** ▶ CR2, read
    // back off the page: `"version": "1.0.0"` pointing at the RC's installer
    // downloads, verifies, installs the RC, and offers "1.0.0" again on the
    // next launch, for ever. ⚠ It needs no asset list, so it runs in both modes.
    if (name !== '' && typeof doc.version === 'string' && !carriesVersion(name, doc.version)) {
      problems.push(
        `⛔⛔ ${platform}'s url names "${name}", which is not a ${doc.version} build — its name ` +
          `does not carry _${doc.version}_. Installing it would leave the updater offering ` +
          `${doc.version} again on every launch.`,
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
    if (published.length > 0) {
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
