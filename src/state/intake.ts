/**
 * ⛔⛔ **HANDSCORE'S INTAKE, THE PAGE'S HALF** — TASK-362.
 *
 * ▶ A file in the explorer — or one picked with *Import as parts…* — comes in
 * as its parts: its melody, chords and bass (and a `.mid`'s counter-melody) as
 * MIDI tracks named for their role, from the playhead, as one undo step. The
 * drums are left out. ⚠ An audio clip's own menu asks the same of the file
 * behind it, landing its parts from the clip's start ([[importClip]]). Rust reads and hears it on a worker of its own
 * (`crates/wavelyne-app/src/intake.rs`, whose note carries the design); this
 * asks it to start, follows it, and says what it found.
 *
 * ⛔ **Polled while it runs, and only then** — `intake_poll` every
 * [[INTAKE_POLL_MS]], the way Handscore's import asked `import_status`. ⚠ The
 * meter snapshot's conversion courier belongs to the clip conversion, and
 * `app.emit` needs a capability this product does not grant (see
 * `lib/backend.ts`). ⛔ **The poll that finds it finished is the one that lands
 * it**: a `done` answer means the parts are in the project, and the
 * arrangement is told at once.
 *
 * ⚠ **Determinate**: the figure is the job's own step, at a fixed point each;
 * never a spinner. ⚠ **Cancelable**: Cancel lets the job go, Rust drops
 * whatever it brings back, and the project is never touched by it.
 */

import type { TFunction } from 'i18next';
import { create } from 'zustand';

import i18n from '../i18n';
import { listOf } from '../i18n/list';
import { callBackend, callBackendResult } from '../lib/backend';
import { percentOf } from '../components/arrangement/layout';
import { projectChanged, SUBTICKS_PER_TICK } from './arrangement';
import { playheadNow } from './meters';

import type { BrowseEntry } from '../bindings/BrowseEntry';
import type { IntakeRefusal } from '../bindings/IntakeRefusal';
import type { IntakeSaid } from '../bindings/IntakeSaid';
import type { IntakeStart } from '../bindings/IntakeStart';
import type { IntakeStatus } from '../bindings/IntakeStatus';
import type { IntakeStep } from '../bindings/IntakeStep';
import type { PartNames } from '../bindings/PartNames';
import type { PartRole } from '../bindings/PartRole';

/** How often a running import is asked how far it has got. */
export const INTAKE_POLL_MS = 150;

/**
 * A job running, as the bar draws it.
 *
 * ⚠ No job number: which ask the page follows is [[following]]'s, and the bar
 * draws nothing a number would say.
 */
export interface IntakeRunning {
  /** The file's name. */
  readonly name: string;
  readonly step: IntakeStep;
  /** ⛔ The job's own figure, a whole percent — never predicted here. */
  readonly percent: number;
}

/**
 * ⛔ **How the last import ended — one of three, never two at once** (M2's
 * `/simplify`, 2026-10-30: three nullable fields that every writer kept two of
 * at `null`). ⚠ Cleared by [[dismissIntake]].
 */
export type IntakeAnswer =
  /** What an import that landed had to say. */
  | { readonly said: IntakeSaid }
  /** Why the file did not come in. */
  | { readonly refused: IntakeRefusal }
  /** ⚠ The seam's own sentence, when the seam itself refused the ask. */
  | { readonly error: string };

interface IntakeStore {
  /** The job running, or `null`. */
  readonly running: IntakeRunning | null;
  /** How the last one ended, or `null` once it has been read. */
  readonly answer: IntakeAnswer | null;
}

export const useIntake = create<IntakeStore>(() => ({ running: null, answer: null }));

/**
 * ⛔ **What each role is called, in the producer's language** — Handscore's own
 * part names (`score:tabs.*`). Sent with the job, so the tracks are named in
 * the language they were made in, and used for the found list too.
 */
export function partNames(t: TFunction): PartNames {
  return {
    melody: t('score:tabs.melody'),
    counter: t('score:tabs.counter'),
    chords: t('score:tabs.chords'),
    bass: t('score:tabs.bass'),
  };
}

/** ⛔ **Where the parts land: the playhead**, on a whole tick. */
function playheadTick(): number {
  const playhead = playheadNow();
  return playhead === null ? 0 : Math.max(0, Math.floor(playhead.position / SUBTICKS_PER_TICK));
}

