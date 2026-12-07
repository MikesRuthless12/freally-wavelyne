/**
 * ⛔⛔ **THE STAGE'S OWN SETTINGS: KEY LABELS, FINGER NUMBERS, THE PLAYER'S HAND AND THE FRET
 * WIRE** — Phase M3, TASK-373 and TASK-374 (Freally Handscore's FR-012 and FR-019, its Settings ▸
 * Stage rows; FR-066's left-handed player; FR-068's Settings ▸ Instrument ▸ Fret wire) — the
 * drummer's hand (TASK-376), and the quality preset and the hands' skin tone (TASK-377, FR-013 and
 * § 8 Settings).
 *
 * ▶ Handscore set them in its Settings modal and kept them in the webview's storage. Wavelyne keeps
 * them in its one preferences document (`state/preferences.ts`' `stage`) — per machine, as
 * Handscore's were — and sets them in the stage's own header, beside the stage they change
 * (`StagePanel.tsx`), where Handscore's Settings had a whole modal to itself.
 *
 * ⚠ No three here: the header reads and writes these before the stage's code has loaded.
 */

import type { KeyLabels, QualityPref } from '../score/state/prefs';
import { usePreferences, type StagePrefs } from '../state/preferences';
import { choosesWireOn, type WireChosen, type WireNeck } from './guitars/ids';
import type { Tone } from './hands/tones';

/** The stage's settings, as kept. */
export function useStageSettings(): StagePrefs {
  return usePreferences((state) => state.stage);
}

/** One of the stage's settings changed, the other kept — and the document written. */
function change(patch: Partial<StagePrefs>): void {
  const { stage, update } = usePreferences.getState();
  update({ stage: { ...stage, ...patch } });
}

/** The header's key labels: every key's name, the white keys', or none. */
export function setKeyLabels(keyLabels: KeyLabels): void {
  change({ keyLabels });
}

/** The header's finger numbers, on or off. */
export function setFingerNumbers(fingerNumbers: boolean): void {
  change({ fingerNumbers });
}

/** ⛔ The header's left-handed player (TASK-374): every guitar and bass held mirrored. */
export function setLeftHanded(leftHanded: boolean): void {
  change({ leftHanded });
}

/**
 * ⛔ The header's quality (TASK-377; Handscore's FR-013): Auto — the stage probes two seconds at a
 * preset, from High down, once an instrument stands — or a preset held.
 */
export function setQuality(quality: QualityPref): void {
  change({ quality });
}

/** ⛔ The header's skin tone for the hands (TASK-377), 1 the fairest … 6 the darkest. */
export function setSkinTone(skinTone: Tone): void {
  change({ skinTone });
}

/**
 * ⛔ The header's left-handed drummer (TASK-376): the kit mirrored, every limb its other side's —
 * which the bridge plans (`follow.ts` asks again as it changes). ⚠ Not `setLeftHanded`'s: a
 * left-handed guitarist may drum right-handed.
 */
export function setKitLeftHanded(kitLeftHanded: boolean): void {
  change({ kitLeftHanded });
}

/**
 * ⛔ **The header's fret wire for neck `neck`** (TASK-374; Handscore's FR-068: *"Settings →
 * Instrument → Fret wire (electric guitar, muted guitar and basses)"*) — each neck its own, as
 * Handscore's `setWireFor` kept them.
 */
export function setFretWire(neck: WireNeck, wire: WireChosen): void {
  const { stage } = usePreferences.getState();
  change({ fretWire: { ...stage.fretWire, [neck]: wire } });
}

/**
 * ⛔ **The wire chosen for neck `model`** (a card's `model`), or `null` — none chosen, or a neck
 * that does not offer the choice: then it wears the wire it is built with (`frets/fretwire.ts`'
 * `wireFor`).
 */
export function wireOf(stage: StagePrefs, model: string): WireChosen | null {
  return choosesWireOn(model) ? (stage.fretWire[model] ?? null) : null;
}
