/**
 * ⛔ **SETTINGS ▸ APPEARANCE ▸ SPEED SAYS WHAT IT SPEEDS** (owner, 2026-12-04: the wordmark never
 * turns, and nothing is left of its turn). *Quick* was first the title's turn in half the time
 * (TASK-F01); since TASK-679O the title stands still, and what Quick halves is the stage's camera
 * between views (`stage/camera/transition.ts` › `VIEW_MS`) and a score's page turn
 * (`sheets/pace.ts`). The hint said "how fast the title turns" for a turn that no longer exists.
 */
import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import '../../i18n';

import { AppearanceSection } from './AppearanceSection';

describe('⛔ Settings ▸ Appearance ▸ Speed', () => {
  it('names the camera and the pages it speeds, and no title', () => {
    render(<AppearanceSection />);
    const control = screen.getByTestId('settings-speed');
    expect(control).toHaveAccessibleDescription(
      "How fast the stage's camera moves between views and a score's pages turn. Quick takes half the time.",
    );
  });
});
