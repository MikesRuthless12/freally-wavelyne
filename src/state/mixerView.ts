/**
 * ⛔⛔ **WHICH VIEW THE MIXER SHOWS: SIMPLE OR FULL** — TASK-866 (the owner,
 * 2026-11-14: *"complex & simple view of mixer - everything (knobs and view
 * meter), or just faders and regular meters"*).
 *
 * - **Full**: every control of every strip, as the mixer has always drawn it;
 * - **Simple**: the name, pan, fader, plain level meter, solo, mute and arm, on a
 *   narrower strip.
 *
 * ⛔ **The project's, not the machine's** — `ProjectSettings::mixer_view`, read
 * off the same seam answer as the snap mode beside it. A mix in progress opens
 * on its full strips and a sketch on its faders, whichever each was left on; a
 * press is one project operation ([[setMixerView]]), so it is one undo press and
 * every window and every peer shows the same view.
 *
 * ⚠ **Anything this build does not know is the full view** ([[mixerViewOf]]): a
 * project written before there was a choice holds no token at all, and it is
 * drawn as it always was.
 */

import { edit } from './arrangement';
import { useArrangement } from './seam';

/** The two views, by their tokens (`wavelyne_project::project::MIXER_VIEWS`). */
export type MixerView = 'simple' | 'full';

/** ⚠ In the order the switch draws them: the lean one first. */
export const MIXER_VIEWS: readonly MixerView[] = ['simple', 'full'];

/** ⛔ The view a project's token means: Simple only when it says so. */
export function mixerViewOf(token: string | undefined): MixerView {
  return token === 'simple' ? 'simple' : 'full';
}

/**
 * ⛔ The open project's view. ⚠ One derived value, so a surface that reads it
 * re-renders when the view changes and not when anything else in the project
 * does.
 */
export function useMixerView(): MixerView {
  return useArrangement((state) => mixerViewOf(state.view?.settings.mixerView));
}

/** ⛔ Sets the project's view: one operation, through the project's own door. */
export function setMixerView(view: MixerView): Promise<boolean> {
  return edit({ do: 'setMixerView', view });
}