let timer: ReturnType<typeof setTimeout> | null = null;
/**
 * ⛔ **Which ask the page follows.** A cancel, or another file, moves it on, so
 * an answer already on its way about the job let go is never shown.
 */
let following = 0;

/** The job asked about again shortly. */
function follow(): void {
  if (timer !== null) clearTimeout(timer);
  timer = setTimeout(() => void ask(), INTAKE_POLL_MS);
}

/** One ask: still running (asked again), landed, or refused. */
async function ask(): Promise<void> {
  timer = null;
  const mine = following;
  const { value, error } = await callBackendResult<IntakeStatus>('intake_poll');
  // ⛔⛔ **A `done` answer is the project's, whoever moved on.** The poll that
  // found the job finished committed its parts, so the arrangement is told
  // even if the page has since asked for another file.
  if (value?.state === 'done') {
    await projectChanged(value.seam);
    // ⛔ **But the bar is the job the page follows now** (review, 2026-10-30:
    // C-7). A job begun while this one landed has drawn its own bar, and
    // writing `running: null` over it lost it, so a newer job's answer wins.
    // ⚠ A Cancel that came too late is not a newer job: the parts are in the
    // project, so what they are is said rather than hidden.
    const newer = mine !== following && useIntake.getState().running !== null;
    if (!newer) useIntake.setState({ running: null, answer: { said: value.said } });
    return;
  }
  if (mine !== following) return;
  if (value === undefined) {
    useIntake.setState(
      error === undefined ? { running: null } : { running: null, answer: { error } },
    );
    return;
  }
  switch (value.state) {
    case 'running': {
      const percent = percentOf(value.permille / 1000);
      const held = useIntake.getState().running;
      // ⚠ Only when it moved: the figure moves three times a job.
      if (held === null || held.step !== value.step || held.percent !== percent) {
        useIntake.setState({ running: { name: value.name, step: value.step, percent } });
      }
      follow();
      return;
    }
    case 'failed':
      useIntake.setState({ running: null, answer: { refused: value.refused } });
      return;
    case 'idle':
      useIntake.setState({ running: null });
      return;
  }
}

/**
 * Starts `command`'s job and follows it.
 *
 * ⚠ **Where the parts land is each door's own**: the playhead for a file, the
 * clip's start — which Rust reads from the project — for a clip.
 */
async function begin(
  command: 'intake_browsed' | 'intake_pick' | 'intake_clip',
  args: object,
): Promise<void> {
  const { value, error } = await callBackendResult<IntakeStart>(command, {
    ...args,
    names: partNames(i18n.t.bind(i18n)),
  });
  if (value === undefined) {
    // ⚠ No backend at all is `error: undefined`: nothing to say, nothing changed.
    if (error !== undefined) useIntake.setState({ answer: { error } });
    return;
  }
  if (value.state === 'cancelled') return;
  if (value.state === 'refused') {
    useIntake.setState({ answer: { refused: value.refused } });
    return;
  }
  following += 1;
  useIntake.setState({
    running: { name: value.name, step: 'reading', percent: 0 },
    answer: null,
  });
  follow();
}

/**
 * ⛔⛔ **A FILE IN THE EXPLORER, IMPORTED AS PARTS.**
 *
 * ⚠ The row's path goes back to Rust, which lets it in only through the record
 * the browser's preview reads by — a folder the producer chose in a native
 * dialog (`Roots::knows`). A folder row is not a file.
 */
export async function importBrowsed(entry: BrowseEntry): Promise<void> {
  if (entry.kind === 'folder') return;
  await begin('intake_browsed', { path: entry.path, atTick: playheadTick() });
}

/**
 * ⛔ **Import as parts…** — the operating system's own picker, offering the six
 * audio formats and `.mid`. ⚠ No path crosses: the producer picks it.
 */
export async function importPicked(): Promise<void> {
  await begin('intake_pick', { atTick: playheadTick() });
}

/**
 * ⛔⛔ **AN AUDIO CLIP, IMPORTED AS PARTS** — the clip menu's door.
 *
 * ⛔ **The clip's id, never a path.** Rust reads the file behind the clip from
 * the project, as *Convert to MIDI* does, and lands the parts from the clip's
 * start — so the playhead is not sent either. The job, the bar and what it
 * says are the explorer's own.
 */
