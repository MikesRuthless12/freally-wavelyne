/**
 * ⛔ **File ▸ Export sheets as PDF… and File ▸ Print sheets…** (TASK-396), and what they say.
 *
 * - each item calls the seam (`export.ts`) — a menu item with no mechanism behind it is this
 *   project's signature defect turned around;
 * - both are disabled while a PDF or a print is being made, and the busy line says which, page
 *   by page;
 * - what it came to is said beside the menu: saved, or why not (`role="alert"`), dismissed by
 *   its own button.
 *
 * ⚠ Watched failing first: before the two items were added to `FileMenu.tsx`, every case here
 * was red (no `menu-sheets-pdf`, no `menu-sheets-print`, no busy line).
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../i18n';

import { FileMenu } from '../components/menus/FileMenu';
import { resetMenusForTest } from '../components/menus/openMenu';
import { usePdfJob } from './job';

const { exportSheetsPdf, printSheets } = vi.hoisted(() => ({
  exportSheetsPdf: vi.fn(() => Promise.resolve('saved' as const)),
  printSheets: vi.fn(() => Promise.resolve()),
}));
vi.mock('./export', () => ({ exportSheetsPdf, printSheets }));

vi.mock('../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
  hasBackend: vi.fn(() => false),
}));

beforeEach(() => {
  resetMenusForTest();
  exportSheetsPdf.mockClear();
  printSheets.mockClear();
  usePdfJob.setState({ busy: null, done: 0, total: 0, said: null });
});

/** Opens the File menu. */
function openFile(): void {
  render(<FileMenu />);
  fireEvent.click(screen.getByRole('button', { name: /^File/ }));
}

describe('⛔ File ▸ the sheets as a PDF, and printed', () => {
  it('Export sheets as PDF… calls the seam', () => {
    openFile();
    const item = screen.getByTestId('menu-sheets-pdf');
    expect(item).toHaveTextContent('Export sheets as PDF…');
    fireEvent.click(item);
    expect(exportSheetsPdf).toHaveBeenCalledTimes(1);
  });

  it('Print sheets… calls the seam', () => {
    openFile();
    const item = screen.getByTestId('menu-sheets-print');
    expect(item).toHaveTextContent('Print sheets…');
    fireEvent.click(item);
    expect(printSheets).toHaveBeenCalledTimes(1);
  });

  it('both wait while one is being made, and the busy line says how far', () => {
    usePdfJob.setState({ busy: 'pdf', done: 3, total: 12 });
    openFile();
    expect(screen.getByTestId('menu-sheets-pdf')).toBeDisabled();
    expect(screen.getByTestId('menu-sheets-print')).toBeDisabled();
    expect(screen.getByTestId('pdf-busy')).toHaveTextContent('Making the PDF: page 3 of 12');
    act(() => usePdfJob.setState({ busy: 'print', done: 0, total: 0 }));
    expect(screen.getByTestId('pdf-busy')).toHaveTextContent('Getting the sheets ready to print');
  });

  it('⛔ a failure is said as an alert, and its own button puts it away', () => {
    usePdfJob.setState({ said: { tone: 'alert', message: 'The PDF could not be made: x' } });
    openFile();
    const said = screen.getByTestId('pdf-said');
    expect(said).toHaveAttribute('role', 'alert');
    expect(said).toHaveTextContent('The PDF could not be made: x');
    fireEvent.click(screen.getByTestId('pdf-said-dismiss'));
    expect(screen.queryByTestId('pdf-said')).toBeNull();
    expect(usePdfJob.getState().said).toBeNull();
  });

  it('a save is said as news, not as an alert', () => {
    usePdfJob.setState({
      said: { tone: 'status', message: 'The sheets’ PDF is saved: C:\\x.pdf' },
    });
    openFile();
    expect(screen.getByTestId('pdf-said')).toHaveAttribute('role', 'status');
  });
});
