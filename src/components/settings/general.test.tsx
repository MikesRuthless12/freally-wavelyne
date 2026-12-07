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

import { render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { resetPreferencesForTest, usePreferences } from '../../state/preferences';

import { AppearanceSection } from './AppearanceSection';
import { GeneralSection } from './GeneralSection';

const { callBackend, hasBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  hasBackend: vi.fn(() => true),
}));

vi.mock('../../lib/backend', () => ({ callBackend, hasBackend }));

const OLD = { name: 'page-1000.txt', at: 1000, kind: 'page' as const };
const NEW = { name: 'panic-2000.txt', at: 2000, kind: 'panic' as const };

/** Makes `crash_list` answer with these reports, newest first. */
function withReports(...reports: { name: string; at: number; kind: 'page' | 'panic' }[]): void {
  callBackend.mockImplementation((command: string) =>
    Promise.resolve(command === 'crash_list' ? reports : undefined),
  );
}

beforeEach(() => {
  resetPreferencesForTest();
  callBackend.mockClear();
  hasBackend.mockReturnValue(true);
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

    const commands = callBackend.mock.calls.map((call) => String(call[0]));
    expect(commands).toContain('crash_open_folder');
    // ⛔ Charter rule 3: nothing is transmitted, ever, without a press.
    expect(commands).not.toContain('open_external');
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

  /**
   * ⛔⛔ **GENERAL IS NEVER JUST A NOTICE** (owner, 2026-10-10: *"the 'General'
   * tab on the 'Settings' modal doesn't have anything inside of it again"*).
   * With no crash on record it drew two grey lines and nothing to set. It holds
   * what a producer sets for the whole application, as Freally MIDI Master's
   * does: whether the splash plays, and the interface sounds. Appearance keeps
   * what the window looks like, and the two are not in both places.
   */
  it('holds the switches a producer sets for the whole application', async () => {
    withReports();
    render(<GeneralSection />);
    // ⛔ No *Skip the splash screen* since 2026-12-04 (TASK-1342): the intro plays once.
    expect(screen.queryByTestId('settings-skip-splash')).not.toBeInTheDocument();
    expect(screen.getByTestId('settings-sounds-interface')).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.getByTestId('general-no-crashes')).toBeInTheDocument();
    });
  });

  it('leaves them out of Appearance, so each has one place', () => {
    render(<AppearanceSection />);
    expect(screen.queryByTestId('settings-skip-splash')).not.toBeInTheDocument();
    expect(screen.queryByTestId('settings-sounds-interface')).not.toBeInTheDocument();
    expect(screen.getByTestId('settings-theme')).toBeInTheDocument();
  });

  it('never points at a report that is not there', async () => {
    withReports();
    render(<GeneralSection />);
    await waitFor(() => {
      expect(screen.getByTestId('general-no-crashes')).toBeInTheDocument();
    });
    expect(screen.getByTestId('general-privacy')).not.toHaveTextContent(/below/i);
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