export async function importClip(clip: string): Promise<void> {
  await begin('intake_clip', { clip });
}

/** ⛔ **The import let go**: the project stays as it is. */
export async function cancelIntake(): Promise<void> {
  following += 1;
  if (timer !== null) clearTimeout(timer);
  timer = null;
  useIntake.setState({ running: null });
  await callBackend('intake_cancel');
}

/** ⚠ The producer has read the answer. */
export function dismissIntake(): void {
  useIntake.setState({ answer: null });
}

/** ⚠ **Puts the module back to how it starts** — its follow is module state. */
export function resetIntakeForTest(): void {
  following = 0;
  if (timer !== null) clearTimeout(timer);
  timer = null;
  useIntake.setState({ running: null, answer: null });
}

/** ⛔ **What the bar says while a job runs.** */
export function stepLine(step: IntakeStep, name: string, t: TFunction): string {
  switch (step) {
    case 'reading':
      return t('intake.reading', { name });
    case 'decoding':
      return t('intake.decoding', { name });
    case 'hearing':
      return t('intake.hearing', { name });
  }
}

/**
 * ⛔⛔ **WHAT A LANDED IMPORT SAYS, IN THE PRODUCER'S LANGUAGE** — the parts it
 * found, what it could not hear, and why anything is not there.
 *
 * ⚠ **Worded as it draws**, so a language change re-words it in place.
 */
export function saidLines(said: IntakeSaid, t: TFunction, locale = 'en'): string[] {
  const names = partNames(t);
  const list = (roles: readonly PartRole[]): string =>
    listOf(
      roles.map((role) => names[role]),
      locale,
    );
  const tempo = (bpm: number): string =>
    new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(bpm);
  const lines = [t('score:import.found', { parts: list(said.found) })];
  // ⛔ FR-054 — what it could not hear is said, never invented.
  if (said.notHeard.length > 0) lines.push(t('intake.notHeard', { parts: list(said.notHeard) }));
  if (said.drumsLeftOut) lines.push(t('intake.drumsLeftOut'));
  if (said.vocalLeftAlone) lines.push(t('intake.vocalAlone'));
  if (said.truncatedFrom !== null) lines.push(t('intake.truncated', { bars: said.truncatedFrom }));
  if (said.readBpm !== null) {
    lines.push(t('intake.tempo', { bpm: tempo(said.readBpm), project: tempo(said.projectBpm) }));
  }
  // ⛔ The match check: said, never a lock — see `intake.rs`.
  for (const match of said.matches) {
    lines.push(
      match.song === null
        ? t('intake.matchesKnown', { parts: list(match.parts) })
        : t('intake.matches', { song: match.song, parts: list(match.parts) }),
    );
  }
  return lines;
}

/**
 * ⛔⛔ **WHY A FILE DID NOT COME IN, NAMING ITS FORMAT** — one sentence per
 * reason, Handscore's own where its lines fit.
 *
 * ⚠ A `switch` over every reason, so a reason Rust adds is a type error here
 * rather than a blank bar. `letGo` is never shown: Rust drops a let-go job.
 */
export function refusalLine(refused: IntakeRefusal, t: TFunction): string {
  const { format } = refused;
  switch (refused.why) {
    case 'unsupported':
      return format === ''
        ? t('intake.refused.noFormat')
        : t('intake.refused.unsupported', { format });
    case 'undecodable':
      return t('intake.refused.undecodable', { format });
    case 'codec':
      return t('intake.refused.codec', { format });
    case 'tooLong':
      return t('score:import.tooLong');
    case 'tooLarge':
      return t('score:intake.tooLarge');
    case 'silent':
      return t('intake.refused.silent');
    case 'nothingFound':
      return t('score:import.nothingFound');
    case 'nothingHeard':
      return t('intake.refused.nothingHeard');
    case 'vocalOnly':
      return t('intake.refused.vocalOnly');
    case 'tooMuch':
      return t('intake.refused.tooMuch');
    case 'unreadable':
      return t('score:intake.unreadable');
    case 'notLocal':
      return t('score:intake.network');
    case 'outside':
      return t('score:intake.outside');
    case 'replaced':
      return t('intake.refused.replaced');
    case 'notLanded':
      return refused.detail;
    case 'letGo':
      return '';
  }
}
