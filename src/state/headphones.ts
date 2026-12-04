/**
 * ⛔⛔ **HEADPHONE CORRECTION, AS THE PAGE HOLDS IT** — TASK-868 (the owner,
 * 2026-11-14: *"on master - headphones toggle for picking your headphones that
 * you own and it tuning the master to your headphones type so mixes sound good
 * everywhere"*).
 *
 * ▶ The page holds what to SHOW and nothing else: whether the correction is on,
 * the name of what is playing, and the list of model names. The curve's numbers
 * stay in the backend, and every rule is the backend's — which model has an
 * address, whether a curve may be downloaded, and that what is corrected is
 * only what is heard, never a render (`wavelyne_app::headphones`,
 * `wavelyne_audio::correction`).
 *
 * ⚠ **The machine's, not the project's.** It is not in the seam, the history
 * or a room: the headphones are the listener's.
 */

import { create } from 'zustand';

import type { CurveRefusal } from '../bindings/CurveRefusal';
import type { HeadphoneAnswer } from '../bindings/HeadphoneAnswer';
import type { HeadphoneView } from '../bindings/HeadphoneView';
import { callBackend } from '../lib/backend';
import { usePreferences } from './preferences';

/** What went wrong with the last pick or file, for the dialog to say. */
export type HeadphoneProblem =
  | { readonly kind: 'unreachable' }
  | { readonly kind: 'notListed' }
  | { readonly kind: 'unreadable' }
  | { readonly kind: 'refused'; readonly refusal: CurveRefusal };

interface Headphones {
  /** The correction as the backend last said it stands; `null` until asked. */
  readonly view: HeadphoneView | null;
  /** Every model a curve is published for, by name; empty until asked. */
  readonly models: readonly string[];
  /** A curve is being fetched, or a file chosen. */
  readonly busy: boolean;
  /** What went wrong last, until the next try. */
  readonly problem: HeadphoneProblem | null;
}

export const useHeadphones = create<Headphones>(() => ({
  view: null,
  models: [],
  busy: false,
  problem: null,
}));

function show(view: HeadphoneView | undefined): void {
  if (view !== undefined) useHeadphones.setState({ view });
}

/** Asks how the correction stands, and — once — for the model names. */
export async function loadHeadphones(): Promise<void> {
  show(await callBackend<HeadphoneView>('headphones_state'));
  if (useHeadphones.getState().models.length === 0) {
    const models = await callBackend<string[]>('headphones_models');
    if (models !== undefined) useHeadphones.setState({ models });
  }
}

/** The key. Heard at once; no plan is rebuilt. */
export async function setHeadphonesOn(on: boolean): Promise<void> {
  show(await callBackend<HeadphoneView>('headphones_set_on', { on }));
}

/** Zero latency, or linear phase. */
export async function setHeadphonesPhase(linearPhase: boolean): Promise<void> {
  show(await callBackend<HeadphoneView>('headphones_set_phase', { linearPhase }));
}

/**
 * ⛔ **The producer's answer to *may curves be downloaded?*** — written to the
 * stored preferences by the backend, which is where the pick reads it, and
 * kept in this window's preferences so Settings shows the same answer.
 */
export async function allowHeadphoneDownloads(allow: boolean): Promise<void> {
  show(await callBackend<HeadphoneView>('headphones_allow_downloads', { allow }));
  usePreferences.getState().update({ headphoneDownloads: allow });
}

/** What an answer means for the page: the new view, or what to say. */
function settle(answer: HeadphoneAnswer | undefined): HeadphoneAnswer['outcome'] | undefined {
  if (answer === undefined) {
    useHeadphones.setState({ busy: false });
    return undefined;
  }
  switch (answer.outcome) {
    case 'set':
      useHeadphones.setState({ view: answer.view, busy: false, problem: null });
      break;
    case 'unreachable':
    case 'notListed':
    case 'unreadable':
      useHeadphones.setState({ busy: false, problem: { kind: answer.outcome } });
      break;
    case 'refused':
      useHeadphones.setState({
        busy: false,
        problem: { kind: 'refused', refusal: answer.refusal },
      });
      break;
    // ⚠ Not a problem: the producer closed the picker, or has not said yes yet.
    case 'cancelled':
    case 'downloadsOff':
      useHeadphones.setState({ busy: false });
      break;
  }
  return answer.outcome;
}

/**
 * ⛔ **A model picked.** The backend fetches its curve only if the stored
 * preference allows it; `downloadsOff` comes back when it does not, and
 * nothing was asked of the network.
 */
export async function pickHeadphones(
  model: string,
): Promise<HeadphoneAnswer['outcome'] | undefined> {
  useHeadphones.setState({ busy: true, problem: null });
  return settle(await callBackend<HeadphoneAnswer>('headphones_pick', { model }));
}

/** A curve file of the producer's own, through the system's picker. No network. */
export async function loadHeadphoneFile(): Promise<HeadphoneAnswer['outcome'] | undefined> {
  useHeadphones.setState({ busy: true, problem: null });
  return settle(await callBackend<HeadphoneAnswer>('headphones_load'));
}

/** Test seam. */
export function resetHeadphonesForTest(): void {
  useHeadphones.setState({ view: null, models: [], busy: false, problem: null });
}
