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
 * flat tag list cannot express that, which is why there are two fields here and
 * not one.
 *
 * ⛔ THE LAYOUT PASS (TASK-437I; the owner, 2026-11-04: *"a dropdown for the
 * different selections … not buttons for each one"*): each axis is the kit's
 * **multi-select dropdown** — several of many, ticked in its list, *All* on
 * top, the closed field summarising what is ticked beside its count — where it
 * was a row of pills. ⚠ The rule is the pills' own: OR within an axis, AND
 * between them, and nothing ticked is no narrowing at all. ⚠ Still a filter,
 * not a place: it narrows what is on screen and leaves you where you are —
 * § 0's own distinction, *"a location is not a filter"*.
 */

import { useTranslation } from 'react-i18next';

import type { Role } from '../../bindings/Role';
import type { Axes } from '../../bindings/Axes';
import { MultiDropdown } from '../kit/Dropdown';
import { IconButton } from '../kit/IconButton';

/**
 * ⚠ **Each value whose ticking changed**, so the store's one-at-a-time toggles
 * (`toggleTagFamily`, `toggleTagRole`) carry the dropdown's whole answer — *All*
 * ticks every one at once.
 */
function changed<T>(was: readonly T[], now: readonly T[]): T[] {
  return [
    ...was.filter((value) => !now.includes(value)),
    ...now.filter((value) => !was.includes(value)),
  ];
}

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
  // families and no roles, and two empty fields above it would be a control
  // that can only ever do nothing.
  if (axes.families.length === 0 && axes.roles.length === 0) return null;

  return (
    <div className="wavelyne-tagfilter" data-testid="tag-filter">
      {/*
        ⛔ **Each axis is its own field with its own name**, because the boundary
        between them is the whole point of the feature.
      */}
      {/* ⚠ **An axis with nothing on it is not drawn** — inside a family's
          folder (TASK-382) the family axis has nothing to narrow, and a field
          over no choices is a control that can only do nothing. */}
      {axes.families.length === 0 ? null : (
        <MultiDropdown
          label={t('tags.familyAxis')}
          emptyLabel={t('browser.pitchModAny')}
          testId="tag-filter-families"
          value={families}
          // ⛔ **The taxonomy's own word, untranslated.** A family is a name the
          // crate owns; translating `Plucked` here would make the field and the
          // roster disagree in seventeen languages.
          options={axes.families.map((family) => ({ value: family, label: family }))}
          onChange={(next) => {
            for (const family of changed(families, next)) onToggleFamily(family);
          }}
        />
      )}

      <MultiDropdown
        label={t('tags.roleAxis')}
        emptyLabel={t('browser.pitchModAny')}
        testId="tag-filter-roles"
        value={roles}
        // ⚠ **A role IS translated**, unlike a family — it is a part of an
        // arrangement, and a producer reads it in their own language. The key
        // comes from Rust so the page never spells one itself.
        options={axes.roles.map((row) => ({ value: row.role, label: t(row.labelKey) }))}
        onChange={(next) => {
          for (const role of changed(roles, next)) onToggleRole(role);
        }}
      />

      {/*
        ⛔ **One way out, and it only exists while there is something to clear.**
        ⚠ A producer who has ticked four across two axes should not have to
        remember and untick all four — and a Clear that is always there, always
        enabled and usually a no-op is a control that teaches people to ignore it.
        ⚠ An icon now (TASK-437I), its name its tooltip.
      */}
      {active ? (
        <IconButton
          glyph="cancel"
          size="sm"
          label={t('tags.clear')}
          testId="tag-filter-clear"
          onClick={onClear}
        />
      ) : null}
    </div>
  );
}
