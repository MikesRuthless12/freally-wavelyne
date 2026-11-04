/**
 * The mock's input (Handscore's PRD FR-157, FR-162, FR-163, FR-165; TASK-405), what the Listen
 * components' tests talk to in place of the bridge's listening: two inputs, a level meter that
 * moves while the input is open, and hooks a test flips — the level, exact zeros, a clip, a steady
 * tone for the tuner, a chord heard, a calibration's scripted result — and detections it injects
 * for the lessons' tests.
 *
 * ⛔ **Never the computer's own microphone**: nothing here hears anything, and nothing here keeps
 * a sample. The rules are the bridge's (`crates/wavelyne-app/src/score/listen.rs`, Handscore's
 * `plugin/src/bridge/listen.rs`): closed until opened for a purpose — a lesson's input left alone
 * by the Listen dialog's opening and closing — its arguments bounded with the same refusals.
 *
 * ⛔ **Carried from Freally Handscore's `src/lib/ipc-mock-listen.ts` at `7949472`** (Phase M5,
 * TASK-405) — a test's stand-in, never imported by the app (Wavelyne's page talks to Wavelyne's
 * bridge, `lib/ipc.ts`, which has no mock). ▶ What changed, and why:
 *
 * - **`mockListen()`, the dispatcher.** Handscore's in-page mock (`ipc-mock.ts`) routed every
 *   `invoke` here and kept the calls on `window.__handscore`; it did not come. A test routes its
 *   mocked `invoke` to `mockListen().invoke` instead (`vi.mock('…/lib/ipc')`), which keeps the
 *   calls, refuses a bad argument as the bridge does (`bridge.badArgs`, its command named) and
 *   answers a copy. ⚠ `listenCommand` throws that refusal itself, where Handscore's threw the
 *   string `'badArgs'` for `ipc-mock.ts` to turn into it.
 * - **The course ids are written out** (`COURSES`) rather than read from Handscore's 732 KB
 *   `ipc-lessons.json`, of which this read only the fifteen keys; **`argsOf`** is the drum-machine
 *   mock's, inlined.
 * - The sidechain switch stays (`listenSidechain`): Wavelyne is never inside a host and its
 *   bridge answers `sidechain: false`, but the shape is Handscore's and the page keeps the branch.
 */

import type { ListenKind } from '../../bindings/score';
import {
  A4_RANGE,
  CLOSED,
  NO_CALIBRATION,
  type CalibrationMethod,
  type CalibrationStatus,
  type ChordHeard,
  type InputDevice,
  type ListenDevices,
  type ListenPurpose,
  type ListenSettings,
  type ListenStatus,
  type TunerReading,
  type TunerStrings,
} from '../lib/bridge-types';
import { BridgeRefusal, type InvokeArgs } from '../lib/ipc';

/** The courses a switch may name: the lesson engine's fifteen (`core::lessons`). */
const COURSES = new Set([
  'arrangement',
  'bass',
  'classicalguitar',
  'drumkit',
  'ear',
  'fingerdrumming',
  'guitar',
  'lyrics',
  'mixing',
  'piano',
  'rap',
  'reading',
  'rhythm',
  'songwriting',
  'theory',
]);

const PURPOSES: ListenPurpose[] = ['dialog', 'lesson', 'tuner', 'calibrate'];
const KINDS: ListenKind[] = [
  'notes',
  'sung',
  'chords',
  'kit',
  'syllables',
  'onsets',
  'tuner',
  'latency',
];
/** What a purpose listens for when it does not say (`listen::Purpose::kind`). */
const PURPOSE_KIND: Record<ListenPurpose, ListenKind> = {
  dialog: 'notes',
  lesson: 'notes',
  tuner: 'tuner',
  calibrate: 'latency',
};

/** The Listen dialog's own purposes: its input, the tuner, a calibration. */
const DIALOG: readonly ListenPurpose[] = ['dialog', 'tuner', 'calibrate'];

