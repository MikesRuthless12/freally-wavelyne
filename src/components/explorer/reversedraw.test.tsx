/**
 * ⛔⛔ **REVERSE IS VISIBLE, NOT ONLY AUDIBLE.**
 *
 * ▶ Owner report, 2026-09-05: *"when i hit the 'reverse' enabler for the
 * 'Preview Player' then it should reverse the shown audio clip so that you can
 * see that it is being played backwards."*
 *
 * ## ⚠ What is mirrored, and what deliberately is not
 *
 * **The shape is mirrored. The playhead and the played tint are not.** In
 * reverse the voice starts at the file's end and walks back, so the sound
 * arriving first is the file's last — mirroring the shape is what puts that
 * sound under the left edge, where the playhead starts and travels rightwards.
 * ⛔ Mirroring the whole strip would send the playhead backwards, which is a
 * different and wrong claim about what is happening.
 *
 * ⛔ **And the mirror is on the `<path>`, not on the `<svg>`.**
 * `.wavelyne-preview-svg-played` is clipped with
 * `clip-path: inset(0 calc(100% - var(--preview-progress)) 0 0)`, and a CSS
 * transform on the element maps the *result* of that clip — so an element-level
 * mirror would fill the played tint from the wrong side and make the two layers
 * disagree about which part had been heard. ⚠ jsdom computes no clip-path, so
 * that failure is invisible to a rendering test; the assertion below is on
 * WHERE the transform sits, which is the thing that can actually be got wrong.
 *
 * ⚠ **Nothing here touches a file.** Reverse means three different things in
 * this product — a baked lane instrument, a clip operation, and this, which is
 * only the direction the read walks.
 */

import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { PreviewStrip } from './PreviewStrip';
import { VIEW_W } from './waveform';

/** A path whose two ends are distinguishable, so a mirror is provable. */
const PATH = 'M0,10 L100,10 L100,90 L0,90 Z';

/** Two notes at opposite ends, for the `.mid` branch. */
const CLIP = {
  notes: [
    { at: 0, width: 0.1, row: 0.1, velocity: 1 },
    { at: 0.9, width: 0.1, row: 0.9, velocity: 1 },
  ],
} as never;

describe('⛔ the preview strip says which way it is playing', () => {
  it('⛔⛔ mirrors the waveform when reverse is on', () => {
    render(
      <PreviewStrip path={PATH} placeholder="nothing" progress={0} reversed onPress={() => {}} />,
    );

    const outlines = document.querySelectorAll('.wavelyne-preview-outline');
    expect(outlines.length).toBeGreaterThan(0);
    for (const outline of outlines) {
      expect(outline.getAttribute('transform')).toBe(`translate(${VIEW_W},0) scale(-1,1)`);
    }
  });

  it('draws it the way round it is when reverse is off', () => {
    render(<PreviewStrip path={PATH} placeholder="nothing" progress={0} onPress={() => {}} />);

    for (const outline of document.querySelectorAll('.wavelyne-preview-outline')) {
      expect(outline.getAttribute('transform')).toBeNull();
    }
  });

  it('⛔ mirrors the PATH, never the <svg> that carries the played clip', () => {
    // ⛔ **The regression that would look right and be wrong.** Moving the
    // transform up to the `<svg>` is the obvious simplification and it breaks
    // the played tint, which jsdom cannot show. So the placement is asserted.
    render(
      <PreviewStrip path={PATH} placeholder="nothing" progress={50} reversed onPress={() => {}} />,
    );

    for (const svg of document.querySelectorAll('.wavelyne-preview-svg')) {
      expect(svg.getAttribute('transform')).toBeNull();
      expect((svg as SVGElement).style.transform).toBe('');
    }
  });

  it('⚠ mirrors a MIDI clip too, in one group rather than per note', () => {
    // A `.mid` preview draws notes instead of a waveform and is played by the
    // same transport — so it reverses the same way, and a producer must be able
    // to see that.
    render(<PreviewStrip clip={CLIP} path="" placeholder="nothing" progress={0} reversed />);

    const notes = document.querySelectorAll('.wavelyne-preview-note');
    expect(notes.length).toBe(2);
    // ⚠ The transform is on the group, so no note carries one of its own.
    for (const note of notes) {
      expect(note.getAttribute('transform')).toBeNull();
    }
    const group = screen.getByTestId('preview-clip').querySelector('g');
    expect(group?.getAttribute('transform')).toBe(`translate(${VIEW_W},0) scale(-1,1)`);
  });

  it('⚠ says so on the strip, so the state is inspectable', () => {
    render(<PreviewStrip path={PATH} placeholder="nothing" progress={0} reversed />);
    expect(screen.getByTestId('preview-wave').getAttribute('data-reversed')).toBe('true');
  });
});
