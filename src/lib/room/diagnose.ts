/**
 * ⛔⛔ **WHY A CONNECTION DID NOT FORM — TASK-104, FR-C09.**
 *
 * ▶ **Roadmap TASK-104:** *"⛔ **No spinner-forever state.** Name the actual
 * cause — symmetric NAT, a blocked port, a firewall, a carrier-grade NAT — and
 * offer the TURN credentials field. Say up front that roughly one pair in ten
 * will need it."*
 *
 * ## ⛔ This file decides nothing
 *
 * ⚠ **Every rule is in `crates/wavelyne-link/src/diagnose.rs`**, where the
 * symmetric-NAT test is a real measurement over candidate lines and has its own
 * gates. ▶ A second implementation here would be the copy without
 * `two_mappings_for_one_local_port_is_symmetric_nat` in front of it — and this
 * project has fourteen recorded instances of exactly that going wrong.
 *
 * ⚠ **So this is a call and a two-line split**, and the only judgement it makes
 * is what to say when the sidecar is not there at all.
 */

import { callBackendResult } from '../backend';

import type { PeerProblem } from './peer';

/**
 * ⛔ **Every cause there is.** ⚠ `Cause::as_str` in Rust for the first six, plus
 * the three this side can decide alone. The locale gate proves each one resolves
 * in all eighteen catalogues.
 */
export const CAUSES = [
  'connected',
  'noNetwork',
  'noStun',
  'symmetricNat',
  'unreachable',
  'relaying',
  /** ⚠ This side's own: gathering never finished, so there is nothing to read. */
  'gathering',
  /** ⚠ This side's own: the webview has no WebRTC at all. */
  'noWebrtc',
  /** ⚠ This side's own: the sidecar could not be asked. */
  'unknown',
] as const;

/**
 * ⛔ **What went wrong.** ⚠ `Cause::as_str` in Rust, by name — the locale key is
 * built from it, so `TEMPLATED_GROUPS` registers the whole set and a cause added
 * in Rust without a translation is a red gate rather than a key drawn on screen.
 *
 * ⚠ **Derived from [`CAUSES`] rather than written beside it.** The two were a
 * union and an array, spelled out twice; missing the second silently narrowed
 * `read`'s validation so every unlisted cause became `unknown`.
 */
export type Cause = (typeof CAUSES)[number];

/** ⛔ A named cause, and whether a relay is the thing that would fix it. */
export interface Diagnosis {
  readonly cause: Cause;
  /**
   * ⛔⛔ **WHETHER TO OFFER THE TURN FIELD.**
   *
   * ⚠ **Not every failure is a TURN failure.** A producer with no network who is
   * told to enter relay credentials has been given a task that cannot work, and
   * will ignore the advice the next time it is right. ▶ `Cause::turn_would_help`
   * decides, once, in Rust.
   */
  readonly turnWouldHelp: boolean;
}

/**
 * ⛔ **What this side already knows**, without asking anybody.
 *
 * ⚠ These three are failures of *this machine* — gathering that never finished,
 * a webview with no WebRTC — and there is no SDP to read for them, so there is
 * nothing for the sidecar to measure.
 */
const OURS: Readonly<Record<PeerProblem, Cause>> = {
  gathering: 'gathering',
  noOffer: 'noNetwork',
  noWebrtc: 'noWebrtc',
  badSdp: 'unknown',
  // ⚠ **Not a network fault at all** — the link was fine and the project could
  // not be read. There is nothing for the sidecar to measure, and offering a
  // connection diagnosis for it would send a producer to look at their router.
  projectFailed: 'unknown',
};

/**
 * ⛔⛔ **NAME THE CAUSE.**
 *
 * `ours` is a failure this side already identified, or `null` to have the
 * sidecar read the evidence in `sdp`.
 *
 * ⚠ **Only ever asked about a link that did NOT form**, so `connected` goes to
 * the sidecar as `false`. Every caller passed `false`; a parameter that is one
 * value everywhere is a question nobody is asking.
 */
export async function diagnose(ours: PeerProblem | null, sdp: string): Promise<Diagnosis> {
  if (ours !== null) {
    const cause = OURS[ours];
    // ⚠ A relay cannot help with any of this side's own failures: there is no
    // network path to relay over yet.
    return { cause, turnWouldHelp: false };
  }

  const answer = await callBackendResult<string>('room_diagnose', { connected: false, sdp });
  if (answer.error !== undefined || answer.value === undefined) {
    // ⛔ **Still not a spinner.** A sidecar that could not be reached is itself a
    // fact worth saying, and `unknown` has a sentence of its own.
    return { cause: 'unknown', turnWouldHelp: false };
  }
  return read(answer.value);
}

/**
 * ⚠ **A split, not a parse.** These two lines came from this machine's own
 * sidecar, so they are read rather than validated — see `relay.ts`'s
 * `parseRouted` for the same distinction.
 */
export function read(said: string): Diagnosis {
  const [name = '', helps = ''] = said.split('\n');
  const cause = (CAUSES as readonly string[]).includes(name) ? (name as Cause) : 'unknown';
  return { cause, turnWouldHelp: helps === 'true' };
}
