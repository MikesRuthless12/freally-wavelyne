/**
 * ⛔⛔ **MIDI MASTER, FLIPCOPY AND TAKELIGHT IN WAVELYNE'S INSTALLER, FOR EVERY
 * DAW** — TASK-361A.
 *
 * ▶ `scripts/lib/bundled-plugins.mjs` and `packaging/installer/bundled-plugins.nsh`
 * have the why. Three layers here:
 *
 *   1. **the functions** — what is staged, where each file lands, the decision
 *      table, the two generated installer inputs and the overlay;
 *   2. **the NSIS installer, run** — the generated hooks and the committed logic
 *      compiled with the makensis Tauri bundles with, run silently over a
 *      scratch folder and a scratch `HKCU` key in place of Common Files and
 *      `HKLM`: both files land with the pinned bytes, the record holds the pin's
 *      version, a newer copy is kept, an upgrade replaces only Wavelyne's own
 *      copy, and every verdict is `installDecision`'s;
 *   3. **the MSI, built and searched** — the generated fragment compiled and
 *      linked (ICE validation on) with the WiX Tauri bundles with, every
 *      component permanent, and the package opened in a Windows Installer
 *      session that runs `AppSearch` and installs nothing: a copy that is there
 *      is never written over.
 *
 * ⚠ Layers 2 and 3 need Windows and Tauri's cached NSIS and WiX
 * (`%LOCALAPPDATA%\tauri`, which `tauri build` downloads); without them they are
 * skipped, and vitest reports them skipped. ⛔ What only a real install can
 * prove — UAC, the real `C:\Program Files\Common Files`, a real uninstall — is
 * the closeout's, and `Live-To-Do.md`'s.
 */

import { spawnSync } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import {
  copyFileSync,
  cpSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, isAbsolute, join } from 'node:path';

import { afterAll, describe, expect, it } from 'vitest';

import { stagedProblems } from './check-bundled-pins.mjs';
import {
  BUNDLED_NAMES,
  destinationOf,
  LICENSES_DIR,
  msiIdentityOf,
  NOTICES_DIR,
  NSIS_LOGIC,
  nsisHooks,
  RECORD_KEY as RECORD_KEY_OF_THE_LIB,
  stagePins,
  stagePlan,
  tauriOverlay,
  WIX_GROUP,
  wixFragment,
  writeInstallerInputs,
} from './lib/bundled-plugins.mjs';
import { ROOT } from './lib/files.mjs';

const hash = (bytes) => createHash('sha256').update(bytes).digest('hex');

/** @type {string[]} */
const made = [];
const scratch = (label) => {
  const dir = mkdtempSync(join(tmpdir(), `wavelyne-bundled-${label}-`));
  made.push(dir);
  return dir;
};

/** Git in `repo`, with no signing and no identity of the machine's. */
function git(repo, args) {
  const done = spawnSync(
    'git',
    [
      '-C',
      repo,
      '-c',
      'user.name=bundled-plugins test',
      '-c',
      'user.email=test@example.invalid',
      '-c',
      'commit.gpgsign=false',
      '-c',
      'core.autocrlf=false',
      ...args,
    ],
    { encoding: 'utf8', windowsHide: true },
  );
  expect(done.status, `git ${args.join(' ')}\n${done.stderr}`).toBe(0);
  return done.stdout.trim();
}

/**
 * ⚠ A plugin's repository with `files` committed, answering the commit. The
 * notices are read out of it AT that commit, so a test can change the working
 * tree afterwards and prove the stage never looked there.
 */
function repoWith(repo, files) {
  mkdirSync(repo, { recursive: true });
  git(repo, ['init', '-q']);
  for (const [path, body] of Object.entries(files)) {
    const file = join(repo, ...path.split('/'));
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, body);
  }
  git(repo, ['add', '-A']);
  git(repo, ['commit', '-q', '-m', 'the tag']);
  return git(repo, ['rev-parse', 'HEAD']);
}

/** What each fixture's notices say, so a staged copy names whose it is. */
const noticesOf = (name, version) => `# Third-party notices of ${name} ${version}\n`;
const attributionOf = (name) => `# Attribution\n\nThe CC BY corpora ${name} was made from.\n`;

/** ⚠ The one of the three Wavelyne builds itself from its tag (owner, 2026-10-30). */
const BUILT_HERE = 'Freally MIDI Master';

/**
 * ⚠ What a build of `name` at `version` holds: a different length for every
 * version, so two builds never share a size — the identity the installer
 * records is the size and the last-write time.
 */
const bodyOf = (name, version) =>
  `${name} ${version} ${'+'.repeat(version.length * 3 + Number(version.split('.')[1] ?? 0))}`;

/** ⚠ Where the fixtures' Wavelyne is: beside the plugins, as the real one is. */
const wavelyneIn = (fleet) => join(fleet, 'Freally Wavelyne');

/**
 * ⛔ A fleet with each plugin's release folder at `versions`, its repository
 * committed with its notices, and the lock that pins exactly those files.
 *
 * ⚠ Two shapes, as the real lock has: Flipcopy and Takelight are their own
 * repositories' release builds, their notices their repositories' own at the
 * pinned commit; MIDI Master is built by Wavelyne from its tag into
 * Wavelyne's own `target/`, its third-party notices generated there, and its
 * `ATTRIBUTION.md` its repository's own.
 *
 * ⚠ `extraNotices`: more notices files a plugin's repository carries at its
 * tag, name -> file -> text — an older build with a notice a newer one dropped.
 *
 * @param {string} fleet
 * @param {Record<string, string>} versions name -> version
 * @param {Record<string, Record<string, string>>} [extraNotices]
 */
function releasesOf(fleet, versions, extraNotices = {}) {
  const plugins = BUNDLED_NAMES.map((name) => {
    const version = versions[name] ?? '0.6.1';
    const here = name === BUILT_HERE;
    const release = here
      ? `target/bundled-plugins-source/${name.replaceAll(' ', '-')}-v${version}`
      : `target/release/${name.replaceAll(' ', '-')}-v${version}`;
    const folder = join(here ? wavelyneIn(fleet) : join(fleet, name), ...release.split('/'));
    const bodies = {
      [`${name}.clap`]: bodyOf(name, version),
      [`${name}.vst3/Contents/x86_64-win/${name}.vst3`]: bodyOf(name, version),
      [`${name}.vst3/desktop.ini`]: '[.ShellClassInfo]\r\nIconResource=PlugIn.ico,0\r\n',
      [`${name}.vst3/PlugIn.ico`]: `${name} icon`,
    };
    const files = {};
    for (const [path, body] of Object.entries(bodies)) {
      const file = join(folder, ...path.split('/'));
      mkdirSync(dirname(file), { recursive: true });
      writeFileSync(file, body);
      files[path] = hash(body);
    }

    const notices = here
      ? {
          source: `generated by Wavelyne from ${name}@v${version}`,
          files: {
            'THIRD-PARTY-NOTICES.md': {
              from: 'generated',
              path: 'THIRD-PARTY-NOTICES.md',
              sha256: hash(noticesOf(name, version)),
            },
            'ATTRIBUTION.md': {
              from: 'tag',
              path: 'ATTRIBUTION.md',
              sha256: hash(attributionOf(name)),
            },
          },
        }
      : {
          source: `${name}@v${version}`,
          files: {
            'THIRD-PARTY-NOTICES.md': {
              from: 'tag',
              path: 'THIRD-PARTY-NOTICES.md',
              sha256: hash(noticesOf(name, version)),
            },
          },
        };
    if (here) writeFileSync(join(folder, 'THIRD-PARTY-NOTICES.md'), noticesOf(name, version));
    const extra = extraNotices[name] ?? {};
    for (const [file, body] of Object.entries(extra)) {
      notices.files[file] = { from: 'tag', path: file, sha256: hash(body) };
    }
    const commit = repoWith(join(fleet, name), {
      '.gitignore': 'target/\n',
      ...(here
        ? { 'ATTRIBUTION.md': attributionOf(name) }
        : { 'THIRD-PARTY-NOTICES.md': noticesOf(name, version) }),
      ...extra,
    });

    return {
      name,
      repo: name,
      tag: `v${version}`,
      commit,
      version,
      clap: { id: `com.example.${name.length}`, name, vendor: 'Freally', domain: 'audio' },
      ...(here
        ? { releaseIn: 'wavelyne', provenance: `built by Wavelyne from ${name}@v${version}` }
        : {}),
      release,
      files,
      notices,
    };
  });
  return { about: 'fixture', plugins };
}

/** @type {{ fleet: string, lock: { plugins: any[] } } | undefined} */
let shared;

/**
 * ⚠ **One fleet at the default versions, built once, for every case that only
 * reads it.** A fleet is three git repositories and their release folders —
 * about a second of `git` on Windows — and six cases used to build one each.
 * ⛔ A case that changes a release folder or a repository builds its own; one
 * that changes the lock takes a `structuredClone` of it.
 */
function sharedFleet() {
  if (shared === undefined) {
    const fleet = scratch('fleet');
    shared = { fleet, lock: releasesOf(fleet, {}) };
  }
  return shared;
}

/**
 * ⛔ **A fleet of its own, for a case that changes one: a COPY of the shared fleet.** The same
 * repositories, so the same commits, and the lock pins them exactly as it pins the shared one.
 *
 * ▶ 2026-11-10 (0.16.0's closeout): the three cases that changed a fleet each made a new one, a
 * dozen `git` runs, 0.9–1.0 s alone. Under the whole suite at below-normal priority on half the
 * CPU those runs crawled past vitest's five seconds, and the cases timed out on three runs in a
 * row. A copy is a few files, so they no longer wait on `git` at all.
 */
function ownFleet() {
  const { fleet, lock } = sharedFleet();
  const copy = scratch('fleet');
  cpSync(fleet, copy, { recursive: true });
  return { fleet: copy, lock: structuredClone(lock) };
}

/** Every notices file of `pin` with the bytes it must have, by its name. */
function noticesBodies(pin) {
  return pin.name === BUILT_HERE
    ? {
        'THIRD-PARTY-NOTICES.md': noticesOf(pin.name, pin.version),
        'ATTRIBUTION.md': attributionOf(pin.name),
      }
    : { 'THIRD-PARTY-NOTICES.md': noticesOf(pin.name, pin.version) };
}

afterAll(() => {
  for (const dir of made.splice(0)) rmSync(dir, { recursive: true, force: true });
});

