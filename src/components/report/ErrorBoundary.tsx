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
 * ⛔ **It sits outside `App`, in `main.tsx`.** The window is borderless, so
 * everything a user can press — including ✕ — is drawn by `App`. A boundary
 * *inside* it would leave a window that cannot be closed or moved.
 */

import { Component, type ErrorInfo, type ReactNode } from 'react';

import { callBackend } from '../../lib/backend';

import { ReportDialog } from './ReportDialog';

interface State {
  readonly failure: true | null;
  /** ⛔ The redacted report from Rust. `null` until it arrives, or if it cannot. */
  readonly report: string | null;
}

export class ErrorBoundary extends Component<{ children: ReactNode }, State> {
  override state: State = { failure: null, report: null };

  static getDerivedStateFromError(): State {
    // ⚠ The raw error is deliberately **not** carried into state. This runs in
    // the render phase, before `componentDidCatch` has had a chance to send it
    // for redaction, and anything kept here is something the dialog could show
    // or send unredacted.
    return { failure: true, report: null };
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

    // ⛔ Written before anything is shown, so a second failure while rendering
    // the report does not lose the first one. ⚠ It comes back **redacted**, and
    // that copy is the only one the dialog ever sees — never a path from the
    // user's disk, never a project name.
    void callBackend<string>('crash_write_page', { message, detail }).then((report) => {
      this.setState({ report: report ?? null });
    });
  }

  override render(): ReactNode {
    const { failure } = this.state;
    if (failure === null) return this.props.children;

    return (
      <ReportDialog
        report={this.state.report}
        onDismiss={() => {
          // ⚠ Dismissing puts the application back, because it never stopped —
          // this is a blank panel, not a dead process. If the same render
          // throws again the boundary catches it again, which is the honest
          // outcome rather than a loop the user cannot leave.
          this.setState({ failure: null });
        }}
      />
    );
  }
}
