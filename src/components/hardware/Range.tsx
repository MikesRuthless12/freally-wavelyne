import type { CSSProperties, InputHTMLAttributes } from 'react';

import { art, share, SLIDER } from './art';

const { thumb } = SLIDER;

/** The rendered thumb, the same for every slider: worked out once. */
const THUMB = {
  '--range-thumb': art(thumb.file),
  // the render's frame, as a share of the pill the thumb's box is
  '--range-thumb-size': `${(thumb.w / thumb.pill.w) * 100}% ${(thumb.h / thumb.pill.h) * 100}%`,
};

/**
 * **A horizontal slider** — Freally Flipcopy's `Range`, exactly (owner,
 * 2026-10-06: the same Blender-rendered controls in every Freally app). A
 * native `<input type="range">` — its keys, its value, its label, all the
 * browser's — drawn as hardware: the thumb is the playbook's render
 * (`slider_thumb.webp`, the fader cap's satin on a grooved pill); the groove,
 * the lit run up to the thumb and the thumb's shadow are the page's
 * (`.wavelyne-hard-range` in `controls.css`).
 */
export function Range({
  value,
  min,
  max,
  style,
  ...rest
}: Omit<InputHTMLAttributes<HTMLInputElement>, 'type' | 'value' | 'min' | 'max' | 'className'> & {
  value: number;
  min: number;
  max: number;
}) {
  return (
    <input
      {...rest}
      type="range"
      min={min}
      max={max}
      value={value}
      className="wavelyne-hard-range"
      style={
        {
          ...style,
          ...THUMB,
          '--range-ratio': share(value, min, max),
        } as CSSProperties
      }
    />
  );
}
