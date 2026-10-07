/**
 * ⛔⛔ **THE INTERFACE SOUNDS — the page's half.**
 *
 * ▶ Owner, 2026-10-06: *"steal the sounds for the panels opening and hiding and
 * the modals for opening and hiding too from Freally Flipcopy … and ensure that
 * in the Settings modal you have a toggle for On & Off"*. The sounds are the
 * Freally family's one set (`public/ui/sfx/ui/`, the playbook's), and each is
 * exactly as long as its move in the timing table
 * (`components/motion/motion.json`). This is Flipcopy's `playMove`, with
 * Wavelyne's door to the engine.
 *
 * ⛔ **Through the engine's output, never an `<audio>` element.** A webview's
 * audio plays on the OS default device rather than the one the producer chose,
 * at its own latency, and not at all while the engine holds the device
 * exclusively. The page only NAMES a sound (`ui_sound_play`); the engine mixes
 * it into the live output after the graph — never into a bounce, an export, a
 * freeze or a take (`wavelyne_audio::uisfx`). With no backend (`vite dev`,
 * Playwright) there is nothing to play it, and nothing does.
 *
 * - **Switched off** (Settings ▸ Appearance ▸ *Interface sounds*), no call is
 *   made at all — and the engine, which reads the same preference, drops one
 *   anyway.
 * - **Reduced motion has no move**, so the short tick plays instead: reduced
 *   motion does not silence them; the switch does.
 * - ⛔ **Nothing plays until the producer has done something in this window.**
 *   A dialog already open, a panel already hidden, a recovery offer or an
 *   update prompt that arrives while the window is still opening — none of
 *   them was opened by a hand, and none makes a sound. One press of a key or a
 *   button anywhere in the window, and every move after it sounds.
 * - Fire and forget: a sound that could not play is never an error in a
 *   producer's way.
 */

import type { UiSound } from '../bindings/UiSound';
import type { MoveId, SoundId } from '../components/motion/motion';
import { usePreferences } from '../state/preferences';

import { callBackend } from './backend';

/**
 * ⛔ **The page names every sound the engine has, and nothing else** — the
 * timing table's ids are exactly `wavelyne_audio::uisfx::UiSound`'s, checked
 * at compile time (and against the table itself in `wavelyne_app::uisfx`).
 */
const SAME: SoundId extends UiSound ? (UiSound extends SoundId ? true : never) : never = true;
void SAME;

/** What counts as the producer doing something in this window. */
const ACTS = ['pointerdown', 'mousedown', 'keydown', 'click'] as const;

/** Has the producer done anything in this window yet? */
let acted = false;

function arm(): void {
  acted = true;
  for (const type of ACTS) window.removeEventListener(type, arm, { capture: true });
}

/**
 * ⚠ **Capture, on the window**, so the press that opens a dialog arms the
 * sounds before the handler that opens it runs — nothing in the page can stop
 * an event before it reaches the window's capture phase.
 */
function listen(): void {
  if (typeof window === 'undefined') return;
  for (const type of ACTS) window.addEventListener(type, arm, { capture: true, passive: true });
}

listen();

/**
 * Does this machine ask for less movement?
 *
 * ⚠ The same question `useReducedMotion` subscribes to, asked at the moment a
 * sound is chosen: Wavelyne follows the operating system's setting and has no
 * second one of its own.
 */
function prefersReducedMotion(): boolean {
  return (
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  );
}

/**
 * ⛔ **Plays the sound of a move that is starting** — a dialog opening or
 * closing, a docked panel shown or hidden, a panel popped out or back in.
 */
export function playMove(id: MoveId): void {
  if (!acted) return;
  if (!usePreferences.getState().interfaceSounds) return;
  const sound: UiSound = prefersReducedMotion() ? 'still' : id;
  void callBackend('ui_sound_play', { sound });
}

/** ⚠ Tests only: a window nobody has touched yet. */
export function resetInterfaceSoundsForTest(): void {
  if (typeof window === 'undefined') return;
  for (const type of ACTS) window.removeEventListener(type, arm, { capture: true });
  acted = false;
  listen();
}
