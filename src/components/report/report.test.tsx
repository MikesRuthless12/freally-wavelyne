/**
 * § F-28's second failure class — `error_boundary.spec.ts` and
 * `crash_notice.spec.ts`, as unit tests.
 *
 * ⛔ **A render throw is not a crash to the person it happens to.** The audio
 * thread runs none of this code, so playback keeps going and the project keeps
 * its state — they say *"the panel went blank"*. Everything here is about the
 * application surviving, and about the report never leaving the machine on its
 * own.
 */

import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi, type Mock } from 'vitest';

import '../../i18n';

import { ErrorBoundary } from './ErrorBoundary';
import { ReportDialog } from './ReportDialog';

const { callBackend, hasBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  hasBackend: vi.fn(() => true),
}));

vi.mock('../../lib/backend', () => ({ callBackend, hasBackend }));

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
  callBackend.mockClear();
  callBackend.mockImplementation(() => Promise.resolve(undefined));
  hasBackend.mockReturnValue(true);
  // ⚠ React logs every caught error. Silenced so a *passing* run is quiet and a
  // real, unexpected error still stands out.
  consoleError = vi.spyOn(console, 'error').mockImplementation(() => undefined);
});

afterEach(() => {
  consoleError.mockRestore();
});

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

  it('writes the report locally, and sends nothing', () => {
    render(
      <ErrorBoundary>
        <Explodes />
      </ErrorBoundary>,
    );
    const commands = callBackend.mock.calls.map((call) => String(call[0]));
    expect(commands).toContain('crash_write_page');
    // ⛔ Charter rule 3. Nothing is transmitted automatically — the only way a
    // report leaves is a button the user presses.
    expect(commands).not.toContain('open_external');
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

  it('hands the report e-mail to the operating system rather than sending it', () => {
    // ⛔ § F-28: "Wavelyne itself never makes the request." That is what keeps the
    // no-HTTP-client-outside-`wavelyne-link` gate honest.
    // ▶ And it goes to the Freally contact (owner, 2026-10-06) — it used to open
    // an issue on a GitHub repository that never existed, a 404 for every report.
    const fetchSpy = vi.spyOn(globalThis, 'fetch');
    render(<ReportDialog report={'boom\n\na stack'} onDismiss={() => undefined} />);
    fireEvent.click(screen.getByTestId('report-email'));

    expect(fetchSpy, 'the report dialog made a network request').not.toHaveBeenCalled();
    const opened = callBackend.mock.calls.find((call) => call[0] === 'open_external');
    expect(opened, 'nothing was handed to the mail program').toBeDefined();
    const url = String((opened?.[1] as { url?: string } | undefined)?.url ?? '');
    expect(url.startsWith('mailto:freallyproducts@gmail.com?subject=')).toBe(true);
    // ⛔ No other recipient rides along — Rust refuses one anyway.
    expect(url).not.toMatch(/[?&](cc|bcc|to)=/i);
    // ⚠ The body carries the report; the subject is deliberately fixed wording,
    // because an error message is the likeliest place for a path to hide.
    expect(decodeURIComponent(url)).toContain('boom');
    fetchSpy.mockRestore();
  });

  /**
   * ⛔ The owner, 2026-12-03: reports with no server, the GitHub issue and the
   * e-mail the same, "the same image on both". The issue goes to the public
   * `freally-bugs` inbox (Wavelyne's repository is private: a 404 for anyone
   * else); before it opens, the dialog steps aside and a picture of Wavelyne's
   * own window goes on the clipboard, and the dialog then says it is waiting.
   */
  it.each([
    ['report-github', 'https://github.com/MikesRuthless12/freally-bugs/issues/new?title=', 'body'],
    [
      'report-gmail',
      'https://mail.google.com/mail/?view=cm&fs=1&to=freallyproducts%40gmail.com&su=',
      'body',
    ],
  ] as const)(
    '%s takes the picture first, then opens the pre-filled report',
    async (id, start, field) => {
      callBackend.mockImplementation((command: string) =>
        Promise.resolve((command === 'report_picture' ? true : undefined) as unknown),
      );
      render(<ReportDialog report={'boom\n\na stack'} onDismiss={() => undefined} />);
      fireEvent.click(screen.getByTestId(id));
      const url = await handed();
      expect(url.startsWith(start), url).toBe(true);
      const query = new URL(url).searchParams;
      expect(query.get(id === 'report-github' ? 'title' : 'su')).toBe(
        '[Freally Wavelyne] Something went wrong in the interface',
      );
      expect(query.get(field)).toContain('boom');
      const order = callBackend.mock.calls.map((call) => call[0]);
      expect(order.indexOf('report_picture')).toBeGreaterThanOrEqual(0);
      expect(order.indexOf('report_picture')).toBeLessThan(order.indexOf('open_external'));
      expect(await screen.findByTestId('report-picture')).toHaveTextContent(/on your clipboard/);
    },
  );

  /** The `mailto:` URL handed to the operating system, once it has been. */
  const handed = async (): Promise<string> => {
    let url = '';
    await waitFor(() => {
      const opened = callBackend.mock.calls.find((call) => call[0] === 'open_external');
      url = String((opened?.[1] as { url?: string } | undefined)?.url ?? '');
      expect(url).not.toBe('');
    });
    return url;
  };

  /** A clipboard that takes the copy, or refuses it, for one test. */
  function withClipboard(lands: boolean): Mock {
    const writeText = vi.fn(() =>
      lands ? Promise.resolve() : Promise.reject(new Error('denied')),
    );
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    return writeText;
  }

  it('keeps a long report whole: the link carries its start, the clipboard all of it', async () => {
    // ⚠ A realistic report — spaces, newlines, a Cyrillic name and an emoji right
    // where a cut could fall — because percent-encoding doubles or triples those,
    // and a budget counted before encoding passed a test made of plain x's.
    const line = 'at Mixer.render (strip 3, «Вокал» 🎤) — the room tail\n';
    const report = `boom\n${line.repeat(120)}THE END`;
    const writeText = withClipboard(true);
    try {
      render(<ReportDialog report={report} onDismiss={() => undefined} />);
      fireEvent.click(screen.getByTestId('report-email'));
      // ⛔ The whole report goes to the clipboard, not the start the link carries.
      expect(writeText).toHaveBeenCalledWith(report);
      const url = await handed();
      // ⚠ Short enough, ENCODED, for a mail program to take whole on every platform.
      expect(url.length).toBeLessThanOrEqual(1800);
      const body = decodeURIComponent(url);
      expect(body).not.toContain('THE END');
      expect(body).toContain('boom');
      // ⛔ …and the e-mail says where the rest is, because it IS there.
      expect(body).toContain('clipboard');
    } finally {
      Reflect.deleteProperty(navigator, 'clipboard');
    }
  });

  it('never claims the clipboard holds a report it could not copy', async () => {
    withClipboard(false);
    try {
      render(<ReportDialog report={'boom\n\na stack'} onDismiss={() => undefined} />);
      fireEvent.click(screen.getByTestId('report-email'));
      const body = decodeURIComponent(await handed());
      expect(body).toContain('boom');
      expect(body).not.toContain('clipboard');
    } finally {
      Reflect.deleteProperty(navigator, 'clipboard');
    }
  });

  it('offers a way out that is not sending it', () => {
    const onDismiss = vi.fn();
    render(<ReportDialog report="boom" onDismiss={onDismiss} />);
    fireEvent.click(screen.getByTestId('report-dismiss'));
    expect(onDismiss).toHaveBeenCalled();
  });
});