describe('⛔ staging takes the release builds as they are, and the gate holds every copy to its hash', () => {
  it('copies each pinned file out of its own release folder, into <stage>/<name>/', () => {
    const { fleet, lock } = sharedFleet();
    const root = wavelyneIn(fleet);
    const stage = join(scratch('stage'), 'bundled-plugins');
    const plan = stagePins({ lock, fleet, stage, root });

    const binaries = plan.filter((copy) => !copy.path.startsWith(`${NOTICES_DIR}/`));
    expect(binaries).toHaveLength(12);
    for (const copy of binaries) {
      // ⚠ MIDI Master's from the build Wavelyne made of its tag; the others' from their own.
      const folder =
        copy.name === BUILT_HERE
          ? join(root, 'target', 'bundled-plugins-source')
          : join(fleet, copy.name, 'target', 'release');
      expect(copy.from.startsWith(folder), copy.from).toBe(true);
      expect(copy.to.startsWith(join(stage, copy.name))).toBe(true);
    }
    expect(stagedProblems({ lock, stage })).toEqual([]);
  });

  it('⛔⛔ carries each plugin’s notices, from its repo at its pin, and MIDI Master’s ATTRIBUTION.md beside the ones generated for it', () => {
    const { fleet, lock } = ownFleet();
    const stage = join(scratch('stage'), 'bundled-plugins');
    // ⚠ Each repository moves on after its tag: the stage must still take the pin's.
    for (const name of BUNDLED_NAMES) {
      for (const file of ['THIRD-PARTY-NOTICES.md', 'ATTRIBUTION.md'])
        writeFileSync(join(fleet, name, file), 'a later edit, never committed');
    }
    const plan = stagePins({ lock, fleet, stage, root: wavelyneIn(fleet) });

    expect(plan.filter((copy) => copy.path.startsWith(`${NOTICES_DIR}/`))).toHaveLength(4);
    for (const pin of lock.plugins) {
      for (const [file, body] of Object.entries(noticesBodies(pin))) {
        const staged = join(stage, pin.name, NOTICES_DIR, file);
        expect(readFileSync(staged, 'utf8'), staged).toBe(body);
      }
    }
    expect(existsSync(join(stage, BUILT_HERE, NOTICES_DIR, 'ATTRIBUTION.md'))).toBe(true);
    expect(stagedProblems({ lock, stage })).toEqual([]);
  });

  it('⛔ names the notices file when the repo at its pin has none', () => {
    const { fleet } = sharedFleet();
    const lock = structuredClone(sharedFleet().lock);
    lock.plugins[1].notices.files['THIRD-PARTY-NOTICES.md'].path = 'NOTICES-THAT-ARE-NOT-THERE.md';
    expect(() =>
      stagePins({ lock, fleet, stage: join(scratch('stage'), 'x'), root: wavelyneIn(fleet) }),
    ).toThrow(/Freally Flipcopy.*NOTICES-THAT-ARE-NOT-THERE\.md/);
  });

  it('⛔ says the repository is not in the fleet folder, never that its notices are missing', () => {
    // ▶ Found 2026-11-17: release:local run in a worktree looked for the fleet beside the
    // worktree (`.claude/worktrees`), and said MIDI Master's tag had no ATTRIBUTION.md, which it
    // has. ⚠ A folder that is not there is said so, with the variable that names the right one.
    const { fleet, lock } = ownFleet();
    rmSync(join(fleet, BUILT_HERE), { recursive: true, force: true });
    const stage = join(scratch('stage'), 'x');
    const staging = () => stagePins({ lock, fleet, stage, root: wavelyneIn(fleet) });
    expect(staging).toThrow(/Freally MIDI Master's repository is not at .*FREALLY_FLEET_DIR/s);
    expect(staging).not.toThrow(/has no/);
  });

  it('⛔ a release folder that changed since the lock was written fails the gate, by file', () => {
    const { fleet, lock } = ownFleet();
    const root = wavelyneIn(fleet);
    const stage = join(scratch('stage'), 'bundled-plugins');
    const [takelight] = stagePlan({ lock, fleet, stage, root }).filter(
      (copy) => copy.path === 'Freally Takelight.clap',
    );
    writeFileSync(takelight.from, 'a later build, in the same folder');
    stagePins({ lock, fleet, stage, root });

    const problems = stagedProblems({ lock, stage });
    expect(problems).toHaveLength(1);
    expect(problems[0]).toContain('Freally Takelight.clap');
  });

  it('⛔ names the file when a release folder is gone', () => {
    const { fleet, lock } = ownFleet();
    rmSync(join(fleet, 'Freally Flipcopy'), { recursive: true, force: true });
    expect(() =>
      stagePins({ lock, fleet, stage: join(scratch('stage'), 'x'), root: wavelyneIn(fleet) }),
    ).toThrow(/Freally Flipcopy/);
  });

  it('⛔ refuses to stage or generate anything for an unproven pin', () => {
    const lock = structuredClone(sharedFleet().lock);
    lock.plugins[0] = { ...lock.plugins[0], release: null, files: {}, unproven: 'not found' };
    expect(() => stagePlan({ lock, fleet: 'x', stage: 'y', root: 'z' })).toThrow(
      /Freally MIDI Master/,
    );
    expect(() => nsisHooks({ lock, stage: 'y' })).toThrow(/Freally MIDI Master/);
    expect(() => wixFragment({ lock, stage: 'y' })).toThrow(/Freally MIDI Master/);
  });
});

describe('where each file lands', () => {
  it('puts the .clap in CLAP\\ and the bundle, folders and all, in VST3\\', () => {
    expect(destinationOf('Freally Takelight.clap')).toEqual({
      folders: ['CLAP'],
      file: 'Freally Takelight.clap',
    });
    expect(
      destinationOf('Freally Takelight.vst3/Contents/x86_64-win/Freally Takelight.vst3'),
    ).toEqual({
      folders: ['VST3', 'Freally Takelight.vst3', 'Contents', 'x86_64-win'],
      file: 'Freally Takelight.vst3',
    });
    expect(destinationOf('Freally Takelight.vst3/desktop.ini')).toEqual({
      folders: ['VST3', 'Freally Takelight.vst3'],
      file: 'desktop.ini',
    });
  });
});

/**
 * ⛔⛔ **THE INSTALLER'S DECISION, AS A TABLE** — the test's oracle: the same
 * table `packaging/installer/bundled-plugins.nsh` writes in NSIS, and the NSIS
 * cases below run the compiled installer against this, row by row. ⚠ Here and
 * not in `scripts/lib/bundled-plugins.mjs`: nothing a release runs calls it,
 * and the `.nsh` is what decides on a user's machine.
 *
 * ⚠ Nothing in the file says which build it is (the binaries carry no version
 * resource), so the only copy whose version is known is one Wavelyne put down
 * itself and recorded — and an unknown copy may be newer than this build.
 *
 * ⛔ 369.2: a link — a junction, a symbolic link — as the `.clap`, as the
 * `.vst3` bundle or anywhere inside it outranks everything (D-1): the elevated
 * installer never writes, deletes or reads through one. And "there" is a
 * binary, never a folder (D-7): a bundle left with only its icon in it is
 * nothing to keep.
 *
 * @param {object} input
 * @param {boolean} [input.linked] a reparse point is the `.clap`, the bundle, or anything in it
 * @param {boolean} input.present the CLAP or the VST3 bundle's binary is there
 * @param {{ version: string, identity: string } | null} input.record what Wavelyne recorded when it put it there
 * @param {string} input.identity each binary's size and last-write time, now
 * @param {-1 | 0 | 1} input.order this build's version against the recorded one
 * @param {boolean} input.writable no program holds a binary open
 * @returns {'install' | 'upgrade' | 'keep-linked' | 'keep-unknown' | 'keep-changed' | 'keep-same' | 'keep-newer' | 'keep-in-use'}
 */
function installDecision({ linked = false, present, record, identity, order, writable }) {
  if (linked) return 'keep-linked';
  if (!present) return 'install';
  if (record === null || record.version === '' || record.identity === '') return 'keep-unknown';
  if (record.identity !== identity) return 'keep-changed';
  if (order === 0) return 'keep-same';
  if (order < 0) return 'keep-newer';
  return writable ? 'upgrade' : 'keep-in-use';
}

describe('⛔⛔ the decision: install where nothing is, upgrade only our own older copy, keep everything else', () => {
  const ours = { version: '0.6.1', identity: 'as-recorded' };
  it.each([
    [
      'nothing there',
      'install',
      { present: false, record: null, identity: '', order: 1, writable: true },
    ],
    [
      'a link in its way, even ours and older',
      'keep-linked',
      {
        linked: true,
        present: true,
        record: ours,
        identity: 'as-recorded',
        order: 1,
        writable: true,
      },
    ],
    [
      'a dangling link where nothing else is',
      'keep-linked',
      { linked: true, present: false, record: null, identity: '', order: 1, writable: true },
    ],
    [
      'ours once, and only a folder with no binary left',
      'install',
      { present: false, record: ours, identity: '|', order: 0, writable: true },
    ],
    [
      'there, never recorded',
      'keep-unknown',
      { present: true, record: null, identity: 'x', order: 1, writable: true },
    ],
    [
      'there, recorded, then replaced',
      'keep-changed',
      { present: true, record: ours, identity: 'other', order: 1, writable: true },
    ],
    [
      'ours, older',
      'upgrade',
      { present: true, record: ours, identity: 'as-recorded', order: 1, writable: true },
    ],
    [
      'ours, this build',
      'keep-same',
      { present: true, record: ours, identity: 'as-recorded', order: 0, writable: true },
    ],
    [
      'ours, newer',
      'keep-newer',
      { present: true, record: ours, identity: 'as-recorded', order: -1, writable: true },
    ],
    [
      'ours, older, held open',
      'keep-in-use',
      { present: true, record: ours, identity: 'as-recorded', order: 1, writable: false },
    ],
  ])('%s -> %s', (_label, verdict, input) => {
    expect(installDecision(input)).toBe(verdict);
  });
});

describe('⛔ the generated installer inputs', () => {
  const { fleet, lock } = sharedFleet();
  const stage = join(scratch('stage'), 'bundled-plugins');
  stagePins({ lock, fleet, stage, root: wavelyneIn(fleet) });

  it('⛔ NSIS: each plugin’s notices, in Wavelyne’s own folder under licenses\\<name>\\, in the macro that puts the plugin down', () => {
    const text = nsisHooks({ lock, stage });
    lock.plugins.forEach((pin, index) => {
      const copy = text.slice(
        text.indexOf(`!macro FREALLY_BUNDLED_COPY_${index}`),
        text.indexOf('!macroend', text.indexOf(`!macro FREALLY_BUNDLED_COPY_${index}`)),
      );
      expect(copy).toContain(`SetOutPath "\${FREALLY_NOTICES_ROOT}\\${pin.name}"`);
      for (const file of Object.keys(pin.notices.files)) {
        expect(copy).toContain(
          `File "/oname=${file}" "${join(stage, pin.name, NOTICES_DIR, file)}"`,
        );
      }
    });
    // ⛔ And the root is Wavelyne's install folder, which a user can find.
    expect(readFileSync(NSIS_LOGIC, 'utf8')).toContain(
      `!define FREALLY_NOTICES_ROOT "$INSTDIR\\${LICENSES_DIR}"`,
    );
  });

  /** The whole `<Component>` element whose opening tag matches `opening`, or ''. */
  const componentOf = (text, opening) => {
    const at = text.search(opening);
    return at === -1 ? '' : text.slice(at, text.indexOf('</Component>', at));
  };

  it('⛔ WiX: each plugin’s notices in INSTALLDIR\\licenses\\<name>\\, on its plugin’s condition, permanent with it, and always this build’s', () => {
    const text = wixFragment({ lock, stage });
    expect(text).toContain('<DirectoryRef Id="INSTALLDIR">');
    expect(text).toContain(`Name="${LICENSES_DIR}"`);
    lock.plugins.forEach((pin, index) => {
      expect(text).toContain(`<Directory Id="FreallyBp${index}NoticesDir" Name="${pin.name}" />`);
      const notices = componentOf(
        text,
        new RegExp(
          `<Component Id="FreallyBp${index}Notices" Directory="FreallyBp${index}NoticesDir" Guid="\\{[0-9A-F]{8}-[0-9A-F]{4}-5[0-9A-F]{3}-[89AB][0-9A-F]{3}-[0-9A-F]{12}\\}" Permanent="yes" NeverOverwrite="yes">`,
        ),
      );
      expect(notices, pin.name).not.toBe('');
      expect(notices).toContain(
        `<Condition><![CDATA[NOT (FREALLYBP${index}CLAP OR FREALLYBP${index}VST3)]]></Condition>`,
      );
      // ⛔ 369.2: keyed on a value named after THIS build's notices, so
      // NeverOverwrite skips them only when these very notices were put down
      // before — never because an older build's are there…
      expect(notices).toMatch(
        new RegExp(
          `<RegistryValue Root="HKLM" Key="${`${RECORD_KEY_OF_THE_LIB}\\${pin.name}`.replaceAll('\\', '\\\\')}" Name="MsiNotices [0-9a-f]{16}" Type="string" Value="${pin.version.replaceAll('.', '\\.')}" KeyPath="yes" />`,
        ),
      );
      // …and an older build's are cleared before this build's go down.
      expect(notices).toContain(
        `<RemoveFile Id="FreallyBp${index}NoticesStale" Name="*" On="install" />`,
      );
      for (const file of Object.keys(pin.notices.files)) {
        expect(notices, `${pin.name} ${file}`).toContain(
          `Name="${file}" Source="${join(stage, pin.name, NOTICES_DIR, file)}" />`,
        );
      }
    });
    // ⚠ Another build's notices are another key path, and so another
    // component GUID; the same build's are the same, MSI after MSI.
    const other = structuredClone(lock);
    other.plugins[2].notices.files['THIRD-PARTY-NOTICES.md'].sha256 = '0'.repeat(64);
    const keyed = (fragment) => {
      const notices = componentOf(fragment, /<Component Id="FreallyBp2Notices"/);
      return [
        /Name="(MsiNotices [0-9a-f]{16})"/.exec(notices)?.[1],
        /Guid="([^"]+)"/.exec(notices)?.[1],
      ];
    };
    const [mark, guid] = keyed(text);
    const [otherMark, otherGuid] = keyed(wixFragment({ lock: other, stage }));
    expect(otherMark).not.toBe(mark);
    expect(otherGuid).not.toBe(guid);
    expect(keyed(wixFragment({ lock, stage }))).toEqual([mark, guid]);
  });

  it('NSIS: a File for every staged copy, under the folder it lands in, then the logic', () => {
    const text = nsisHooks({ lock, stage });
    for (const pin of lock.plugins) {
      for (const path of Object.keys(pin.files)) {
        const { folders, file } = destinationOf(path);
        expect(text).toContain(`SetOutPath "\${FREALLY_PLUGINS_ROOT}\\${folders.join('\\')}"`);
        expect(text).toContain(
          `File "/oname=${file}" "${join(stage, pin.name, ...path.split('/'))}"`,
        );
      }
      expect(text).toContain(`!insertmacro FREALLY_BUNDLED_PLUGIN "${pin.name}" "${pin.version}"`);
    }
    expect(text.trimEnd().endsWith(`!include "${NSIS_LOGIC}"`)).toBe(true);
  });

  it('NSIS: a $ in a path is a literal, never a variable', () => {
    const text = nsisHooks({ lock, stage: 'C:\\stage$x' });
    expect(text).toContain('C:\\stage$$x');
  });

  it('⛔⛔ NSIS: nothing on uninstall, nothing ever removed recursively, and removing only in the branch that puts a plugin down', () => {
    const logic = readFileSync(NSIS_LOGIC, 'utf8');
    const code = logic
      .split(/\r?\n/)
      .filter((line) => !line.trimStart().startsWith(';'))
      .join('\n');
    expect(code).toContain('!macro NSIS_HOOK_POSTINSTALL');
    expect(code).not.toMatch(/UNINSTALL/);
    expect(code).not.toMatch(/DeleteReg/);
    // ⛔ 369.2 (D-1): `RMDir /r` follows a junction into whatever it points at.
    expect(code).not.toMatch(/RMDir\s+\/r/i);
    // ⚠ The plugin's own files go only through the generated removal, once,
    // after the writability check, in the branch that puts the plugin down.
    expect(code.match(/!insertmacro FREALLY_BUNDLED_REMOVE_/g)).toHaveLength(1);
    const putDown = code.indexOf('${If} $FreallyVerdict == "install"');
    expect(putDown).toBeGreaterThan(code.indexOf('FREALLY_WRITABLE "$FreallyClap"'));
    expect(code.indexOf('!insertmacro FREALLY_BUNDLED_REMOVE_')).toBeGreaterThan(putDown);
    // ⚠ The only other Delete and RMDir: the notices folder's, in the same branch.
    for (const verb of [/\bDelete\b/g, /\bRMDir\b/g]) {
      for (const match of code.matchAll(verb)) expect(match.index).toBeGreaterThan(putDown);
    }
  });

  it('⛔⛔ NSIS: putting a plugin down first deletes exactly the files the lock pins, then the bundle’s folders, deepest first, never recursively (369.2 D-1)', () => {
    const text = nsisHooks({ lock, stage });
    lock.plugins.forEach((pin, index) => {
      const begin = text.indexOf(`!macro FREALLY_BUNDLED_REMOVE_${index}\n`);
      expect(begin, pin.name).toBeGreaterThan(-1);
      const body = text
        .slice(begin, text.indexOf('!macroend', begin))
        .split('\n')
        .slice(1)
        .map((line) => line.trim())
        .filter(Boolean);
      const root = '${FREALLY_PLUGINS_ROOT}';
      const deletes = Object.keys(pin.files)
        .sort()
        .map((path) => {
          const { folders, file } = destinationOf(path);
          return `Delete "${root}\\${[...folders, file].join('\\')}"`;
        });
      const bundle = `${root}\\VST3\\${pin.name}.vst3`;
      expect(body).toEqual([
        ...deletes,
        `RMDir "${bundle}\\Contents\\x86_64-win"`,
        `RMDir "${bundle}\\Contents"`,
        `RMDir "${bundle}"`,
      ]);
      // ⚠ No wildcard, no /r, and never Common Files' own CLAP\ or VST3\.
      expect(body.join('\n')).not.toMatch(/\*|\/r|RMDir "\$\{FREALLY_PLUGINS_ROOT\}\\(VST3|CLAP)"/);
    });
  });

  it('⛔⛔ WiX: each plugin’s record, the MSI’s own form, where the NSIS installer reads it (369.2 D-2)', () => {
    const text = wixFragment({ lock, stage });
    const recordKey = /!define FREALLY_RECORD_KEY "([^"]+)"/.exec(
      readFileSync(NSIS_LOGIC, 'utf8'),
    )?.[1];
    // ⚠ One key, two installers: the NSIS logic's default and the fragment's.
    expect(recordKey).toBe(RECORD_KEY_OF_THE_LIB);
    expect(recordKey).toBe('SOFTWARE\\Freally\\Bundled Plugins');
    lock.plugins.forEach((pin, index) => {
      // ⚠ Each binary's size and its MD5 as Windows Installer's own
      // MsiGetFileHash gives it — four signed 32-bit words — CLAP first.
      const msiForm = (path) => {
        const bytes = readFileSync(join(stage, pin.name, ...path.split('/')));
        const md5 = createHash('md5').update(bytes).digest();
        return `msi:${bytes.length}:${[0, 4, 8, 12].map((at) => md5.readInt32LE(at)).join(':')}`;
      };
      const identity = `${msiForm(`${pin.name}.clap`)}|${msiForm(
        `${pin.name}.vst3/Contents/x86_64-win/${pin.name}.vst3`,
      )}`;
      // ⛔ 369.2: in the CLAP's own component, whose key path is the CLAP —
      // so the record is written exactly when the MSI writes the plugin, and a
      // stale one (its key path was `Version`) never stops it.
      const clap = componentOf(
        text,
        new RegExp(
          `<Component Id="FreallyBp${index}C\\d+" Directory="FreallyBpClapFolder" Guid="\\*" Permanent="yes" NeverOverwrite="yes">`,
        ),
      );
      expect(clap, pin.name).toContain(`Name="${pin.name}.clap"`);
      expect(clap).toMatch(/<File [^>]*KeyPath="yes"/);
      expect(clap).toMatch(
        new RegExp(
          `<RegistryKey Root="HKLM" Key="${`${recordKey}\\${pin.name}`.replaceAll('\\', '\\\\')}">\\s*` +
            `<RegistryValue Name="Version" Type="string" Value="${pin.version.replaceAll('.', '\\.')}" />\\s*` +
            `<RegistryValue Name="Identity" Type="string" Value="${identity.replaceAll('|', '\\|')}" />\\s*` +
            '<RegistryValue Name="InstalledBy" Type="string" Value="Freally Wavelyne \\[ProductVersion\\] \\(MSI\\)" />',
        ),
      );
      // ⚠ And nowhere else: one record, no component of its own.
      expect(text.match(/<RegistryValue Name="Version"/g)).toHaveLength(lock.plugins.length);
      expect(text).not.toContain('Record"');
    });
  });

  it('⛔⛔ WiX: every component permanent, never written over a copy that is there (a repair included), and installed only where nothing is', () => {
    const text = wixFragment({ lock, stage });
    const components = text.match(/<Component [^>]*>/g) ?? [];
    // ⚠ Four files of each plugin, and one for its notices (369.2).
    expect(components).toHaveLength(15);
    for (const component of components) {
      expect(component).toContain('Permanent="yes"');
      // ⛔ 369.2 (D-8). ⚠ Never `Transitive`: a repair re-asks a transitive
      // component's condition, finds the plugin there, and DELETES it
      // (2026-10-30, a per-user test MSI, installed, repaired, uninstalled).
      expect(component).toContain('NeverOverwrite="yes"');
      expect(component).not.toContain('Transitive');
    }
    expect(text.match(/<Condition>/g)).toHaveLength(15);
    for (const [index] of lock.plugins.entries()) {
      expect(text).toContain(`NOT (FREALLYBP${index}CLAP OR FREALLYBP${index}VST3)`);
    }
    // ⛔ Nothing removed in Common Files, ever. ⚠ The one RemoveFile is each
    // plugin's notices component clearing an older build's notices in
    // Wavelyne's own folder, on install only (369.2).
    expect(text).not.toMatch(/RemoveFolder/);
    const removes = text.match(/<RemoveFile [^>]*>/g) ?? [];
    expect(removes).toEqual(
      lock.plugins.map(
        (_pin, index) => `<RemoveFile Id="FreallyBp${index}NoticesStale" Name="*" On="install" />`,
      ),
    );
    for (const [index] of lock.plugins.entries()) {
      expect(componentOf(text, new RegExp(`<Component Id="FreallyBp${index}Notices"`))).toContain(
        `FreallyBp${index}NoticesStale`,
      );
    }
    expect(text).toContain(`<ComponentGroup Id="${WIX_GROUP}">`);
    expect(text).toMatch(/Name="desktop\.ini" [^>]*Hidden="yes" System="yes"/);
  });

  it('the overlay names both by absolute path, and the WiX group', () => {
    const overlay = writeInstallerInputs({ lock, stage });
    const config = JSON.parse(readFileSync(overlay, 'utf8'));
    expect(config).toEqual(
      tauriOverlay({
        hooks: join(stage, 'bundled-plugins.hooks.nsh'),
        fragment: join(stage, 'bundled-plugins.wxs'),
      }),
    );
    expect(isAbsolute(config.bundle.windows.nsis.installerHooks)).toBe(true);
    expect(config.bundle.windows.wix.componentGroupRefs).toEqual([WIX_GROUP]);
    // ⚠ The stage's own files sit beside the plugins' folders, never in one.
    expect(stagedProblems({ lock, stage })).toEqual([]);
  });
});

