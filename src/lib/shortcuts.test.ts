/**
 * The shortcut matcher.
 *
 * Two things here are worth more than the rest put together, and neither would
 * ever be found on the machine this was written on:
 *
 * ⛔ **A digit is matched by `code`, not by `key`.** On a French AZERTY keyboard
 * the unshifted `1` key produces `&`, so `event.key === '1'` is false for the
 * keystroke a French user thinks of as "one" — `Ctrl+1` simply would not work
 * in France, and nothing here would say so.
 *
 * ⛔ **Modifiers are matched in both directions.** Checking only the modifiers
 * the chord asks for makes `Ctrl+1` fire on `Ctrl+Shift+1` too, quietly
 * stealing a chord that belongs to something else.
 */

import { describe, expect, it } from 'vitest';

import {
  IS_APPLE,
  SHORTCUTS,
  actionFor,
  chordFor,
  chordFromEvent,
  conflictFor,
  formatChord,
  matchesChord,
  mayShare,
  normaliseChord,
} from './shortcuts';
import { usePreferences } from '../state/preferences';

/** A keyboard event as the browser would deliver it. */
function keydown(init: Partial<KeyboardEventInit> & { code?: string }): KeyboardEvent {
  return new KeyboardEvent('keydown', { bubbles: true, ...init });
}

/** The primary modifier for whichever platform the tests are running on. */
const primary = (down: boolean) => (IS_APPLE ? { metaKey: down } : { ctrlKey: down });

describe('the registry', () => {
  it('binds a distinct chord to every action that answers in the same place', () => {
    // ⛔ Two actions on one chord is a conflict the user meets as "this key
    // does the wrong thing sometimes". `SHORTCUTS.find` returns the first, so
    // the second action would simply be unreachable.
    // ⚠ TASK-377: the window's actions among themselves — and a panel's own keys among
    // themselves and against the window's (`sharesChord`'s rule, below).
    const window = SHORTCUTS.filter((shortcut) => shortcut.scope === undefined).map((s) => s.chord);
    expect(new Set(window).size, `duplicate chords: ${window.join(', ')}`).toBe(window.length);
    const clashes = SHORTCUTS.flatMap((a, i) =>
      SHORTCUTS.slice(i + 1)
        .filter((b) => normaliseChord(a.chord) === normaliseChord(b.chord) && !mayShare(a, b))
        .map((b) => `${a.id} / ${b.id}`),
    );
    expect(clashes).toEqual([]);
  });

  it('names every action once', () => {
    const ids = SHORTCUTS.map((shortcut) => shortcut.id);
    expect(new Set(ids).size).toBe(ids.length);
  });

  it('refuses to answer for an action it does not have', () => {
    // @ts-expect-error — the whole point: an unregistered id is a type error
    // first and a loud failure second, never a silent `undefined` chord that
    // renders as "undefined" in a tooltip.
    expect(() => chordFor('panel.nonexistent')).toThrow();
  });

  it('writes chords for the platform the user is on', () => {
    expect(formatChord('Mod+1')).toBe(IS_APPLE ? '⌘1' : 'Ctrl+1');
    expect(formatChord('Mod+Shift+3')).toBe(IS_APPLE ? '⌘⇧3' : 'Ctrl+Shift+3');
  });
});

describe('matching a chord', () => {
  it('matches the digit by its physical key, not by the character it produces', () => {
    // ⛔ AZERTY. `key` is `&` and `code` is `Digit1` — the same physical key a
    // French user presses for "one".
    expect(matchesChord(keydown({ key: '&', code: 'Digit1', ...primary(true) }), 'Mod+1')).toBe(
      true,
    );
    // …and a `key` of '1' from somewhere that is not that physical key does not
    // match, which is the same rule seen from the other side.
    expect(matchesChord(keydown({ key: '1', code: 'Numpad1', ...primary(true) }), 'Mod+1')).toBe(
      false,
    );
  });

  it('needs the modifier', () => {
    expect(matchesChord(keydown({ key: '1', code: 'Digit1' }), 'Mod+1')).toBe(false);
    expect(matchesChord(keydown({ key: '1', code: 'Digit1', ...primary(true) }), 'Mod+1')).toBe(
      true,
    );
  });

  it('refuses extra modifiers the chord did not ask for', () => {
    // ⛔ Without this, `Mod+1` also fires on `Mod+Shift+1` and on `Mod+Alt+1`,
    // taking two more chords nobody meant to spend.
    expect(
      matchesChord(
        keydown({ key: '1', code: 'Digit1', shiftKey: true, ...primary(true) }),
        'Mod+1',
      ),
    ).toBe(false);
    expect(
      matchesChord(keydown({ key: '1', code: 'Digit1', altKey: true, ...primary(true) }), 'Mod+1'),
    ).toBe(false);
  });

  it('does not confuse the two primary modifiers on Apple keyboards', () => {
    // On macOS `Ctrl+1` and `⌘1` are different chords that mean different
    // things, and Wavelyne binds the second.
    const event = keydown({ key: '1', code: 'Digit1', ctrlKey: true, metaKey: true });
    expect(matchesChord(event, 'Mod+1')).toBe(false);
  });
});

