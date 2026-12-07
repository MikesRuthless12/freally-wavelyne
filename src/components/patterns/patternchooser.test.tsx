/**
 * ⛔⛔ **THE SEARCHABLE PATTERN CHOOSER** — OWNER-B3, 2026-09-19.
 *
 * ▶ The `<select>` this replaces had **no test at all** — nothing in
 * `patternrack.test.tsx` ever named `pattern-open`, which is why replacing the
 * element outright left all 25 of its cases green. ⚠ That is the reassuring
 * kind of green and the useless kind: the control a producer picks patterns
 * with was unguarded in both directions.
 *
 * # ⛔ WHAT THESE CASES ARE ACTUALLY FOR
 *
 * A native `<select>` is keyboard- and screen-reader-correct for free. A custom
 * combobox is correct only if somebody wrote it down, so every case below is a
 * thing the `<select>` did that would otherwise be silently lost:
 *
 * - the field states which pattern is open when nobody is searching;
 * - the keyboard can reach every option and take one;
 * - the current option is *announced* — `aria-activedescendant`, because focus
 *   deliberately never moves;
 * - `Escape` abandons a search without changing the selection;
 * - `Tab` still leaves.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { PatternRackPattern } from '../../bindings/PatternRackPattern';

/** ⚠ A pattern's length, grid and swing (TASK-387B) — one bar of sixteenths. */
const SHAPE = {
  bars: 1,
  grid: 16,
  lengthTicks: 3840,
  stepTicks: 240,
  steps: 16,
  swing: 0,
  maxSteps: 256,
  barSteps: 16,
} as const;

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (key: string, opts?: { readonly query?: string }) =>
      key === 'patterns.noMatch' ? `no match: ${String(opts?.query)}` : key,
  }),
}));

const { PatternChooser } = await import('./PatternChooser');

function pattern(id: string, name: string): PatternRackPattern {
  return { id, name, rows: [], ...SHAPE };
}

/** Verse, Chorus, Bridge — two share a letter so filtering has work to do. */
const PATTERNS = [
  pattern('p-verse', 'Verse'),
  pattern('p-chorus', 'Chorus'),
  pattern('p-bridge', 'Bridge'),
];

function draw(open: string | null = 'p-verse') {
  const onOpen = vi.fn();
  render(<PatternChooser patterns={PATTERNS} open={open} onOpen={onOpen} />);
  return { onOpen, field: screen.getByTestId('pattern-open') };
}

/**
 * ⚠ jsdom has no `scrollIntoView`. A spy stands in for it, so a case can ask
 * WHICH element was scrolled — the method's `this` — rather than only whether
 * something was.
 */
const scrollIntoView = vi.fn();

beforeEach(() => {
  scrollIntoView.mockClear();
  Object.defineProperty(Element.prototype, 'scrollIntoView', {
    configurable: true,
    writable: true,
    value: scrollIntoView,
  });
});

afterEach(() => {
  Reflect.deleteProperty(Element.prototype, 'scrollIntoView');
});

/** The text of the option `aria-activedescendant` names. */
function activeText(field: HTMLElement): string | null | undefined {
  return document.getElementById(String(field.getAttribute('aria-activedescendant')))?.textContent;
}

