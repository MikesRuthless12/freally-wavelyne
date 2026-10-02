/**
 * § F-28's second failure class — `error_boundary.spec.ts` and
 * `crash_notice.spec.ts`, as unit tests.
 *
 * ⛔ **A render throw is not a crash to the person it happens to.** The audio
 * thread runs none of this code, so playback keeps going and the project keeps
 * its state — they say *"the panel went blank"*. Everything here is about the
 * application surviving, and about the report never leaving the machine on its
 * own.
 *
 * ⛔⛔ **"REPORT THIS"** (owner, 2026-10-01). The pre-filled GitHub issue is
 * gone; the dialog offers the signed report instead — only once Rust kept the
 * throw as a fault it can sign, only after the agreement, and with only an id
 * crossing the seam.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from 'vitest';

import '../../i18n';

import { acceptEula } from '../../state/eula';
import { resetPreferencesForTest } from '../../state/preferences';

import { ErrorBoundary } from './ErrorBoundary';
import { ReportDialog } from './ReportDialog';

/** What a fake Rust holds: the words each fault was shown as, and its id. */
const rust = vi.hoisted(() => ({
  faults: new Map<string, number>(),
  opened: [] as { report: number; lang: string }[],
  refusing: false,
  written: 'Freally Wavelyne crash report\n\nboom' as string | undefined,
}));

type Args = Record<string, unknown> | undefined;
type Answer = { value?: unknown; error?: string };

const { callBackend, callBackendResult, hasBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((command: string, args?: Args): Promise<unknown> => {
    if (command === 'crash_write_page') return Promise.resolve(rust.written);
    if (command === 'report_find') {
      return Promise.resolve(rust.faults.get(String(args?.message)) ?? null);
    }
    return Promise.resolve(undefined);
  }),
  callBackendResult: vi.fn((command: string, args?: Args): Promise<Answer> => {
    if (command !== 'report_open') return Promise.resolve({});
    if (rust.refusing) return Promise.resolve({ error: 'the report page could not be opened' });
    rust.opened.push({ report: Number(args?.report), lang: String(args?.lang) });
    return Promise.resolve({ value: null });
  }),
  hasBackend: vi.fn(() => true),
}));

vi.mock('../../lib/backend', () => ({ callBackend, callBackendResult, hasBackend }));

/** The words `componentDidCatch` sends for {@link Explodes}. */
const THROWN = 'Error: the mixer panel could not render';

/** A component that throws on its first render. */
function Explodes(): never {
  throw new Error('the mixer panel could not render');
}

/** The same, with a chosen stack — for the redaction cases below. */
function ExplodesWith({ detail }: { detail: string }): never {
  const error = new Error('the mixer panel could not render');
  error.stack = detail;
  throw error;
}

let consoleError: Mock<typeof console.error>;

beforeEach(() => {
  resetPreferencesForTest();
  rust.faults.clear();
  rust.opened.length = 0;
  rust.refusing = false;
  rust.written = 'Freally Wavelyne crash report\n\nboom';
  callBackend.mockClear();
  callBackendResult.mockClear();
  hasBackend.mockReturnValue(true);
  // ⚠ React logs every caught error. Silenced so a *passing* run is quiet and a
  // real, unexpected error still stands out.
  consoleError = vi.spyOn(console, 'error').mockImplementation(() => undefined);
});

afterEach(() => {
  consoleError.mockRestore();
});

/** Every command the page sent, by name. */
function commands(): string[] {
  return [...callBackend.mock.calls, ...callBackendResult.mock.calls].map((call) =>
    String(call[0]),
  );
}