describe('⛔⛔ tauri.conf.json: per machine, and naming no plugin', () => {
  const config = JSON.parse(readFileSync(join(ROOT, 'src-tauri', 'tauri.conf.json'), 'utf8'));
  it('installs per machine, one UAC (owner, 2026-10-29)', () => {
    expect(config.bundle.windows.nsis.installMode).toBe('perMachine');
  });
  it('⛔ leaves the hooks and the fragment to release:local, so a plain build carries none it has not checked', () => {
    expect(config.bundle.windows.nsis.installerHooks).toBeUndefined();
    expect(config.bundle.windows.wix.fragmentPaths).toBeUndefined();
    expect(config.bundle.windows.wix.componentGroupRefs).toBeUndefined();
  });
});

describe('⛔ CI’s tag build is not the release: its Windows installer carries no bundled plugin, and says so', () => {
  // ▶ 369.2 (D-9): `ci.yml`'s release job runs a plain `npm run tauri:build`
  // — no overlay, no stage, no gate — so its Windows installer is per machine
  // and carries none of the three. Its header said it built "what a user would
  // install", and its artifact was named like the release's.
  const workflow = readFileSync(join(ROOT, '.github', 'workflows', 'ci.yml'), 'utf8').replaceAll(
    '\r\n',
    '\n',
  );
  const start = workflow.indexOf('\n  release:\n');
  const next = workflow.slice(start + 1).search(/\n {2}[a-z][\w-]*:\n/);
  const job = next === -1 ? workflow.slice(start) : workflow.slice(start, start + 1 + next);
  // ⚠ The comment block above `release:`, back to the blank line before it.
  const header = workflow.slice(workflow.lastIndexOf('\n\n', start), start);

  /** The `with: name:` of the step named `step`, its `${{ matrix.<key> }}` resolved for `os`. */
  const artifactName = (step, os) => {
    const at = job.indexOf(`- name: ${step}\n`);
    expect(at, step).toBeGreaterThan(-1);
    const name = /\n\s+name: (.+)/.exec(job.slice(job.indexOf('with:', at)))?.[1]?.trim() ?? '';
    const entry = job.slice(job.indexOf(`- os: ${os}\n`));
    return name.replace(/\$\{\{\s*matrix\.(\w+)\s*\}\}/g, (_all, key) =>
      key === 'os'
        ? os
        : (new RegExp(`\\n\\s+${key}: (.+)`).exec(entry)?.[1]?.trim() ?? `<no ${key}>`),
    );
  };

  it('still builds with a plain tauri:build: no overlay, so no plugin', () => {
    expect(start).toBeGreaterThan(-1);
    expect(job).toContain('npm run tauri:build -- --bundles "$bundles"');
    // ⚠ No overlay: the hooks and fragment are only ever release:local's.
    expect(job).not.toMatch(/tauri\.bundled-plugins\.conf\.json|--config/);
  });

  it('⛔ names the Windows artifact for what it is: -no-bundled-plugins', () => {
    expect(artifactName('Upload the installers', 'windows')).toBe(
      'installers-windows-no-bundled-plugins',
    );
    // ⚠ Linux carries no plugin in any build (TASK-361A), so its name is unchanged.
    expect(artifactName('Upload the installers', 'linux')).toBe('installers-linux');
  });

  it('⛔ and its header no longer claims it builds what a Windows user installs', () => {
    expect(header).not.toMatch(/ONLY JOB THAT BUILDS WHAT A USER WOULD INSTALL/);
    expect(header).toContain('release:local');
    expect(header).toContain('-no-bundled-plugins');
  });
});

