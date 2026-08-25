/**
 * The theme toggle.
 *
 * ⛔ No colour-only meaning: the button carries an icon **and** the name of the
 * theme it is currently on, and `aria-label` says what pressing it does rather
 * than what it looks like.
 */

import { Monitor, Moon, Sun } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { cycleTheme, useThemeChoice, type ThemeChoice } from '../state/theme';

const ICONS: Record<ThemeChoice, typeof Sun> = {
  system: Monitor,
  dark: Moon,
  light: Sun,
};

export function ThemeToggle() {
  const { t } = useTranslation();
  const choice = useThemeChoice();
  const Icon = ICONS[choice];

  // ⚠ All three choices have a name of their own now. Phase 0's toggle showed
  // "Theme" for `system`, which was honest but told the user nothing about what
  // pressing it would do next.
  const label = t(`theme.${choice}`);

  return (
    <button
      type="button"
      onClick={cycleTheme}
      aria-label={t('theme.toggle')}
      data-testid="theme-toggle"
      className="inline-flex items-center gap-[var(--space-2)] rounded-[var(--radius-control)] border border-[var(--color-border)] bg-[var(--color-surface-2)] px-[var(--space-3)] py-[var(--space-2)] text-[var(--color-text)] transition-colors duration-[var(--duration-fast)] hover:bg-[var(--color-surface)]"
    >
      <Icon size={16} aria-hidden="true" />
      <span className="text-[length:var(--text-small)]">{label}</span>
    </button>
  );
}
