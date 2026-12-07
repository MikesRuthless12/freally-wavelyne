/**
 * ⛔⛔ **THE REPORT, LAID OUT IN THE PASS'S STYLE** — THE LAYOUT PASS, TASK-437I
 * (`design-system/freally-wavelyne/MASTER.md`): *Back to work* is the dialog's
 * ONE rendered key; *Copy*, *Save a copy* and *Email it* are small icons, each
 * named, its name (and what it does) its tooltip. Nothing loses its test id.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { violations } from '../../test/axe';
import { ReportDialog } from './ReportDialog';

const { callBackend, hasBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  hasBackend: vi.fn(() => true),
}));

vi.mock('../../lib/backend', () => ({ callBackend, hasBackend }));

beforeEach(() => {
  callBackend.mockClear();
  hasBackend.mockReturnValue(true);
});

describe('⛔ the report dialog, one key and five icons', () => {
  it('draws Back to work as its one rendered key', () => {
    render(<ReportDialog report="boom" onDismiss={() => undefined} />);
    const keys = Array.from(document.querySelectorAll('.wavelyne-hard-button'));
    const dismiss = screen.getByTestId('report-dismiss');
    expect(keys).toEqual([dismiss]);
    expect(dismiss).toHaveAttribute('data-primary', 'true');
    expect(dismiss).toHaveTextContent('Back to work');
  });

  it.each([
    ['report-copy', 'Copy', 'Copy to clipboard'],
    ['report-save', 'Save a copy', null],
    ['report-email', 'Email it', 'freallyproducts@gmail.com'],
    // ⛔ The owner, 2026-12-03: a GitHub issue and Gmail beside the e-mail, the
    // same subject and report in all three; the issue in the public inbox.
    ['report-github', 'Open a GitHub issue', 'freally-bugs'],
    ['report-gmail', 'Write it in Gmail', 'freallyproducts@gmail.com'],
  ] as const)('%s is a small icon named %s, its tooltip its name', (id, name, said) => {
    render(<ReportDialog report="boom" onDismiss={() => undefined} />);
    const icon = screen.getByTestId(id);
    expect(icon).toHaveClass('wavelyne-kit-cap');
    expect(icon).toHaveAccessibleName(name);
    expect(icon).toHaveAttribute('data-tip', name);
    expect(icon).not.toHaveAttribute('title');
    expect(icon.querySelector('svg')).not.toBeNull();
    // ⚠ What it does, at length, is its description — said, never lost.
    if (said !== null) expect(icon).toHaveAccessibleDescription(new RegExp(said));
  });

  it('the icons still do what the keys did', () => {
    const write = vi.fn(() => Promise.resolve());
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText: write },
      configurable: true,
    });
    try {
      render(<ReportDialog report="boom" onDismiss={() => undefined} />);
      fireEvent.click(screen.getByTestId('report-copy'));
      expect(write).toHaveBeenCalledWith('boom');
    } finally {
      Reflect.deleteProperty(navigator, 'clipboard');
    }
  });
});

describe.each(['dark', 'light'] as const)('⛔ axe over the report dialog — %s theme', (theme) => {
  it('finds nothing', async () => {
    document.documentElement.dataset.theme = theme;
    try {
      render(<ReportDialog report="boom" onDismiss={() => undefined} />);
      expect(await violations()).toEqual([]);
    } finally {
      delete document.documentElement.dataset.theme;
    }
  });
});