describe('what the report dialog is allowed to show and send', () => {
  const PRIVATE = String.raw`at load (C:\Users\Ægir Þórsson\Music\my track (final).wavelyne:12)`;

  /** Makes the backend answer `crash_write_page` with a redacted report. */
  function withRedaction(): void {
    callBackend.mockImplementation((command: string) =>
      Promise.resolve(
        command === 'crash_write_page'
          ? 'Freally Wavelyne crash report\n\nboom\n\nat load <path>'
          : undefined,
      ),
    );
  }

  it('⛔ never puts an absolute path into the report e-mail', async () => {
    // ⛔ THE test. The Rust side redacts on the way to *disk*; the dialog used
    // to re-join the raw props itself, so the copy that actually left the
    // machine — clipboard, download, and a public GitHub issue — was the one
    // nothing had redacted, under a banner promising it contained no file
    // paths. Two reports, one of them true.
    withRedaction();
    render(
      <ErrorBoundary>
        <ExplodesWith detail={PRIVATE} />
      </ErrorBoundary>,
    );
    await waitFor(() => {
      expect(screen.getByTestId('report-email')).toBeEnabled();
    });
    fireEvent.click(screen.getByTestId('report-email'));

    const opened = callBackend.mock.calls.find((call) => call[0] === 'open_external');
    const url = decodeURIComponent(
      String((opened?.[1] as { url?: string } | undefined)?.url ?? ''),
    );
    expect(url, 'a user name reached the e-mail').not.toContain('Ægir');
    expect(url, 'a project name reached the e-mail').not.toContain('my track');
    expect(url).not.toMatch(/[A-Za-z]:\\/);
  });

  it('⛔ shows the user the same bytes that are on disk', async () => {
    // "Shown to you in full" has to mean the report, not a second draft of it.
    withRedaction();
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

  it('offers nothing to send while there is no redacted report to send', () => {
    // ⚠ A real state: no backend means no redactor, and an unredacted report is
    // not something to put a *Copy* button under.
    hasBackend.mockReturnValue(false);
    callBackend.mockImplementation(() => Promise.resolve(undefined));
    render(
      <ErrorBoundary>
        <ExplodesWith detail={PRIVATE} />
      </ErrorBoundary>,
    );
    expect(screen.queryByTestId('report-email')).not.toBeInTheDocument();
    expect(screen.queryByTestId('report-copy')).not.toBeInTheDocument();
    // ⛔ But it still says what happened, and still lets the user carry on.
    expect(screen.getByTestId('report-dismiss')).toBeInTheDocument();
  });
});
