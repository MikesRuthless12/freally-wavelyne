/**
 * ⛔⛔ **THE ICON BUTTON AND THE ICON TOGGLE** — TASK-437B (the owner, 2026-11-04:
 * *"a small icon for "Quantize", "Humanize", etc. not a bunch of long buttons"*).
 *
 * A real `<button>` drawn as direction C's flush cap: its glyph from the one
 * family (`glyphs/geometry.ts`, § F-34), its accessible name the label, and the
 * same label as its tooltip with the shortcut beside it (`Tooltip.tsx`).
 *
 * - **The toggle** wears `aria-pressed` and an LED pip — a hollow ring off, a lit
 *   dot on — so its state is shape as well as colour. Its looks are the fleet's
 *   four (gray, white under the pointer, green on), in `kit.css`, held by
 *   `toggles.test.ts`.
 * - ⛔ **Disabled means disabled** (TASK-430A): the `disabled` attribute, no
 *   hover and no press look, and nothing reaches `onClick` — the app's capture
 *   guard (`state/disabled.ts`) and this component both refuse it. The tooltip
 *   still shows, and says why when a reason is given.
 */

import { useId, type ButtonHTMLAttributes, type MouseEvent, type ReactNode } from 'react';

import { Glyph } from '../glyphs/Glyph';
import type { GlyphName } from '../glyphs/geometry';
import { tipOf } from './layer';

/** ⚠ Each optional prop takes `undefined` too, so a caller passes what it holds as it is. */
type Base = Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'children' | 'aria-label' | 'title'> & {
  /** Its name, said and shown. */
  label: string;
  /** Its shortcut, shown beside the name in the tooltip (*Q*, *Ctrl+D*). */
  shortcut?: string | undefined;
  /** A glyph of the family, or a drawn icon of the same family. */
  glyph?: GlyphName | undefined;
  icon?: ReactNode;
  /** What it does, at more length — its accessible description (and its tooltip's second line). */
  description?: string | undefined;
  /** Why it is disabled — said in its tooltip while it is. */
  disabledReason?: string | undefined;
  /** `sm` in the densest toolbars (28 px); never under the 24 px target. */
  size?: 'md' | 'sm';
  testId?: string | undefined;
};

/** A cap's face: the drawn icon, or the family's glyph at the cap's size (`IconMenu`'s too). */
export function Face({
  glyph,
  icon,
  size,
}: {
  glyph?: GlyphName | undefined;
  icon?: ReactNode;
  size: 'md' | 'sm';
}) {
  if (icon !== undefined) return <>{icon}</>;
  if (glyph !== undefined) return <Glyph name={glyph} size={size === 'sm' ? 16 : 18} />;
  return null;
}

/** ⚠ The one cap both draw: the toggle adds `aria-pressed` and its pip. */
function Cap({
  label,
  shortcut,
  glyph,
  icon,
  description,
  disabledReason,
  size = 'md',
  testId,
  pressed,
  onPress,
  ...rest
}: Omit<Base, 'onClick'> & {
  pressed?: boolean;
  onPress: (event: MouseEvent<HTMLButtonElement>) => void;
}) {
  const describedBy = useId();
  return (
    <button
      type="button"
      {...rest}
      className="wavelyne-kit-cap"
      aria-label={label}
      aria-describedby={description === undefined ? undefined : describedBy}
      aria-pressed={pressed}
      data-tip={tipOf(label, rest.disabled, disabledReason)}
      data-tip-key={shortcut}
      data-size={size}
      data-testid={testId}
      onClick={(event) => {
        if (rest.disabled === true) return;
        onPress(event);
      }}
    >
      <Face glyph={glyph} icon={icon} size={size} />
      {description !== undefined && (
        <span id={describedBy} className="wavelyne-visually-hidden">
          {description}
        </span>
      )}
      {pressed !== undefined && <span className="wavelyne-kit-pip" aria-hidden="true" />}
    </button>
  );
}

/**
 * ⚠ `pressed`: a momentary cap held down (Wavelyne Echo Reverb's hold-to-freeze) wears the
 * toggle's on state while the hand is on it — `aria-pressed` and its pip — so it takes the
 * toggles' gray, white and green (TASK-678) rather than a look of its own.
 */
export function IconButton({ onClick, ...rest }: Base & { pressed?: boolean }) {
  return (
    <Cap
      {...rest}
      onPress={(event) => {
        onClick?.(event);
      }}
    />
  );
}

export function IconToggle({
  on,
  onChange,
  ...rest
}: Omit<Base, 'onClick' | 'onChange'> & {
  on: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <Cap
      {...rest}
      pressed={on}
      onPress={() => {
        onChange(!on);
      }}
    />
  );
}