// ─────────────────────────────────────────────────────────────────────────────
// The NSIS installer, run
// ─────────────────────────────────────────────────────────────────────────────

const TAURI_TOOLS = join(process.env.LOCALAPPDATA ?? '', 'tauri');
const MAKENSIS = join(TAURI_TOOLS, 'NSIS', 'makensis.exe');
const NSIS_PLUGINS = join(TAURI_TOOLS, 'NSIS', 'Plugins', 'x86-unicode', 'additional');
const CAN_RUN_NSIS =
  process.platform === 'win32' && existsSync(MAKENSIS) && existsSync(NSIS_PLUGINS);

/**
 * ⚠ One scratch key per run, under one parent: the run removes its own, and
 * the parent too once no other run is using it.
 */
const TEST_KEYS = 'Software\\Freally Wavelyne Tests';
const RUN_KEY = `${TEST_KEYS}\\bundled-plugins-${process.pid}`;

function reg(args) {
  return spawnSync('reg.exe', args, { encoding: 'utf8', windowsHide: true });
}

function removeTestKeys() {
  reg(['delete', `HKCU\\${RUN_KEY}`, '/f']);
  const left = reg(['query', `HKCU\\${TEST_KEYS}`]);
  if (left.status === 0 && !left.stdout.includes(`${TEST_KEYS}\\`))
    reg(['delete', `HKCU\\${TEST_KEYS}`, '/f']);
}

/** The value Wavelyne recorded for `name`, or `undefined`. */
function recorded(key, name, value) {
  const done = reg(['query', `HKCU\\${key}\\${name}`, '/v', value]);
  if (done.status !== 0) return undefined;
  return /REG_SZ\s+(.*)$/m.exec(done.stdout)?.[1]?.trim();
}

/** A scratch machine: a Common Files of its own, and a record key of its own. */
function machine() {
  const dir = scratch('machine');
  const key = `${RUN_KEY}\\${made.length}`;
  return { root: join(dir, 'Common Files'), key, log: join(dir, 'verdicts.txt'), dir };
}

/** @type {Map<string, { exe: string, lock: { plugins: any[] }, stage: string }>} */
const built = new Map();

/** ⚠ The version a harness in Tauri's order defines, after the hooks (369.2 D-5). */
const TAURI_ORDER_VERSION = '9.9.9';

/**
 * ⛔ The installer the hooks file makes for `versions`: the committed logic,
 * the generated hooks, Tauri's makensis and its plugin. ⚠ Which Common Files,
 * which key and which log are the environment's at run time, so one build
 * serves every machine a case makes — and compression is off, because these
 * are bytes, not a download.
 *
 * ⚠ `tauriOrder`: the hooks `!include`d before `!define VERSION`, as Tauri's
 * `installer.nsi` does (its line 36 includes them, its line 43 defines
 * VERSION), and no `FREALLY_INSTALLED_BY` of the test's. `extraNotices`: see
 * `releasesOf`.
 *
 * @param {Record<string, string>} versions
 * @param {{ tauriOrder?: boolean, extraNotices?: Record<string, Record<string, string>> }} [options]
 */
function installerFor(versions, { tauriOrder = false, extraNotices = {} } = {}) {
  const id = JSON.stringify([
    BUNDLED_NAMES.map((name) => versions[name] ?? '0.6.1'),
    tauriOrder,
    extraNotices,
  ]);
  const known = built.get(id);
  if (known !== undefined) return known;
  const work = scratch('nsis');
  const fleet = join(work, 'fleet');
  const stage = join(work, 'stage');
  const lock = releasesOf(fleet, versions, extraNotices);
  stagePins({ lock, fleet, stage, root: wavelyneIn(fleet) });
  const hooks = join(work, 'hooks.nsh');
  writeFileSync(hooks, nsisHooks({ lock, stage }));
  const script = join(work, 'harness.nsi');
  writeFileSync(
    script,
    [
      'Unicode true',
      'SetCompress off',
      `!addplugindir "${NSIS_PLUGINS}"`,
      'Var FreallyTestRoot',
      'Var FreallyTestKey',
      'Var FreallyTestLog',
      '!define FREALLY_PLUGINS_ROOT "$FreallyTestRoot"',
      '!define FREALLY_NOTICES_ROOT "$FreallyTestRoot\\Freally Wavelyne\\licenses"',
      '!define FREALLY_RECORD_ROOT HKCU',
      '!define FREALLY_RECORD_KEY "$FreallyTestKey"',
      '!define FREALLY_VERDICT_LOG "$FreallyTestLog"',
      ...(tauriOrder ? [] : ['!define FREALLY_INSTALLED_BY "the bundled-plugins test"']),
      `!include "${hooks}"`,
      ...(tauriOrder ? [`!define VERSION "${TAURI_ORDER_VERSION}"`] : []),
      'Name "bundled-plugins test"',
      `OutFile "${join(work, 'setup.exe')}"`,
      'RequestExecutionLevel user',
      'SilentInstall silent',
      'Section',
      '  ReadEnvStr $FreallyTestRoot FREALLY_TEST_ROOT',
      '  ReadEnvStr $FreallyTestKey FREALLY_TEST_KEY',
      '  ReadEnvStr $FreallyTestLog FREALLY_TEST_LOG',
      '  SetOutPath "$EXEDIR"',
      '  !insertmacro NSIS_HOOK_POSTINSTALL',
      'SectionEnd',
      '',
    ].join('\r\n'),
  );
  const done = spawnSync(MAKENSIS, ['-V2', script], { encoding: 'utf8', windowsHide: true });
  expect(done.status, `${done.stdout}\n${done.stderr}`).toBe(0);
  const installer = { exe: join(work, 'setup.exe'), lock, stage };
  built.set(id, installer);
  return installer;
}