/** The open strings' notes, lowest first (`core::listen::tuner::Strings`). */
const OPEN_STRINGS: Record<TunerStrings, number[]> = {
  guitar: [40, 45, 50, 55, 59, 64],
  bass: [28, 33, 38, 43],
};
/** A calibration's clicks (`listen::CLICKS`), and how long the mock's run takes (ms) — shorter
 * than the bridge's six seconds, so a test waits less. */
const CLICKS = 8;
export const MOCK_CALIBRATION_MS = 1200;

/** What the mock's next calibration measures (a test sets it). */
export interface MockCalibration {
  ms: number;
  spreadMs: number;
  /** Clicks (or onsets) heard back, of eight: fewer than six is refused. */
  found: number;
}

/** The mock's inputs. */
export const MOCK_DEVICES: InputDevice[] = [
  { name: 'Microphone (USB Audio)', channels: 1, default: true },
  { name: 'Line In (Audio Interface)', channels: 2, default: false },
];

/** A detection a test hands the mock (for the lessons' tests): a note (its key) or an onset, and
 * its tick. */
export interface MockDetection {
  what: 'note' | 'onset';
  /** The song's tick it lands on (`null`: the clock stood). */
  tick: number | null;
  midi?: number;
}

export interface ListenMock {
  open: boolean;
  purpose: ListenPurpose | null;
  kind: ListenKind | null;
  /** Inside a host: no devices, a sidechain (Handscore's; never Wavelyne's own bridge). */
  sidechain: boolean;
  settings: ListenSettings;
  /** The level the mocked input plays at (dBFS), its meter moving around it. */
  level: number;
  /** Exact zeros since (`performance.now()`), or `null` while sound comes in. */
  silentSince: number | null;
  /** A clip, said by the next status. */
  clip: boolean;
  /** Detections injected and not yet taken. */
  detections: MockDetection[];
  /** The steady tone the tuner hears (Hz), or `null`: nothing pitched. */
  tone: number | null;
  /** The chord the Listen dialog's input hears, or `null`. */
  chord: ChordHeard | null;
  /** The calibration: its way, when it started (`performance.now()`), the input it measures. */
  calibration: { method: CalibrationMethod; since: number; input: string } | null;
  /** Whether the calibration's result was kept (it is idle again then). */
  kept: boolean;
  /** What the next calibration measures. */
  script: MockCalibration;
}

export function listenState(): ListenMock {
  return {
    open: false,
    purpose: null,
    kind: null,
    sidechain: false,
    settings: { device: null, channel: null, a4: 440, strings: null, courses: {}, latency: {} },
    level: -18,
    silentSince: null,
    clip: false,
    detections: [],
    tone: null,
    chord: null,
    calibration: null,
    kept: false,
    script: { ms: 12.5, spreadMs: 0.4, found: 8 },
  };
}

const isObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === 'object' && v !== null && !Array.isArray(v);

/** The bridge's refusal of an argument it does not take (Handscore's mock threw `'badArgs'`,
 * which its `ipc-mock.ts` turned into this; thrown as the refusal itself here). */
export const BAD_ARGS = 'bridge.badArgs';

function refuse(): never {
  throw new BridgeRefusal({ key: BAD_ARGS });
}

/** A command's arguments, refused when they are not an object of `known` names (Handscore's
 * `ipc-mock-drum-machine.ts`, inlined). */
function argsOf(args: InvokeArgs | undefined, known: string[]): Record<string, unknown> {
  const a = args ?? {};
  if (!isObject(a) || Object.keys(a).some((k) => !known.includes(k))) refuse();
  return a;
}

/** The input open, as its latency is kept. */
function inputKey(state: ListenMock): string {
  const device = state.settings.device ?? MOCK_DEVICES[0]?.name ?? '';
  return state.sidechain
    ? 'sidechain@48000/512'
    : `device:${device}#${state.settings.channel ?? 'all'}@48000/2048`;
}

