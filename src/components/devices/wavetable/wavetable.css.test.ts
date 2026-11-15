/**
 * ⛔⛔ **WAVELYNE WAVETABLE'S FACE KEEPS THE FLEET'S RULES IN ITS OWN FILES** — TASK-674, with
 * TASK-677 (the fleet cursor) and TASK-678 (toggles under the pointer):
 *
 * - no cursor asked for inline: the arrow and the hand come from stylesheets, and the cursors
 *   that mean something (the editor's crosshair, a drag's grab, a scrub) are the system's, named
 *   there;
 * - both themes' tokens only: no colour of its own in its stylesheet;
 * - its own toggle (a clip's cell) gray off, white under the pointer, green on — the on rule
 *   given its own `:hover` selector;
 * - no 3-D in CSS (the WebKit rule): the stack is drawn, never composited.
 */
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

const HERE = __dirname;
const CSS = readFileSync(join(HERE, 'wavetable.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
const SOURCES = readdirSync(HERE)
  .filter((file) => file.endsWith('.tsx') && !file.includes('.test.'))
  .map((file) => ({ file, text: readFileSync(join(HERE, file), 'utf8') }));

/** A rule's declarations, by its exact selector. */
function rule(selector: string): string {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const found = new RegExp(`(?:^|[},])\\s*${escaped}\\s*(?:,[^{]*)?\\{([^}]*)\\}`, 'm').exec(CSS);
  return found?.[1] ?? '';
}

describe("Wavelyne Wavetable's face and the fleet's rules", () => {
  it('reads its own files', () => {
    expect(SOURCES.length).toBeGreaterThan(8);
    expect(CSS.length).toBeGreaterThan(1000);
  });

  it('asks for no cursor inline', () => {
    const inline = SOURCES.filter(({ text }) => /\bcursor\s*:/.test(text)).map(({ file }) => file);
    expect(inline).toEqual([]);
  });

  it('names its meaningful cursors in its stylesheet: the crosshair, the grab, the scrub', () => {
    expect(rule('.wavelyne-wt-draw-pad')).toMatch(/cursor:\s*crosshair/);
    expect(rule('.wavelyne-wt-chip')).toMatch(/cursor:\s*grab/);
    expect(rule('.wavelyne-wt-view-picture')).toMatch(/cursor:\s*ns-resize/);
    // ⛔ TASK-674: a ring's depth and a waveform's markers move sideways, bars up and down.
    expect(rule('.wavelyne-wt-ring-tick')).toMatch(/cursor:\s*ew-resize/);
    expect(rule('.wavelyne-wt-wave')).toMatch(/cursor:\s*ew-resize/);
    expect(rule('.wavelyne-wt-voice-lane')).toMatch(/cursor:\s*ns-resize/);
    expect(rule('.wavelyne-wt-velocity-lane')).toMatch(/cursor:\s*ns-resize/);
  });

  it('tells a held note from its start by shape, under the pointer too', () => {
    const held =
      /\.wavelyne-wt-cell\[data-held='true'\],\s*\.wavelyne-wt-cell\[data-held='true'\]:hover:not\(:disabled\)\s*\{([^}]*)\}/.exec(
        CSS,
      );
    expect(held?.[1]).toMatch(/box-shadow:/);
  });

  it('paints with the tokens only, in both themes', () => {
    expect(CSS).not.toMatch(/#[0-9a-fA-F]{3,8}\b/);
    expect(CSS).not.toMatch(/\b(?:rgb|rgba|hsl|hsla)\(/);
    expect(CSS).not.toMatch(/var\(--color-(?:signal|warning)\)/);
  });

  it('draws no 3-D: no perspective, no 3-D transform', () => {
    expect(CSS).not.toMatch(/perspective|3d\(|rotate[XY]|translateZ|preserve-3d/);
  });

  it('gives its clip cell the toggles’ four looks', () => {
    // Off: gray (the control line); off under the pointer: white; on: green, with the pointer or not.
    expect(rule('.wavelyne-wt-cell')).toMatch(/border:\s*1px solid var\(--color-ctl-line\)/);
    expect(rule('.wavelyne-wt-cell:hover:not(:disabled)')).toMatch(/var\(--color-text\)/);
    const on =
      /\.wavelyne-wt-cell\[aria-pressed='true'\],\s*\.wavelyne-wt-cell\[aria-pressed='true'\]:hover:not\(:disabled\)\s*\{([^}]*)\}/.exec(
        CSS,
      );
    expect(on?.[1]).toMatch(/background:\s*var\(--color-primary\)/);
    expect(on?.[1]).toMatch(/border-color:\s*var\(--color-primary-ink\)/);
    // ⚠ The on rule comes after the hover one, so it wins where both reach.
    expect(CSS.indexOf(".wavelyne-wt-cell[aria-pressed='true']")).toBeGreaterThan(
      CSS.indexOf('.wavelyne-wt-cell:hover:not(:disabled)'),
    );
  });

  it('keeps a picture’s axis left to right in every language, and the rest logical', () => {
    for (const picture of [
      '.wavelyne-wt-view',
      '.wavelyne-wt-line',
      '.wavelyne-wt-draw-pad',
      '.wavelyne-wt-wave',
      '.wavelyne-wt-clip-grid',
      '.wavelyne-wt-velocity-lane',
    ]) {
      expect(rule(picture), picture).toMatch(/direction:\s*ltr/);
    }
    expect(CSS).not.toMatch(/\b(?:margin|padding)-(?:left|right)\b|\b(?:left|right):/);
  });
});
