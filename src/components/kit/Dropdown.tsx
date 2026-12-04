/**
 * ⛔⛔ **THE DROPDOWN AND THE MULTI-SELECT DROPDOWN** — TASK-437B (the owner,
 * 2026-11-04: *"a dropdown for the different selections for "Spotify",
 * "Phone", etc. not buttons for each one"*).
 *
 * Direction C's selector window (a recessed field, its value, a chevron behind
 * a rule) opening a list in a floating layer:
 *
 * - **one of many**: `role="listbox"`, the chosen option ticked;
 * - **several of many**: `aria-multiselectable`, a checkbox well per row, *All*
 *   on top (a bar when some are ticked), the closed box summarising what is
 *   ticked (*Spotify, CD + 2*) beside a count.
 *
 * ⚠ **The keyboard, all of it**: Enter, Space or ArrowDown opens (ArrowUp opens
 * at the end); the arrows, Home and End move; letters jump (type-ahead); Enter
 * or Space chooses; Escape closes and gives focus back to the field; Tab closes
 * from the field's place; a press outside closes; and the keys the list answers
 * never reach the page's shortcuts. ⚠ The list is portalled to `<body>` and placed from
 * the field (`layer.ts`), so no panel clips it.
 * ⛔ Disabled means disabled (TASK-430A): the field takes no press and the
 * list never opens; its tooltip says why.
 *
 * ▶ `controls/Selector.tsx` stays the native `<select>` for Settings' labelled
 * rows (the language picker above all); this is for a panel's own choices.
 */

import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
} from 'react';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';

import { anchorMoved, edge, nextEnabled, pageIsRtl, place } from './layer';
import { summary } from './summary';

/** One choice in a dropdown. */
export interface Choice<T extends string> {
  readonly value: T;
  readonly label: string;
  /** A second line beside it (a figure, a format) in the list only. */
  readonly detail?: string;
  readonly disabled?: boolean;
  /** For a language's own name, so a screen reader says it in that voice. */
  readonly lang?: string;
}

interface Common {
  /** Its name — the field's accessible name, shown above it unless `hideLabel`. */
  label: string;
  hideLabel?: boolean;
  disabled?: boolean;
  disabledReason?: string;
  testId?: string;
  /** The field's width (`150px`, `12em`); its content's by default. */
  width?: string;
  /** ⚠ What it chooses, said more fully than its name: its tooltip, and a reader's description. */
  description?: string;
  /** ⚠ The status bar's line for it, under the pointer (`status/hints.ts`). */
  hint?: string;
}

const TYPE_AHEAD_MS = 500;

/** The chevron behind the field's rule — and the performance meter's ▾ (TASK-638). */
export function Chevron() {
  return (
    <svg viewBox="0 0 12 12" aria-hidden="true" focusable="false">
      <polyline points="2.5,4.5 6,8 9.5,4.5" fill="none" stroke="currentColor" strokeWidth="1.75" />
    </svg>
  );
}

/** The tick on the chosen option, and inside a checkbox well. */
export function Tick() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true" focusable="false">
      <polyline
        points="3.5,8.5 6.5,11.5 12.5,4.5"
        fill="none"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

/**
 * ⛔ **The list's open, placement, keyboard and outside press** — shared by both
 * dropdowns (and nothing else needs to know how a floating list behaves).
 */
