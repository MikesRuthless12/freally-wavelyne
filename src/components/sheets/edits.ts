/**
 * ⛔⛔ **THE TRAY'S EDIT OF ITS OWN: THE AUDIO ↔ MIDI BALANCE** — Phase M4, TASK-393B (owner,
 * 2026-11-02, TASK-390).
 *
 * The balance blends the project's audio tracks against its MIDI tracks: −1 only the audio, 0 both
 * at full, +1 only the MIDI. Heard at once, saved with the project, never written into a track's
 * own fader. It goes through the arrangement's one door (`state/arrangement.ts`' `edit`:
 * `arrangement_edit`, its refusal said on the arrangement's bar) and is read back from its seam:
 * the view's `audioMidiBalance` (absent from an older answer: both at full).
 *
 * ⚠ **Clamped where the model takes it** (`ops::set_audio_midi_balance`, which refuses NaN) and
 * where the audio does (`Balance::set`) — never a third time here: the slider's own range keeps
 * what it sends inside −1 … 1, and what comes back is the model's.
 *
 * (The chip's Lock is the arrangement's own `setTrackLocked`, the one the track's header and its
 * strip press — `SheetTray.tsx` calls it there: one lock, never a second.)
 */

import type { ArrangementView } from '../../bindings/ArrangementView';
import { sendLatest } from '../../lib/sendLatest';
import { edit } from '../../state/arrangement';

/** The project's Audio ↔ MIDI balance, −1 … 1 (0, both at full, where the view does not say). */
export function balanceOf(view: ArrangementView | undefined): number {
  return view?.audioMidiBalance ?? 0;
}

/**
 * ⛔ Moves the balance. ⛔ **Through `sendLatest`**, as a fader is (`state/mixer.ts`' `setGain`):
 * a slider's drag is sixty values a second, and only the newest one matters.
 */
export function setAudioMidiBalance(balance: number): Promise<void> {
  return sendLatest('audio-midi-balance', () => edit({ do: 'setAudioMidiBalance', balance }));
}
