/**
 * ⛔⛔ **THE TWO-AXIS INSTRUMENT FILTER — TASK-091B.**
 *
 * ▶ **Owner's requirement, 2026-08-26:** *"I need a feature to have tags for my
 * instruments in my file explorer, just like Ableton, where it has Brass,
 * Woodwind, etc., to filter them all, but I also need stuff like 'Melody',
 * 'Chords', etc. to filter them further, so that way someone can fine-tune
 * their generators, not just use an instrument."*
 *
 * ⛔ **Two axes, and the intersection is the feature.** *Plucked* alone is
 * eleven instruments; *Chords* alone is over a hundred; **Plucked + Chords** is
 * the handful a producer actually wants for a strummed harmony part. A single
 * flat tag list cannot express that, which is why there are two rows here and
 * not one.
 *
 * ⚠ **Drawn as pills, and that is NOT the thing § 3 ruled against.** The
 * categories are *destinations you navigate to*, so a row of pills repeating
 * that choice would be a second control for a decision already made. A filter
 * is the opposite: it narrows what is on screen and leaves you where you are —
 * § 0's own distinction, *"a location is not a filter"*.
 */

import { useTranslation } from 'react-i18next';

import type { Role } from '../../bindings/Role';
import type { Axes } from '../../bindings/Axes';

export function TagFilter({
  axes,
  families,
  roles,
  onToggleFamily,
  onToggleRole,
  onClear,
}: {
  /** What there is to draw. */
  axes: Axes;
  /** The families currently chosen. Empty means every family. */
  families: readonly string[];
  /** The roles currently chosen. Empty means every role. */
  roles: readonly Role[];
  onToggleFamily: (family: string) => void;
  onToggleRole: (role: Role) => void;
  onClear: () => void;
}) {
  const { t } = useTranslation();
  const active = families.length > 0 || roles.length > 0;

  // ⚠ Nothing to filter is nothing to draw. A category of effects has no
  // families and no roles, and two empty rows of pills above it would be a
  // control that can only ever do nothing.
  if (axes.families.length === 0 && axes.roles.length === 0) return null;

  return (
    <div className="wavelyne-tagfilter" data-testid="tag-filter">
      {/*
        ⛔ **Each axis is its own group with its own name**, because a screen
        reader meeting eleven pills followed by five more has no way to know it
        crossed a boundary — and the boundary is the whole point of the feature.
      */}
      {/* ⚠ **An axis with nothing on it is not drawn** — inside a family's
          folder (TASK-382) the family axis has nothing to narrow, and a label
          over no pills is a control that can only do nothing. */}
      {axes.families.length === 0 ? null : (
        <div
          className="wavelyne-tagfilter-axis"
          role="group"
          aria-label={t('tags.familyAxis')}
          data-testid="tag-filter-families"
        >
          <span className="wavelyne-tagfilter-label">{t('tags.familyAxis')}</span>
          {axes.families.map((family) => (
            <button
              key={family}
              type="button"
              className="wavelyne-browser-pill"
              data-testid={`tag-family-${family}`}
              // ⚠ `aria-pressed`, so what a sighted producer sees lit is the same
              // fact a screen reader is told — the rule the pitch-mod pills and
              // the preview's toggles already follow.
              aria-pressed={families.includes(family)}
              onClick={() => {
                onToggleFamily(family);
              }}
            >
              {/* ⛔ **The taxonomy's own word, untranslated.** A family is a name
                the crate owns; translating `Plucked` here would make the pill
                and the roster disagree in seventeen languages. */}
              {family}
            </button>
          ))}
        </div>
      )}

      <div
        className="wavelyne-tagfilter-axis"
        role="group"
        aria-label={t('tags.roleAxis')}
        data-testid="tag-filter-roles"
      >
        <span className="wavelyne-tagfilter-label">{t('tags.roleAxis')}</span>
        {axes.roles.map((row) => (
          <button
            key={row.role}
            type="button"
            className="wavelyne-browser-pill"
            data-testid={`tag-role-${row.role}`}
            aria-pressed={roles.includes(row.role)}
            onClick={() => {
              onToggleRole(row.role);
            }}
          >
            {/* ⚠ **A role IS translated**, unlike a family — it is a part of an
                arrangement, and a producer reads it in their own language. The
                key comes from Rust so the page never spells one itself. */}
            {t(row.labelKey)}
          </button>
        ))}
      </div>

      {/*
        ⛔ **One way out, and it only exists while there is something to clear.**
        ⚠ A producer who has pressed four pills across two axes should not have
        to remember and un-press all four — and a Clear that is always there,
        always enabled and usually a no-op is a control that teaches people to
        ignore it.
      */}
      {active ? (
        <button
          type="button"
          className="wavelyne-tagfilter-clear"
          data-testid="tag-filter-clear"
          onClick={onClear}
        >
          {t('tags.clear')}
        </button>
      ) : null}
    </div>
  );
}
