/**
 * ⛔⛔ **A number reads left to right in every language** — the owner's Arabic finding of
 * 2026-11-14: every knob's readout read *"18−"* for −18.
 *
 * ▶ A minus sign is a weak character to the bidirectional algorithm. In a right-to-left page it
 * takes the direction of the text around it, so a figure such as `−18.0 dB` is drawn with its
 * sign on the far side of its digits. Arabic studios write a figure as the rest of the world
 * does, sign first, so the figure is isolated left to right wherever it is drawn:
 *
 * - a figure that is the whole of its element carries `dir="ltr"` (which isolates it, too), and
 *   `controls.css` gives its class `direction: ltr; unicode-bidi: isolate` as well, so a readout
 *   drawn somewhere this file does not reach still reads right;
 * - a figure inside a translated sentence is wrapped by {@link ltr}, because a sentence's own
 *   words still run the language's way round.
 */

/** U+2066 LEFT-TO-RIGHT ISOLATE: what follows runs left to right, isolated from its neighbours. */
const LRI = '⁦';
/** U+2069 POP DIRECTIONAL ISOLATE: the isolate ends. */
const PDI = '⁩';

/**
 * ⛔ **A figure for a translated sentence**, isolated left to right — `t('…', { level:
 * ltr(db.toFixed(1)) })`. ⚠ The marks are invisible and take no space; a screen reader passes
 * over them.
 */
export function ltr(figure: string | number): string {
  return `${LRI}${String(figure)}${PDI}`;
}
