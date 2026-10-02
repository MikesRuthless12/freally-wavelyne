/**
 * The boundary that catches a React render throw — § F-28's second failure
 * class.
 *
 * ⚠ **The person it happens to does not call it a crash.** They say *"the panel
 * went blank"* — because the audio thread runs none of this code, so **playback
 * keeps going and the project keeps its state**. That is the honest description
 * and it is the one this screen uses.
 *
 * ⛔ **The report is written locally and shown in full**, and it leaves the
 * machine only if the user chooses to send it. Nothing is transmitted
 * automatically — charter rule 3, and what the EULA promises.
 *
 * ⚠ **A class component, and it has to be.** `componentDidCatch` has no hook
 * equivalent; React has never shipped one. This is the one place in Wavelyne where
 * a class is not a style choice.
 *
 * ⛔⛔ **TWO OF THEM, AND THE TITLEBAR IS BETWEEN THEM** — CRB17.
 *
 * ▶ This used to sit only outside `App`, in `main.tsx`, on the reasoning that
 * the window is borderless and a boundary inside `App` would leave a window
 * that cannot be closed. ⛔ It was exactly backwards: a throw in ANY panel
 * replaced the whole application — titlebar and ✕ included — and when the same
 * render threw again after *Dismiss*, the producer had a window only the task
 * manager could close.
 *
 * ⚠ So `App` (and a detached `PanelWindow`) wrap everything BELOW their
 * titlebar in one of these with `belowTitlebar`, which keeps the bar mounted
 * and keeps the report's scrim off it. The one in `main.tsx` stays as the last
 * resort, for a throw in the titlebar itself.
 */

import { Component, type ErrorInfo, type ReactNode } from 'react';

import { callBackend } from '../../lib/backend';
import { findReport } from '../../lib/report';

import { ReportDialog, type BelowTitlebar } from './ReportDialog';

interface State {
  readonly failure: true | null;
  /** ⛔ The redacted report from Rust. `null` until it arrives, or if it cannot. */
  readonly report: string | null;
  /**
   * ⛔ **This throw's report id** (owner, 2026-10-01) — Rust kept it as a fault
   * it can sign. `null` offers no Report button: a build without a key, a
   * browser, no agreement yet, or no answer yet.
   */
  readonly reportId: number | null;
}

interface Props {
  readonly children: ReactNode;
  /** ⛔ The titlebar this boundary sits under, left uncovered — CRB17. */
  readonly belowTitlebar?: BelowTitlebar;
}

export class ErrorBoundary extends Component<Props, State> {
  override state: State = { failure: null, report: null, reportId: null };

  /**
   * ⚠ Which catch an answer belongs to. A dismiss and a newer throw can both
   * land before Rust answers; an id for an older throw must never be drawn
   * beside a newer one.
   */
  private caught = 0;

  static getDerivedStateFromError(): State {
    // ⚠ The raw error is deliberately **not** carried into state. This runs in
    // the render phase, before `componentDidCatch` has had a chance to send it
    // for redaction, and anything kept here is something the dialog could show
    // or send unredacted.
    return { failure: true, report: null, reportId: null };
  }

  override componentDidCatch(error: unknown, info: ErrorInfo): void {
    const message = error instanceof Error ? `${error.name}: ${error.message}` : String(error);
    // ⚠ The **component stack**, not the JavaScript stack. § F-28 asks for it by
    // name because it is the half that says *which panel* went blank, and a
    // minified JS stack from a production build says almost nothing.
    const detail = [info.componentStack, error instanceof Error ? error.stack : undefined]
      .filter((part) => typeof part === 'string' && part.trim() !== '')
      .join('\n\n');

    this.setState({ failure: true });
    this.caught += 1;
    const mine = this.caught;

    // ⛔ Written before anything is shown, so a second failure while rendering
    // the report does not lose the first one. ⚠ It comes back **redacted**, and
    // that copy is the only one the dialog ever sees — never a path from the
    // user's disk, never a project name.
    void callBackend<string>('crash_write_page', { message, detail })
      .then((report) => {
        if (mine === this.caught) this.setState({ report: report ?? null });
        // ⛔⛔ "Report this" (owner, 2026-10-01). Rust kept the throw as a
        // fault, found by the words just sent — asked for HERE, from the local
        // `message`, so the raw error still never reaches state. Only the id
        // does, and only for the throw still on screen.
        return findReport(message);
      })
      .then((reportId) => {
        if (reportId !== null && mine === this.caught && this.state.failure !== null) {
          this.setState({ reportId });
        }
      });
  }

  override render(): ReactNode {
    const { failure } = this.state;
    if (failure === null) return this.props.children;

    return (
      <ReportDialog
        report={this.state.report}
        reportId={this.state.reportId}
        belowTitlebar={this.props.belowTitlebar}
        onDismiss={() => {
          // ⚠ Dismissing puts the application back, because it never stopped —
          // this is a blank panel, not a dead process. If the same render
          // throws again the boundary catches it again, which is the honest
          // outcome rather than a loop the user cannot leave.
          this.setState({ failure: null, reportId: null });
        }}
      />
    );
  }
}