function useList(rows: readonly { label: string; disabled: boolean }[]) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);
  const [at, setAt] = useState<{ left: number; top: number; minWidth: number } | null>(null);
  const field = useRef<HTMLButtonElement | null>(null);
  const list = useRef<HTMLUListElement | null>(null);
  /** Where the field stood when the list was placed: a scroll that leaves it there moved nothing. */
  const stood = useRef<{ top: number; left: number } | null>(null);
  const typed = useRef({ text: '', at: 0 });
  const disabled = rows.map((row) => row.disabled);

  const close = useCallback((refocus: boolean) => {
    setOpen(false);
    setAt(null);
    if (refocus) field.current?.focus();
  }, []);

  // ⚠ Placed once drawn, so its real height decides above or below.
  useLayoutEffect(() => {
    if (!open || field.current === null || list.current === null) return;
    const anchor = field.current.getBoundingClientRect();
    stood.current = { top: anchor.top, left: anchor.left };
    const size = list.current.getBoundingClientRect();
    const spot = place(
      anchor,
      { width: Math.max(size.width, anchor.width), height: size.height },
      { width: window.innerWidth, height: window.innerHeight },
      { rtl: pageIsRtl() },
    );
    setAt({ left: spot.left, top: spot.top, minWidth: anchor.width });
  }, [open]);

  // ⛔⛔ 488.2: **focused once shown, never while hidden** — Chromium and WebKit refuse the focus
  // to a `visibility: hidden` element, so a list focused as it was placed kept none, and its keys
  // (the arrows, Enter, Escape) went to the field. ⚠ Still before the browser paints.
  const placed = at !== null;
  useLayoutEffect(() => {
    if (open && placed) list.current?.focus();
  }, [open, placed]);

  // ⛔ 488.2: **the active row in sight**, opened on a chosen row far down and as the keys move
  // it. A list taller than its window scrolls (sixteen bar counts, thirteen snaps), and
  // `aria-activedescendant` moves no scroll in any engine: the row about to be chosen went out of
  // view. ⚠ A row is the list's child at its own index (*All* is row 0 of a multi-select).
  useLayoutEffect(() => {
    if (open && placed && active >= 0) {
      list.current?.children[active]?.scrollIntoView?.({ block: 'nearest' });
    }
  }, [open, placed, active]);

  // ⚠ A press outside, the window resizing, or a scroll that moves the field closes it: placed
  // `fixed` from the field, the list would float where the field was. ⛔ VC-2 (488.2): only a
  // scroll of the page or of a pane that HOLDS the field — never the list's own, nor a pane beside
  // it (the sheet reader following playback, a room chat's new line), which moves nothing it is
  // placed from.
  useEffect(() => {
    if (!open) return;
    const outside = (event: PointerEvent) => {
      const target = event.target as Node | null;
      if (target !== null && (list.current?.contains(target) || field.current?.contains(target)))
        return;
      close(false);
    };
    const scroll = (event: Event) => {
      const { target } = event;
      const anchor = field.current;
      if (
        (target === window ||
          (target instanceof Node && anchor !== null && target.contains(anchor))) &&
        (anchor === null || anchorMoved(anchor, stood.current))
      )
        close(false);
    };
    const resize = () => {
      close(false);
    };
    document.addEventListener('pointerdown', outside, true);
    window.addEventListener('scroll', scroll, true);
    window.addEventListener('resize', resize);
    return () => {
      document.removeEventListener('pointerdown', outside, true);
      window.removeEventListener('scroll', scroll, true);
      window.removeEventListener('resize', resize);
    };
  }, [open, close]);

  const openAt = (row: number) => {
    setActive(row >= 0 && disabled[row] !== true ? row : edge(disabled, 1));
    setOpen(true);
  };

  /** Type-ahead: the next row whose label starts with what was typed. */
  const jump = (key: string) => {
    const now = Date.now();
    const text = now - typed.current.at < TYPE_AHEAD_MS ? typed.current.text + key : key;
    typed.current = { text, at: now };
    const wanted = text.toLocaleLowerCase();
    const start = text.length === 1 ? active + 1 : active;
    for (let i = 0; i < rows.length; i += 1) {
      const at = (start + i) % rows.length;
      const row = rows[at];
      if (row !== undefined && !row.disabled && row.label.toLocaleLowerCase().startsWith(wanted)) {
        setActive(at);
        return;
      }
    }
  };

  /**
   * The list's keys; `choose` takes the active row.
   *
   * ⛔ 488.2: **a key the list answers is the list's** — kept from the page as well as from the
   * browser, so Space choosing a row never also plays the transport (`useShortcuts` hands a
   * Space that no button owns to Play). ⛔ **Tab gives the focus back to the field first**, so
   * the browser's own Tab moves on from the field's place — never from the end of `<body>`,
   * where the portalled list sits, and never out of a modal's trap.
   */
  const onListKey = (event: ReactKeyboardEvent, choose: (row: number) => void) => {
    const own = (): void => {
      event.preventDefault();
      event.stopPropagation();
    };
    switch (event.key) {
      case 'ArrowDown':
        own();
        setActive((was) => nextEnabled(disabled, was, 1));
        return;
      case 'ArrowUp':
        own();
        setActive((was) => nextEnabled(disabled, was, -1));
        return;
      case 'Home':
        own();
        setActive(edge(disabled, 1));
        return;
      case 'End':
        own();
        setActive(edge(disabled, -1));
        return;
      case 'Enter':
      case ' ':
        own();
        if (active >= 0 && disabled[active] !== true) choose(active);
        return;
      case 'Escape':
        own();
        close(true);
        return;
      case 'Tab':
        close(true);
        return;
      default:
        if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
          own();
          jump(event.key);
        } else if (!event.ctrlKey && !event.metaKey) {
          // ⛔ 488.2: nor a key it does not answer — the list is portalled out of every editor, so
          // Delete would delete the arrangement's chosen clips and the arrows nudge them. Only a
          // Ctrl/⌘ chord (save, undo) goes on to the page.
          event.stopPropagation();
        }
    }
  };

  /** The field's keys: open, from the start or the end. */
  const onFieldKey = (event: ReactKeyboardEvent, selected: number) => {
    if (event.key === 'ArrowDown' || event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      openAt(selected);
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      openAt(edge(disabled, -1));
    }
  };

  // ⚠ Hidden until placed, so it never shows a frame at the corner.
  const style: CSSProperties =
    at === null
      ? { visibility: 'hidden', left: 0, top: 0 }
      : { left: at.left, top: at.top, minInlineSize: at.minWidth };

  return { open, active, setActive, style, field, list, openAt, close, onListKey, onFieldKey };
}