describe('the error boundary', () => {
  it('catches a render throw instead of taking the window down', () => {
    render(
      <ErrorBoundary>
        <Explodes />
      </ErrorBoundary>,
    );
    expect(screen.getByTestId('report')).toBeInTheDocument();
  });

  it('says the sound kept going, because it did', () => {
    // ⛔ The honest description. Calling this a crash teaches the user to
    // expect to have lost their work, which is the opposite of what happened.
    render(
      <ErrorBoundary>
        <Explodes />
      </ErrorBoundary>,
    );
    expect(screen.getByTestId('report-explanation')).toHaveTextContent(/playback did not stop/i);
    expect(screen.getByTestId('report-explanation')).toHaveTextContent(/nothing has been lost/i);
  });

  it('writes the report locally, and sends nothing', async () => {
    acceptEula();
    rust.faults.set(THROWN, 7);
    render(
      <ErrorBoundary>
        <Explodes />
      </ErrorBoundary>,
    );
    await screen.findByTestId('crash-report');
    expect(commands()).toContain('crash_write_page');
    // ⛔ Charter rule 3. Nothing is transmitted automatically — the only way a
    // report leaves is a button the user presses, and even then it is the
    // browser, not Wavelyne.
    expect(commands()).not.toContain('report_open');
    expect(rust.opened).toEqual([]);
  });

  it('carries the component stack, which is the half that names the panel', () => {
    render(
      <ErrorBoundary>
        <Explodes />
      </ErrorBoundary>,
    );
    const written = callBackend.mock.calls.find((call) => call[0] === 'crash_write_page');
    const args = written?.[1] as { message?: string; detail?: string } | undefined;
    expect(args?.message).toContain('the mixer panel could not render');
    // ⚠ A minified JS stack from a production build says almost nothing; the
    // component stack says *which panel*.
    expect(args?.detail).toContain('Explodes');
  });

  it('puts the application back when dismissed', () => {
    // ⚠ Dismissing restores, because the application never stopped — this is a
    // blank panel, not a dead process.
    //
    // ⚠ The failure is turned off by a **prop** before dismissing, not by a
    // flag the component flips itself. React re-renders the subtree to recover
    // from a throw, so a component that decides on its first render never
    // reaches the boundary at all — and the version of this test that used a
    // flag silently stopped testing the boundary.
    function Panel({ explode }: { explode: boolean }) {
      if (explode) throw new Error('the mixer panel could not render');
      return <p>the mixer</p>;
    }

    const { rerender } = render(
      <ErrorBoundary>
        <Panel explode />
      </ErrorBoundary>,
    );
    expect(screen.getByTestId('report')).toBeInTheDocument();

    // The cause is gone; the dialog is still up, because the user has not
    // dismissed it.
    rerender(
      <ErrorBoundary>
        <Panel explode={false} />
      </ErrorBoundary>,
    );
    expect(screen.getByTestId('report')).toBeInTheDocument();

    fireEvent.click(screen.getByTestId('report-dismiss'));
    expect(screen.getByText('the mixer')).toBeInTheDocument();
    expect(screen.queryByTestId('report')).not.toBeInTheDocument();
  });
});

