/**
 * ⛔ **SETTINGS ▸ SPEED IS GONE** — TASK-1344 (the owner, 2026-12-04, late: *"ensure you get rid
 * of the speed settings for the text spinning and stuff for all these apps"*). *Quick* was first
 * the title's turn in half the time (TASK-F01), then the stage's camera and a score's page turn;
 * the title stands still and is plain text now (TASK-1341), and those two motions keep one fixed
 * pace, which *Reduce motion* still stills.
 */
import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import '../../i18n';

import { AppearanceSection } from './AppearanceSection';

describe('⛔ Settings ▸ Appearance', () => {
  it('has no Speed control, and Reduce motion is still there', () => {
    render(<AppearanceSection />);
    expect(screen.queryByTestId('settings-speed')).toBeNull();
    expect(screen.queryByText('Speed')).toBeNull();
    expect(screen.getByTestId('settings-reduce')).toBeInTheDocument();
  });
});
