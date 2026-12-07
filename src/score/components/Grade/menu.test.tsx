/**
 * ⛔ **The producer can open the grade** (TASK-364): View ▸ *Hit-readiness
 * grade* raises the panel over the arrangement and pressing it again puts it
 * away — a menu item with a mechanism behind it, not the signature defect's
 * mirror image (`menubar.test.tsx`). With no Rust behind the page, the panel
 * says so in the bridge's own words rather than drawing a grade.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

vi.mock('../../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

const { MenuBar } = await import('../../../components/menus/MenuBar');
const { resetMenusForTest } = await import('../../../components/menus/openMenu');
const { followGrade, useGrade } = await import('../../state/grade');
const { FloatingGrade } = await import('./GradePanel');

let stop: () => void = () => undefined;

beforeEach(() => {
  resetMenusForTest();
  useGrade.setState({ open: false, craft: null, refusal: null });
  stop = followGrade();
});

afterEach(() => {
  stop();
});

/** View ▸ the grade's item. */
function pressViewGrade(): void {
  fireEvent.click(screen.getByTestId('view-menu-button'));
  fireEvent.click(screen.getByTestId('menu-view-grade'));
}

describe('View ▸ Hit-readiness grade (TASK-364)', () => {
  it('opens the panel and closes it again', async () => {
    render(
      <>
        <MenuBar />
        <FloatingGrade />
      </>,
    );
    expect(screen.queryByTestId('grade-panel')).toBeNull();
    fireEvent.click(screen.getByTestId('view-menu-button'));
    expect(screen.getByTestId('menu-view-grade').textContent).toBe('Hit-readiness grade');
    act(() => {
      fireEvent.click(screen.getByTestId('menu-view-grade'));
    });
    expect(screen.getByTestId('grade-panel')).toBeInTheDocument();
    // ⚠ No Rust behind a test render: the bridge's own sentence, never a made-up grade.
    await waitFor(() =>
      expect(screen.getByTestId('grade-refused').textContent).toContain('nothing answered'),
    );
    expect(screen.queryByTestId('grade-letter')).toBeNull();
    pressViewGrade();
    expect(screen.queryByTestId('grade-panel')).toBeNull();
  });
});