function Field({
  id,
  label,
  hideLabel,
  disabled,
  disabledReason,
  testId,
  width,
  description,
  hint,
  open,
  listId,
  fieldRef,
  value,
  after,
  onPress,
  onKeyDown,
  multi,
  chosen,
}: Common & {
  id: string;
  open: boolean;
  listId: string;
  fieldRef: React.RefObject<HTMLButtonElement | null>;
  value: ReactNode;
  after?: ReactNode;
  onPress: () => void;
  onKeyDown: (event: ReactKeyboardEvent) => void;
  multi: boolean;
  /** ⚠ The value held, as `data-value` — what a test or the app leg's sweep reads back. */
  chosen?: string;
}) {
  const tip =
    disabled === true && disabledReason !== undefined
      ? `${label} — ${disabledReason}`
      : description;
  return (
    <span className="wavelyne-kit-dropdown" data-hint={hint}>
      <span id={`${id}-label`} className="wavelyne-kit-eng" hidden={hideLabel === true}>
        {label}
      </span>
      <button
        ref={fieldRef}
        id={id}
        type="button"
        className="wavelyne-kit-selwin"
        style={width === undefined ? undefined : { inlineSize: width }}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        aria-labelledby={`${id}-label ${id}`}
        aria-description={description}
        data-multi={multi}
        data-value={chosen}
        data-tip={tip}
        data-testid={testId}
        disabled={disabled}
        onClick={() => {
          if (disabled !== true) onPress();
        }}
        onKeyDown={(event) => {
          if (disabled !== true) onKeyDown(event);
        }}
      >
        <span className="wavelyne-kit-selwin-value">{value}</span>
        {after}
        <span className="wavelyne-kit-selwin-chevron" aria-hidden="true">
          <Chevron />
        </span>
      </button>
    </span>
  );
}

/** ⛔ **One of many.** */
export function Dropdown<T extends string>({
  value,
  options,
  onChange,
  ...common
}: Common & {
  value: T;
  options: readonly Choice<T>[];
  onChange: (value: T) => void;
}) {
  const id = useId();
  const listId = `${id}-list`;
  const rows = options.map((option) => ({
    label: option.label,
    disabled: option.disabled === true,
  }));
  const list = useList(rows);
  const selected = options.findIndex((option) => option.value === value);
  const choose = (row: number) => {
    const option = options[row];
    if (option === undefined) return;
    list.close(true);
    if (option.value !== value) onChange(option.value);
  };

  return (
    <>
      <Field
        {...common}
        id={id}
        listId={listId}
        open={list.open}
        fieldRef={list.field}
        multi={false}
        chosen={value}
        value={options[selected]?.label ?? ''}
        onPress={() => {
          if (list.open) list.close(false);
          else list.openAt(selected);
        }}
        onKeyDown={(event) => {
          list.onFieldKey(event, selected);
        }}
      />
      {list.open &&
        createPortal(
          <ul
            ref={list.list}
            id={listId}
            role="listbox"
            tabIndex={-1}
            className="wavelyne-kit-list"
            aria-labelledby={`${id}-label`}
            aria-activedescendant={list.active >= 0 ? `${id}-o${String(list.active)}` : undefined}
            data-testid={common.testId === undefined ? undefined : `${common.testId}-list`}
            style={list.style}
            onKeyDown={(event) => {
              list.onListKey(event, choose);
            }}
          >
            {options.map((option, row) => (
              <li
                key={option.value}
                id={`${id}-o${String(row)}`}
                role="option"
                className="wavelyne-kit-option"
                data-value={option.value}
                aria-selected={row === selected}
                aria-disabled={option.disabled === true ? true : undefined}
                data-active={row === list.active}
                lang={option.lang}
                onPointerMove={() => {
                  if (option.disabled !== true) list.setActive(row);
                }}
                onClick={() => {
                  if (option.disabled !== true) choose(row);
                }}
              >
                <span className="wavelyne-kit-tick">
                  <Tick />
                </span>
                {option.label}
                {option.detail !== undefined && (
                  <span className="wavelyne-kit-option-detail">{option.detail}</span>
                )}
              </li>
            ))}
          </ul>,
          document.body,
        )}
    </>
  );
}

