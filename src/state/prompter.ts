/**
 * ⛔⛔ **WHICH OF § F-14'S THREE DISPLAY MODES ARE OPEN** — TASK-119.
 *
 * § F-14: *"Three display modes: inline in the lane · a large floating prompter
 * · a detached window for a second display."*
 *
 * ⛔ **They are three surfaces, not three values of one switch, and that is the
 * design.** § F-14's last rule is ⛔ *"Never require the second window. Every
 * mode works on one screen."* A single exclusive selector would make the
 * floating prompter close the lane a producer was editing in, and would make
 * "which mode am I in" a question with an answer on the *other* display. So each
 * is toggled on its own:
 *
 * | mode | who owns the flag |
 * |---|---|
 * | inline | `Arrangement`'s own `showLyrics` — TASK-118, the lyrics glyph |
 * | floating | **this store**, one boolean, this window only |
 * | window | Rust — `panel_detach('prompter')`, mirrored back on the meter mask |
 *
 * ⚠ **Only the middle one lives here**, because it is the only one that is a
 * fact about *this webview* which two components need: `TransportBar` presses
 * it and `AppFrame` mounts the layer. ⛔ It is deliberately **not** a stored
 * preference — the same rule `panel_detach` records for detachment. A floating
 * prompter that reopened over the arrangement on the next launch would be a
 * layer covering the timeline of somebody who closed it last night.
 */

import { create } from 'zustand';

import {
  PROMPTER_GLIDE_MAX_MS,
  clampPrompterSize,
  usePreferences,
  type PrompterSettings,
} from './preferences';

/** Whether the floating prompter is up, in this window. */
interface PrompterStore {
  readonly floating: boolean;
}

/** ⚠ The house shape — `create<T>(() => …)` with no `set`. See `state/seam.ts`. */
export const usePrompter = create<PrompterStore>(() => ({ floating: false }));

/** Raises or dismisses the floating prompter. */
export function toggleFloatingPrompter(): void {
  usePrompter.setState({ floating: !usePrompter.getState().floating });
}

/** Dismisses it — what `Esc` and the ✕ both do. */
export function dismissFloatingPrompter(): void {
  usePrompter.setState({ floating: false });
}

/**
 * ⛔ **Changes one of the four prompter settings and remembers it.**
 *
 * ⚠ **A patch, not a whole `PrompterSettings`.** Four controls each writing the
 * whole object is four places that have to remember the other three — and the
 * one that forgot would silently reset a singer's type size when they toggled
 * the mirror.
 */
export function setPrompterSettings(patch: Partial<PrompterSettings>): void {
  const { prompter, update } = usePreferences.getState();
  update({ prompter: { ...prompter, ...patch } });
}

/**
 * The size slider's answer, put through the floor.
 *
 * ⛔ **The raw number never reaches the preference.** `clampPrompterSize` is the
 * only thing that makes a `PrompterSize`, so this function is the only way a
 * slider can move the type — see the brand's own note.
 */
export function setPrompterSize(raw: number): void {
  setPrompterSettings({ size: clampPrompterSize(raw) });
}

/**
 * The scroll-speed slider's answer, bounded.
 *
 * ⚠ **Bounded here as well as in `parsePreferences`**, and the two bounds guard
 * different things: that one is a file somebody edited, this one is a slider
 * whose `max` attribute somebody could change. ⛔ 0 is a real value — an instant
 * cut, which is what a producer who finds any travel distracting wants.
 */
export function setPrompterGlide(raw: number): void {
  const held = Number.isFinite(raw) ? Math.round(raw) : 0;
  setPrompterSettings({ glideMs: Math.min(Math.max(held, 0), PROMPTER_GLIDE_MAX_MS) });
}

/** ⚠ Tests only — lets a case start with no prompter up. */
export function resetPrompterForTest(): void {
  usePrompter.setState({ floating: false });
}