describe('⛔ the chooser opens where the producer is, and keeps the active row in view', () => {
  /**
   * ▶ CR9: the list opened on the FIRST pattern whatever was open, so with the
   * 40th of 50 open, `↓` walked from the top and `Enter` took the wrong one.
   */
  it('⛔ opens on the pattern that is open, not on the first', () => {
    const { field } = draw('p-bridge');
    fireEvent.focus(field);
    expect(activeText(field)).toBe('Bridge');
  });

  /**
   * ▶ CR9: with more options than the list's height, the arrows walked the
   * active row out of sight — `aria-activedescendant` still named it, but a
   * sighted producer watched nothing move.
   */
  it('⛔ scrolls the active option into view as the arrows move', () => {
    const { field } = draw();
    fireEvent.focus(field);
    scrollIntoView.mockClear();

    fireEvent.keyDown(field, { key: 'ArrowDown' });

    expect(scrollIntoView, 'nothing was scrolled').toHaveBeenCalled();
    const scrolled = scrollIntoView.mock.contexts.at(-1) as Element | undefined;
    expect(scrolled?.textContent, 'the wrong option was scrolled').toBe('Chorus');
    expect(scrollIntoView).toHaveBeenLastCalledWith({ block: 'nearest' });
  });

  /**
   * ▶ CR10: after taking a pattern the field keeps focus and the list closes —
   * so pressing the field again fired no `focus` and nothing opened. The only way
   * back into the list was to click away and back.
   */
  it('⛔ pressing the focused field again reopens the list', () => {
    const { field, onOpen } = draw();
    // ⚠ REAL focus, not `fireEvent.focus`: taking an option calls `focus()` on
    // the field, and that must find it already focused — as it is in a browser,
    // where the option's `mousedown` is prevented — or it fires a second `focus`
    // that reopens the list and hides the defect.
    act(() => {
      field.focus();
    });
    fireEvent.click(screen.getByTestId('pattern-option-p-chorus'));
    expect(onOpen).toHaveBeenCalledWith('p-chorus');
    expect(field).toHaveAttribute('aria-expanded', 'false');

    fireEvent.click(field);
    expect(field, 'a press on the field did not reopen it').toHaveAttribute(
      'aria-expanded',
      'true',
    );
  });
});