/** ⛔ **Several of many**, *All* on top. */
export function MultiDropdown<T extends string>({
  value,
  options,
  onChange,
  emptyLabel,
  ...common
}: Common & {
  value: readonly T[];
  options: readonly Choice<T>[];
  onChange: (value: T[]) => void;
  /** ⚠ What the closed box says with nothing ticked: *None* by default; a filter's is *Any*. */
  emptyLabel?: string;
}) {
  const { t } = useTranslation();
  const id = useId();
  const listId = `${id}-list`;
  const ticked = new Set(value);
  const enabled = options.filter((option) => option.disabled !== true);
  const all = enabled.length > 0 && enabled.every((option) => ticked.has(option.value));
  const some = !all && enabled.some((option) => ticked.has(option.value));
  // ⚠ Row 0 is *All*; the options follow it.
  const rows = [
    { label: t('kit.all'), disabled: enabled.length === 0 },
    ...options.map((option) => ({ label: option.label, disabled: option.disabled === true })),
  ];
  const list = useList(rows);
  const inOrder = (set: ReadonlySet<T>): T[] =>
    options.filter((option) => set.has(option.value)).map((option) => option.value);
  const toggle = (row: number) => {
    if (row === 0) {
      const next = new Set(ticked);
      for (const option of enabled) {
        if (all) next.delete(option.value);
        else next.add(option.value);
      }
      onChange(inOrder(next));
      return;
    }
    const option = options[row - 1];
    if (option === undefined || option.disabled === true) return;
    const next = new Set(ticked);
    if (next.has(option.value)) next.delete(option.value);
    else next.add(option.value);
    onChange(inOrder(next));
  };
  const names = options.filter((option) => ticked.has(option.value)).map((option) => option.label);

  return (
    <>
      <Field
        {...common}
        id={id}
        listId={listId}
        open={list.open}
        fieldRef={list.field}
        multi
        // ⚠ Every one of several ticked says so: *All*, as the list's top row does.
        value={
          all && enabled.length > 1
            ? t('kit.all')
            : summary(names, emptyLabel ?? t('kit.none'), (rest) => t('kit.more', { n: rest }))
        }
        after={
          <span className="wavelyne-kit-count" data-zero={names.length === 0} aria-hidden="true">
            {names.length}
          </span>
        }
        onPress={() => {
          if (list.open) list.close(false);
          else list.openAt(1);
        }}
        onKeyDown={(event) => {
          list.onFieldKey(event, 1);
        }}
      />
      {list.open &&
        createPortal(
          <ul
            ref={list.list}
            id={listId}
            role="listbox"
            aria-multiselectable="true"
            tabIndex={-1}
            className="wavelyne-kit-list"
            aria-labelledby={`${id}-label`}
            aria-activedescendant={list.active >= 0 ? `${id}-o${String(list.active)}` : undefined}
            data-testid={common.testId === undefined ? undefined : `${common.testId}-list`}
            style={list.style}
            onKeyDown={(event) => {
              list.onListKey(event, toggle);
            }}
          >
            <li
              id={`${id}-o0`}
              role="option"
              className="wavelyne-kit-option"
              aria-selected={all}
              aria-disabled={enabled.length === 0 ? true : undefined}
              data-active={list.active === 0}
              data-all="true"
              data-testid={common.testId === undefined ? undefined : `${common.testId}-all`}
              // ⛔ Disabled with nothing it could tick (488.2): no active look, no press.
              onPointerMove={() => {
                if (enabled.length > 0) list.setActive(0);
              }}
              onClick={() => {
                if (enabled.length > 0) toggle(0);
              }}
            >
              <span className="wavelyne-kit-box" data-mixed={some}>
                <Tick />
              </span>
              {t('kit.all')}
            </li>
            {options.map((option, index) => {
              const row = index + 1;
              return (
                <li
                  key={option.value}
                  id={`${id}-o${String(row)}`}
                  role="option"
                  className="wavelyne-kit-option"
                  data-value={option.value}
                  aria-selected={ticked.has(option.value)}
                  aria-disabled={option.disabled === true ? true : undefined}
                  data-active={row === list.active}
                  lang={option.lang}
                  onPointerMove={() => {
                    if (option.disabled !== true) list.setActive(row);
                  }}
                  onClick={() => {
                    toggle(row);
                  }}
                >
                  <span className="wavelyne-kit-box">
                    <Tick />
                  </span>
                  {option.label}
                  {option.detail !== undefined && (
                    <span className="wavelyne-kit-option-detail">{option.detail}</span>
                  )}
                </li>
              );
            })}
          </ul>,
          document.body,
        )}
    </>
  );
}
