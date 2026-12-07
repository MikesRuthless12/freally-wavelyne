/**
 * ⛔⛔ **A FACE'S LAYOUT, DECLARED** — TASK-654. What `ControlFace` draws, as data: the head (the
 * switches that change what the device IS), the main controls (large and first), its sections
 * (an engraved label over each group, split by rules) and its rails of tabs (detail too deep to
 * show at once). ⛔ Every control of the device is in it exactly once (`layouts.test.ts` reads
 * the registry's own lists). ⚠ No React: read by the faces and asserted without mounting
 * anything.
 */

/** A control's value by its id — `NaN` for one the device does not have. */
export type ValueOf = (id: string) => number;

/**
 * ⚠ A label that is one of a control's choices — a mode's own name, exactly as its switch shows
 * it (the choices are the device's words, never translated apart from it).
 */
export type ChoiceLabel = readonly [id: string, choice: number];

/** ⛔ A group of controls under its engraved label. */
export interface FaceSection {
  /** Its label's key, `m13Faces.<key>`, and its test id's tail. */
  readonly key: string;
  /** ⚠ Labelled by a control's choice instead (a mode's own part). */
  readonly labelFrom?: ChoiceLabel;
  readonly ids: readonly string[];
  /** ⚠ Whether what it sets is heard now (a mode's own part) — an LED word says so. */
  readonly inUse?: (value: ValueOf) => boolean;
  /** A picture or an editor the face draws under its controls, by the face's slot name. */
  readonly slot?: string;
}

/** One tab of a rail: its sections. */
export interface FaceTab {
  readonly key: string;
  /** ⚠ Labelled by a control's choice instead (a mode's own part). */
  readonly labelFrom?: ChoiceLabel;
  readonly sections: readonly FaceSection[];
}

/** ⛔ A rail of tabs, for detail too deep to show at once. */
export interface FaceRail {
  readonly key: string;
  readonly tabs: readonly FaceTab[];
  /**
   * ⚠ The tab that shows what the device is doing now (Chorus's Mode, the modulation source), or
   * `null` — the rail opens on it and moves to it when that changes; the producer can still look
   * at any other.
   */
  readonly follow?: (value: ValueOf) => string | null;
}

/** ⛔⛔ **A face's layout**: every control of the device, once. */
export interface FaceLayout {
  readonly head: readonly string[];
  readonly main: readonly string[];
  readonly sections?: readonly FaceSection[];
  readonly rails?: readonly FaceRail[];
}

/** ⛔ Every control id a layout draws, in the order it draws them. */
export function idsOf(layout: FaceLayout): string[] {
  const ofSections = (sections: readonly FaceSection[] | undefined) =>
    (sections ?? []).flatMap((section) => section.ids);
  return [
    ...layout.head,
    ...layout.main,
    ...ofSections(layout.sections),
    ...(layout.rails ?? []).flatMap((rail) => rail.tabs.flatMap((tab) => ofSections(tab.sections))),
  ];
}