/** The tuner's reading of the steady tone, as the bridge names it (`TunerReading::view`). */
function tuning(state: ListenMock): TunerReading | null {
  if (state.tone === null || state.kind !== 'tuner') return null;
  const { a4, strings } = state.settings;
  const at = 6900 + 1200 * Math.log2(state.tone / a4);
  const midi = Math.round(at / 100);
  let string: TunerReading['string'] = null;
  if (strings) {
    const notes = OPEN_STRINGS[strings];
    const index = notes.reduce(
      (best, note, i) =>
        Math.abs(at - note * 100) < Math.abs(at - (notes[best] ?? 0) * 100) ? i : best,
      0,
    );
    const open = notes[index] ?? 0;
    string = { strings, index, midi: open, cents: Math.round(at - open * 100) };
  }
  return { hz: state.tone, midi, cents: Math.round(at - midi * 100), clarity: 240, string };
}

/** The calibration now: running until its time is up, then measured — or refused with fewer
 * than six of eight back. */
function calibrationOf(state: ListenMock): CalibrationStatus {
  const run = state.calibration;
  if (!run || state.kept) return NO_CALIBRATION;
  const part = Math.min(1, (performance.now() - run.since) / MOCK_CALIBRATION_MS);
  const { ms, spreadMs, found } = state.script;
  if (part < 1) {
    const sent = Math.floor(part * CLICKS);
    return {
      ...NO_CALIBRATION,
      state: 'running',
      method: run.method,
      sent,
      found: Math.min(sent, found),
    };
  }
  const done = found >= 6;
  return {
    state: done ? 'done' : 'refused',
    method: run.method,
    sent: CLICKS,
    found,
    of: CLICKS,
    ms: done ? ms : null,
    spreadMs: done ? spreadMs : null,
  };
}

/** What the bridge's status reads now: the meter moving around the level while open (its peak
 * linear, as the bridge sends it). */
function status(state: ListenMock): ListenStatus {
  if (!state.open) return { ...CLOSED, calibration: calibrationOf(state) };
  const now = performance.now();
  const silentSince = state.silentSince;
  const silent = silentSince !== null;
  const clip = state.clip && !silent;
  state.clip = false;
  const input = inputKey(state);
  return {
    open: true,
    purpose: state.purpose,
    kind: state.kind,
    peak: silent ? 0 : clip ? 1.05 : 10 ** ((state.level + 6 * Math.sin(now / 350)) / 20),
    clip,
    silentMs: silent ? Math.round(now - silentSince) : 0,
    tuner: silent ? null : tuning(state),
    input,
    latencyMs: state.settings.latency[input]?.ms ?? 0,
    calibration: calibrationOf(state),
    chord: state.purpose === 'dialog' && !silent ? state.chord : null,
  };
}

/**
 * The input opened for `purpose`, listening for `kind` — open already, its purpose and kind move
 * and nothing it heard is let go (a fresh open hears nothing from before); a calibration it is
 * turned from let go.
 */
export function openFor(state: ListenMock, purpose: ListenPurpose, kind: ListenKind): void {
  if (!state.open) state.detections = [];
  if (purpose !== 'calibrate') state.calibration = null;
  state.open = true;
  state.purpose = purpose;
  state.kind = kind;
}

/** Whether the input is open for a lesson: the Listen dialog leaves it the lesson's. */
const lessons = (state: ListenMock) => state.open && state.purpose === 'lesson';

/** Whether `purpose` is the owner's the input is open for: a lesson's, or the Listen dialog's
 * (its input, the tuner, a calibration). */
const owns = (state: ListenMock, purpose: ListenPurpose) =>
  state.purpose === purpose ||
  (state.purpose !== null && DIALOG.includes(state.purpose) && DIALOG.includes(purpose));

/**
 * The input closed — with `purpose`, only if it is open for that purpose's owner. ⛔ Nothing
 * kept: what was heard goes with the input, and a calibration with it.
 */
export function closeFor(state: ListenMock, purpose?: ListenPurpose): void {
  if (purpose !== undefined && !owns(state, purpose)) return;
  state.open = false;
  state.purpose = null;
  state.kind = null;
  state.clip = false;
  state.detections = [];
  state.chord = null;
  state.calibration = null;
}

