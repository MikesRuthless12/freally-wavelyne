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
 */

import { describe, expect, it } from 'vitest';

import {
  REQUIRED_PLATFORMS,
  artifactFor,
  buildManifest,
  verifyManifest,
} from './lib/updater-manifest.mjs';

/** A complete, healthy release — the control every case below departs from. */
const COMPLETE = [
  { name: 'Freally Wavelyne_1.0.0b_x64-setup.nsis.zip', size: 84_000_000 },
  { name: 'Freally Wavelyne_1.0.0b_x64-setup.nsis.zip.sig', size: 200 },
  { name: 'Freally Wavelyne_1.0.0b_x64_en-US.msi', size: 88_000_000 },
  { name: 'Freally Wavelyne.app.tar.gz', size: 79_000_000 },
  { name: 'Freally Wavelyne.app.tar.gz.sig', size: 200 },
  { name: 'freally-wavelyne_1.0.0b_amd64.AppImage', size: 92_000_000 },
  { name: 'freally-wavelyne_1.0.0b_amd64.AppImage.sig', size: 200 },
  { name: 'freally-wavelyne_1.0.0b_amd64.deb', size: 76_000_000 },
];

function signaturesFrom(files) {
  const names = new Set(files.map((file) => file.name));
  return (name) => (names.has(name) ? `untrusted comment: signature\nRWT${name}\n` : undefined);
}

function build(files, overrides = {}) {
  return buildManifest({
    version: '1.0.0b',
    notes: 'The first beta.',
    pubDate: '2026-09-11T20:00:00.000Z',
    baseUrl: (name) =>
      `https://github.com/FreallyProducts/freally-wavelyne/releases/download/v1.0.0b/${encodeURIComponent(name)}`,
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
    const missing = COMPLETE.filter((file) => !file.name.endsWith('.nsis.zip.sig'));
    const { manifest, problems } = build(missing);
    expect(manifest).toBeUndefined();
    expect(problems.join('\n')).toContain('nsis.zip.sig');
  });

  it('⛔⛔ refuses when a required platform has no artifact at all', () => {
    const noLinux = COMPLETE.filter((file) => !file.name.includes('AppImage'));
    const { manifest, problems } = build(noLinux);
    expect(manifest).toBeUndefined();
    expect(problems.join('\n')).toContain('linux-x86_64');
  });

  it('⛔⛔ serves BOTH Macs from the one universal artifact, at the same URL', () => {
    // ⛔ This is the assertion that makes the universal build load-bearing
    // rather than incidental. A `.app.tar.gz` carries no architecture in its
    // name, so both Darwin keys point at the same file — correct for
    // `--target universal-apple-darwin`, and a silent disaster for anything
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
    // ⛔ The quietest possible break: `v1.0.0b` parses, publishes, and never
    // compares as newer than the running `1.0.0b`, so no installation is ever
    // offered anything and nothing reports a fault.
    const { manifest, problems } = build(COMPLETE, { version: 'v1.0.0b' });
    expect(manifest).toBeUndefined();
    expect(problems.join('\n')).toContain('that is the TAG');
  });

  /**
   * ⛔⛔ **A RELEASE MAY COVER FEWER PLATFORMS, AND ONLY BECAUSE SOMEBODY SAID SO.**
   *
   * ▶ The release workflow stopped building on three runners on 2026-09-17:
   * the owner signs locally on Windows and uploads a draft, so `.app.tar.gz`
   * and `.AppImage.tar.gz` **cannot exist**. ⛔ The manifest step demanded all
   * four and exited 1 on every run — the draft could never be finished at all,
   * which is a release pipeline that cannot release.
   *
   * ⚠ `REQUIRED_PLATFORMS` ends *"a shorter list is the honest way to drop
   * one"*, and this is that list, passed per release rather than inferred from
   * whatever happened to be in the folder.
   */
  it('⛔⛔ builds a Windows-only release when the release says it is Windows-only', () => {
    const windowsOnly = COMPLETE.filter(
      (file) => file.name.includes('nsis') || file.name.includes('.msi'),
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
      (file) => file.name.includes('nsis') || file.name.includes('.msi'),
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
    // ⚠ An `.msi` and a `.deb` are what a *person* installs by hand. Handing
    // one to the updater fails on the producer's machine, after the download.
    const onlyHandInstallers = COMPLETE.filter(
      (file) => file.name.endsWith('.msi') || file.name.endsWith('.deb'),
    );
    for (const platform of REQUIRED_PLATFORMS) {
      expect(artifactFor(onlyHandInstallers, platform)).toBeUndefined();
    }
  });

  it('⛔ tells a .msi.zip from a .nsis.zip rather than matching bare .zip', () => {
    const both = [
      { name: 'App_x64_en-US.msi.zip', size: 10 },
      { name: 'App_x64-setup.nsis.zip', size: 20 },
    ];
    // ⚠ NSIS first: `installMode: "passive"` in `tauri.conf.json` describes the
    // NSIS installer, so a manifest that pointed at the MSI would promise a
    // behaviour the configuration does not deliver.
    expect(artifactFor(both, 'windows-x86_64').name).toBe('App_x64-setup.nsis.zip');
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
    const withoutTheInstaller = publishedNames.filter((name) => !name.endsWith('.nsis.zip'));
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
});
