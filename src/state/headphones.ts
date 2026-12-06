/**
 * ⛔⛔ **HEADPHONE CORRECTION, AS THE PAGE HOLDS IT** — TASK-868 (the owner,
 * 2026-11-14: *"on master - headphones toggle for picking your headphones that
 * you own and it tuning the master to your headphones type so mixes sound good
 * everywhere"*).
 *
 * ▶ The page holds what to SHOW and nothing else: whether the correction is on,
 * and the name of what is playing. The curve's numbers stay in the backend, and
 * every rule is the backend's — that what is corrected is only what is heard,
 * never a render (`wavelyne_app::headphones`, `wavelyne_audio::correction`).
 *
 * ⛔⛔ **A curve file of the producer's own, only** (2026-12-05 night, the owner's *"Your own
 * curve file only"*): no model list and no download (Sonarworks' US 10,021,484 B2;
 * `docs/legal/decisions-2026-12-05.md` § 15).
 *
 * ⚠ **The machine's, not the project's.** It is not in the seam, the history
 * or a room: the headphones are the listener's.
 */

import { create } from 'zustand';

import type { CurveRefusal } from '../bindings/CurveRefusal';
import type { HeadphoneAnswer } from '../bindings/HeadphoneAnswer';
import type { HeadphoneView } from '../bindings/HeadphoneView';
import { callBackend } from '../lib/backend';

/** What went wrong with the last file, for the dialog to say. */
export type HeadphoneProblem =
  { readonly kind: 'unreadable' } | { readonly kind: 'refused'; readonly refusal: CurveRefusal };

interface Headphones {
  /** The correction as the backend last said it stands; `null` until asked. */
  readonly view: HeadphoneView | null;
  /** A file is being chosen. */
  readonly busy: boolean;
  /** What went wrong last, until the next try. */
  readonly problem: HeadphoneProblem | null;
}

export const useHeadphones = create<Headphones>(() => ({
  view: null,
  busy: false,
  problem: null,
}));

function show(view: HeadphoneView | undefined): void {
  if (view !== undefined) useHeadphones.setState({ view });
}

/** Asks how the correction stands. */
export async function loadHeadphones(): Promise<void> {
  show(await callBackend<HeadphoneView>('headphones_state'));
}

/** The key. Heard at once; no plan is rebuilt. */
export async function setHeadphonesOn(on: boolean): Promise<void> {
  show(await callBackend<HeadphoneView>('headphones_set_on', { on }));
}

/** Zero latency, or linear phase. */
export async function setHeadphonesPhase(linearPhase: boolean): Promise<void> {
  show(await callBackend<HeadphoneView>('headphones_set_phase', { linearPhase }));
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
    case 'unreadable':
      useHeadphones.setState({ busy: false, problem: { kind: answer.outcome } });
      break;
    case 'refused':
      useHeadphones.setState({
        busy: false,
        problem: { kind: 'refused', refusal: answer.refusal },
      });
      break;
    // ⚠ Not a problem: the producer closed the picker.
    case 'cancelled':
      useHeadphones.setState({ busy: false });
      break;
  }
  return answer.outcome;
}

/** A curve file of the producer's own, through the system's picker. No network. */
export async function loadHeadphoneFile(): Promise<HeadphoneAnswer['outcome'] | undefined> {
  useHeadphones.setState({ busy: true, problem: null });
  return settle(await callBackend<HeadphoneAnswer>('headphones_load'));
}

/** Test seam. */
export function resetHeadphonesForTest(): void {
  useHeadphones.setState({ view: null, busy: false, problem: null });
}
