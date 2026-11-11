/**
 * ⛔⛔ **THE DOCS SITE'S SHORTCUT TABLE CANNOT DRIFT FROM THE PRODUCT'S** —
 * owner, 2026-09-16: *"have you updated my keyboard shortcuts for my app and for
 * my docs site lately, if not is there anything that you might need to update
 * for them?"*
 *
 * ▶ **The answer was no, and the reason was structural.** `docs/documentation.html`
 * carries a hand-written table of chords beside `src/lib/shortcuts.ts`, which is
 * the product's actual binding table, and **nothing compared them**. Two places
 * naming one shape with no gate between them is this codebase's recorded failure
 * mode — the same one `src/test/arrangement.ts` and `ArrangementView` exist to
 * close from the other direction.
 *
 * ⚠ **A published page that promises a chord the product does not have is worse
 * than an undocumented one.** A producer tries it, nothing happens, and they
 * conclude the feature is missing rather than the page wrong.
 *
 * # ⛔ WHAT IT CHECKS, AND WHY IT IS NOT A LINE-FOR-LINE MATCH
 *
 * ⚠ The table groups deliberately — `Ctrl+1…5` is five bindings on one row,
 * `← →` is two, `↑ ↓` is four with and without `Shift`. Insisting on one row per
 * binding would make the page worse to read. ▶ So the rule is: **every binding's
 * chord must be REACHABLE from the page**, either as its own row or through a
 * group that is named here with its reason.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { SHORTCUTS } from './shortcuts';

const page = readFileSync(join(__dirname, '..', '..', 'docs', 'documentation.html'), 'utf8');

/** The `<tbody>` of the Shortcuts section, and nothing else on the page. */
function shortcutTable(): string {
  const section = page.slice(page.indexOf('id="shortcuts"'));
  const from = section.indexOf('<tbody>');
  const to = section.indexOf('</tbody>');
  expect(from, 'the Shortcuts section has no table').toBeGreaterThanOrEqual(0);
  return section.slice(from, to);
}

/**
 * ⛔ **Bindings the page covers through a GROUPED row**, each with the row that
 * covers it.
 *
 * ⚠ **An allowlist with a reason per entry, not a mute button.** Adding a
 * binding here is a decision somebody makes on purpose; forgetting to document
 * one is not.
 */
const GROUPED: Readonly<Record<string, string>> = {
  // ⚠ `Ctrl`+`3`…`5` — one row for the three regions that show and hide.
  //
  // ⛔ **`panel.patterns` was MISSING from the page entirely** until this gate
  // was written: the Pattern Rack took `Ctrl`+`2` when it arrived, pushing the
  // Editor, the Mixer and the Room each one along, and the docs table still
  // said `1`…`4`. ▶ Three chords the page named were the wrong panels and a
  // fourth was not named at all — exactly the drift this file exists for, found
  // the first time it ran.
  //
  // ⛔⛔ **AND THEN `Ctrl`+`2` STOPPED BEING A PANEL TOGGLE AT ALL.** The rack
  // moved into the centre on 2026-09-16, so that chord now SWITCHES THE VIEW
  // rather than showing or hiding a region — see `toggleCentreView`. ⚠ A
  // single `1`…`5` row could only describe it as *"show or hide a panel"*,
  // which was a sentence about something the product had stopped doing. So the
  // two chords whose answer is not *"show or hide"* get their own rows, and
  // only the three that still are stay grouped.
  'panel.editor': 'Ctrl</kbd>+<kbd>3</kbd>…<kbd>5',
  'panel.mixer': 'Ctrl</kbd>+<kbd>3</kbd>…<kbd>5',
  'panel.room': 'Ctrl</kbd>+<kbd>3</kbd>…<kbd>5',
  // ⚠ `C` / `V` — the blade and the pointer share a row, because choosing
  // between them is one decision. ⛔ The blade moved from `B` to `C`, FL Studio's
  // slice key (TASK-437S); `B` is the paint tool's.
  'arrangement.blade': 'C</kbd> / <kbd>V',
  'arrangement.pointer': 'C</kbd> / <kbd>V',
  // ⚠ The marker jumps share a row: the page writes the arrows, the table `ArrowLeft`.
  'arrangement.markerPrevious': 'Alt</kbd>+<kbd>←</kbd> / <kbd>Alt</kbd>+<kbd>→',
  'arrangement.markerNext': 'Alt</kbd>+<kbd>←</kbd> / <kbd>Alt</kbd>+<kbd>→',
  // ⚠ `Home` / `End` share a row for the same reason.
  'arrangement.home': 'Home</kbd> / <kbd>End',
  'arrangement.end': 'Home</kbd> / <kbd>End',
  // ⚠ The arrows: one row for sideways, one for vertical — and the vertical row
  // says what `Shift` adds rather than repeating itself.
  'editor.nudgeLeft': '←</kbd> <kbd>→',
  'editor.nudgeRight': '←</kbd> <kbd>→',
  'editor.moveUp': '↑</kbd> <kbd>↓',
  'editor.moveDown': '↑</kbd> <kbd>↓',
  'editor.octaveUp': '↑</kbd> <kbd>↓',
  'editor.octaveDown': '↑</kbd> <kbd>↓',
};

