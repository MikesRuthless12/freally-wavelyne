import { describe, expect, it } from 'vitest';

import dark from '../../../public/ui/fader/dark/hardware.json';
import light from '../../../public/ui/fader/light/hardware.json';
import { declarationsIn, readTokensCss, themeDeclarations } from '../../styles/tokens.parse';

import {
  art,
  artProperty,
  capFrame,
  framePosition,
  KNOB,
  SWITCH,
  toggleFrame,
  TOGGLE,
} from './art';

/**
 * ⛔ **One set, two variants, every layer reachable** (owner, 2026-10-06: the
 * same Blender-rendered controls in every Freally app, in light and dark). The
 * playbook renders each layer on both grounds; `tokens.css` names the dark one
 * on `:root` and maps the light one in the light theme, so a theme switch
 * repaints the hardware with no re-render.
 */

/** Every image layer the set's anchors name. */
function layers(of: unknown): string[] {
  const out = new Set<string>();
  const walk = (value: unknown) => {
    if (typeof value === 'string' && value.endsWith('.webp')) out.add(value);
    else if (value !== null && typeof value === 'object') Object.values(value).forEach(walk);
  };
  walk(of);
  return [...out].sort();
}

const root = declarationsIn(readTokensCss(), ':root');
const lightTheme = themeDeclarations('light');
/** Each theme as the page resolves it: the Freally UI kit's, under Wavelyne's. */
const kitAndOwn = themeDeclarations('dark');

describe('the hardware set in both themes', () => {
  it('has the same anchors in both variants: only the ground they were lit on differs', () => {
    const strip = ({ bg: _bg, variant: _variant, ...rest }: Record<string, unknown>) => rest;
    expect(dark.variant).toBe('dark');
    expect(light.variant).toBe('light');
    expect(strip(light)).toEqual(strip(dark));
  });

  it.each(layers(dark))(
    '%s: the dark render on :root, the light one in the light theme',
    (file) => {
      const token = artProperty(file);
      const stem = token.replace('--hw-art-', '');
      expect(art(file)).toBe(`var(${token})`);
      expect(root.get(token)).toBe(`url('/ui/fader/dark/${file}')`);
      expect(root.get(`--light-hw-art-${stem}`)).toBe(`url('/ui/fader/light/${file}')`);
      expect(lightTheme.get(token)).toBe(`var(--light-hw-art-${stem})`);
    },
  );

  it('declares no layer the set does not have', () => {
    const named = [...root.keys()].filter((t) => t.startsWith('--hw-art-'));
    expect(named.sort()).toEqual(layers(dark).map(artProperty).sort());
  });
});

describe("the switch's proportions", () => {
  it("are the render's own, so the pill's ends and the knob are drawn as rendered", () => {
    // ⚠ The Freally UI kit's, which rounds them to two places.
    const { track, knob, knobShadow, endPx } = SWITCH;
    const number = (token: string) => Number(kitAndOwn.get(token));
    expect(number('--switch-slice')).toBe(Math.round(endPx));
    expect(number('--switch-end')).toBeCloseTo(endPx / track.on.h, 2);
    expect(number('--switch-knob-share')).toBeCloseTo(knob.w / track.on.h, 2);
    expect(number('--switch-shadow-share')).toBeCloseTo(knobShadow.w / track.on.h, 2);
  });
});

describe('the knob cap atlas', () => {
  it('turns through its frames once per knurl period, the light never moving', () => {
    expect(capFrame(0)).toBe(0);
    expect(capFrame(KNOB.stepDeg)).toBe(1);
    expect(capFrame(KNOB.periodDeg)).toBe(0);
    expect(capFrame(-KNOB.stepDeg)).toBe(KNOB.frames - 1);
    expect(capFrame(Number.NaN)).toBe(0);
  });

  it('finds a frame by column and row', () => {
    expect(framePosition(0)).toBe('0% 0%');
    expect(framePosition(KNOB.frames - 1)).toBe('100% 100%');
  });
});

describe('the toggle key atlas', () => {
  it('has off, on and each pressed', () => {
    expect(TOGGLE.frames[toggleFrame(false, false)]).toBe('off');
    expect(TOGGLE.frames[toggleFrame(true, false)]).toBe('on');
    expect(TOGGLE.frames[toggleFrame(true, true)]).toBe('onPressed');
  });
});
