/**
 * ⛔⛔ **THE UPDATER, FROM THE PAGE'S SIDE — TASK-128, § F-32.**
 *
 * ▶ This is the only module in the front end whose actions can cause a network
 * request, and it makes none of its own: every one goes through `update_check`
 * in Rust, which refuses before opening a socket unless the producer pressed the
 * button or switched the launch opt-in on.
 *
 * ## ⛔ What this module must never do
 *
 * - ⛔ **Never `fetch`.** Not the manifest, not the changelog, not an icon. The
 *   charter's exception is one static GET made by the Rust side, and a second
 *   request from here would be outside everything that bounds it — including
 *   `check-denylist.mjs`, which walks the *Rust* graph and would never see it.
 * - ⛔ **Never check on its own.** `checkAtLaunch` is called once from the startup
 *   path with `'launch'`, and Rust answers `refused` unless the stored flag is
 *   on. ⚠ The page asking is not the same as the page deciding.
 * - ⛔ **Never install without a press.** `installUpdate()` has exactly one caller,
 *   the button in `UpdatesSection`.
 *
 * ⚠ **A refusal is swallowed, deliberately.** A producer who has never opted in
 * and never pressed anything sees nothing at all — which is right — but the
 * panel must never say *"you are up to date"* over a check that did not happen.
 */

import { create } from 'zustand';

import type { UpdateCheck } from '../bindings/UpdateCheck';
import type { UpdateOffer } from '../bindings/UpdateOffer';
import { callBackendResult } from '../lib/backend';

import { usePreferences } from './preferences';

/**
 * Where the panel is.
 *
 * ⛔ **`upToDate` and `failed` are different things** and each is a different
 * sentence. Folding them would mean telling somebody their build is current when
 * nothing was asked, which is the one lie this feature could tell.
 *
 * ⛔⛔ **THERE IS NO `refused` HERE, AND THAT IS THE POINT.** Rust's
 * `UpdateCheck::Refused` is a real and distinct answer — it is what stops the
 * "last checked" stamp being written — but it has no *phase*, because it is only
 * ever the launch check meeting a toggle that is off. Giving it one meant the
 * panel drew "Nothing was contacted." as a live status under a hint that already
 * said "Off.". ⚠ The distinction is enforced by `check()` returning before the
 * stamp, not by a sentence on the screen; `updates.test.ts` is what proves the
 * two answers are still handled differently.
 */
export type UpdatePhase =
  /** Nothing has been asked. ⚠ The state a fresh install stays in for ever unless somebody acts. */
  | { readonly kind: 'idle' }
  | { readonly kind: 'checking' }
  /** ⛔ Asked, answered, and there is nothing newer. Never shown for a refusal. */
  | { readonly kind: 'upToDate' }
  /**
   * ⛔⛔ **`reason` IS WHAT DECIDES WHETHER A MODAL APPEARS OVER THE APP.**
   *
   * ▶ A launch check that finds something is drawn by `UpdatePrompt` -- a
   * dialog, over everything, because nothing else on screen asked a question.
   * A *pressed* check is drawn inline in Settings, where the producer is
   * already looking and a modal would be an interruption they just requested
   * the answer to.
   *
   * ⚠ **Carried on the phase rather than kept beside it.** The offer and the
   * reason it exists arrive in the same instant and are meaningless apart; two
   * pieces of store state would be two things to keep in step, and the one that
   * went stale would put a dialog over a producer who pressed a button.
   */
  | { readonly kind: 'found'; readonly offer: UpdateOffer; readonly reason: CheckReason }
  /**
   * ⛔⛔ **AND `installing` CARRIES THE REASON TOO, FOR THE SAME REASON.**
   *
   * ⛔ It did not, and the consequence was the exact interruption the note
   * above forbids: `UpdatePrompt` drew its full-screen scrim for **any**
   * `installing`, so pressing *Install* on an inline check in Settings threw a
   * modal over the application — on top of `UpdatesSection`'s own busy line,
   * which was rendering at the same moment.
   *
   * ⚠ Carried rather than remembered: `installUpdate` takes it off the offer
   * it is installing, so neither caller has to pass it and neither can pass the
   * wrong one.
   */
  | { readonly kind: 'installing'; readonly reason: CheckReason }
  /** ⚠ The reason is shown. A failed check with no reason reads as a broken button. */
  | { readonly kind: 'failed'; readonly reason: string };

interface UpdatesState {
  readonly phase: UpdatePhase;
  /**
   * The manifest URL, read from Rust.
   *
   * ⚠ `null` until it has been read, and outside Tauri for ever. The panel
   * draws the disclosure without it rather than hiding the disclosure.
   */
  readonly endpoint: string | null;
}

export const useUpdates = create<UpdatesState>(() => ({
  phase: { kind: 'idle' },
  endpoint: null,
}));