/**
 * A chord as the page writes it.
 *
 * ⚠ The page spells `Mod` as `Ctrl` and says so above the table — *"On macOS
 * read Ctrl as Cmd"* — so the comparison has to do the same.
 */
function asPageWritesIt(chord: string): string {
  return (
    chord
      .replace('Mod', 'Ctrl')
      // ⚠ **The page writes `Esc`**, which is what the key says on a keyboard
      // and what every other application's documentation calls it. The binding
      // table stores `Escape` because that is `KeyboardEvent.key`.
      .replace('Escape', 'Esc')
      .split('+')
      .join('</kbd>+<kbd>')
  );
}

/** A chord with the page's markup taken off, so two sides can be compared. */
function bare(chord: string): string {
  return chord.replace(/<\/?kbd>/g, '').trim();
}

describe('the docs site and the product agree about the shortcuts', () => {
  it('⛔ finds a table to check at all', () => {
    // Without this, every assertion below passes over an empty string — the
    // failure HANDOFF trap 15 records: a gate that selects nothing must never
    // look like a pass.
    const body = shortcutTable();
    expect(body.length).toBeGreaterThan(500);
    expect(body).toContain('<kbd>');
  });

  it('⛔⛔ documents every chord the product binds', () => {
    const body = shortcutTable();
    const missing: string[] = [];
    for (const shortcut of SHORTCUTS) {
      const grouped = GROUPED[shortcut.id];
      const wanted = grouped ?? asPageWritesIt(shortcut.chord);
      if (!body.includes(wanted)) missing.push(`${shortcut.id} (${shortcut.chord})`);
    }
    expect(
      missing,
      `the docs site does not mention these bindings:\n  ${missing.join('\n  ')}\n` +
        'Add a row to the Shortcuts table in docs/documentation.html, or group it in GROUPED with a reason.',
    ).toEqual([]);
  });

  it('⛔ promises no chord the product does not bind', () => {
    // ▶ The direction that hurts a producer most: they read the page, press the
    // key, nothing happens, and they conclude the feature is missing. ⚠ The
    // ellipsis row is the one exception and it is checked by name rather than
    // skipped silently.
    const body = shortcutTable();
    // ⚠ **Both sides stripped to bare text** before they are compared. The
    // first draft compared marked-up chords against stripped ones and reported
    // the two arrow rows as orphans — a gate failing on its own formatting
    // rather than on the product.
    const bound = new Set(
      [...SHORTCUTS.map((each) => asPageWritesIt(each.chord)), ...Object.values(GROUPED)].map(bare),
    );
    const promised = [...body.matchAll(/<td>((?:<kbd>[^<]*<\/kbd>[^<]*)+)<\/td>/g)].map((m) =>
      bare(m[1] ?? ''),
    );
    const orphans = promised.filter((chord) => {
      // ⚠ `Ctrl+1…5` cannot match a single binding by construction — it stands
      // for five, and `GROUPED` is where that is written down.
      if (chord.includes('…')) return false;
      return ![...bound].some((known) => known.includes(chord) || chord.includes(known));
    });
    expect(orphans, `the docs site promises chords nothing binds: ${orphans.join(', ')}`).toEqual(
      [],
    );
  });

  it('⛔ tells a reader how Mod is written', () => {
    // ⚠ The whole comparison above rests on the page saying `Ctrl` and meaning
    // `Mod`. If that sentence ever goes, every macOS reader is being told the
    // wrong key and this gate stops meaning anything.
    const section = page.slice(page.indexOf('id="shortcuts"'));
    expect(section.slice(0, section.indexOf('<table'))).toContain('Cmd');
  });
});
