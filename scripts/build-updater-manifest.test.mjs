/**
 * ⛔⛔ **A RELEASE MISSING A `.sig` OR A PLATFORM MUST FAIL LOUDLY — TASK-129,
 * § F-32.**
 *
 * ▶ § F-32 names this test: *"`updater_manifest.mjs` test — a release missing
 * `latest.json` or any `.sig` fails `verify-downloads`."*
 *
 * ## ⚠ Why this file exists at all, given the script already refuses
 *
 * ⛔ **Because the refusal is the feature.** Everything else in this product
 * fails in front of somebody: a broken panel is visible, a silent device is
 * audible. A manifest with a platform missing is **invisible** — the release is
 * green, the page looks right, and every producer on that platform is told
 * "there is no update" for as long as it takes somebody to notice. There is no
 * user-facing symptom to report.
 *
 * ⚠ **And it was collected by nothing until TASK-129.** `vitest.config.ts`'s
 * `include` was `src/**` alone, so a test written beside a script would have
 * been green by never running — this project's signature defect, aimed at its
 * own suite. The `scripts/**` entry there is part of this task.
 *
 * ## ⛔⛔ THE FIXTURES ARE TAURI v2's NAMES, AND FOR A YEAR THEY WERE v1's
 *
 * ▶ Review, 2026-09-24 (CR1): the suffix table and every fixture here said
 * `.nsis.zip` / `.msi.zip` / `.AppImage.tar.gz` — the **v1** updater layout.
 * `src-tauri/tauri.updater.conf.json` sets `createUpdaterArtifacts: true`, and
 * Tauri v2 answers that by **signing the installers themselves**:
 * `bundle/nsis/` holds a `*-setup.exe` and a `*-setup.exe.sig` and nothing
 * else. So `artifactFor(files, 'windows-x86_64')` found nothing in a real
 * build, no `latest.json` could ever be written — and this file was green the
 * whole time, because its fixtures described the same imaginary layout the code
 * did. ⚠ The last `describe` below reads the overlay, so the table and the
 * config can no longer disagree in silence.
 */

import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

import {
  REQUIRED_PLATFORMS,
  UPDATABLE,
  artifactFor,
  buildManifest,
  carriesVersion,
  declaredPlatforms,
  releaseNotes,
  verifyManifest,
} from './lib/updater-manifest.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

/** The version every fixture below is built at. */
const VERSION = '1.0.0';

/**
 * A complete, healthy release — the control every case below departs from.
 *
 * ⚠ Tauri v2's own names, with one exception said out loud: Tauri writes the
 * macOS tarball as `Freally Wavelyne.app.tar.gz`, with **no version in it**,
 * and a release page cannot tell that file from last year's. So the tarball is
 * staged under a versioned name before it is uploaded — see
 * `packaging/README.md` — and `artifactFor` refuses one that is not.
 */
const COMPLETE = [
  { name: 'Freally Wavelyne_1.0.0_x64-setup.exe', size: 84_000_000 },
  { name: 'Freally Wavelyne_1.0.0_x64-setup.exe.sig', size: 200 },
  { name: 'Freally Wavelyne_1.0.0_x64_en-US.msi', size: 88_000_000 },
  { name: 'Freally Wavelyne_1.0.0_x64_en-US.msi.sig', size: 200 },
  { name: 'Freally Wavelyne_1.0.0_universal.app.tar.gz', size: 79_000_000 },
  { name: 'Freally Wavelyne_1.0.0_universal.app.tar.gz.sig', size: 200 },
  { name: 'Freally Wavelyne_1.0.0_universal.dmg', size: 81_000_000 },
  { name: 'freally-wavelyne_1.0.0_amd64.AppImage', size: 92_000_000 },
  { name: 'freally-wavelyne_1.0.0_amd64.AppImage.sig', size: 200 },
  { name: 'freally-wavelyne_1.0.0_amd64.deb', size: 76_000_000 },
];

