/**
 * ⛔⛔ **LIVE LISTENING, THE PAGE'S SIDE** — Phase M5, TASK-405 (Handscore's PRD FR-157, FR-162,
 * FR-163, FR-165; its TASK-258, TASK-261).
 *
 * The bridge's input — open or not, its meter, its silence, the tuner, a calibration, a chord —
 * asked for (`listen_status`) while it is open; the inputs to choose from; the input opened and
 * closed for a purpose; A4 and the tuner's strings; a latency calibrated and kept.
 *
 * ⛔ **The light is the bridge's `open`, never the page's wish.** Every reading comes from the
 * bridge, and while its input is open the page keeps asking — which is also what keeps it open:
 * the bridge's watchdog closes an input nobody asks about within 3 s, so a page that stops (a
 * crash, a reload) can never leave a microphone listening. **Who may take or close the input is
 * the bridge's to say**: the Listen dialog's opening leaves a lesson's input alone, and a close
 * names whose input it closes.
 *
 * ⛔ **No audio is ever saved** (TASK-405): the page only reads statuses — a peak, a silence, a
 * note, a chord, a latency — and never a sample. Nothing here asks for one, and nothing here keeps
 * one.
 *
 * ▶ **Carried from Freally Handscore's `src/state/listen.ts` at `7949472`**, every command name
 * and argument shape unchanged (the bridge answers Handscore's exact envelope through
 * `lib/ipc.ts`). ⚠ One change: Handscore said a refusal in its session's toast (`said`), and
 * Wavelyne has no such toast — so the store keeps it as **`problem`**: the bridge's own refusal,
 * or `bridge.unavailable` when nothing answered, set by the command that was refused and cleared
 * by the next one answered (`clearListenProblem` lets it go by hand). The status poll never sets
 * it: a refused `listen_status` reads as closed, as in Handscore.
 */

import { create } from 'zustand';

import type { ListenKind } from '../../bindings/score';
import { localDay } from '../../lessons/lessonClock';
import {
  CLOSED,
  type CalibrationMethod,
  type ListenDevices,
  type ListenPurpose,
  type ListenSettings,
  type ListenStatus,
  type Settling,
  type TunerStrings,
} from '../lib/bridge-types';
import { invoke, refusalOf, type BridgeError, type InvokeArgs } from '../lib/ipc';

export { A4_RANGE, CLOSED } from '../lib/bridge-types';

/** How long exact zeros last before the page says why it may hear nothing (ms, PRD FR-157). */
export const SILENT_MS = 1500;

interface ListenStore {
  /** The bridge's last word: the light, the meter, the silence. */
  status: ListenStatus;
  /** The clip light: lit by any status that clipped, held until it is pressed. */
  clipped: boolean;
  /** The inputs to choose from and the settings (`null` until asked). */
  devices: ListenDevices | null;
  /** What the input is open for on this page's asking (`null`: nothing). */
  wanted: ListenPurpose | null;
  /**
   * ⛔ Why the last command was not answered — the bridge's own refusal, or `bridge.unavailable`
   * when nothing answered — or `null` once one is. Handscore's toast, kept for the page to say.
   */
  problem: BridgeError | null;
}

export const useListen = create<ListenStore>(() => ({
  status: CLOSED,
  clipped: false,
  devices: null,
  wanted: null,
  problem: null,
}));

/** How often the status is asked for while the Listen dialog shows its meter (ms) … */
export const POLL_MS = 80;
/** … and otherwise while the input is open: the light, and the bridge's watchdog fed well inside
 * its 3 s. */
export const IDLE_POLL_MS = 250;

let timer: ReturnType<typeof setTimeout> | null = null;
/** The poller is running: an ask in flight or the next one waiting. Never two. */
let polling = false;
/** The Listen dialogs showing (its meter wants the quicker poll). */
let watching = 0;

/** `command` was refused: why, kept for the page to say (Handscore's `said`). */
function refused(error: unknown, command: string): void {
  useListen.setState({ problem: refusalOf(error, command) });
}

/** A command answered: the last refusal is no longer the news. */
function answeredFine(): void {
  if (useListen.getState().problem !== null) useListen.setState({ problem: null });
}

function take(status: ListenStatus): void {
  useListen.setState((s) => ({
    status,
    clipped: status.open && (s.clipped || status.clip),
  }));
  if (status.open && !polling) {
    polling = true;
    void poll();
  }
}

async function poll(): Promise<void> {
  try {
    await refreshListen();
  } finally {
    if (useListen.getState().status.open) {
      timer = setTimeout(() => void poll(), watching > 0 ? POLL_MS : IDLE_POLL_MS);
    } else {
      polling = false;
      timer = null;
    }
  }
}

/** The bridge's input, asked now. A refusal (nothing behind the page) reads as closed. */
export async function refreshListen(): Promise<void> {
  let status: ListenStatus;
  try {
    status = await invoke<ListenStatus>('listen_status');
  } catch {
    status = CLOSED;
  }
  take(status);
}

/** The Listen dialog shows (`true`) or goes (`false`): its meter is asked for quicker. */
export function watchListen(on: boolean): void {
  watching = Math.max(0, watching + (on ? 1 : -1));
}

/**
 * The page has come up: the input as the bridge has it — and if it is open with nothing on this
 * page having asked for it (a page before this one opened it), closed.
 */