/**
 * ⚠ The record key the NSIS logic reads by default — the one the real
 * installer and the MSI share; the harness points the NSIS side elsewhere.
 */
const RECORD_KEY =
  /!define FREALLY_RECORD_KEY "([^"]+)"/.exec(readFileSync(NSIS_LOGIC, 'utf8'))?.[1] ?? '';

/**
 * ⛔ What the MSI does on a machine with none of them (369.2 D-2): every
 * pinned file of `installer`'s build put down where the MSI puts it, and —
 * with `record` — the record its fragment writes for them, every value of
 * every `<RegistryKey>` under the record key, into the scratch key instead of
 * HKLM. ⚠ The files are copies, so their last-write time is the copy's, as an
 * MSI's is its own and not the build's: the MSI's record cannot carry one.
 */
function putDownAsTheMsiDoes(box, { lock, stage }, { record }) {
  for (const pin of lock.plugins) {
    for (const path of Object.keys(pin.files)) {
      const to = landed(box, path);
      mkdirSync(dirname(to), { recursive: true });
      copyFileSync(join(stage, pin.name, ...path.split('/')), to);
    }
  }
  if (!record) return;
  const fragment = wixFragment({ lock, stage });
  const keys = [
    ...fragment.matchAll(/<RegistryKey Root="HKLM" Key="([^"]+)">([\s\S]*?)<\/RegistryKey>/g),
  ];
  expect(keys, 'the MSI writes a record of what it puts down').toHaveLength(lock.plugins.length);
  for (const [, key, values] of keys) {
    expect(key.startsWith(`${RECORD_KEY}\\`), key).toBe(true);
    const name = key.slice(RECORD_KEY.length + 1);
    for (const [, value, data] of values.matchAll(
      /<RegistryValue Name="([^"]+)" Type="string" Value="([^"]*)"/g,
    )) {
      const added = reg([
        'add',
        `HKCU\\${box.key}\\${name}`,
        '/v',
        value,
        '/t',
        'REG_SZ',
        '/d',
        data.replaceAll('[ProductVersion]', '0.8.0'),
        '/f',
      ]);
      expect(added.status, added.stderr).toBe(0);
    }
  }
}

/**
 * Run it silently over `box` and answer each plugin's verdict. ⚠ `holding`: a
 * file held open against writing while it runs, as a DAW holds a loaded plugin.
 */
function run(box, exe, holding) {
  rmSync(box.log, { force: true });
  const env = {
    ...process.env,
    FREALLY_TEST_ROOT: box.root,
    FREALLY_TEST_KEY: box.key,
    FREALLY_TEST_LOG: box.log,
  };
  if (holding === undefined) {
    const done = spawnSync(exe, ['/S'], { windowsHide: true, env });
    expect(done.status).toBe(0);
  } else {
    const ps = [
      `$f = [System.IO.File]::Open('${holding.replaceAll("'", "''")}', 'Open', 'Read', 'Read')`,
      `try { $p = Start-Process -FilePath '${exe.replaceAll("'", "''")}' -ArgumentList '/S' -Wait -PassThru; exit $p.ExitCode } finally { $f.Close() }`,
    ].join('; ');
    const done = spawnSync('powershell.exe', ['-NoProfile', '-Command', ps], {
      windowsHide: true,
      env,
    });
    expect(done.status).toBe(0);
  }
  return Object.fromEntries(
    readFileSync(box.log, 'utf8')
      .split(/\r?\n/)
      .filter(Boolean)
      .map((line) => line.split('=')),
  );
}

/** Where `path` of `name` lands under the scratch Common Files. */
const landed = (box, path) => {
  const { folders, file } = destinationOf(path);
  return join(box.root, ...folders, file);
};

/** Where `pin`'s notices land under the scratch machine's Wavelyne. */
const noticesFolder = (box, name) => join(box.root, 'Freally Wavelyne', 'licenses', name);

/** ⛔ Every pinned file of `pin` is there with exactly its pinned bytes, and its notices. */
function expectLanded(box, pin) {
  for (const [path, sha256] of Object.entries(pin.files)) {
    const file = landed(box, path);
    expect(existsSync(file), file).toBe(true);
    expect(hash(readFileSync(file)), file).toBe(sha256);
  }
  for (const [name, { sha256 }] of Object.entries(pin.notices.files)) {
    const file = join(noticesFolder(box, pin.name), name);
    expect(existsSync(file), file).toBe(true);
    expect(hash(readFileSync(file)), file).toBe(sha256);
  }
}

/** ⚠ A case compiles an installer and runs it: seconds, not milliseconds. */
const SLOW = { timeout: 120_000 };