function signaturesFrom(files) {
  const names = new Set(files.map((file) => file.name));
  return (name) => (names.has(name) ? `untrusted comment: signature\nRWT${name}\n` : undefined);
}

function build(files, overrides = {}) {
  return buildManifest({
    version: VERSION,
    notes: 'The first release.',
    pubDate: '2026-09-11T20:00:00.000Z',
    baseUrl: (name) =>
      `https://github.com/MikesRuthless12/freally-wavelyne/releases/download/v1.0.0/${encodeURIComponent(name)}`,
    files,
    signatureOf: signaturesFrom(files),
    ...overrides,
  });
}

describe('building latest.json', () => {
  it('⛔ writes every required platform from a complete release', () => {
    // ⛔⛔ **THE ANTI-VACUITY CASE.** Without it every refusal below would pass
    // against a builder that refuses everything — and a builder that refuses
    // everything means no release ever publishes a manifest, which is the
    // silent failure this whole file is about.
    const { manifest, problems } = build(COMPLETE);
    expect(problems).toEqual([]);
    expect(manifest).toBeDefined();
    for (const platform of REQUIRED_PLATFORMS) {
      expect(Object.keys(manifest.platforms)).toContain(platform);
    }
  });

  it('⛔ carries the size off the file, because a producer is shown it', () => {
    const { manifest } = build(COMPLETE);
    // ⚠ The number `UpdateOffer.declaredBytes` renders, and the one
    // `wavelyne_app::update::declared_size` reads back out. If this field ever
    // stops being written, the panel silently says "the list does not say how
    // large the download is" on every release.
    expect(manifest.platforms['windows-x86_64'].size).toBe(84_000_000);
    expect(manifest.platforms['linux-x86_64'].size).toBe(92_000_000);
  });

  it('⛔⛔ refuses when ONE signature is missing, naming the file', () => {
    const missing = COMPLETE.filter((file) => !file.name.endsWith('-setup.exe.sig'));
    const { manifest, problems } = build(missing);
    expect(manifest).toBeUndefined();
    expect(problems.join('\n')).toContain('x64-setup.exe.sig');
  });

  it('⛔⛔ refuses when a required platform has no artifact at all', () => {
    const noLinux = COMPLETE.filter((file) => !file.name.includes('AppImage'));
    const { manifest, problems } = build(noLinux);
    expect(manifest).toBeUndefined();
    expect(problems.join('\n')).toContain('linux-x86_64');
  });

  it('⛔⛔ serves BOTH Macs from the one universal artifact, at the same URL', () => {
    // ⛔ This is the assertion that makes the universal build load-bearing
    // rather than incidental. A `.app.tar.gz` carries no architecture Tauri
    // can be asked about, so both Darwin keys point at the same file — correct
    // for `--target universal-apple-darwin`, and a silent disaster for anything
    // else: an Apple-silicon-only build would install on an Intel Mac and
    // refuse to launch, with the update having "succeeded".
    //
    // ⚠ **If this test ever has to change, the release workflow's macOS target
    // is what changed** — and `artifactFor` must learn to tell the two apart
    // before the manifest stops lying.
    const { manifest, problems } = build(COMPLETE);
    expect(problems).toEqual([]);
    expect(manifest.platforms['darwin-aarch64'].url).toBe(manifest.platforms['darwin-x86_64'].url);
    expect(manifest.platforms['darwin-x86_64'].url).toContain('.app.tar.gz');
  });

  it('⛔⛔ refuses a release with no macOS artifact at all', () => {
    // ⚠ Both Mac keys are REQUIRED, so a release whose macOS job silently did
    // not run fails here rather than publishing a manifest that leaves every
    // Mac on earth reporting "no update available".
    const noMac = COMPLETE.filter((file) => !file.name.includes('app.tar.gz'));
    const { manifest, problems } = build(noMac);
    expect(manifest).toBeUndefined();
    expect(problems.join(' ')).toContain('darwin-aarch64');
    expect(problems.join(' ')).toContain('darwin-x86_64');
  });

  it("⛔⛔ refuses a version carrying the tag's leading v", () => {
    // ⛔ The quietest possible break: `v1.0.0` parses, publishes, and never
    // compares as newer than the running `1.0.0`, so no installation is ever
    // offered anything and nothing reports a fault.
    const { manifest, problems } = build(COMPLETE, { version: 'v1.0.0' });
    expect(manifest).toBeUndefined();
    expect(problems.join('\n')).toContain('that is the TAG');
  });

  /**
   * ⛔⛔ **A RELEASE MAY COVER FEWER PLATFORMS, AND ONLY BECAUSE SOMEBODY SAID SO.**
   *
   * ▶ The release workflow stopped building on three runners on 2026-09-17:
   * the owner signs locally on Windows and uploads a draft, so `.app.tar.gz`
   * and `.AppImage` **cannot exist**. ⛔ The manifest step demanded all four
   * and exited 1 on every run — the draft could never be finished at all,
   * which is a release pipeline that cannot release.
   *
   * ⚠ `REQUIRED_PLATFORMS` ends *"a shorter list is the honest way to drop
   * one"*, and this is that list, passed per release rather than inferred from
   * whatever happened to be in the folder.
   */
  it('⛔⛔ builds a Windows-only release when the release says it is Windows-only', () => {
    const windowsOnly = COMPLETE.filter(
      (file) => file.name.includes('x64-setup') || file.name.includes('.msi'),
    );
    const { manifest, problems } = build(windowsOnly, { platforms: ['windows-x86_64'] });

    expect(problems, 'a declared Windows-only release was still refused').toEqual([]);
    expect(Object.keys(manifest.platforms)).toEqual(['windows-x86_64']);
  });

  /**
   * ⛔ **And the same files with the default list are still a refusal.** ⚠
   * The negative control: without it the case above would pass against a
   * builder that had simply stopped requiring anything.
   */
  it('⛔ still refuses the same release when it claims to cover everything', () => {
    const windowsOnly = COMPLETE.filter(
      (file) => file.name.includes('x64-setup') || file.name.includes('.msi'),
    );
    const { problems } = build(windowsOnly);
    expect(problems.join(' ')).toContain('darwin-aarch64');
    expect(problems.join(' ')).toContain('linux-x86_64');
  });

  /**
   * ⛔⛔ **AN EMPTY SET IS REFUSED, BECAUSE IT WOULD BE VALID.**
   *
   * ⚠ `--platforms=` with nothing after it, or a list of names that all get
   * filtered out, would write a manifest with `"platforms": {}` — downloadable,
   * parseable, and read by every installation on earth as *"there is no
   * update"*, for ever, with a green tick on the release.
   */
  it('⛔⛔ refuses a release that covers no platforms at all', () => {
    const { problems } = build(COMPLETE, { platforms: [] });
    expect(problems.join(' ')).toContain('NO PLATFORMS');
  });

  /**
   * ⛔ **A misspelt platform is refused rather than silently narrowing.**
   *
   * ⚠ Tauri looks the running machine's key up EXACTLY, so `windows-x86-64`
   * with a hyphen is not a near miss — it is a platform nothing matches, and
   * the manifest that carried it would be a release nobody could install.
   */
  it('⛔ refuses a platform name that is not one of the real ones', () => {
    const { problems } = build(COMPLETE, { platforms: ['windows-x86-64'] });
    expect(problems.join(' ')).toContain('not a platform this updater knows');
  });

  it('⛔ reports every problem at once, not the first', () => {
    // ⚠ A release takes tens of minutes. Two failures reported one per run is
    // two failed releases for one cause.
    const broken = COMPLETE.filter(
      (file) => !file.name.endsWith('.sig') || file.name.includes('app.tar.gz'),
    );
    const { problems } = build(broken);
    expect(problems.length).toBeGreaterThan(1);
  });

  it('⛔ never picks an installer the updater cannot install', () => {
    // ⚠ A `.dmg` and a `.deb` are what a *person* installs by hand. Handing
    // one to the updater fails on the producer's machine, after the download.
    const onlyHandInstallers = COMPLETE.filter(
      (file) => file.name.endsWith('.dmg') || file.name.endsWith('.deb'),
    );
    for (const platform of REQUIRED_PLATFORMS) {
      expect(artifactFor(onlyHandInstallers, platform, VERSION)).toBeUndefined();
    }
  });

  it('⛔ prefers the NSIS installer, and takes the MSI only when it is alone', () => {
    // ⚠ NSIS first: `installMode: "passive"` in `tauri.conf.json` describes the
    // NSIS installer, and a pre-release cannot build an MSI at all — so the
    // manifest must not change installer between an RC and its final.
    expect(artifactFor(COMPLETE, 'windows-x86_64', VERSION)?.name).toBe(
      'Freally Wavelyne_1.0.0_x64-setup.exe',
    );
    const msiOnly = COMPLETE.filter((file) => !file.name.includes('-setup.exe'));
    expect(artifactFor(msiOnly, 'windows-x86_64', VERSION)?.name).toBe(
      'Freally Wavelyne_1.0.0_x64_en-US.msi',
    );
  });

  it('⛔⛔ does not pick the v1 updater layout, which this build never writes', () => {
    // ▶ CR1. `.nsis.zip`, `.msi.zip` and `.AppImage.tar.gz` are what Tauri v1
    // (and v2's `"v1Compatible"`) produce. The overlay says `true`, so a folder
    // holding only these is a folder holding a leftover — never this release.
    const v1 = [
      { name: 'Freally Wavelyne_1.0.0_x64-setup.nsis.zip', size: 10 },
      { name: 'Freally Wavelyne_1.0.0_x64_en-US.msi.zip', size: 10 },
      { name: 'freally-wavelyne_1.0.0_amd64.AppImage.tar.gz', size: 10 },
    ];
    expect(artifactFor(v1, 'windows-x86_64', VERSION)).toBeUndefined();
    expect(artifactFor(v1, 'linux-x86_64', VERSION)).toBeUndefined();
  });
});

