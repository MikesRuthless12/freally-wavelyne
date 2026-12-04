/**
 * ⛔⛔ **THE EXPLORER'S PREVIEW, A WAVEFORM IN DEPTH** — TASK-679I.
 *
 * ▶ The owner, 2026-11-16: *"the waveforms need to look ultra-realistic too though not just
 * filled in lines"*. The strip drew one filled outline of the peaks. It draws the fleet pen's
 * three layers now (`waveLayers`, from `Freally Bugs/plot-kit`): the band between each column's
 * extremes, the engine's loudness lit inside it, and a fine lit edge along its top and its foot;
 * the part not yet played matte, the part played lit, under the playhead's CSS clip.
 */
import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { PreviewStrip } from './PreviewStrip';
import { VIEW_W, outlineOf, waveOf } from './waveform';

const LOW = [-0.8, -0.5, -0.2, -0.05];
const HIGH = [0.9, 0.6, 0.25, 0.04];
const RMS = [0.5, 0.3, 0.1, 0.02];

describe('⛔ the peaks in depth (`waveOf`)', () => {
  it('draws the band, its two edges and the loudness inside it', () => {
    const wave = waveOf(LOW, HIGH, RMS);
    expect(wave.peak).toMatch(/^M.* Z$/);
    expect(wave.top.startsWith('M')).toBe(true);
    expect(wave.foot.startsWith('M')).toBe(true);
    expect(wave.body).toMatch(/^M.* Z$/);
  });

  it('⚠ no loudness measured: the band and its edges alone, never a made-up body', () => {
    expect(waveOf(LOW, HIGH).body).toBe('');
    // ⚠ A list that does not match the columns is not this shape's: drawn as none.
    expect(waveOf(LOW, HIGH, [0.5]).body).toBe('');
  });

  it('⚠ fewer than two columns: no layers, so the strip keeps the outline', () => {
    expect(waveOf([-0.5], [0.5], [0.3]).peak).toBe('');
    expect(outlineOf([-0.5], [0.5])).not.toBe('');
  });
});

describe('⛔ the strip draws the three layers', () => {
  const wave = waveOf(LOW, HIGH, RMS);
  const path = outlineOf(LOW, HIGH);

  it('⛔⛔ matte under the clip, lit in the played copy, its body the core light', () => {
    render(<PreviewStrip path={path} wave={wave} placeholder="nothing" progress={40} />);

    const rest = screen.getByTestId('preview-wave-rest');
    const played = screen.getByTestId('preview-wave-played');
    for (const group of [rest, played]) {
      expect(group.querySelector('.plot-wave-peak')?.getAttribute('d')).toBe(wave.peak);
      expect(group.querySelector('.plot-wave-body')?.getAttribute('d')).toBe(wave.body);
      expect(group.querySelectorAll('.plot-wave-edge')).toHaveLength(2);
    }
    // ⚠ The played copy is the one the playhead's clip reveals.
    expect(played.closest('svg')?.classList.contains('wavelyne-preview-svg-played')).toBe(true);
    expect(rest.closest('svg')?.classList.contains('wavelyne-preview-svg-played')).toBe(false);
    // ⛔ The played body is lit from the centre line by the kit's `core` ink, defined beside it.
    const fill = played.querySelector('.plot-wave-body')?.getAttribute('fill') ?? '';
    const id = /^url\(#(.+)\)$/.exec(fill)?.[1];
    expect(id).toMatch(/core$/);
    expect(played.closest('svg')?.querySelector(`linearGradient[id="${id ?? ''}"]`)).not.toBeNull();
    // ⚠ The resting body wears the stylesheet's matte tone, no ink.
    expect(rest.querySelector('.plot-wave-body')?.getAttribute('fill')).toBeNull();
    // ⛔ Never the one filled outline any more.
    expect(document.querySelector('.wavelyne-preview-outline')).toBeNull();
  });

  it('⛔ mirrors the layers on their group when reversed, never the <svg>', () => {
    render(<PreviewStrip path={path} wave={wave} placeholder="nothing" progress={0} reversed />);

    for (const part of ['rest', 'played']) {
      expect(screen.getByTestId(`preview-wave-${part}`).getAttribute('transform')).toBe(
        `translate(${VIEW_W},0) scale(-1,1)`,
      );
    }
    for (const svg of document.querySelectorAll('.wavelyne-preview-svg')) {
      expect(svg.getAttribute('transform')).toBeNull();
    }
  });

  it('⚠ a shape too short for layers draws the outline, as before', () => {
    const short = outlineOf([-0.5], [0.5]);
    render(
      <PreviewStrip path={short} wave={waveOf([-0.5], [0.5])} placeholder="nothing" progress={0} />,
    );
    expect(document.querySelectorAll('.wavelyne-preview-outline')).toHaveLength(2);
    expect(screen.queryByTestId('preview-wave-rest')).toBeNull();
  });
});