export async function startListen(): Promise<void> {
  await refreshListen();
  const { status, wanted } = useListen.getState();
  if (status.open && wanted === null) await closeListening();
}

/** The bridge's answer to an open or a close: the light, and what the input is open for now. */
function answered(status: ListenStatus): void {
  take(status);
  useListen.setState({ wanted: status.open ? status.purpose : null });
}

/**
 * Open the input for `purpose` (listening for `kind`, or the purpose's own); whether it was
 * asked. Open already, the bridge moves its purpose and kind — or, a lesson listening, leaves it
 * the lesson's.
 */
export async function openListening(purpose: ListenPurpose, kind?: ListenKind): Promise<boolean> {
  useListen.setState({ wanted: purpose });
  try {
    answered(await invoke<ListenStatus>('listen_open', kind ? { purpose, kind } : { purpose }));
    answeredFine();
    return true;
  } catch (error) {
    useListen.setState({ wanted: null });
    refused(error, 'listen_open');
    return false;
  }
}

/**
 * Close the input — with `purpose`, only if it is open for it (the bridge decides: the Listen
 * dialog's closing never closes a lesson's listening, nor a lesson's the dialog's).
 */
export async function closeListening(purpose?: ListenPurpose): Promise<void> {
  try {
    answered(
      await (purpose
        ? invoke<ListenStatus>('listen_close', { purpose })
        : invoke<ListenStatus>('listen_close')),
    );
    answeredFine();
  } catch (error) {
    refused(error, 'listen_close');
  }
}

/** The bridge opened its input for a lesson (a run heard, a take rapped): the light read, and
 * kept on by asking. */
export function lessonInputOpened(): void {
  useListen.setState({ wanted: 'lesson' });
  void refreshListen();
}

/** The bridge closed the lesson's input (the run judged, the take timed): the light read again. */
export function lessonInputClosed(): void {
  if (useListen.getState().wanted === 'lesson') useListen.setState({ wanted: null });
  void refreshListen();
}

/**
 * Ask `command` until it no longer answers `{ settling }` — a take heard, its last notes still on
 * their way (PRD FR-164) — waiting as long as it says between asks; `null` when `still()` says
 * the take is no longer wanted after a wait (halted, another step opened). ⚠ A refusal is the
 * caller's: it rejects, as `invoke` does.
 */
export async function untilSettled<T extends object>(
  command: string,
  args?: InvokeArgs,
  still: () => boolean = () => true,
): Promise<T | null> {
  for (;;) {
    const answer = await invoke<T | Settling>(command, args);
    if (!('settling' in answer)) return answer;
    await new Promise<void>((done) => setTimeout(done, answer.settling));
    if (!still()) return null;
  }
}

/** The settings as the bridge kept them. */
function keepSettings(settings: ListenSettings): void {
  useListen.setState((s) => ({ devices: s.devices && { ...s.devices, settings } }));
}

/** A4 (415–466 Hz) or the tuner's strings (`null`: chromatic) chosen and kept; the open input
 * hears it from its next block. */
export async function tune(set: { a4?: number; strings?: TunerStrings | null }): Promise<void> {
  try {
    keepSettings(await invoke<ListenSettings>('listen_set', set));
    answeredFine();
  } catch (error) {
    refused(error, 'listen_set');
  }
}

/** A latency calibration started (PRD FR-162): eight clicks, looped back or played along with;
 * the status follows it. */
export async function calibrate(method: CalibrationMethod): Promise<void> {
  useListen.setState({ wanted: 'calibrate' });
  try {
    answered(await invoke<ListenStatus>('listen_calibrate', { method }));
    answeredFine();
  } catch (error) {
    refused(error, 'listen_calibrate');
  }
}

/** The latency measured, kept for this input on this computer, and taken off every detection
 * from now on. */
export async function keepCalibration(): Promise<void> {
  try {
    keepSettings(
      await invoke<ListenSettings>('listen_calibrate_keep', { today: localDay(new Date()) }),
    );
    answeredFine();
    await refreshListen();
  } catch (error) {
    refused(error, 'listen_calibrate_keep');
  }
}

/** The inputs to choose from, and the settings, asked now. */
export async function loadDevices(): Promise<void> {
  try {
    useListen.setState({ devices: await invoke<ListenDevices>('listen_devices') });
    answeredFine();
  } catch (error) {
    refused(error, 'listen_devices');
  }
}

/** The input: a device (`null`, the system's default) and its channel (`null`, every channel
 * mixed). Open now, it opens again on it. */
export async function chooseInput(device: string | null, channel: number | null): Promise<void> {
  try {
    keepSettings(await invoke<ListenSettings>('listen_set', { device, channel }));
    answeredFine();
  } catch (error) {
    refused(error, 'listen_set');
  }
}

/** The clip light pressed: cleared. */
export function clearListenClip(): void {
  useListen.setState({ clipped: false });
}

/** The refusal said and read: let go. */
export function clearListenProblem(): void {
  useListen.setState({ problem: null });
}

/** For the tests: no poller, nothing asked. */
export function resetListen(): void {
  if (timer !== null) clearTimeout(timer);
  timer = null;
  polling = false;
  watching = 0;
  useListen.setState({
    status: CLOSED,
    clipped: false,
    devices: null,
    wanted: null,
    problem: null,
  });
}