/**
 * ⛔⛔ **THE VERSION IS PART OF THE NAME, AND IT IS MATCHED AS A WHOLE TOKEN.**
 *
 * ▶ Review, 2026-09-24 (CR2). `release-upload.mjs` picked what to upload with
 * `squash(name).includes(squash(version))`, where `squash` deletes `-`, `_`,
 * spaces — so `1.0.0` "matched" every one of `1.0.0-rc`, `1.0.0-rc.2`,
 * `1.0.0-b` and `11.0.0`, and `1.0.1` matched `1.0.10`. ⚠ And `artifactFor`
 * checked no version at all: the first `-setup.exe` in `readdir` order won. At
 * `1.0.0` final, with the RC installer still in `target/` beside it, the
 * manifest could have pointed every Windows installation at the RC — for ever,
 * because the RC is older and the updater would offer it again on every launch.
 *
 * ⚠ Tauri's names put the version between two `_`:
 * `Freally Wavelyne_1.0.0-rc_x64-setup.exe`. So the version is matched as
 * exactly `_<version>_`, which no longer or shorter version can satisfy.
 */
describe('carriesVersion — the version as a delimited token', () => {
  const at = (version) => `Freally Wavelyne_${version}_x64-setup.exe`;

  it('matches the version it was built at', () => {
    expect(carriesVersion(at('1.0.0'), '1.0.0')).toBe(true);
    expect(carriesVersion(at('1.0.0-rc'), '1.0.0-rc')).toBe(true);
    expect(carriesVersion(at('1.0.0-rc.2'), '1.0.0-rc.2')).toBe(true);
    expect(carriesVersion('freally-wavelyne_1.0.0_amd64.AppImage.sig', '1.0.0')).toBe(true);
  });

  it('⛔⛔ does not take a pre-release of the same version for the release', () => {
    for (const other of ['1.0.0-rc', '1.0.0-rc.2', '1.0.0-b']) {
      expect(carriesVersion(at(other), '1.0.0'), `1.0.0 matched ${other}`).toBe(false);
    }
  });

  it('⛔⛔ does not take a longer version that happens to contain this one', () => {
    expect(carriesVersion(at('11.0.0'), '1.0.0'), '1.0.0 matched 11.0.0').toBe(false);
    expect(carriesVersion(at('1.0.10'), '1.0.1'), '1.0.1 matched 1.0.10').toBe(false);
    expect(carriesVersion(at('1.0.0-rc.2'), '1.0.0-rc'), '1.0.0-rc matched 1.0.0-rc.2').toBe(false);
  });

  it('⛔ does not treat a dot as a wildcard', () => {
    expect(carriesVersion(at('1x0x0'), '1.0.0')).toBe(false);
  });
});

