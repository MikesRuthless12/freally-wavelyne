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
  formatChord,
  matchesChord,
} from './shortcuts';

/** A keyboard event as the browser would deliver it. */
function keydown(init: Partial<KeyboardEventInit> & { code?: string }): KeyboardEvent {
  return new KeyboardEvent('keydown', { bubbles: true, ...init });
}

/** The primary modifier for whichever platform the tests are running on. */
const primary = (down: boolean) => (IS_APPLE ? { metaKey: down } : { ctrlKey: down });

describe('the registry', () => {
  it('binds a distinct chord to every action', () => {
    // ⛔ Two actions on one chord is a conflict the user meets as "this key
    // does the wrong thing sometimes". `SHORTCUTS.find` returns the first, so
    // the second action would simply be unreachable.
    const chords = SHORTCUTS.map((shortcut) => shortcut.chord);
    expect(new Set(chords).size, `duplicate chords: ${chords.join(', ')}`).toBe(chords.length);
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
    // things, and Ronin binds the second.
    const event = keydown({ key: '1', code: 'Digit1', ctrlKey: true, metaKey: true });
    expect(matchesChord(event, 'Mod+1')).toBe(false);
  });
});

describe('dispatching', () => {
  it('finds the action a chord belongs to', () => {
    const event = keydown({ key: '4', code: 'Digit4', ...primary(true) });
    expect(actionFor(event)).toBe('panel.mixer');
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
    expect(actionFor(keydown({ key: '9', code: 'Digit9', ...primary(true) }))).toBeUndefined();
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