/** ⚠ Module scope, so two panels opening cannot start two round trips. */
let endpointPending: Promise<void> | undefined;

/**
 * Reads the disclosed endpoint, once.
 *
 * ⛔ From Rust rather than written here: § F-32 requires the URL to be
 * disclosed, and a second copy in TypeScript is the copy that goes stale — on
 * the screen whose entire job is to be accurate about what the application
 * contacts.
 */
export function loadUpdateEndpoint(): Promise<void> {
  endpointPending ??= callBackendResult<string>('update_endpoint').then(({ value }) => {
    useUpdates.setState({ endpoint: value ?? null });
  });
  return endpointPending;
}

/**
 * ⛔ Asks Rust whether there is a newer build.
 *
 * ⚠ `reason` is passed, but it is **not** the permission — Rust reads the
 * stored flag itself. Passing `'pressed'` from a page that nobody pressed would
 * still be a lie, and it would still open the socket; what stops that is that
 * this function has two callers and both are named in the module header.
 */
/** Why a check happened -- and, for a `found`, how its offer is drawn. */
export type CheckReason = 'pressed' | 'launch';

async function check(reason: CheckReason): Promise<void> {
  useUpdates.setState({ phase: { kind: 'checking' } });
  const { value, error } = await callBackendResult<UpdateCheck>('update_check', { reason });

  if (error !== undefined) {
    useUpdates.setState({ phase: { kind: 'failed', reason: error } });
    return;
  }
  if (value === undefined) {
    // ⚠ No backend — `vite dev`, Playwright. Back to idle rather than to a
    // failure: there is nothing wrong, there is simply nothing to ask.
    useUpdates.setState({ phase: { kind: 'idle' } });
    return;
  }

  if (value.kind === 'refused') {
    // ⛔⛔ **BACK TO IDLE, AND THE PANEL SAYS NOTHING.**
    //
    // ▶ `Refused` is only ever the answer to the *launch* check with the toggle
    // off — `may_check` allows every press — so it is not news. It is what the
    // toggle two lines above it already says, and it happened on a launch the
    // producer did not ask anything of.
    //
    // ⚠ It used to set a `refused` phase, which the panel drew as a
    // `role="status"` line reading *"Nothing was contacted."* directly under a
    // hint that already begins *"Off."* So opening Settings on a fresh install
    // announced, as a live result, the outcome of something nobody did. The
    // module header's promise — "a producer who has never opted in and never
    // pressed anything sees nothing at all" — was false in the shipped app.
    //
    // ⛔ **The refusal is still not an "up to date".** Falling through to
    // `idle` is what keeps the stamp below unwritten: the one lie this feature
    // could tell is claiming to have reached the internet on a day it did not,
    // and that is enforced here by *returning before* the stamp, not by which
    // sentence is drawn.
    useUpdates.setState({ phase: { kind: 'idle' } });
    return;
  }

  // ⛔ Recorded only when a request actually happened. A "last checked" stamp
  // written by a refusal would say the application contacted the internet on a
  // day it did not, on the screen that promises it did not.
  usePreferences.getState().update({ updateLastChecked: new Date().toISOString() });

  useUpdates.setState({
    phase:
      value.kind === 'found' ? { kind: 'found', offer: value.offer, reason } : { kind: 'upToDate' },
  });
}

/** The producer pressed *Check for updates*. */
export function checkForUpdates(): Promise<void> {
  return check('pressed');
}

/**
 * The launch check — the opt-in one.
 *
 * ⛔ **Called once, from the startup path, and it asks every time.** ⚠ Deciding
 * here whether the flag is on would put the charter's rule in the page; Rust
 * reads the document and answers `refused`, which is what makes a tampered
 * front end unable to open the socket. See `wavelyne_app::update::may_check`.
 */
export function checkAtLaunch(): Promise<void> {
  return check('launch');
}

/**
 * ⛔ Installs the update the producer was shown.
 *
 * ⚠ **On Windows the application does not come back from this call** — the
 * installer exits it. So the phase is set *before* the await, or the last thing
 * on screen would be a button that looks unpressed.
 */
export async function installUpdate(): Promise<void> {
  // ⛔ **The reason travels with the offer being installed.** Whether this
  // becomes a modal or an inline line was decided when the check was made, not
  // when *Install* was pressed. ⚠ `'pressed'` for anything else is the
  // conservative half: it draws inline, and an inline line over a producer who
  // was expecting a dialog is a smaller wrong than a scrim over one who was not.
  const current = useUpdates.getState().phase;
  const reason: CheckReason = current.kind === 'found' ? current.reason : 'pressed';
  useUpdates.setState({ phase: { kind: 'installing', reason } });
  const { error } = await callBackendResult<null>('update_install');
  if (error !== undefined) {
    useUpdates.setState({ phase: { kind: 'failed', reason: error } });
  }
}