describe('artifactFor — this version, exactly one', () => {
  it('⛔⛔ takes the final over the RC when both are in the folder', () => {
    // ▶ The RC is listed FIRST on purpose: that is `readdir` order for
    // `…_1.0.0-rc_…` beside `…_1.0.0_…` on some filesystems, and the first
    // match used to win.
    const both = [
      { name: 'Freally Wavelyne_1.0.0-rc_x64-setup.exe', size: 1 },
      { name: 'Freally Wavelyne_1.0.0_x64-setup.exe', size: 2 },
    ];
    expect(artifactFor(both, 'windows-x86_64', '1.0.0')?.name).toBe(
      'Freally Wavelyne_1.0.0_x64-setup.exe',
    );
  });

  it('⛔⛔ finds nothing when only an older build is there', () => {
    const stale = [{ name: 'Freally Wavelyne_1.0.0-rc_x64-setup.exe', size: 1 }];
    expect(artifactFor(stale, 'windows-x86_64', '1.0.0')).toBeUndefined();
  });

  it('⛔⛔ refuses rather than choosing between two candidates', () => {
    // ⚠ Two x64 installers at one version is a folder nobody can reason about:
    // an arm64 build beside it, or the same file staged twice. Picking one by
    // `readdir` order is the defect this replaced.
    const two = [
      { name: 'Freally Wavelyne_1.0.0_x64-setup.exe', size: 1 },
      { name: 'Freally Ronin_1.0.0_x64-setup.exe', size: 2 },
    ];
    expect(() => artifactFor(two, 'windows-x86_64', '1.0.0')).toThrow(/more than one/i);
  });

  it('⛔ reports the ambiguity as a problem, alongside every other one', () => {
    const doubled = [...COMPLETE, { name: 'Freally Ronin_1.0.0_x64-setup.exe', size: 2 }];
    const { manifest, problems } = build(doubled);
    expect(manifest).toBeUndefined();
    expect(problems.join('\n')).toMatch(/more than one/i);
  });

  it('⛔ names the stale build it saw, so the reader knows why nothing matched', () => {
    const stale = [
      { name: 'Freally Wavelyne_1.0.0-rc_x64-setup.exe', size: 1 },
      { name: 'Freally Wavelyne_1.0.0-rc_x64-setup.exe.sig', size: 1 },
    ];
    const { problems } = build(stale, { platforms: ['windows-x86_64'] });
    expect(problems.join('\n')).toContain('Freally Wavelyne_1.0.0-rc_x64-setup.exe');
  });
});