describe('dispatching', () => {
  it('finds the action a chord belongs to', () => {
    // ⚠ **The numbering is POSITIONAL and it has moved twice.** `generators`
    // was removed with the feature (TASK-099), and the Pattern Rack was added
    // beside the File Explorer (OWNER-B3) — so the five panels are Explorer,
    // Patterns, Editor, Mixer, Room. ▶ This is the gate that says so out loud:
    // a producer's muscle memory for Mod+4 changed, and it changed on purpose
    // rather than because a list was appended to without anybody looking.
    const event = keydown({ key: '5', code: 'Digit5', ...primary(true) });
    expect(actionFor(event)).toBe('panel.room');
    const second = keydown({ key: '2', code: 'Digit2', ...primary(true) });
    expect(actionFor(second)).toBe('panel.patterns');
    const third = keydown({ key: '4', code: 'Digit4', ...primary(true) });
    expect(actionFor(third)).toBe('panel.mixer');
  });

  it('⛔ the panels appended since keep the numbers before them: the Stage 6, the Sheets 7, the Lessons 8', () => {
    // ⚠ Appended, never inserted (TASK-372, TASK-390, TASK-401): `Mod+1…5` are
    // still the five above, and each new panel took the next number.
    const panelChord = (digit: number) =>
      actionFor(keydown({ key: String(digit), code: `Digit${digit}`, ...primary(true) }));
    expect(panelChord(6)).toBe('panel.stage');
    expect(panelChord(7)).toBe('panel.sheets');
    expect(panelChord(8)).toBe('panel.lessons');
    expect(chordFor('panel.lessons')).toBe('Mod+8');
  });

  it('⛔ answers to a bare Home and a bare End, for the arrangement', () => {
    // ⛔ Owner's requirement at Phase Gate 4: a producer who zoomed in on
    // bar 40 needs a way back to bar 1. ⚠ And it is in THIS table — a local
    // listener on the arrangement would be a second place that knows a chord,
    // and Settings ▸ Shortcuts would then list ten of the twelve bindings it
    // actually controls.
    expect(actionFor(keydown({ key: 'Home', code: 'Home' }))).toBe('arrangement.home');
    expect(actionFor(keydown({ key: 'End', code: 'End' }))).toBe('arrangement.end');
  });

  it('⚠ leaves Home and End alone inside a text field', () => {
    // ⚠ `Home` in a track-name field moves the caret. A binding that stole it
    // would make renaming a track impossible to correct from the front.
    const field = document.createElement('input');
    document.body.append(field);
    const event = keydown({ key: 'Home', code: 'Home' });
    field.dispatchEvent(event);
    expect(actionFor(event)).toBeUndefined();
    field.remove();
  });

  it('claims nothing for an unbound chord', () => {
    // ⚠ `Mod+0`: the panels take `Mod+1…9` since the Final check window (Phase M6).
    expect(actionFor(keydown({ key: '0', code: 'Digit0', ...primary(true) }))).toBeUndefined();
  });

  it('stays out of the way while somebody is typing', () => {
    // ⛔ A shortcut that fires inside a text field eats what was being written.
    // Renaming a track to "Kick 1" must not hide the explorer.
    const field = document.createElement('input');
    document.body.append(field);
    const event = keydown({ key: '1', code: 'Digit1', ...primary(true) });
    field.dispatchEvent(event);
    expect(actionFor(event)).toBeUndefined();
    field.remove();
  });
});