describe.skipIf(!CAN_RUN_NSIS)(
  '⛔⛔ the NSIS installer, compiled with Tauri’s makensis and run',
  SLOW,
  () => {
    afterAll(removeTestKeys);

    it('⛔ on a machine with none: both files of all three land, with the pinned bytes and version', () => {
      const box = machine();
      const { exe, lock } = installerFor({});
      const verdicts = run(box, exe);
      for (const pin of lock.plugins) {
        expect(verdicts[pin.name]).toBe(
          installDecision({ present: false, record: null, identity: '', order: 1, writable: true }),
        );
        expectLanded(box, pin);
        expect(recorded(box.key, pin.name, 'Version')).toBe(pin.version);
        expect(recorded(box.key, pin.name, 'Identity')).toMatch(
          /^\d+:-?\d+:-?\d+\|\d+:-?\d+:-?\d+$/,
        );
        // ⚠ An installer that names itself keeps its name.
        expect(recorded(box.key, pin.name, 'InstalledBy')).toBe('the bundled-plugins test');
      }
    });

    it('a second run of the same build changes nothing', () => {
      const box = machine();
      const { exe, lock } = installerFor({});
      run(box, exe);
      const verdicts = run(box, exe);
      const ours = { version: '0.6.1', identity: 'same' };
      for (const pin of lock.plugins) {
        expect(verdicts[pin.name]).toBe(
          installDecision({
            present: true,
            record: ours,
            identity: 'same',
            order: 0,
            writable: true,
          }),
        );
        expectLanded(box, pin);
      }
    });

    it('⛔⛔ a newer copy is kept: an older Wavelyne never downgrades what a newer one put down', () => {
      const box = machine();
      const newer = installerFor({ 'Freally Takelight': '0.9.0' });
      run(box, newer.exe);
      const older = installerFor({ 'Freally Takelight': '0.6.1' });
      const verdicts = run(box, older.exe);

      const takelight = newer.lock.plugins.find((pin) => pin.name === 'Freally Takelight');
      const ours = { version: '0.9.0', identity: 'same' };
      expect(verdicts['Freally Takelight']).toBe(
        installDecision({
          present: true,
          record: ours,
          identity: 'same',
          order: -1,
          writable: true,
        }),
      );
      expectLanded(box, takelight);
      expect(recorded(box.key, 'Freally Takelight', 'Version')).toBe('0.9.0');
    });

    it('⛔⛔ a copy Wavelyne did not put there is kept, whatever it is', () => {
      const box = machine();
      const clap = join(box.root, 'CLAP', 'Freally MIDI Master.clap');
      mkdirSync(dirname(clap), { recursive: true });
      writeFileSync(clap, 'a copy its own installer put here, maybe newer');
      const vst3 = join(
        box.root,
        'VST3',
        'Freally Flipcopy.vst3',
        'Contents',
        'x86_64-win',
        'Freally Flipcopy.vst3',
      );
      mkdirSync(dirname(vst3), { recursive: true });
      writeFileSync(vst3, 'a hand-copied bundle');

      const { exe, lock } = installerFor({});
      const verdicts = run(box, exe);
      const unknown = installDecision({
        present: true,
        record: null,
        identity: 'x',
        order: 1,
        writable: true,
      });
      expect(verdicts['Freally MIDI Master']).toBe(unknown);
      expect(verdicts['Freally Flipcopy']).toBe(unknown);
      expect(readFileSync(clap, 'utf8')).toBe('a copy its own installer put here, maybe newer');
      expect(readFileSync(vst3, 'utf8')).toBe('a hand-copied bundle');
      // ⚠ …and nothing of the bundle's put down beside it: the copy is the user's.
      expect(existsSync(join(box.root, 'VST3', 'Freally MIDI Master.vst3'))).toBe(false);
      expect(recorded(box.key, 'Freally MIDI Master', 'Version')).toBeUndefined();
      // ⛔ Nor notices for a build that is not the one there: they would name the wrong one.
      expect(existsSync(noticesFolder(box, 'Freally MIDI Master'))).toBe(false);
      expect(existsSync(noticesFolder(box, 'Freally Flipcopy'))).toBe(false);
      expectLanded(
        box,
        lock.plugins.find((pin) => pin.name === 'Freally Takelight'),
      );
    });

    it('⛔ a copy something else replaced after Wavelyne put it down is kept', () => {
      const box = machine();
      const { exe } = installerFor({ 'Freally Flipcopy': '0.6.1' });
      run(box, exe);
      const clap = join(box.root, 'CLAP', 'Freally Flipcopy.clap');
      writeFileSync(clap, "Flipcopy's own installer, a later build of a different size");

      const next = installerFor({ 'Freally Flipcopy': '0.7.0' });
      const verdicts = run(box, next.exe);
      const changed = installDecision({
        present: true,
        record: { version: '0.6.1', identity: 'then' },
        identity: 'now',
        order: 1,
        writable: true,
      });
      expect(verdicts['Freally Flipcopy']).toBe(changed);
      expect(readFileSync(clap, 'utf8')).toBe(
        "Flipcopy's own installer, a later build of a different size",
      );
    });

    it('⛔ upgrades its own older copy: the files the lock pins replaced, the new version recorded, and a file it does not know left alone', () => {
      const box = machine();
      run(box, installerFor({ 'Freally Takelight': '0.6.1' }).exe);
      const leftover = join(
        box.root,
        'VST3',
        'Freally Takelight.vst3',
        'Contents',
        'moduleinfo.json',
      );
      writeFileSync(leftover, '{"from": "the older build"}');

      const next = installerFor({ 'Freally Takelight': '0.7.0' });
      const verdicts = run(box, next.exe);
      const ours = { version: '0.6.1', identity: 'same' };
      expect(verdicts['Freally Takelight']).toBe(
        installDecision({
          present: true,
          record: ours,
          identity: 'same',
          order: 1,
          writable: true,
        }),
      );
      expectLanded(
        box,
        next.lock.plugins.find((pin) => pin.name === 'Freally Takelight'),
      );
      // ⛔ 369.2 (D-1): the upgrade deletes the files the lock names, never a
      // folder recursively — `RMDir /r` followed a junction planted in the
      // bundle into whatever it pointed at. ⚠ The price, written down: a file
      // only an older build had is left where it is. Its folder stays with it.
      expect(readFileSync(leftover, 'utf8')).toBe('{"from": "the older build"}');
      expect(recorded(box.key, 'Freally Takelight', 'Version')).toBe('0.7.0');
      // ⚠ The other two were this build already.
      expect(verdicts['Freally MIDI Master']).toBe('keep-same');
    });

    it('⛔ leaves an upgrade a DAW holds open exactly as it was, and finishes it on the next run', () => {
      const box = machine();
      const first = installerFor({ 'Freally Takelight': '0.6.1' });
      run(box, first.exe);
      const clap = landed(box, 'Freally Takelight.clap');
      const before = readFileSync(clap);

      const next = installerFor({ 'Freally Takelight': '0.7.0' });
      const held = run(box, next.exe, clap);
      const ours = { version: '0.6.1', identity: 'same' };
      expect(held['Freally Takelight']).toBe(
        installDecision({
          present: true,
          record: ours,
          identity: 'same',
          order: 1,
          writable: false,
        }),
      );
      expect(readFileSync(clap).equals(before)).toBe(true);
      expect(
        existsSync(
          landed(box, 'Freally Takelight.vst3/Contents/x86_64-win/Freally Takelight.vst3'),
        ),
      ).toBe(true);
      expect(recorded(box.key, 'Freally Takelight', 'Version')).toBe('0.6.1');

      const free = run(box, next.exe);
      expect(free['Freally Takelight']).toBe('upgrade');
      expectLanded(
        box,
        next.lock.plugins.find((pin) => pin.name === 'Freally Takelight'),
      );
    });

    it('⚠ the identity follows the last-write time, not only the size', () => {
      const box = machine();
      run(box, installerFor({}).exe);
      const clap = landed(box, 'Freally Takelight.clap');
      utimesSync(clap, new Date(2020, 0, 1), new Date(2020, 0, 1));
      const verdicts = run(box, installerFor({ 'Freally Takelight': '0.7.0' }).exe);
      expect(verdicts['Freally Takelight']).toBe('keep-changed');
    });

    // ── 369.2 ──────────────────────────────────────────────────────────────

    const TAKELIGHT_BINARY = 'Freally Takelight.vst3/Contents/x86_64-win/Freally Takelight.vst3';
    const takelightOf = (lock) => lock.plugins.find((pin) => pin.name === 'Freally Takelight');

    it('⛔⛔ a junction inside a bundle is never followed: the bundle is kept, and what it points at survives (D-1)', () => {
      const box = machine();
      run(box, installerFor({ 'Freally Takelight': '0.6.1' }).exe);
      const bundle = join(box.root, 'VST3', 'Freally Takelight.vst3');
      // ⚠ Outside the box: the binary's same size and same time (CopyFile
      // keeps the last-write time), so the record's identity still matches
      // through the junction — and a file of somebody else's beside it.
      const outside = join(box.dir, 'outside');
      mkdirSync(join(outside, 'x86_64-win'), { recursive: true });
      copyFileSync(
        landed(box, TAKELIGHT_BINARY),
        join(outside, 'x86_64-win', 'Freally Takelight.vst3'),
      );
      const theirs = readFileSync(join(outside, 'x86_64-win', 'Freally Takelight.vst3'));
      writeFileSync(join(outside, 'sentinel.txt'), 'not the installer’s');
      rmSync(join(bundle, 'Contents'), { recursive: true, force: true });
      symlinkSync(outside, join(bundle, 'Contents'), 'junction');

      const verdicts = run(box, installerFor({ 'Freally Takelight': '0.7.0' }).exe);
      expect(verdicts['Freally Takelight']).toBe(
        installDecision({
          linked: true,
          present: true,
          record: { version: '0.6.1', identity: 'same' },
          identity: 'same',
          order: 1,
          writable: true,
        }),
      );
      expect(readFileSync(join(outside, 'sentinel.txt'), 'utf8')).toBe('not the installer’s');
      expect(
        readFileSync(join(outside, 'x86_64-win', 'Freally Takelight.vst3')).equals(theirs),
      ).toBe(true);
      expect(lstatSync(join(bundle, 'Contents')).isSymbolicLink()).toBe(true);
      expect(recorded(box.key, 'Freally Takelight', 'Version')).toBe('0.6.1');
    });

    it('⛔ a dangling junction where a bundle goes is not "nothing there": kept, and nothing is made where it points (D-1)', () => {
      const box = machine();
      const target = join(box.dir, 'not-yet');
      mkdirSync(join(box.root, 'VST3'), { recursive: true });
      symlinkSync(target, join(box.root, 'VST3', 'Freally Takelight.vst3'), 'junction');

      const verdicts = run(box, installerFor({}).exe);
      expect(verdicts['Freally Takelight']).toBe(
        installDecision({
          linked: true,
          present: false,
          record: null,
          identity: '',
          order: 1,
          writable: true,
        }),
      );
      expect(existsSync(target)).toBe(false);
      expect(existsSync(landed(box, 'Freally Takelight.clap'))).toBe(false);
      expect(recorded(box.key, 'Freally Takelight', 'Version')).toBeUndefined();
      // ⚠ The other two, with nothing in their way, go down as ever.
      expect(verdicts['Freally Flipcopy']).toBe('install');
    });

    it('⛔ and likewise a .clap that is a link (D-1)', () => {
      const box = machine();
      const outside = join(box.dir, 'outside');
      mkdirSync(outside, { recursive: true });
      writeFileSync(join(outside, 'sentinel.txt'), 'not the installer’s');
      mkdirSync(join(box.root, 'CLAP'), { recursive: true });
      symlinkSync(outside, join(box.root, 'CLAP', 'Freally Takelight.clap'), 'junction');

      const verdicts = run(box, installerFor({}).exe);
      expect(verdicts['Freally Takelight']).toBe('keep-linked');
      expect(readdirSync(outside)).toEqual(['sentinel.txt']);
      expect(existsSync(join(box.root, 'VST3', 'Freally Takelight.vst3'))).toBe(false);
    });

    it('⛔ a bundle left with no binary in it does not block the next install (D-7)', () => {
      const box = machine();
      const { exe, lock } = installerFor({});
      run(box, exe);
      rmSync(landed(box, 'Freally Takelight.clap'));
      rmSync(landed(box, TAKELIGHT_BINARY));
      expect(existsSync(landed(box, 'Freally Takelight.vst3/PlugIn.ico'))).toBe(true);

      const verdicts = run(box, exe);
      // ⚠ `install`: nothing usable is there in either format, so there is
      // nothing to keep and nothing to downgrade; what is left is this plugin's
      // own icon and desktop.ini, by name, and putting the bundle down fills
      // the hole. It was `keep-changed` for good: the identity of no binary
      // ("|") never matches the record.
      expect(verdicts['Freally Takelight']).toBe(
        installDecision({
          present: false,
          record: { version: '0.6.1', identity: 'then' },
          identity: '|',
          order: 0,
          writable: true,
        }),
      );
      expectLanded(box, takelightOf(lock));
      expect(recorded(box.key, 'Freally Takelight', 'Identity')).toMatch(/^\d+:-?\d+:-?\d+\|\d+:/);
    });

    it('⛔ an upgrade leaves no notices of the older build behind (D-4)', () => {
      const box = machine();
      const older = installerFor(
        { 'Freally Takelight': '0.6.1' },
        { extraNotices: { 'Freally Takelight': { 'OLD-NOTICE.txt': 'only the older build\n' } } },
      );
      run(box, older.exe);
      const folder = noticesFolder(box, 'Freally Takelight');
      expect(readdirSync(folder).sort()).toEqual(['OLD-NOTICE.txt', 'THIRD-PARTY-NOTICES.md']);

      const next = installerFor({ 'Freally Takelight': '0.7.0' });
      const verdicts = run(box, next.exe);
      expect(verdicts['Freally Takelight']).toBe('upgrade');
      expect(readdirSync(folder)).toEqual(['THIRD-PARTY-NOTICES.md']);
      expectLanded(box, takelightOf(next.lock));
    });

    it('⛔ a notices folder that is a link is taken away, never emptied or written through (D-4)', () => {
      const box = machine();
      const outside = join(box.dir, 'outside');
      mkdirSync(outside, { recursive: true });
      writeFileSync(join(outside, 'theirs.txt'), 'not the installer’s');
      const folder = noticesFolder(box, 'Freally Takelight');
      mkdirSync(dirname(folder), { recursive: true });
      symlinkSync(outside, folder, 'junction');

      const { exe, lock } = installerFor({});
      expect(run(box, exe)['Freally Takelight']).toBe('install');
      expect(readdirSync(outside)).toEqual(['theirs.txt']);
      expect(lstatSync(folder).isSymbolicLink()).toBe(false);
      expectLanded(box, takelightOf(lock));
    });

    it('⛔ InstalledBy names Wavelyne’s version, with the hooks included before VERSION is, as Tauri’s template does (D-5)', () => {
      const box = machine();
      const { exe, lock } = installerFor({}, { tauriOrder: true });
      run(box, exe);
      for (const pin of lock.plugins) {
        expect(recorded(box.key, pin.name, 'InstalledBy'), pin.name).toBe(
          `Freally Wavelyne ${TAURI_ORDER_VERSION}`,
        );
      }
    });

    it('⛔⛔ a copy the MSI put down, with the record the MSI writes, is Wavelyne’s own: a newer pin upgrades it (D-2)', () => {
      const box = machine();
      putDownAsTheMsiDoes(box, installerFor({}), { record: true });

      const next = installerFor({ 'Freally Takelight': '0.7.0' });
      const verdicts = run(box, next.exe);
      expect(verdicts['Freally Takelight']).toBe(
        installDecision({
          present: true,
          record: { version: '0.6.1', identity: 'msi' },
          identity: 'msi',
          order: 1,
          writable: true,
        }),
      );
      expect(verdicts['Freally Flipcopy']).toBe('keep-same');
      expectLanded(box, takelightOf(next.lock));
      expect(recorded(box.key, 'Freally Takelight', 'Version')).toBe('0.7.0');
      // ⚠ From here on it is the NSIS installer's, in its own form.
      expect(recorded(box.key, 'Freally Takelight', 'Identity')).toMatch(/^\d+:-?\d+:-?\d+\|/);
    });

    it('⛔ an MSI-placed copy with no record stays unknown, and one replaced by a same-size build is kept (D-2)', () => {
      const next = installerFor({ 'Freally Takelight': '0.7.0' });

      const bare = machine();
      putDownAsTheMsiDoes(bare, installerFor({}), { record: false });
      expect(run(bare, next.exe)['Freally Takelight']).toBe('keep-unknown');

      // ⚠ Why the MSI's form carries the file's hash and not its size alone: a
      // PE binary's size moves in 512-byte steps, so a different build of the
      // same size is ordinary — and it must never be taken for Wavelyne's.
      const replaced = machine();
      putDownAsTheMsiDoes(replaced, installerFor({}), { record: true });
      const binary = landed(replaced, TAKELIGHT_BINARY);
      const size = readFileSync(binary).length;
      writeFileSync(binary, 'x'.repeat(size));
      expect(run(replaced, next.exe)['Freally Takelight']).toBe('keep-changed');
      expect(readFileSync(binary, 'utf8')).toBe('x'.repeat(size));
    });
  },
);