/** Whether `listen_set`'s arguments are ones the bridge refuses. */
function badSet(state: ListenMock, set: Record<string, unknown>): boolean {
  const { device, channel, a4, strings, courses } = set;
  const movesInput = device !== undefined || channel !== undefined;
  return (
    (movesInput && state.sidechain) ||
    (device !== undefined && device !== null && !MOCK_DEVICES.some((d) => d.name === device)) ||
    (channel !== undefined &&
      channel !== null &&
      !(
        typeof channel === 'number' &&
        Number.isInteger(channel) &&
        channel >= 1 &&
        channel <= 64
      )) ||
    (a4 !== undefined && !(typeof a4 === 'number' && a4 >= A4_RANGE[0] && a4 <= A4_RANGE[1])) ||
    (strings !== undefined && strings !== null && strings !== 'guitar' && strings !== 'bass') ||
    (courses !== undefined &&
      (!isObject(courses) ||
        Object.entries(courses).some(([id, on]) => !COURSES.has(id) || typeof on !== 'boolean')))
  );
}

/** The bridge's Listen commands, or `undefined` for another command; a refusal throws a
 * [`BridgeRefusal`] of [`BAD_ARGS`]. */
export function listenCommand(
  state: ListenMock,
  command: string,
  args: InvokeArgs | undefined,
): unknown {
  switch (command) {
    case 'listen_status':
      return status(state);
    case 'listen_devices':
      return {
        sidechain: state.sidechain,
        devices: state.sidechain ? [] : MOCK_DEVICES,
        settings: state.settings,
      } satisfies ListenDevices;
    case 'listen_set': {
      const set = argsOf(args, ['device', 'channel', 'a4', 'strings', 'courses']);
      if (badSet(state, set)) refuse();
      const { device, channel, a4, strings, courses } = set;
      const settings = state.settings;
      if (device !== undefined) settings.device = device as string | null;
      if (channel !== undefined) settings.channel = channel as number | null;
      if (a4 !== undefined) settings.a4 = a4 as number;
      if (strings !== undefined) settings.strings = strings as TunerStrings | null;
      // A course's Listen is on or not there, as the bridge keeps it.
      if (courses !== undefined)
        for (const [id, on] of Object.entries(courses as Record<string, boolean>)) {
          if (on) settings.courses[id] = true;
          else delete settings.courses[id];
        }
      return settings;
    }
    case 'listen_open': {
      const open = argsOf(args, ['purpose', 'kind']);
      const purpose = open.purpose as ListenPurpose;
      if (!PURPOSES.includes(purpose)) refuse();
      if (open.kind !== undefined && !KINDS.includes(open.kind as ListenKind)) refuse();
      const kind = (open.kind as ListenKind | undefined) ?? PURPOSE_KIND[purpose];
      // A lesson's input is the lesson's: the Listen dialog shows it as it is.
      if (purpose === 'lesson' || !lessons(state)) openFor(state, purpose, kind);
      return status(state);
    }
    case 'listen_close': {
      const { purpose } = argsOf(args, ['purpose']);
      if (purpose !== undefined && !PURPOSES.includes(purpose as ListenPurpose)) refuse();
      closeFor(state, purpose as ListenPurpose | undefined);
      return status(state);
    }
    case 'listen_calibrate': {
      const { method } = argsOf(args, ['method']);
      if (method !== 'loop' && method !== 'playAlong') refuse();
      // A lesson listening: no run, the calibration waits for the input.
      if (lessons(state)) return status(state);
      openFor(state, 'calibrate', method === 'loop' ? 'latency' : 'onsets');
      state.calibration = { method, since: performance.now(), input: inputKey(state) };
      state.kept = false;
      return status(state);
    }
    case 'listen_calibrate_keep': {
      const { today } = argsOf(args, ['today']);
      const measured = calibrationOf(state);
      const run = state.calibration;
      if (
        !(typeof today === 'number' && Number.isInteger(today) && today >= 0) ||
        measured.state !== 'done' ||
        measured.ms === null ||
        measured.spreadMs === null ||
        !run
      )
        refuse();
      // Only this input's number: the others stay as they were.
      state.settings.latency[run.input] = {
        ms: measured.ms,
        spreadMs: measured.spreadMs,
        method: run.method,
        day: today,
      };
      state.kept = true;
      return state.settings;
    }
    default:
      return undefined;
  }
}