describe('verifying a published latest.json', () => {
  const sound = build(COMPLETE).manifest;
  const publishedNames = COMPLETE.map((file) => file.name).concat('latest.json');

  it('⛔ passes a release whose manifest matches what was published', () => {
    expect(verifyManifest(sound, publishedNames)).toEqual([]);
  });

  it('⛔⛔ checks a manifest on its own when no asset list is given', () => {
    // ▶ **The mode a person uses, and it was broken from the first commit.**
    // `build-updater-manifest.mjs` documents an empty list as "do not
    // cross-check, which is what a purely local run wants" — but only the
    // `.sig` half honoured it. So `--verify --manifest latest.json` printed
    // *"the manifest points at a file that does not exist"* for every platform
    // over a sound manifest and exited 1.
    //
    // ⚠ CI never saw it: `release.yml` and `verify-downloads.yml` both pass
    // `--assets`. It only ever bit the human doing the last check before a
    // release, with the one message that must never cry wolf.
    expect(verifyManifest(sound, [])).toEqual([]);
  });

  it('⛔ still cross-checks the moment an asset list IS given', () => {
    // ⚠ The anti-vacuity half of the pair above. Skipping the cross-check when
    // the list is empty must not become skipping it when the list is wrong —
    // that would turn § F-32's catastrophe check off in the one place it runs.
    expect(verifyManifest(sound, ['something-else.zip']).join('\n')).toContain(
      'NOT among the published assets',
    );
  });

  it('⛔⛔ fails when latest.json is absent entirely', () => {
    // ⚠ `undefined` is what a failed download parses to, and it is the exact
    // case § F-32 calls "the worst possible failure".
    expect(verifyManifest(undefined, publishedNames).join('\n')).toContain('missing');
  });

  it('⛔⛔ fails when the manifest points at a file that was never uploaded', () => {
    // ⛔ The release step that uploads the manifest and then fails uploading an
    // installer. Everything looks published; nothing can be installed.
    const withoutTheInstaller = publishedNames.filter((name) => !name.endsWith('x64-setup.exe'));
    expect(verifyManifest(sound, withoutTheInstaller).join('\n')).toContain(
      'NOT among the published assets',
    );
  });

  it('⛔⛔ fails when a required platform is missing from the manifest', () => {
    const partial = structuredClone(sound);
    delete partial.platforms['linux-x86_64'];
    expect(verifyManifest(partial, publishedNames).join('\n')).toContain('linux-x86_64');
  });

  it('⛔ fails a platform whose url is not HTTPS', () => {
    const insecure = structuredClone(sound);
    insecure.platforms['linux-x86_64'].url = insecure.platforms['linux-x86_64'].url.replace(
      'https://',
      'http://',
    );
    expect(verifyManifest(insecure, publishedNames).join('\n')).toContain('not HTTPS');
  });

  it('⛔ fails a platform whose signature is blank', () => {
    const unsigned = structuredClone(sound);
    unsigned.platforms['windows-x86_64'].signature = '   ';
    expect(verifyManifest(unsigned, publishedNames).join('\n')).toContain('no signature');
  });

  it('⛔ notices a release that dropped a .sig even though the manifest embeds it', () => {
    // ⚠ Not fatal to *this* update — the signature is inside latest.json — but
    // the release is no longer reproducible, and the next one built from these
    // assets would have nothing to copy.
    const withoutSig = publishedNames.filter((name) => !name.endsWith('.AppImage.sig'));
    expect(verifyManifest(sound, withoutSig).join('\n')).toContain('.sig');
  });

  it('⛔⛔ fails a platform whose file is not of the version the manifest announces', () => {
    // ▶ CR2, read back off the release page: `"version": "1.0.0"` pointing at
    // the RC's installer publishes, verifies its signature and installs — the
    // RC — and the updater offers "1.0.0" again on the next launch, for ever.
    const mixed = structuredClone(sound);
    mixed.platforms['windows-x86_64'].url = mixed.platforms['windows-x86_64'].url.replace(
      '_1.0.0_',
      '_1.0.0-rc_',
    );
    expect(verifyManifest(mixed, []).join('\n')).toContain('1.0.0-rc');
  });
});