// ─────────────────────────────────────────────────────────────────────────────
// The MSI, built and searched
// ─────────────────────────────────────────────────────────────────────────────

const WIX = join(TAURI_TOOLS, 'WixTools314');
const CAN_BUILD_MSI =
  process.platform === 'win32' &&
  existsSync(join(WIX, 'candle.exe')) &&
  existsSync(join(WIX, 'light.exe'));

/**
 * A product with nothing in it but the fragment, as Tauri's references it — and
 * an `INSTALLDIR`, as Tauri's own `main.wxs` defines one, for the notices.
 */
const PRODUCT = `<?xml version="1.0" encoding="utf-8"?>
<Wix xmlns="http://schemas.microsoft.com/wix/2006/wi">
  <Product Id="*" Name="Bundled plugins test" Language="1033" Version="1.0.0" Manufacturer="Freally" UpgradeCode="5d0c1b8e-6a3a-4c43-9a0e-2b1f3c4d5e6f">
    <Package InstallerVersion="500" Compressed="yes" InstallScope="perMachine" Platform="x64" />
    <MediaTemplate EmbedCab="yes" />
    <Directory Id="TARGETDIR" Name="SourceDir">
      <Directory Id="ProgramFiles64Folder">
        <Directory Id="INSTALLDIR" Name="Bundled plugins test" />
      </Directory>
    </Directory>
    <Feature Id="Main" Level="1">
      <ComponentGroupRef Id="${WIX_GROUP}" />
    </Feature>
  </Product>
</Wix>
`;

/**
 * ⚠ Windows Installer's own automation, in a session that installs nothing:
 * `AppSearch` with Common Files pointed at `root`, then every component's own
 * `Condition`, read out of the package and evaluated there (1 true, 0 false,
 * 2 none at all — which is "always"). One JSON line out.
 */
const SESSION = String.raw`
param([string]$Msi, [string]$Root)
$ErrorActionPreference = 'Stop'
$i = New-Object -ComObject WindowsInstaller.Installer
$i.UILevel = 2
function Call($o, [string]$m, [string]$kind, $a) { $o.GetType().InvokeMember($m, $kind, $null, $o, $a) }
$s = Call $i 'OpenPackage' 'InvokeMethod' @($Msi, 1)
Call $s 'Property' 'SetProperty' @('CommonFiles64Folder', $Root) | Out-Null
$search = Call $s 'DoAction' 'InvokeMethod' @('AppSearch')
$db = Call $s 'Database' 'GetProperty' $null
$view = Call $db 'OpenView' 'InvokeMethod' @('SELECT Component, Attributes, Condition FROM Component')
Call $view 'Execute' 'InvokeMethod' $null | Out-Null
$components = @()
while ($true) {
  $r = Call $view 'Fetch' 'InvokeMethod' $null
  if ($null -eq $r) { break }
  $condition = Call $r 'StringData' 'GetProperty' @(3)
  $components += @{
    id = (Call $r 'StringData' 'GetProperty' @(1))
    attributes = [int](Call $r 'StringData' 'GetProperty' @(2))
    install = [int](Call $s 'EvaluateCondition' 'InvokeMethod' @($condition))
  }
}
Call $view 'Close' 'InvokeMethod' $null | Out-Null
$registry = @()
try {
  # ⚠ Every column, read by position: Registry, Root, Key, Name, Value, Component_.
  # KEY is a reserved word of Windows Installer's SQL, and naming it failed the query.
  $view = Call $db 'OpenView' 'InvokeMethod' @('SELECT * FROM Registry')
  Call $view 'Execute' 'InvokeMethod' $null | Out-Null
  while ($true) {
    $r = Call $view 'Fetch' 'InvokeMethod' $null
    if ($null -eq $r) { break }
    $registry += @{
      root = [int](Call $r 'StringData' 'GetProperty' @(2))
      key = (Call $r 'StringData' 'GetProperty' @(3))
      name = (Call $r 'StringData' 'GetProperty' @(4))
      value = (Call $r 'StringData' 'GetProperty' @(5))
      component = (Call $r 'StringData' 'GetProperty' @(6))
    }
  }
  Call $view 'Close' 'InvokeMethod' $null | Out-Null
} catch {
  # ⚠ A package with no Registry table: no rows.
}
@{ components = $components; registry = $registry; search = [int]$search } | ConvertTo-Json -Compress -Depth 4
`;

describe.skipIf(!CAN_BUILD_MSI)(
  '⛔⛔ the MSI, linked with Tauri’s WiX and searched in a session that installs nothing',
  SLOW,
  () => {
    const work = scratch('wix');
    const fleet = join(work, 'fleet');
    const stage = join(work, 'stage');
    const lock = releasesOf(fleet, {});
    stagePins({ lock, fleet, stage, root: wavelyneIn(fleet) });
    writeFileSync(join(work, 'fragment.wxs'), wixFragment({ lock, stage }));
    writeFileSync(join(work, 'product.wxs'), PRODUCT);
    writeFileSync(join(work, 'session.ps1'), SESSION);
    const msi = join(work, 'test.msi');

    /**
     * Search a Common Files of `root`'s making: the components, and — per plugin,
     * in the lock's order — what its components' own conditions say, every one.
     */
    const searched = (root) => {
      const done = spawnSync(
        'powershell.exe',
        [
          '-NoProfile',
          '-ExecutionPolicy',
          'Bypass',
          '-File',
          join(work, 'session.ps1'),
          '-Msi',
          msi,
          '-Root',
          `${root}\\`,
        ],
        { encoding: 'utf8', windowsHide: true },
      );
      expect(done.status, done.stderr).toBe(0);
      const { components, registry } = JSON.parse(done.stdout.trim());
      // ⚠ A plugin's files (its record among them, 369.2) and its notices alike.
      const install = lock.plugins.map((_pin, index) => [
        ...new Set(
          components
            .filter((each) => new RegExp(`^FreallyBp${index}(C\\d+|Notices)$`).test(each.id))
            .map((each) => each.install),
        ),
      ]);
      return { components, registry: [registry ?? []].flat(), install };
    };

    it('compiles and links, ICE validation and all', () => {
      const candle = spawnSync(
        join(WIX, 'candle.exe'),
        [
          '-nologo',
          '-arch',
          'x64',
          '-out',
          `${work}\\`,
          join(work, 'product.wxs'),
          join(work, 'fragment.wxs'),
        ],
        { encoding: 'utf8', windowsHide: true },
      );
      expect(candle.status, candle.stdout).toBe(0);
      const light = spawnSync(
        join(WIX, 'light.exe'),
        ['-nologo', '-out', msi, join(work, 'product.wixobj'), join(work, 'fragment.wixobj')],
        { encoding: 'utf8', windowsHide: true },
      );
      expect(light.status, light.stdout).toBe(0);
      expect(light.stdout).not.toMatch(/warning/i);
    });

    it('⛔⛔ every component is permanent, so uninstalling Wavelyne leaves all three', () => {
      const { components } = searched(join(work, 'empty'));
      // ⚠ The notices too: they stay with the plugins they describe.
      expect(components).toHaveLength(15);
      // msidbComponentAttributesPermanent (0x10), on the 64-bit view (0x100).
      for (const component of components)
        expect(component.attributes & 0x110, component.id).toBe(0x110);
    });

    it('⛔⛔ a repair never writes over a copy that is there, and never deletes one (369.2 D-8)', () => {
      // ▶ Tauri's MSI sets REINSTALLMODE=amus, so a repair rewrites every
      // installed component: a newer plugin a DAW user installed over ours was
      // put back to ours. ⚠ Measured 2026-10-30 with a per-user test MSI,
      // installed, its file replaced, repaired with Tauri's REINSTALLMODE and
      // uninstalled: plain Permanent — overwritten; Permanent + Transitive —
      // DELETED (the condition, re-asked, finds the plugin there and the
      // component is removed); Permanent + NeverOverwrite — kept, and kept on
      // uninstall.
      const { components } = searched(join(work, 'empty'));
      for (const component of components) {
        // msidbComponentAttributesNeverOverwrite (0x80), never Transitive (0x40).
        expect(component.attributes & 0x80, component.id).toBe(0x80);
        expect(component.attributes & 0x40, component.id).toBe(0);
      }
    });

    it('⛔⛔ writes each plugin’s record to HKLM, on that plugin’s own condition (369.2 D-2)', () => {
      const { registry, install } = searched(join(work, 'empty'));
      lock.plugins.forEach((pin, index) => {
        const rows = registry.filter((row) => row.key.endsWith(`\\${pin.name}`));
        // msidbRegistryRootLocalMachine (2), the 64-bit view as the component is.
        for (const row of rows) {
          expect(row.root, pin.name).toBe(2);
          expect(row.key, pin.name).toBe(`SOFTWARE\\Freally\\Bundled Plugins\\${pin.name}`);
        }
        const record = rows.filter((row) => !row.name.startsWith('MsiNotices '));
        expect(record.map((row) => row.name).sort(), pin.name).toEqual([
          'Identity',
          'InstalledBy',
          'Version',
        ]);
        expect(record.find((row) => row.name === 'Version')?.value).toBe(pin.version);
        // ⛔ 369.2: the record is one of the plugin's FILE components (the
        // CLAP's), so it is written exactly when the plugin is…
        expect(new Set(record.map((row) => row.component)).size, pin.name).toBe(1);
        expect(record[0]?.component, pin.name).toMatch(new RegExp(`^FreallyBp${index}C\\d+$`));
        // …and the notices are keyed on a value of their own.
        expect(
          rows.filter((row) => row.name.startsWith('MsiNotices ')).map((row) => row.component),
          pin.name,
        ).toEqual([`FreallyBp${index}Notices`]);
      });
      // ⚠ …so the record is written exactly when the plugin's files are.
      expect(install).toEqual([[1], [1], [1]]);
    });

    it('⛔ puts each one down where nothing is', () => {
      expect(searched(join(work, 'empty')).install).toEqual([[1], [1], [1]]);
    });

    it('⛔⛔ never writes over a copy that is there, a lone CLAP or a lone bundle', () => {
      const root = join(work, 'some');
      mkdirSync(join(root, 'CLAP'), { recursive: true });
      writeFileSync(
        join(root, 'CLAP', 'Freally MIDI Master.clap'),
        'its own installer’s, maybe newer',
      );
      mkdirSync(join(root, 'VST3', 'Freally Takelight.vst3'), { recursive: true });
      // ⚠ Every component of a plugin answers alike: none of its files is put
      // down beside a copy that is there.
      expect(searched(root).install).toEqual([[0], [1], [0]]);
    });
  },
);