describe('a chord whose key is a plus sign', () => {
  // ⛔ Reachable from Settings → Shortcuts: `Ctrl` and the `+` key is an
  // ordinary thing to bind, and `chordFromEvent` happily produces `Mod++`.
  // `conflictFor` saw no clash, `setChord` stored it, the list displayed it —
  // and it simply never fired, with nothing anywhere saying why.
  const event = (init: Partial<KeyboardEventInit> & { key: string }) =>
    new KeyboardEvent('keydown', { code: 'Equal', ctrlKey: true, ...init });

  it('is what chordFromEvent produces for it', () => {
    expect(chordFromEvent(event({ key: '+' }))).toBe('Mod++');
  });

  it('⛔ actually matches the keystroke it was bound to', () => {
    expect(matchesChord(event({ key: '+' }), 'Mod++')).toBe(true);
  });

  it('does not match some other key', () => {
    expect(matchesChord(event({ key: 'k' }), 'Mod++')).toBe(false);
  });

  it('still reads correctly in the shortcut list', () => {
    expect(formatChord('Mod++')).toContain('+');
  });
});

describe('⛔ Space, and the reason the table spells it as a word', () => {
  // ⛔⛔ **§ 9 gate 10's other half.** `removal.test.tsx` proves the browser row
  // lets the key go; this proves there is something for it to reach. Wavelyne had
  // NO `Space` binding at all before EXP-04 — the space bar did nothing
  // anywhere in the product — so a gate that only watched the row would have
  // been green over a transport that still could not hear it.

  it('the space bar matches the chord written `Space`', () => {
    // ⚠ **The two spellings a browser uses**, and both have to work: `key` is a
    // single space and `code` is `Space`.
    expect(matchesChord(keydown({ key: ' ', code: 'Space' }), 'Space')).toBe(true);
  });

  it('dispatches to the transport', () => {
    expect(actionFor(keydown({ key: ' ', code: 'Space' }))).toBe('transport.playPause');
  });

  it('⛔ a modified space is NOT play/pause', () => {
    // ⚠ `Ctrl+Space` is an input-method switcher on several platforms and a
    // chord somebody may yet bind. Matching it here would take it silently.
    expect(actionFor(keydown({ key: ' ', code: 'Space', ...primary(true) }))).toBeUndefined();
    expect(actionFor(keydown({ key: ' ', code: 'Space', shiftKey: true }))).toBeUndefined();
  });

  it('⛔ the chord reads as a WORD in the settings list, not as a blank', () => {
    // ⛔ **The reason `Space` is reconciled in `matchesChord` rather than
    // stored as `' '`.** A chord whose key is a literal space renders as
    // nothing in Settings ▸ Shortcuts — an empty row a producer cannot read,
    // cannot search for, and would rebind by accident. Same class of defect as
    // the `Mod++` chord that was storable, displayable and dead.
    expect(formatChord('Space')).toContain('Space');
    expect(formatChord('Space').trim()).not.toBe('');
  });

  it('is not a chord some other action already owns', () => {
    const owners = SHORTCUTS.filter((shortcut) => shortcut.chord === 'Space');
    expect(owners.map((shortcut) => shortcut.id)).toEqual(['transport.playPause']);
  });

  /**
   * ⛔⛔ **CRB8: BINDING THE SPACE BAR IN SETTINGS STOLE PLAY/PAUSE.**
   *
   * ▶ `chordFromEvent` captured the space bar as a literal `' '` and the table
   * spells it `Space`, so `conflictFor` compared two different strings, saw no
   * clash and let `setChord` store it — and `matchesChord` matched both, so
   * whichever action came first in the table took the key.
   */
  it('⛔ is captured in the spelling the table uses', () => {
    expect(chordFromEvent(keydown({ key: ' ', code: 'Space' }))).toBe('Space');
    expect(chordFromEvent(keydown({ key: ' ', code: 'Space', ...primary(true) }))).toBe(
      'Mod+Space',
    );
  });

  it('⛔ binding it to something else is refused as play/pause’s', () => {
    const captured = chordFromEvent(keydown({ key: ' ', code: 'Space' }));
    expect(captured).toBeDefined();
    expect(conflictFor(captured ?? '', 'panel.explorer')).toBe('transport.playPause');
  });

  it('⚠ a legacy `Mod+ ` binding conflicts with a captured `Mod+Space`', () => {
    usePreferences.setState({ shortcuts: { 'panel.explorer': 'Mod+ ' } });
    try {
      expect(conflictFor('Mod+Space', 'panel.mixer')).toBe('panel.explorer');
      // ⚠ And the two spellings match the same keystroke.
      const press = keydown({ key: ' ', code: 'Space', ...primary(true) });
      expect(matchesChord(press, 'Mod+ ')).toBe(matchesChord(press, 'Mod+Space'));
      expect(normaliseChord('Mod+ ')).toBe('Mod+Space');
    } finally {
      usePreferences.setState({ shortcuts: {} });
    }
  });
});

