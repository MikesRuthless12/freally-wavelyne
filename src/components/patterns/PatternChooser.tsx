/**
 * ⛔⛔ **THE PATTERN CHOOSER, SEARCHABLE** — OWNER-B3.
 *
 * ▶ Owner instruction, 2026-09-19: *"rework the pattern chooser into a
 * searchable one"*. A project holds up to `MAX_PATTERNS` — **512** — and the
 * `<select>` this replaces offered them as one flat list with no way to narrow
 * it. At two patterns that is fine; at fifty it is a scroll.
 *
 * # ⛔⛔ WHAT A `<select>` GAVE FREE, AND WHAT IT COSTS TO REPLACE IT
 *
 * ⚠ HANDOFF's warning, kept because it was right: *"three plain `<select>`s are
 * a deliberate shape and replacing them with a custom widget costs keyboard and
 * screen-reader behaviour that comes free today."* ▶ So this implements the
 * whole ARIA combobox contract rather than a styled text field beside a list:
 * `role="combobox"` on the input, `aria-expanded`, `aria-controls`,
 * `aria-autocomplete="list"` and `aria-activedescendant`; the popup is a
 * `listbox` of `option`s; `↓`/`↑`/`Home`/`End` move the active option, `Enter`
 * takes it, `Escape` abandons, and `Tab` leaves without eating the key.
 *
 * # ⛔ FOCUS STAYS IN THE INPUT — `aria-activedescendant`, NOT ROVING FOCUS
 *
 * ⚠ `explorer/Browser.tsx` walks its listbox by moving **real focus** between
 * rows, and that is correct **there**: it is a listbox a producer lands in.
 * ⛔ It would be wrong here. Moving focus onto an option takes it off the input,
 * which stops typing and closes the popup — so the search would end the instant
 * a producer pressed `↓`. The combobox pattern exists precisely for this case,
 * and `aria-activedescendant` is how a screen reader is told which option is
 * current while focus never moves. ▶ Two widgets, two correct patterns; this is
 * not a second answer to one question.
 *
 * # ⛔ AND IT IS DELIBERATELY NOT `useModalKeys`
 *
 * ⚠ That hook is the one-place contract for the six menus and every dialog, and
 * skipping it is normally this codebase's signature defect. ▶ It does two things
 * a combobox must not: it **traps `Tab`** inside the element, and it **moves
 * focus to the first focusable child on open**. A chooser a producer cannot
 * `Tab` out of is broken, and focus jumping to an option is the defect described
 * above. ⛔ What it owns that this needs — `Escape`, and dismissal by pressing
 * outside — is reimplemented here in nine lines rather than inherited wrongly.
 */