describe('Report, in the dialog — owner, 2026-10-01', () => {
  it('offers Report for the throw Rust kept, and opens it by id alone', async () => {
    acceptEula();
    rust.faults.set(THROWN, 7);
    render(
      <ErrorBoundary>
        <Explodes />
      </ErrorBoundary>,
    );
    fireEvent.click(await screen.findByTestId('crash-report'));
    // ⚠ In the producer's language — the one the page is drawn in.
    await waitFor(() => {
      expect(rust.opened).toEqual([{ report: 7, lang: document.documentElement.lang }]);
    });
    // ⛔ Only the id and the language cross: the page cannot say where it failed.
    const sent = callBackendResult.mock.calls.find((call) => call[0] === 'report_open');
    expect(Object.keys(sent?.[1] ?? {}).sort()).toEqual(['lang', 'report']);
  });

  it('asks Rust by the very words it sent with the report', async () => {
    acceptEula();
    render(
      <ErrorBoundary>
        <Explodes />
      </ErrorBoundary>,
    );
    await waitFor(() => {
      expect(commands()).toContain('report_find');
    });
    const sent = callBackend.mock.calls.find((call) => call[0] === 'crash_write_page');
    const asked = callBackend.mock.calls.find((call) => call[0] === 'report_find');
    expect((asked?.[1] as { message?: string }).message).toBe(
      (sent?.[1] as { message?: string }).message,
    );
  });

  it('offers nothing in a build that cannot report — the dialog is as it was', async () => {
    acceptEula();
    render(
      <ErrorBoundary>
        <Explodes />
      </ErrorBoundary>,
    );
    await waitFor(() => {
      expect(commands()).toContain('report_find');
    });
    expect(screen.queryByTestId('crash-report')).not.toBeInTheDocument();
    expect(screen.getByTestId('report-copy')).toBeInTheDocument();
  });

  it('⛔ offers nothing, and asks nothing, before the agreement is accepted', async () => {
    rust.faults.set(THROWN, 7);
    render(
      <ErrorBoundary>
        <Explodes />
      </ErrorBoundary>,
    );
    await waitFor(() => {
      expect(screen.getByTestId('report-copy')).toBeInTheDocument();
    });
    expect(commands()).not.toContain('report_find');
    expect(screen.queryByTestId('crash-report')).not.toBeInTheDocument();
  });

  it('says so, and keeps the button, when the report page could not be opened', async () => {
    acceptEula();
    rust.faults.set(THROWN, 7);
    rust.refusing = true;
    render(
      <ErrorBoundary>
        <Explodes />
      </ErrorBoundary>,
    );
    fireEvent.click(await screen.findByTestId('crash-report'));
    expect(await screen.findByTestId('report-unavailable')).toHaveTextContent(
      'The report page could not be opened.',
    );
    expect(screen.getByTestId('crash-report')).toBeInTheDocument();
  });

  it('⛔ has no GitHub issue left in it, and no URL of its own', () => {
    // ▶ The pre-filled issue pointed at an organisation that no longer exists
    // and pasted the report into a public tracker. The dialog builds no
    // address at all now: Rust opens the one page `freally_report` signs.
    for (const file of ['ReportDialog.tsx', 'ErrorBoundary.tsx', 'ReportButton.tsx']) {
      const source = readFileSync(join(__dirname, file), 'utf8');
      expect(source, file).not.toMatch(/issues\/new|open_external|ISSUES_URL|URL_BUDGET/);
      expect(source, file).not.toMatch(/https?:\/\//);
    }
    render(<ReportDialog report={'boom\n\na stack'} onDismiss={() => undefined} />);
    expect(screen.queryByTestId('report-issue')).not.toBeInTheDocument();
  });
});

describe('the report dialog', () => {
  it('shows the whole report before anything happens to it', () => {
    // ⛔ Not a summary, not "details ▸". A user who cannot read what they are
    // about to hand over cannot consent to handing it over, and that is the
    // whole difference between this and telemetry.
    render(<ReportDialog report={'boom\n\na stack'} onDismiss={() => undefined} />);
    const text = screen.getByTestId('report-text');
    expect(text).toHaveTextContent('boom');
    expect(text).toHaveTextContent('a stack');
  });

  it('says where the report is and what is in it', () => {
    render(<ReportDialog report="boom" onDismiss={() => undefined} />);
    expect(screen.getByTestId('report-privacy')).toHaveTextContent(/only if you choose to send/i);
  });

  it('offers a way out that is not sending it', () => {
    const onDismiss = vi.fn();
    render(<ReportDialog report="boom" onDismiss={onDismiss} />);
    fireEvent.click(screen.getByTestId('report-dismiss'));
    expect(onDismiss).toHaveBeenCalled();
  });

  it('draws Report only for an id', () => {
    const { rerender } = render(<ReportDialog report="boom" onDismiss={() => undefined} />);
    expect(screen.queryByTestId('crash-report')).not.toBeInTheDocument();
    rerender(<ReportDialog report="boom" reportId={3} onDismiss={() => undefined} />);
    expect(screen.getByTestId('crash-report')).toHaveTextContent('Report');
  });
});

describe('what the report dialog is allowed to show', () => {
  const PRIVATE = String.raw`at load (C:\Users\Ægir Þórsson\Music\my track (final).wavelyne:12)`;

  it('⛔ shows the user the same bytes that are on disk', async () => {
    // "Shown to you in full" has to mean the report, not a second draft of it.
    rust.written = 'Freally Wavelyne crash report\n\nboom\n\nat load <path>';
    render(
      <ErrorBoundary>
        <ExplodesWith detail={PRIVATE} />
      </ErrorBoundary>,
    );
    await waitFor(() => {
      expect(screen.getByTestId('report-text')).toHaveTextContent('<path>');
    });
    expect(screen.getByTestId('report-text')).not.toHaveTextContent('Ægir');
  });

  it('offers nothing to copy while there is no redacted report to copy', () => {
    // ⚠ A real state: no backend means no redactor, and an unredacted report is
    // not something to put a *Copy* button under.
    hasBackend.mockReturnValue(false);
    rust.written = undefined;
    render(
      <ErrorBoundary>
        <ExplodesWith detail={PRIVATE} />
      </ErrorBoundary>,
    );
    expect(screen.queryByTestId('report-copy')).not.toBeInTheDocument();
    expect(screen.queryByTestId('crash-report')).not.toBeInTheDocument();
    // ⛔ But it still says what happened, and still lets the user carry on.
    expect(screen.getByTestId('report-dismiss')).toBeInTheDocument();
  });
});