describe('⛔ the stage’s own keys, while it has the focus (TASK-377)', () => {
  /** A control focused inside the stage panel's scope. */
  function inStage(tag: 'button' | 'select' = 'button'): HTMLElement {
    const panel = document.createElement('div');
    panel.dataset.shortcutScope = 'stage';
    const control = document.createElement(tag);
    panel.append(control);
    document.body.append(panel);
    return control;
  }
  /** `init` pressed on `target`, as the window's listener receives it. */
  function pressedOn(target: EventTarget, init: Partial<KeyboardEventInit>): KeyboardEvent {
    const event = keydown(init);
    target.dispatchEvent(event);
    return event;
  }

  it('⛔ V steps the stage’s view in the stage, and is nobody’s outside it and the arrangement', () => {
    const control = inStage();
    expect(actionFor(pressedOn(control, { key: 'v', code: 'KeyV' }))).toBe('stage.viewNext');
    // ⛔ TASK-437S: the pointer's V answers with the focus in the arrangement (arrangekeys.test.tsx).
    expect(actionFor(pressedOn(document.body, { key: 'v', code: 'KeyV' }))).toBeUndefined();
    control.parentElement!.remove();
  });

  it('⛔ Shift+V is the view before in the stage, and the velocity lane everywhere else', () => {
    const control = inStage();
    const back = { key: 'V', code: 'KeyV', shiftKey: true };
    expect(actionFor(pressedOn(control, back))).toBe('stage.viewBack');
    expect(actionFor(pressedOn(document.body, back))).toBe('editor.velocityLane');
    control.parentElement!.remove();
  });

  it('⚠ leaves a select in the stage its own letters', () => {
    const select = inStage('select');
    expect(actionFor(pressedOn(select, { key: 'v', code: 'KeyV' }))).toBeUndefined();
    select.parentElement!.remove();
  });

  it('⛔ lets a stage key share an editing surface’s chord, never a window-wide one or another of the stage’s', () => {
    // ⚠ The arrangement's pointer and the roll's lane: no arrangement and no roll in the stage.
    expect(conflictFor('V', 'stage.viewNext')).toBeUndefined();
    expect(conflictFor('Shift+V', 'stage.viewBack')).toBeUndefined();
    // ⛔ The window's own answer everywhere, the stage too.
    expect(conflictFor('Space', 'stage.viewNext')).toBe('transport.playPause');
    expect(conflictFor('Mod+S', 'stage.viewBack')).toBe('project.save');
    expect(conflictFor('Mod+6', 'stage.viewNext')).toBe('panel.stage');
    // …and the stage's two never one key.
    expect(conflictFor('Shift+V', 'stage.viewNext')).toBe('stage.viewBack');
    // ⚠ The window's actions still clash among themselves on V.
    expect(conflictFor('V', 'arrangement.blade')).toBe('arrangement.pointer');
  });
});

/**
 * ⛔⛔ **A KEY THAT ANSWERS ONLY WHILE ITS PANEL SHOWS** — the stage's views from anywhere (owner,
 * 2026-10-31) and the reader's 1–9 (TASK-394), one field (`whileShown`) checked once beside `scope`
 * (M4's `/simplify`, 2026-11-02). While the panel is hidden, or in a window that does not draw it,
 * the key is nobody's: nothing claims it, so nothing prevents it.
 */
describe('⛔ the keys that answer while their panel shows', () => {
  const shown = (panels: readonly string[]) => (panel: string) => panels.includes(panel);

  it('names its panel on the entry, for the stage’s view keys and the reader’s nine', () => {
    const gated = SHORTCUTS.filter((shortcut) => shortcut.whileShown !== undefined);
    expect(gated.map((shortcut) => `${shortcut.id}:${shortcut.whileShown}`).sort()).toEqual(
      [
        'stage.viewNextShown:stage',
        'stage.viewBackShown:stage',
        ...Array.from({ length: 9 }, (_, at) => `sheets.open${at + 1}:sheets`),
      ].sort(),
    );
  });

  it('⛔ answers a digit only while the Sheets panel shows', () => {
    const one = keydown({ key: '1', code: 'Digit1' });
    expect(actionFor(one, shown(['sheets']))).toBe('sheets.open1');
    expect(actionFor(one, shown([])), '⛔ a hidden panel’s key answered').toBeUndefined();
  });

  it('⛔ answers Alt+V only while the stage shows', () => {
    const view = keydown({ key: 'v', code: 'KeyV', altKey: true });
    expect(actionFor(view, shown(['stage']))).toBe('stage.viewNextShown');
    expect(actionFor(view, shown(['sheets'])), '⛔ a hidden stage’s key answered').toBeUndefined();
  });
});