describe('⛔ the searchable pattern chooser', () => {
  it('states which pattern is open, rather than sitting empty', () => {
    const { field } = draw();
    expect(field).toHaveValue('Verse');
  });

  it('⛔ carries the ARIA combobox contract, which a <select> gave free', () => {
    const { field } = draw();
    expect(field).toHaveAttribute('role', 'combobox');
    expect(field).toHaveAttribute('aria-autocomplete', 'list');
    expect(field).toHaveAttribute('aria-expanded', 'false');
    // ⚠ The popup it controls must be NAMED, not merely adjacent — that is the
    // whole of how a screen reader connects the two.
    expect(field.getAttribute('aria-controls')).toBeTruthy();
  });

  it('offers every pattern when it opens', () => {
    const { field } = draw();
    fireEvent.focus(field);
    expect(field).toHaveAttribute('aria-expanded', 'true');
    expect(screen.getAllByRole('option')).toHaveLength(3);
  });

  /** ⛔⛔ The whole point of the rework. */
  it('⛔⛔ narrows the list to what was typed', () => {
    const { field } = draw();
    fireEvent.focus(field);
    fireEvent.change(field, { target: { value: 'r' } });

    // Verse, Chorus and Bridge all contain an "r"...
    expect(screen.getAllByRole('option')).toHaveLength(3);

    fireEvent.change(field, { target: { value: 'ch' } });
    const left = screen.getAllByRole('option').map((one) => one.textContent);
    expect(left).toEqual(['Chorus']);
  });

  it('⚠ matches without regard to case', () => {
    const { field } = draw();
    fireEvent.focus(field);
    fireEvent.change(field, { target: { value: 'VERSE' } });
    expect(screen.getAllByRole('option').map((o) => o.textContent)).toEqual(['Verse']);
  });

  it('⛔ takes the active option on Enter, and reports it', () => {
    const { field, onOpen } = draw();
    fireEvent.focus(field);
    fireEvent.change(field, { target: { value: 'bri' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    expect(onOpen).toHaveBeenCalledWith('p-bridge');
  });

  /**
   * ⛔⛔ **The keyboard walk is only real if it is ANNOUNCED.**
   *
   * ▶ Focus never moves — see the component header — so there is nothing a
   * screen reader could infer from focus. `aria-activedescendant` is the only
   * thing telling it which option is current, and a version of this widget that
   * merely highlighted a row would look perfect and say nothing.
   */
  it('⛔⛔ names the active option in aria-activedescendant as the arrows move', () => {
    const { field } = draw();
    fireEvent.focus(field);

    const first = field.getAttribute('aria-activedescendant');
    expect(first).toBeTruthy();
    // ⚠ And it must name a node that is actually on the page.
    expect(document.getElementById(String(first))).not.toBeNull();

    fireEvent.keyDown(field, { key: 'ArrowDown' });
    const second = field.getAttribute('aria-activedescendant');
    expect(second).not.toBe(first);
    expect(document.getElementById(String(second))?.textContent).toBe('Chorus');
  });

  it('⚠ wraps at the ends rather than stopping dead', () => {
    const { field } = draw();
    fireEvent.focus(field);
    fireEvent.keyDown(field, { key: 'ArrowUp' });
    const id = field.getAttribute('aria-activedescendant');
    expect(document.getElementById(String(id))?.textContent).toBe('Bridge');
  });

  it('⚠ Home and End reach both ends', () => {
    const { field } = draw();
    fireEvent.focus(field);
    fireEvent.keyDown(field, { key: 'End' });
    expect(
      document.getElementById(String(field.getAttribute('aria-activedescendant')))?.textContent,
    ).toBe('Bridge');
    fireEvent.keyDown(field, { key: 'Home' });
    expect(
      document.getElementById(String(field.getAttribute('aria-activedescendant')))?.textContent,
    ).toBe('Verse');
  });

  /**
   * ⛔ **Abandoning a search must not leave the field lying.** ▶ Closing with
   * "Chor" still in the box would state that *Chor* is the open pattern, which
   * is not a pattern at all.
   */
  it('⛔ Escape abandons the search and restates the open pattern', () => {
    const { field, onOpen } = draw();
    fireEvent.focus(field);
    fireEvent.change(field, { target: { value: 'chor' } });
    fireEvent.keyDown(field, { key: 'Escape' });

    expect(field).toHaveAttribute('aria-expanded', 'false');
    expect(field).toHaveValue('Verse');
    expect(onOpen).not.toHaveBeenCalled();
  });

  it('⚠ says so when nothing matches, and Enter then does nothing', () => {
    const { field, onOpen } = draw();
    fireEvent.focus(field);
    fireEvent.change(field, { target: { value: 'zzz' } });

    expect(screen.getByTestId('pattern-no-match')).toHaveTextContent('no match: zzz');
    expect(screen.queryAllByRole('option')).toHaveLength(0);

    fireEvent.keyDown(field, { key: 'Enter' });
    expect(onOpen).not.toHaveBeenCalled();
    // ⚠ And it stays open, because the producer's search is still on screen.
    expect(field).toHaveAttribute('aria-expanded', 'true');
  });

  it('takes a pattern when one is pressed', () => {
    const { field, onOpen } = draw();
    fireEvent.focus(field);
    fireEvent.click(screen.getByTestId('pattern-option-p-chorus'));
    expect(onOpen).toHaveBeenCalledWith('p-chorus');
  });

  /**
   * ⛔ **`Tab` must LEAVE.** ▶ `useModalKeys` traps it, which is right for the
   * six menus and wrong here; this is the case that would go red if somebody
   * "tidied" this widget onto that hook.
   */
  it('⛔ Tab closes the popup without swallowing the key', () => {
    const { field } = draw();
    fireEvent.focus(field);
    expect(field).toHaveAttribute('aria-expanded', 'true');

    const tab = fireEvent.keyDown(field, { key: 'Tab' });
    // `fireEvent` answers false when a handler called preventDefault.
    expect(tab, 'Tab was consumed — focus would have nowhere to go').toBe(true);
    expect(field).toHaveAttribute('aria-expanded', 'false');
  });

  it('⚠ marks which option is the open one, not merely the active one', () => {
    const { field } = draw('p-bridge');
    fireEvent.focus(field);
    const selected = screen
      .getAllByRole('option')
      .filter((o) => o.getAttribute('aria-selected') === 'true');
    expect(selected.map((o) => o.textContent)).toEqual(['Bridge']);
  });

  it('⚠ draws nothing rather than crashing when there are no patterns', () => {
    const onOpen = vi.fn();
    render(<PatternChooser patterns={[]} open={null} onOpen={onOpen} />);
    const field = screen.getByTestId('pattern-open');
    expect(field).toHaveValue('');
    fireEvent.focus(field);
    fireEvent.keyDown(field, { key: 'Enter' });
    expect(onOpen).not.toHaveBeenCalled();
  });
});
