/**
 * ⛔⛔ **THE CLIP LAUNCHER** — TASK-437S (FL Studio's performance mode and a
 * session view, by function).
 *
 * What the launcher draws comes from Rust (`launch::Performance::view`): every
 * track's playing and queued clip and every scene's slots. A press launches a
 * clip (or a scene's row) on the next bar line — or beat, or at once — through
 * `launch_*`; ⛔ none of it is an operation: a launch is a performance, never
 * in the undo history, the room or the save. **The scenes are** project state:
 * every scene edit goes through `scenes_edit`, one undo step each.
 *
 * ⚠ A launch on a stopped transport starts it — the gesture a launcher is.
 *
 * ⛔ TASK-437S's second round: **Record the performance** (`launch_record`, a
 * toggle that never starts the transport) writes what the launcher played onto
 * the current arrangement at Stop, as one operation; a scene's **follow
 * action** and its bars are one scene edit each (`setFollow`).
 */

import { create } from 'zustand';

import type { FollowAction } from '../bindings/FollowAction';
import type { LaunchView } from '../bindings/LaunchView';
import type { SceneEdit } from '../bindings/SceneEdit';
import type { TrackLaunch } from '../bindings/TrackLaunch';
import { callBackend, callBackendResult } from '../lib/backend';

import { nextNumber, projectChanged } from './arrangement';
import { commitSeam } from './commit';
import { play } from './transport';

/** Where a launch lands, as the page offers it. */
export const QUANTIZE = ['bar', 'beat', 'off'] as const;
export type Quantize = (typeof QUANTIZE)[number];

/** ⛔ What a scene can do after its bars, in the order the dropdown offers them. */
export const FOLLOW: readonly FollowAction[] = ['none', 'next', 'previous', 'first', 'any', 'stop'];

/** ⛔ How many bars a follow action waits — Rust's `MIN_FOLLOW_BARS` and `MAX_FOLLOW_BARS`. */
export const FOLLOW_BARS = { min: 1, max: 64 } as const;

interface LaunchStore {
  /** What the launcher draws, or `undefined` before the first read. */
  readonly view: LaunchView | undefined;
  /** Whether the launcher is drawn above the timeline. */
  readonly shown: boolean;
  /** The last refusal, in the backend's words. */
  readonly problem: string | undefined;
  /** The last take report the producer dismissed, by its serial. */
  readonly dismissedTake: number;
}

export const useLaunch = create<LaunchStore>(() => ({
  view: undefined,
  shown: false,
  problem: undefined,
  dismissedTake: 0,
}));

/** Shows or hides the launcher. */
export function showLauncher(shown: boolean): void {
  useLaunch.setState({ shown });
}

/** Clears the last refusal. */
export function dismissLaunchProblem(): void {
  useLaunch.setState({ problem: undefined });
}

/** ⛔ **Reads what the launcher draws again.** */
export async function refreshLaunch(): Promise<void> {
  const view = await callBackend<LaunchView>('launch_view');
  if (view !== undefined) useLaunch.setState({ view });
}

/**
 * The body of every launch: the answer drawn, a refusal said — and a stopped
 * transport started, when `starts`.
 */
async function act(
  command: string,
  args: Record<string, unknown>,
  starts: boolean,
): Promise<boolean> {
  const { value, error } = await callBackendResult<LaunchView>(command, args);
  if (error !== undefined) {
    useLaunch.setState({ problem: error });
    return false;
  }
  if (value === undefined) return false;
  useLaunch.setState({ view: value, problem: undefined });
  if (starts && !value.rolling) await play();
  return true;
}

/** ⛔ **Launches one clip on its track**, on the next boundary. */
export function launchClip(track: string, clip: string): Promise<boolean> {
  return act('launch_clip', { track, clip }, true);
}

/** ⛔ **Launches a scene** — its whole row, on one boundary. */
export function launchScene(scene: number): Promise<boolean> {
  return act('launch_scene', { scene }, true);
}

/** ⛔ **Stops one track**, on the next boundary. */
export function stopTrack(track: string): Promise<boolean> {
  return act('launch_stop', { track }, false);
}

/** ⛔ **Stops every track**, on the next boundary. */
export function stopAll(): Promise<boolean> {
  return act('launch_stop', { track: null }, false);
}

/** ⛔ **Every track plays its arrangement again**, from the next boundary. */
export function backToArrangement(): Promise<boolean> {
  return act('launch_back', {}, false);
}

/** Where a launch lands. */
export function setQuantize(quantize: Quantize): Promise<boolean> {
  return act('launch_quantize', { quantize }, false);
}

/**
 * ⛔ **Record the performance, on or off.** ⚠ Never starts the transport: the take begins with
 * Play (or now, if it rolls) and lands at Stop, or when this goes off.
 */
export function setRecording(on: boolean): Promise<boolean> {
  return act('launch_record', { on }, false);
}

/** Puts the last take's report away. */
export function dismissTake(serial: number): void {
  useLaunch.setState({ dismissedTake: serial });
}

function refuse(problem: string | undefined): void {
  useLaunch.setState({ problem });
}

/** ⛔ **One edit of the scenes** — one operation, one undo step. */
export async function editScenes(edit: SceneEdit): Promise<boolean> {
  if (!(await commitSeam('scenes_edit', { edit }, refuse))) return false;
  await projectChanged();
  await refreshLaunch();
  return true;
}

/** ⛔ **A scene's follow action and its bars** — one scene edit, one undo step. */
export function setFollow(scene: number, follow: FollowAction, bars: number): Promise<boolean> {
  return editScenes({ do: 'setFollow', scene, follow, bars });
}

/** How a slot draws: what its track plays now, or will next. */
export type SlotState = 'playing' | 'queued' | 'idle';

/**
 * ⛔ **A slot's state**: `clip` on the track `lane` draws, playing now, queued,
 * or neither. ⚠ The slot's own column: a scene's slots are in the view's
 * tracks' order (Rust's `Performance::view`).
 */
export function slotState(lane: TrackLaunch | undefined, clip: string | null): SlotState {
  if (clip === null || lane === undefined) return 'idle';
  if (lane.queued?.plays === 'clip' && lane.queued.clip === clip) return 'queued';
  if (lane.playing === 'clip' && lane.clip === clip) return 'playing';
  return 'idle';
}

/** A scene name no scene has yet — the highest number in use plus one ([[nextNumber]]). */
export function nextSceneName(view: LaunchView, named: (number: number) => string): string {
  return named(
    nextNumber(
      view.scenes.map((scene) => scene.name),
      view.scenes.length,
    ),
  );
}

/** ⚠ Tests only. */
export function resetLaunchForTest(): void {
  useLaunch.setState({ view: undefined, shown: false, problem: undefined, dismissedTake: 0 });
}