// ─────────────────────────────────────────────────────────────────────────────
// The MSI, installed for real — per user, over a scratch machine
// ─────────────────────────────────────────────────────────────────────────────

/**
 * ⚠ A product with nothing in it but the fragment, installed PER USER so no
 * test ever needs elevation, with Tauri's `REINSTALLMODE=amus`. `INSTALLDIR`
 * and the fragment's Common Files are set on the command line.
 */
const PER_USER_PRODUCT = (upgradeCode) => `<?xml version="1.0" encoding="utf-8"?>
<Wix xmlns="http://schemas.microsoft.com/wix/2006/wi">
  <Product Id="*" Name="Bundled plugins per-user test" Language="1033" Version="1.0.0" Manufacturer="Freally Test" UpgradeCode="${upgradeCode}">
    <Package InstallerVersion="500" Compressed="yes" InstallScope="perUser" Platform="x64" />
    <MediaTemplate EmbedCab="yes" />
    <Property Id="REINSTALLMODE" Value="amus" />
    <Directory Id="TARGETDIR" Name="SourceDir">
      <Directory Id="INSTALLDIR" Name="osc" />
    </Directory>
    <Feature Id="Main" Level="1">
      <ComponentGroupRef Id="${WIX_GROUP}" />
    </Feature>
  </Product>
</Wix>
`;

/** ⚠ Waits `ms` without a timer: msiexec's own mutex is the only thing it waits on. */
const pause = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);

describe.skipIf(!CAN_BUILD_MSI || !CAN_RUN_NSIS)(
  '⛔⛔ the MSI, installed and repaired for real, per user, over a scratch machine',
  SLOW,
  () => {
    afterAll(removeTestKeys);

    /**
     * ⛔ The generated fragment of `installer`'s build, as a per-user package
     * over `box`: Common Files is `box.root`, the record is the box's scratch
     * key under HKCU, the notices land in `box.root\Freally Wavelyne\licenses`.
     * ⚠ Two changes that are the test's, not the product's: no `Permanent`
     * (so the uninstall at the end leaves nothing in Windows Installer's own
     * database, run after run) and a fresh GUID for every component (WiX
     * derives `Guid="*"` only under a standard folder, and two test packages
     * must never share a component). ICE is the per-machine link test's,
     * above; this one is linked without it.
     */
    function perUserMsi(box, { lock, stage }) {
      const work = scratch('msi-user');
      const fragment = wixFragment({ lock, stage })
        .replaceAll('CommonFiles64Folder', 'FREALLYTESTROOT')
        .replaceAll(`Root="HKLM" Key="${RECORD_KEY}\\`, `Root="HKCU" Key="${box.key}\\`)
        .replaceAll(' Permanent="yes"', '')
        .replace(/Guid="[^"]*"/g, () => `Guid="{${randomUUID().toUpperCase()}}"`);
      expect(fragment).not.toContain('HKLM');
      writeFileSync(join(work, 'fragment.wxs'), fragment);
      writeFileSync(join(work, 'product.wxs'), PER_USER_PRODUCT(randomUUID()));
      const candle = spawnSync(
        join(WIX, 'candle.exe'),
        ['-nologo', '-arch', 'x64', '-out', `${work}\\`, 'product.wxs', 'fragment.wxs'],
        { cwd: work, encoding: 'utf8', windowsHide: true },
      );
      expect(candle.status, candle.stdout).toBe(0);
      const msi = join(work, 'test.msi');
      const light = spawnSync(
        join(WIX, 'light.exe'),
        ['-nologo', '-sval', '-out', msi, 'product.wixobj', 'fragment.wixobj'],
        { cwd: work, encoding: 'utf8', windowsHide: true },
      );
      expect(light.status, light.stdout).toBe(0);
      return { msi, work, box };
    }

    /**
     * msiexec, quietly, with the box's folders: an install, a repair (`/i`
     * with `REINSTALL=ALL`, which takes the package's REINSTALLMODE) or an
     * uninstall. ⚠ The command line is written out whole
     * (`windowsVerbatimArguments`): msiexec reads `NAME="value\"` its own way,
     * not the C runtime's.
     */
    function msiexec(installed, verb) {
      const { msi, work, box } = installed;
      const log = join(work, `${verb}.log`);
      const args =
        verb === 'uninstall'
          ? ['/x', `"${msi}"`]
          : [
              '/i',
              `"${msi}"`,
              ...(verb === 'repair' ? ['REINSTALL=ALL'] : []),
              `FREALLYTESTROOT="${box.root}\\"`,
              `INSTALLDIR="${join(box.root, 'Freally Wavelyne')}\\"`,
            ];
      for (let attempt = 0; ; attempt += 1) {
        const done = spawnSync(
          'msiexec.exe',
          [...args, '/qn', 'MSIFASTINSTALL=1', 'REBOOT=ReallySuppress', '/l*v', `"${log}"`],
          { windowsHide: true, windowsVerbatimArguments: true },
        );
        // ⚠ 1618: another installation holds Windows Installer's mutex.
        if (done.status === 1618 && attempt < 6) {
          pause(5000);
          continue;
        }
        const tail = existsSync(log) ? readFileSync(log, 'utf16le').slice(-4000) : '(no log)';
        expect([0, 3010], `msiexec ${verb} → ${String(done.status)}\n${tail}`).toContain(
          done.status,
        );
        return;
      }
    }

    it('⛔⛔ a stale record and stale notices, and no plugin there: the MSI writes the pin’s record and this build’s notices (369.2)', () => {
      // ▶ Wavelyne put Takelight 0.6.1 down, with a notice the next build no
      // longer carries…
      const box = machine();
      const older = installerFor(
        { 'Freally Takelight': '0.6.1' },
        { extraNotices: { 'Freally Takelight': { 'OLD-NOTICE.txt': 'only the older build\n' } } },
      );
      run(box, older.exe);
      // …and Takelight's own uninstaller took the plugin away, leaving
      // Wavelyne's record and notices behind.
      rmSync(landed(box, 'Freally Takelight.clap'));
      rmSync(join(box.root, 'VST3', 'Freally Takelight.vst3'), { recursive: true, force: true });
      expect(recorded(box.key, 'Freally Takelight', 'Version')).toBe('0.6.1');

      const next = installerFor({ 'Freally Takelight': '0.7.0' });
      const installed = perUserMsi(box, next);
      msiexec(installed, 'install');
      try {
        const pin = next.lock.plugins.find((each) => each.name === 'Freally Takelight');
        expectLanded(box, pin);
        // ⛔ The record says what the MSI just put down…
        expect(recorded(box.key, pin.name, 'Version')).toBe('0.7.0');
        expect(recorded(box.key, pin.name, 'Identity')).toBe(
          [`${pin.name}.clap`, `${pin.name}.vst3/Contents/x86_64-win/${pin.name}.vst3`]
            .map((path) =>
              msiIdentityOf(readFileSync(join(next.stage, pin.name, ...path.split('/')))),
            )
            .join('|'),
        );
        // …and so do its notices, every one, and nothing of the older build's.
        expect(readdirSync(noticesFolder(box, pin.name)).sort()).toEqual(
          Object.keys(pin.notices.files).sort(),
        );
        // ⚠ So the NSIS installer of the same build reads it as its own.
        expect(run(box, next.exe)['Freally Takelight']).toBe('keep-same');
        // ⚠ The other two were there: the MSI put neither down, nor recorded them.
        expect(recorded(box.key, 'Freally Flipcopy', 'InstalledBy')).toBe(
          'the bundled-plugins test',
        );
      } finally {
        msiexec(installed, 'uninstall');
      }
    });

    it('⛔⛔ a repair rewrites nothing that is there: not the plugin an NSIS update upgraded, nor its record, nor its notices (369.2 D-8)', () => {
      const box = machine();
      const base = installerFor({});
      const installed = perUserMsi(box, base);
      msiexec(installed, 'install');
      try {
        for (const pin of base.lock.plugins) {
          expectLanded(box, pin);
          expect(recorded(box.key, pin.name, 'Version'), pin.name).toBe(pin.version);
        }
        // ▶ The NSIS update upgrades the MSI's Takelight as Wavelyne's own (D-2)…
        const next = installerFor({ 'Freally Takelight': '0.7.0' });
        expect(run(box, next.exe)['Freally Takelight']).toBe('upgrade');
        const identity = recorded(box.key, 'Freally Takelight', 'Identity');
        // …and then the MSI is repaired, with Tauri's REINSTALLMODE=amus.
        msiexec(installed, 'repair');
        const pin = next.lock.plugins.find((each) => each.name === 'Freally Takelight');
        expectLanded(box, pin);
        expect(readdirSync(noticesFolder(box, pin.name))).toEqual(['THIRD-PARTY-NOTICES.md']);
        expect(recorded(box.key, pin.name, 'Version')).toBe('0.7.0');
        expect(recorded(box.key, pin.name, 'Identity')).toBe(identity);
        // ⚠ And the two it did put down and nobody changed, as they were.
        for (const each of base.lock.plugins.filter((p) => p.name !== 'Freally Takelight')) {
          expectLanded(box, each);
        }
      } finally {
        msiexec(installed, 'uninstall');
      }
    });
  },
);