/**
 * ⛔ **Which platforms a PUBLISHED release is checked against.**
 *
 * ▶ Review, 2026-09-24 (CRH3): `verify-downloads.yml` ran `--verify` with no
 * `--platforms`, so it required all four — and every release this project can
 * actually make is Windows-only, so it was red on every one of them. ⚠ The
 * release's own declaration is the dispatch input of a workflow that has
 * finished; what survives on the page is the manifest. So the manifest's own
 * keys are checked in full, and Windows is a floor that a manifest cannot
 * narrow itself out of.
 */
describe('declaredPlatforms', () => {
  it('reads the platforms the manifest describes, with Windows as a floor', () => {
    expect(declaredPlatforms({ platforms: { 'windows-x86_64': {} } })).toEqual(['windows-x86_64']);
    expect(declaredPlatforms({ platforms: { 'linux-x86_64': {} } })).toEqual([
      'windows-x86_64',
      'linux-x86_64',
    ]);
  });

  it('⛔ keeps a key the updater does not know, so the verify refuses it by name', () => {
    expect(declaredPlatforms({ platforms: { 'windows-x86-64': {} } })).toContain('windows-x86-64');
  });

  it('⛔ still demands Windows from a manifest that describes nothing', () => {
    expect(declaredPlatforms(undefined)).toEqual(['windows-x86_64']);
    expect(declaredPlatforms({ platforms: {} })).toEqual(['windows-x86_64']);
  });
});