import { useEffect, useId, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { PatternRackPattern } from '../../bindings/PatternRackPattern';

interface PatternChooserProps {
  /** Every pattern in the project, in the model's order. */
  readonly patterns: readonly PatternRackPattern[];
  /** Which one is open, or `null` for none. */
  readonly open: string | null;
  /** Called with the id a producer chose. */
  readonly onOpen: (id: string) => void;
}

/**
 * ⛔ **Matching is `toLocaleLowerCase`, not `toLowerCase`.**
 *
 * ⚠ Pattern names are typed by the producer in whatever language they work in,
 * and the default name is `patterns.newName` in all eighteen. `toLowerCase` gets
 * Turkish dotted/dotless `I` wrong — searching *"pattern"* would not match a
 * pattern called *"PATTERN"* on a Turkish locale, which is a bug report nobody
 * can reproduce anywhere else.
 */
function matches(name: string, query: string): boolean {
  return name.toLocaleLowerCase().includes(query.toLocaleLowerCase());
}

export function PatternChooser({ patterns, open, onOpen }: PatternChooserProps) {
  const { t } = useTranslation();
  const listId = useId();
  const optionId = useId();

  // ⚠ **`null` means "not searching"**, which is not the same as an empty
  // query. Not-searching shows the open pattern's name and the whole list;
  // an empty query is something a producer typed their way to, and it should
  // still show everything rather than snapping back.
  const [typed, setTyped] = useState<string | null>(null);
  const [expanded, setExpanded] = useState(false);
  const [active, setActive] = useState(0);

  const box = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLUListElement>(null);

  const current = patterns.find((one) => one.id === open) ?? null;
  const shown = useMemo(
    () => (typed === null ? [...patterns] : patterns.filter((one) => matches(one.name, typed))),
    [patterns, typed],
  );

  // ⚠ The active row is clamped rather than reset: filtering from 9 matches to
  // 2 while sitting on the 7th must not leave `aria-activedescendant` naming an
  // option that is no longer rendered — a screen reader then announces nothing
  // at all, which reads as the widget having died.
  useEffect(() => {
    setActive((was) => (was >= shown.length ? Math.max(0, shown.length - 1) : was));
  }, [shown.length]);

  // ⛔ **The active option is scrolled into view** — CR9. Focus never moves (see
  // the header), so the browser has no reason to scroll the list itself: with
  // more patterns than the list is tall, the arrows walked the active row out of
  // sight while `aria-activedescendant` went on naming it. ⚠ `nearest`, so a row
  // already visible does not jump the list.
  useEffect(() => {
    if (!expanded) return;
    list.current
      ?.querySelector<HTMLElement>('[data-active="true"]')
      ?.scrollIntoView({ block: 'nearest' });
  }, [expanded, active, shown]);

  /**
   * ⛔ **Opens on the pattern that is open**, not on the first — CR9. ▶ With
   * the 40th of 50 open, the list used to start at the top, so `↓` walked from
   * *Pattern 1* and `Enter` took a pattern the producer was not looking at.
   */
  const reveal = (): void => {
    setExpanded(true);
    if (typed !== null) return;
    const at = patterns.findIndex((one) => one.id === open);
    setActive(Math.max(0, at));
  };

  /** Closes, and forgets the search so the field states the truth again. */
  const dismiss = (): void => {
    setExpanded(false);
    setTyped(null);
    setActive(0);
  };

  const choose = (id: string): void => {
    onOpen(id);
    dismiss();
    field.current?.focus();
  };

  // ⚠ Dismissing by pressing outside — the one thing a popover needs that a
  // modal does not, because a modal has a scrim to catch it. Same shape as
  // `menus/Menu.tsx`, which is where this rule already lives.
  useEffect(() => {
    if (!expanded) return undefined;
    const onPointerDown = (event: PointerEvent) => {
      if (!(event.target instanceof Node)) return;
      if (box.current?.contains(event.target) === true) return;
      dismiss();
    };
    document.addEventListener('pointerdown', onPointerDown);
    return () => document.removeEventListener('pointerdown', onPointerDown);
  }, [expanded]);

  const onKeyDown = (event: React.KeyboardEvent<HTMLInputElement>): void => {
    // ⛔ **`Tab` is not ours.** Closing is right; swallowing the key is not —
    // a producer tabbing on must land on the next control, not nowhere.
    if (event.key === 'Tab') {
      dismiss();
      return;
    }

    // ⛔ Everything below is a key the application's own dispatcher also binds
    // — `editor.delete` is on a bare key — so a chooser that let them through
    // would edit the project while somebody was typing a search.
    if (['ArrowDown', 'ArrowUp', 'Home', 'End', 'Enter', 'Escape'].includes(event.key)) {
      event.stopPropagation();
    }

    if (event.key === 'Escape') {
      event.preventDefault();
      dismiss();
      return;
    }

    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      if (!expanded) {
        reveal();
        return;
      }
      if (shown.length === 0) return;
      const step = event.key === 'ArrowDown' ? 1 : -1;
      setActive((was) => (was + step + shown.length) % shown.length);
      return;
    }

    if (event.key === 'Home' || event.key === 'End') {
      if (!expanded || shown.length === 0) return;
      event.preventDefault();
      setActive(event.key === 'Home' ? 0 : shown.length - 1);
      return;
    }

    if (event.key === 'Enter') {
      // ⚠ Only when there is something to take. Enter on no matches must do
      // nothing rather than close, or the field silently abandons a search.
      const pick = expanded ? shown[active] : undefined;
      if (pick === undefined) return;
      event.preventDefault();
      choose(pick.id);
    }
  };

  const activeId = shown[active] === undefined ? undefined : `${optionId}-${String(active)}`;

  return (
    <div className="wavelyne-combobox" ref={box} data-testid="pattern-chooser">
      <input
        ref={field}
        type="text"
        className="wavelyne-combobox-field"
        data-testid="pattern-open"
        role="combobox"
        aria-label={t('patterns.open')}
        aria-expanded={expanded}
        aria-controls={listId}
        aria-autocomplete="list"
        aria-activedescendant={expanded ? activeId : undefined}
        autoComplete="off"
        placeholder={t('patterns.search')}
        // ⚠ The open pattern's name whenever nobody is searching, so the field
        // answers *"which pattern am I looking at"* when it is not being used
        // to answer *"which do I want"*.
        value={typed ?? current?.name ?? ''}
        onChange={(event) => {
          setTyped(event.target.value);
          setExpanded(true);
          setActive(0);
        }}
        onFocus={reveal}
        // ⛔ **A press on the field opens it even when it already has focus** —
        // CR10. ▶ Taking a pattern closes the list and leaves focus here, so
        // the next press fired no `focus` and nothing opened; the only way back
        // was to click away and return.
        onClick={() => {
          if (!expanded) reveal();
        }}
        onKeyDown={onKeyDown}
      />

      {expanded && (
        <ul
          ref={list}
          className="wavelyne-combobox-list"
          id={listId}
          role="listbox"
          data-testid="pattern-list"
        >
          {shown.length === 0 ? (
            <li
              className="wavelyne-combobox-empty"
              role="presentation"
              data-testid="pattern-no-match"
            >
              {t('patterns.noMatch', { query: typed ?? '' })}
            </li>
          ) : (
            shown.map((one, at) => (
              <li key={one.id}>
                <button
                  type="button"
                  id={`${optionId}-${String(at)}`}
                  className="wavelyne-combobox-option"
                  role="option"
                  aria-selected={one.id === open}
                  data-active={at === active ? 'true' : undefined}
                  data-testid={`pattern-option-${one.id}`}
                  // ⛔ `tabIndex={-1}` — the option is a real button so a
                  // pointer can press it, but it must never take focus: see
                  // the header on why focus staying in the field is the whole
                  // design.
                  tabIndex={-1}
                  // ⚠ `onMouseDown` prevented, or pressing an option blurs the
                  // field and the outside-press handler closes the popup before
                  // the click ever lands.
                  onMouseDown={(event) => {
                    event.preventDefault();
                  }}
                  onClick={() => {
                    choose(one.id);
                  }}
                >
                  {one.name}
                </button>
              </li>
            ))
          )}
        </ul>
      )}
    </div>
  );
}