/** The hooks a test drives the mocked input with. */
export interface ListenHooks {
  /** The mocked input: its level (dBFS), exact zeros on or off, a clip. */
  listenInput?: (input: { level?: number; silent?: boolean; clip?: boolean }) => void;
  /** Inside a host (a sidechain, no devices), or not. ⚠ Never Wavelyne's own bridge. */
  listenSidechain?: (on: boolean) => void;
  /** Something heard, for the lessons' tests (only while the input is open). */
  listenDetect?: (detection: MockDetection) => void;
  /** Whether the input is open — the bridge's own state, the light's. */
  listenOpen?: () => boolean;
  /** A steady tone (Hz) the tuner hears, or `null`: nothing pitched. */
  listenTone?: (hz: number | null) => void;
  /** The chord the Listen dialog's input hears, or `null`. */
  listenChord?: (chord: ChordHeard | null) => void;
  /** What the next calibration measures (eight back at 12.5 ms, spread 0.4, until set). */
  listenCalibration?: (script: Partial<MockCalibration>) => void;
}

/** The hooks, onto the test hook. */
export function listenHooks(hooks: ListenHooks, state: ListenMock): void {
  hooks.listenInput = ({ level, silent, clip }) => {
    if (level !== undefined) state.level = level;
    if (silent !== undefined) state.silentSince = silent ? performance.now() : null;
    if (clip) state.clip = true;
  };
  hooks.listenSidechain = (on) => {
    state.sidechain = on;
  };
  hooks.listenDetect = (detection) => {
    if (state.open) state.detections.push(detection);
  };
  hooks.listenOpen = () => state.open;
  hooks.listenTone = (hz) => {
    state.tone = hz;
  };
  hooks.listenChord = (chord) => {
    state.chord = chord;
  };
  hooks.listenCalibration = (script) => {
    state.script = { ...state.script, ...script };
  };
}

/** One ask the mock answered, as Handscore's in-page mock kept them. */
export interface MockCall {
  command: string;
  args?: InvokeArgs;
}

/** A mocked bridge's listening: its state, its hooks, the asks made, and the `invoke` to route
 * a test's mocked `lib/ipc` to. */
export interface ListenBridge {
  readonly state: ListenMock;
  readonly hooks: Required<ListenHooks>;
  readonly calls: MockCall[];
  readonly invoke: <T>(command: string, args?: InvokeArgs) => Promise<T>;
}

/**
 * ⛔ **The dispatcher a test routes `invoke` to** — Handscore's `ipc-mock.ts`, for the listening
 * commands alone: each ask kept, a bad argument refused as the bridge refuses it
 * (`bridge.badArgs`), any other command refused as unknown, and the answer a copy (a test's
 * reading never shares an object with the mock's state, as a real answer never does).
 */
export function mockListen(): ListenBridge {
  const state = listenState();
  const hooks: ListenHooks = {};
  listenHooks(hooks, state);
  const calls: MockCall[] = [];
  return {
    state,
    hooks: hooks as Required<ListenHooks>,
    calls,
    invoke: <T>(command: string, args?: InvokeArgs): Promise<T> => {
      calls.push(args === undefined ? { command } : { command, args });
      let answer: unknown;
      try {
        answer = listenCommand(state, command, args);
      } catch {
        return Promise.reject(new BridgeRefusal({ key: BAD_ARGS, args: { command } }));
      }
      if (answer === undefined)
        return Promise.reject(
          new BridgeRefusal({ key: 'bridge.unknownCommand', args: { command } }),
        );
      return Promise.resolve(structuredClone(answer) as T);
    },
  };
}