/**
 * ⛔⛔ **THE NOTES A PRODUCER READS BEFORE AGREEING TO INSTALL.**
 *
 * ▶ Review, 2026-09-24 (CRH16): `release.yml` cut them out of CHANGELOG.md with
 * `awk '$0 ~ "^## \\[?" v "\\]?"'` — a PREFIX match with the version's dots as
 * regex wildcards. So `1.0.0` took the `## [1.0.0-rc]` section, `1.0.1` took
 * `## [1.0.10]`, and a missing section only warned: the manifest shipped with
 * empty notes, which § F-32 requires a producer to be shown.
 */
describe('releaseNotes — the section for exactly this version', () => {
  const CHANGELOG = [
    '# Changelog',
    '',
    '## [Unreleased]',
    '',
    'Nothing yet.',
    '',
    '## [1.0.10] — 2026-12-01',
    '',
    'Ten.',
    '',
    '## [1.0.0-rc] — 2026-09-30',
    '',
    '### Added',
    '',
    '- The release candidate.',
    '',
    '## [1.0.0] — 2026-10-15',
    '',
    '### Fixed',
    '',
    '- The final.',
    '',
    '## [0.1.0] — 2026-08-25',
    '',
    'Old.',
  ].join('\n');

  it('takes the section, its subsections, and nothing after it', () => {
    const { notes, problems } = releaseNotes(CHANGELOG, '1.0.0-rc');
    expect(problems).toEqual([]);
    expect(notes).toContain('### Added');
    expect(notes).toContain('The release candidate.');
    expect(notes).not.toContain('The final.');
  });

  it('⛔⛔ does not take the RC section for the final', () => {
    const { notes } = releaseNotes(CHANGELOG, '1.0.0');
    expect(notes).toContain('The final.');
    expect(notes).not.toContain('The release candidate.');
  });

  it('⛔⛔ does not take 1.0.10 for 1.0.1, and says there is no section', () => {
    const { notes, problems } = releaseNotes(CHANGELOG, '1.0.1');
    expect(notes).toBe('');
    expect(problems.join('\n')).toContain('## [1.0.1]');
  });

  it('⛔ does not read a dot as "any character"', () => {
    const { notes } = releaseNotes('## [1x0x0]\n\nWrong.\n', '1.0.0');
    expect(notes).toBe('');
  });

  it('⛔ refuses a section that is there and empty', () => {
    const { problems } = releaseNotes('## [2.0.0]\n\n## [1.0.0]\n\nOld.\n', '2.0.0');
    expect(problems.join('\n')).toMatch(/empty/i);
  });

  it('⛔ refuses a version with two sections, rather than choosing one', () => {
    const { problems } = releaseNotes('## [2.0.0]\n\nA.\n\n## [2.0.0]\n\nB.\n', '2.0.0');
    expect(problems.join('\n')).toMatch(/twice|more than once/i);
  });
});

