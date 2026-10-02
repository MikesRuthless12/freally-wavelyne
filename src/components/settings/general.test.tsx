/**
 * § F-28's notice — `crash_notice.spec.ts`.
 *
 * ⛔ **Dismissal is recorded against that specific crash, not globally.** A
 * notice that never comes back is a notice that never tells anybody about the
 * *next* one, which makes the whole feature pointless. That is the assertion
 * this file exists for, and it is the only one here that would be easy to get
 * wrong and never notice.
 *
 * ⚠ Driven from the store rather than through a browser: the crash folder is
 * the Rust side's, and Playwright has no backend to read one from. The rule
 * being checked is the front end's.
 */

import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { PendingCrash } from '../../bindings/PendingCrash';
import { acceptEula } from '../../state/eula';
import { resetPreferencesForTest, usePreferences } from '../../state/preferences';

import { GeneralSection } from './GeneralSection';

type Answer = { value?: unknown; error?: string };

/** What a fake Rust keeps for "Report this": the crash, and what was asked of it. */
const rust = vi.hoisted(() => ({
  kept: null as PendingCrash | null,
  refusing: false,
  asked: [] as { send: boolean; lang: string }[],
}));

const { callBackend, callBackendResult, hasBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  callBackendResult: vi.fn((command: string, args?: Record<string, unknown>): Promise<Answer> => {
    if (command !== 'report_kept_crash') return Promise.resolve({});
    const send = args?.send === true;
    if (send && rust.refusing) {
      return Promise.resolve({ error: 'the report page could not be opened' });
    }
    rust.asked.push({ send, lang: String(args?.lang) });
    rust.kept = null;
    return Promise.resolve({ value: null });
  }),
  hasBackend: vi.fn(() => true),
}));

vi.mock('../../lib/backend', () => ({ callBackend, callBackendResult, hasBackend }));

const OLD = { name: 'page-1000.txt', at: 1000, kind: 'page' as const };
const NEW = { name: 'panic-2000.txt', at: 2000, kind: 'panic' as const };

/** A crash the panic hook kept, in a build that can report it. */
const KEPT: PendingCrash = {
  message: 'the len is 3 but the index is 7',
  location: 'crates/wavelyne-audio/src/mixer.rs:212:17',
  time: 2000,
};

/** Makes `crash_list` answer with these reports, newest first. */
function withReports(...reports: { name: string; at: number; kind: 'page' | 'panic' }[]): void {
  callBackend.mockImplementation((command: string) => {
    if (command === 'crash_list') return Promise.resolve(reports);
    if (command === 'report_pending') return Promise.resolve(rust.kept);
    return Promise.resolve(undefined);
  });
}

/** Every command the section sent, by name. */
function commands(): string[] {
  return [...callBackend.mock.calls, ...callBackendResult.mock.calls].map((call) =>
    String(call[0]),
  );
}

beforeEach(() => {
  resetPreferencesForTest();
  callBackend.mockClear();
  callBackendResult.mockClear();
  hasBackend.mockReturnValue(true);
  rust.kept = null;
  rust.refusing = false;
  rust.asked.length = 0;
});

describe('the crash notice', () => {
  it('names the most recent report', async () => {
    withReports(NEW, OLD);
    render(<GeneralSection />);
    await waitFor(() => {
      expect(screen.getByTestId('crash-notice')).toBeInTheDocument();
    });
    expect(screen.getByTestId('crash-notice-name')).toHaveTextContent('panic-2000.txt');
  });

  it('says which of the two failures it was', async () => {
    // ⚠ The words matter: a render throw left the transport running, and
    // calling it a crash teaches the user to expect to have lost their work.
    withReports(OLD);
    render(<GeneralSection />);
    await waitFor(() => {
      expect(screen.getByTestId('crash-notice')).toHaveTextContent(/panel stopped drawing/i);
    });
  });

  it('does not come back for a crash it has already named', async () => {
    usePreferences.getState().update({ dismissedCrash: NEW.name });
    withReports(NEW, OLD);
    render(<GeneralSection />);
    await waitFor(() => {
      expect(screen.getByTestId('general-privacy')).toBeInTheDocument();
    });
    expect(screen.queryByTestId('crash-notice')).not.toBeInTheDocument();
  });

  it('does come back for a new one', async () => {
    // ⛔ THE test. A global "do not show again" passes every other assertion in
    // this file and fails this one — and in the wild it means nobody is ever
    // told about a second crash.
    usePreferences.getState().update({ dismissedCrash: OLD.name });
    withReports(NEW, OLD);
    render(<GeneralSection />);
    await waitFor(() => {
      expect(screen.getByTestId('crash-notice')).toBeInTheDocument();
    });
    expect(screen.getByTestId('crash-notice-name')).toHaveTextContent(NEW.name);
  });

  it('records the dismissal against that crash by name', async () => {
    withReports(NEW);
    render(<GeneralSection />);
    await waitFor(() => {
      expect(screen.getByTestId('crash-dismiss')).toBeInTheDocument();
    });
    screen.getByTestId('crash-dismiss').click();
    await waitFor(() => {
      expect(usePreferences.getState().dismissedCrash).toBe(NEW.name);
    });
  });

  it('opens the folder through the operating system, and sends nothing', async () => {
    withReports(NEW);
    render(<GeneralSection />);
    await waitFor(() => {
      expect(screen.getByTestId('crash-open-folder')).toBeInTheDocument();
    });
    screen.getByTestId('crash-open-folder').click();

    expect(commands()).toContain('crash_open_folder');
    // ⛔ Charter rule 3: nothing is transmitted, ever, without a press — and
    // even the report is only ever a page the browser opens when asked.
    expect(commands()).not.toContain('report_kept_crash');
    expect(commands()).not.toContain('report_open');
  });

  it('says so when there are no reports, rather than showing nothing', async () => {
    withReports();
    render(<GeneralSection />);
    await waitFor(() => {
      expect(screen.getByTestId('general-no-crashes')).toBeInTheDocument();
    });
  });

  it('says so when there is no backend to ask', () => {
    // ⚠ A real state — `vite dev` in a browser has no crashes folder. Rendering
    // nothing would read as "no crashes have happened", which is a different
    // claim and not one this screen can make.
    hasBackend.mockReturnValue(false);
    withReports();
    render(<GeneralSection />);
    expect(screen.getByTestId('general-no-backend')).toBeInTheDocument();
  });

  it('repeats the promise where the reports are', async () => {
    withReports(NEW);
    render(<GeneralSection />);
    await waitFor(() => {
      expect(screen.getByTestId('general-privacy')).toHaveTextContent(
        /only if you choose to send/i,
      );
    });
  });
});

