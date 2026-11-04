/**
 * The first-run agreement gate — § F-27.
 *
 * ⛔ **The text comes from `EULA.md` itself.** Never a second copy pasted into a
 * component: that is exactly how a file and a dialog start disagreeing, and the
 * dialog is the one a user reads while the file is the one a lawyer does.
 *
 * ⛔ **Acceptance is recorded against a hash of that text**, so a *materially
 * changed* agreement asks again. That is the promise the EULA itself makes, and
 * it has to be true.
 *
 * ## ⚠ Why this is front-end code and `crates/wavelyne-app/src/eula.rs` is not
 *
 * The roadmap names a Rust module. It is not here, and the reason is the rule
 * the roadmap cares about more: **one reader of the file, one implementation of
 * the hash.** Rust would have to `include_str!` the agreement and hash it, the
 * front end would have to read it to render it, and the two hashes would have
 * to agree for ever — two answers to "has the agreement changed?", which Build
 * Philosophy §5 says will eventually disagree. Vite inlines the same file the
 * repository ships, acceptance lives in the same per-machine document as every
 * other preference, and there is one place that decides.
 *
 * ⚠ The hash is **FNV-1a, not SHA-256**, and that is deliberate rather than
 * lazy: it answers "is this the same text I showed last time?" about our own
 * file. It is not a signature and nothing security-relevant rests on it — an
 * attacker who can edit `preferences.json` can equally edit a stored SHA.
 */

import agreementText from '../../EULA.md?raw';

import { create } from 'zustand';

import { buildVersion } from './build';
import { usePreferences } from './preferences';

/** The agreement, exactly as the repository ships it. */
export const EULA_TEXT: string = agreementText;

/**
 * FNV-1a, 64-bit, as a hex string.
 *
 * ⚠ `BigInt` rather than two 32-bit halves. The 32-bit version of this is the
 * one everybody writes and it collides on realistic inputs; a legal record that
 * silently fails to notice a changed agreement is the one failure this must not
 * have.
 */
export function hashOf(text: string): string {
  const PRIME = 1099511628211n;
  const MASK = (1n << 64n) - 1n;
  let hash = 14695981039346656037n;
  for (let index = 0; index < text.length; index += 1) {
    hash = ((hash ^ BigInt(text.charCodeAt(index))) * PRIME) & MASK;
  }
  return hash.toString(16).padStart(16, '0');
}

/** The hash of the agreement this build ships. */
export const EULA_HASH: string = hashOf(EULA_TEXT);

/** What a machine remembers about the agreement. */
export interface EulaAcceptance {
  /** The hash of the text that was agreed to. */
  readonly versionHash: string;
  /** When, as epoch milliseconds. */
  readonly acceptedAt: number;
  /** Which build it was agreed in, for a support conversation. */
  readonly appVersion: string;
}

/**
 * Is `eula` an acceptance of **this** agreement?
 *
 * ⛔ The hash has to match. An acceptance of an older text is not an acceptance
 * of this one — that is the whole point of storing the hash rather than a flag.
 */
const acceptsThis = (state: { readonly eula: EulaAcceptance | null }): boolean =>
  state.eula?.versionHash === EULA_HASH;

/** Has this machine accepted this agreement? — a component's, re-rendered as it changes. */
export function useEulaAccepted(): boolean {
  return usePreferences(acceptsThis);
}

/**
 * Has this machine accepted this agreement? — read now, outside a component
 * (`state/reopen.ts`' wait for *Agree*). The hook's rule, the same one place.
 */
export function eulaAccepted(): boolean {
  return acceptsThis(usePreferences.getState());
}

/** Records acceptance of the agreement this build ships. */
export function acceptEula(): void {
  // ⛔ Read here rather than taken as an argument. This goes into a legal
  // record, and a caller that had not finished its own `build_info` fetch was
  // quietly writing `"unknown"` into one.
  const appVersion = buildVersion();
  usePreferences.getState().update({
    eula: { versionHash: EULA_HASH, acceptedAt: Date.now(), appVersion },
  });
}

/**
 * Withdraws acceptance.
 *
 * ⚠ *Decline* is not a penalty and costs nothing already saved (§ F-27). It
 * leaves the application inert with the agreement reopenable, and accepting
 * later makes it usable immediately.
 */
export function declineEula(): void {
  usePreferences.getState().update({ eula: null });
}

/**
 * Reopening the agreement from Settings → About.
 *
 * ⚠ A separate flag from acceptance, because reading the agreement again is
 * not the same act as agreeing to it — § F-27 requires it to be reopenable *at
 * any time*, including by somebody who already agreed years ago.
 */
interface ViewerState {
  readonly viewing: boolean;
  readonly setViewing: (viewing: boolean) => void;
}

const useViewer = create<ViewerState>((set) => ({
  viewing: false,
  setViewing: (viewing) => {
    set({ viewing });
  },
}));

/** Is the agreement open for reading? */
export function useAgreementOpen(): boolean {
  return useViewer((state) => state.viewing);
}

/** Opens the agreement for reading. */
export function viewAgreement(): void {
  useViewer.getState().setViewing(true);
}

/** Closes it again. */
export function closeAgreement(): void {
  useViewer.getState().setViewing(false);
}