/**
 * ⛔⛔ **AND THE CLI FAILS OVER EMPTY NOTES INSTEAD OF WARNING.** Driven as a
 * process, because the refusal is the exit code and a warning on stderr is
 * exactly what nobody reads in a green run.
 */
describe('build-updater-manifest.mjs --build', () => {
  const SCRIPT = join(ROOT, 'scripts', 'build-updater-manifest.mjs');

  function run(notes) {
    const dir = mkdtempSync(join(tmpdir(), 'wavelyne-manifest-'));
    try {
      writeFileSync(join(dir, 'Freally Wavelyne_1.0.0_x64-setup.exe'), 'x'.repeat(2048));
      writeFileSync(join(dir, 'Freally Wavelyne_1.0.0_x64-setup.exe.sig'), 'RWTsignature');
      writeFileSync(join(dir, 'notes.md'), notes);
      const out = join(dir, 'out.json');
      const done = spawnSync(
        process.execPath,
        [
          SCRIPT,
          '--build',
          '--dir',
          dir,
          '--version',
          '1.0.0',
          '--notes-file',
          join(dir, 'notes.md'),
          '--platforms',
          'windows-x86_64',
          '--out',
          out,
        ],
        { encoding: 'utf8' },
      );
      return done.status;
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }

  it('writes a manifest when there are notes (the control)', () => {
    expect(run('- A real note.\n')).toBe(0);
  });

  it('⛔⛔ exits non-zero when the notes are empty', () => {
    expect(run('   \n')).not.toBe(0);
  });
});

/**
 * ⛔⛔ **THE SUFFIX TABLE AND THE CONFIG THAT DECIDES THE LAYOUT, SIDE BY SIDE.**
 *
 * ▶ CR1 was possible because nothing connected them. `true` in the overlay
 * means v2's signed installers; `"v1Compatible"` means v1's zips. If the
 * overlay ever changes, this fails and names the table that has to change too.
 */
describe('the suffix table matches the overlay', () => {
  it('⛔⛔ describes the layout `createUpdaterArtifacts: true` actually produces', () => {
    const overlay = JSON.parse(
      readFileSync(join(ROOT, 'src-tauri', 'tauri.updater.conf.json'), 'utf8'),
    );
    expect(
      overlay.bundle.createUpdaterArtifacts,
      'the overlay no longer says `true` — UPDATABLE in scripts/lib/updater-manifest.mjs ' +
        'describes the v2 layout and must change with it',
    ).toBe(true);
    expect(UPDATABLE['windows-x86_64']).toEqual(['-setup.exe', '.msi']);
    expect(UPDATABLE['linux-x86_64']).toEqual(['.AppImage']);
  });
});

describe('⛔ the release and the app name one repository', () => {
  it('latest.json points at the releases the installed app asks (owner, 2026-12-04: GitHub, his own)', () => {
    // ⚠ The script's REPO writes every installer's address into latest.json; the app asks the
    // endpoint in tauri.conf.json. Two different repositories and every update is a 404.
    const script = readFileSync(join(ROOT, 'scripts', 'build-updater-manifest.mjs'), 'utf8');
    const repo = /^const REPO = '([^']+)';$/m.exec(script)?.[1];
    const config = JSON.parse(readFileSync(join(ROOT, 'src-tauri', 'tauri.conf.json'), 'utf8'));
    const [endpoint] = config.plugins.updater.endpoints;
    expect(repo).toBe('MikesRuthless12/freally-wavelyne');
    expect(endpoint).toBe(`https://github.com/${repo}/releases/latest/download/latest.json`);
  });
});