/**
 * ⛔⛔ **"REPORT THIS" beside the notice** (owner, 2026-10-01). A closing
 * application is no place to open a browser, so a keyed build keeps the panic's
 * facts and this notice offers Report — after the agreement, beside a panic
 * only, and only ever opening a page the producer then decides about.
 */
describe('Report, beside the crash notice', () => {
  it('offers Report beside a panic, and reporting is dismissing', async () => {
    acceptEula();
    rust.kept = KEPT;
    withReports(NEW);
    render(<GeneralSection />);
    fireEvent.click(await screen.findByTestId('crash-report'));
    await waitFor(() => {
      expect(rust.asked).toEqual([{ send: true, lang: document.documentElement.lang }]);
    });
    // ⛔ Reported is dismissed — against this crash, by name, as Dismiss does.
    await waitFor(() => {
      expect(usePreferences.getState().dismissedCrash).toBe(NEW.name);
    });
    expect(screen.queryByTestId('crash-notice')).not.toBeInTheDocument();
  });

  it('forgets the kept crash when the notice is dismissed, without reporting it', async () => {
    acceptEula();
    rust.kept = KEPT;
    withReports(NEW);
    render(<GeneralSection />);
    await screen.findByTestId('crash-report');
    fireEvent.click(screen.getByTestId('crash-dismiss'));
    await waitFor(() => {
      expect(rust.asked).toEqual([{ send: false, lang: '' }]);
    });
    expect(usePreferences.getState().dismissedCrash).toBe(NEW.name);
  });

  it('keeps the notice and says so when the report page could not be opened', async () => {
    acceptEula();
    rust.kept = KEPT;
    rust.refusing = true;
    withReports(NEW);
    render(<GeneralSection />);
    fireEvent.click(await screen.findByTestId('crash-report'));
    expect(await screen.findByTestId('report-unavailable')).toHaveTextContent(
      'The report page could not be opened.',
    );
    expect(screen.getByTestId('crash-notice')).toBeInTheDocument();
    expect(screen.getByTestId('crash-report')).toBeInTheDocument();
    expect(usePreferences.getState().dismissedCrash).not.toBe(NEW.name);
  });

  it('offers the folder but no Report in a build that cannot report', async () => {
    acceptEula();
    withReports(NEW);
    render(<GeneralSection />);
    await waitFor(() => {
      expect(commands()).toContain('report_pending');
    });
    expect(screen.getByTestId('crash-open-folder')).toBeInTheDocument();
    expect(screen.queryByTestId('crash-report')).not.toBeInTheDocument();
  });

  it('⛔ asks nothing and offers nothing before the agreement is accepted', async () => {
    rust.kept = KEPT;
    withReports(NEW);
    render(<GeneralSection />);
    await waitFor(() => {
      expect(screen.getByTestId('crash-notice')).toBeInTheDocument();
    });
    expect(commands()).not.toContain('report_pending');
    expect(screen.queryByTestId('crash-report')).not.toBeInTheDocument();
  });

  it('offers no Report beside a panel that stopped drawing', async () => {
    // ⚠ That throw was offered in its own dialog when it happened; a kept crash
    // named beside it would be a different failure under its sentence.
    acceptEula();
    rust.kept = KEPT;
    withReports(OLD);
    render(<GeneralSection />);
    await waitFor(() => {
      expect(commands()).toContain('report_pending');
    });
    expect(screen.getByTestId('crash-notice')).toHaveTextContent(/panel stopped drawing/i);
    expect(screen.queryByTestId('crash-report')).not.toBeInTheDocument();
  });
});
