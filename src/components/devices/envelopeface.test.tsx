/**
 * ⛔⛔ **AN INSTRUMENT'S ENVELOPES ON ITS FACE** — TASK-378.
 *
 * ▶ The traces come from the backend (`wavelyne_dsp::contour::trace`, read
 * from the saved controls); this holds the seam: an `Wavelyne Modelled Synth` panel whose face
 * is `envelope` draws each envelope that is on, names it in words with its
 * length, draws nothing for one that is off, and nothing at all when none is.
 */

import { render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { DevicePanelView } from '../../bindings/DevicePanelView';
import type { EnvelopeTrace } from '../../bindings/EnvelopeTrace';
import type { ShapeView } from '../../bindings/ShapeView';

import { DevicePanel } from './DevicePanel';
import { EnvelopeFace } from './EnvelopeFace';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

/** The shape a trace was run from — stage 2's, for the editor; the face reads only the run. */
const PLUCK: ShapeView = {
  start: 0,
  points: [
    { time: 0, level: 0, tension: 0, bend: 'tension' },
    { time: 2, level: 1, tension: 0, bend: 'tension' },
    { time: 0, level: 1, tension: 0, bend: 'tension' },
    { time: 180, level: 0, tension: 0, bend: 'tension' },
    { time: 120, level: 0, tension: 0, bend: 'tension' },
  ],
  sustain: 3,
  loopStart: null,
  loopMode: 'off',
};

/** A pluck: up, down to nothing. */
function trace(kind: string, on: boolean): EnvelopeTrace {
  return {
    kind,
    on,
    seconds: 0.6,
    released: 0.43,
    levels: [0, 1, 0.5, 0.1, 0, 0],
    a: PLUCK,
    b: PLUCK,
  };
}

const FOUR = [
  trace('amp', true),
  trace('filter', false),
  trace('pitch', true),
  trace('pan', false),
];

describe('the envelope face', () => {
  it('draws each envelope that is on, and names it with its length', () => {
    render(<EnvelopeFace traces={FOUR} />);
    expect(screen.getByTestId('face-envelope-path-amp')).toBeInTheDocument();
    expect(screen.getByTestId('face-envelope-path-pitch')).toBeInTheDocument();
    expect(screen.queryByTestId('face-envelope-path-filter')).toBeNull();
    expect(screen.queryByTestId('face-envelope-path-pan')).toBeNull();
    // ⚠ § 9: in words, beside the picture.
    expect(screen.getByTestId('face-envelope-readout-amp')).toHaveTextContent('Volume 0.60 s');
    expect(screen.getByTestId('face-envelope-readout-pitch')).toHaveTextContent('Pitch 0.60 s');
    expect(screen.getByRole('img', { name: 'Envelopes' })).toBeInTheDocument();
  });

  it('draws the run as it was measured — the peak at the top, the end at the floor', () => {
    render(<EnvelopeFace traces={[trace('amp', true)]} />);
    const d = screen.getByTestId('face-envelope-path-amp').getAttribute('d') ?? '';
    const points = d
      .split(/[ML]/)
      .map((point) => point.trim())
      .filter(Boolean);
    expect(points).toHaveLength(6);
    expect(points[1]).toBe('20.00,0.00');
    expect(points[5]).toBe('100.00,100.00');
  });

  it('draws nothing at all when no envelope is on', () => {
    const { container } = render(
      <EnvelopeFace traces={FOUR.map((one) => ({ ...one, on: false }))} />,
    );
    expect(container).toBeEmptyDOMElement();
  });

  it('is what a Crucible panel shows above its controls', () => {
    const panel: DevicePanelView = {
      id: 'device-1',
      typeId: 'modelled_synth',
      name: 'Wavelyne Modelled Synth',
      whatItIs: 'front panel for the modelled synthesis engines',
      latencySamples: 0,
      latencyMs: 0,
      params: [],
      face: { visual: 'envelope', width: 'wide', headline: 4 },
      curve: [],
      transfer: [],
      reductionDb: null,
      correlation: null,
      movedNotes: null,
      voiceOverflow: null,
      envelopes: FOUR,
    };
    render(<DevicePanel panel={panel} enabled onBypass={() => {}} onParam={() => {}} />);
    expect(screen.getByTestId('face-envelope')).toBeInTheDocument();
    expect(screen.getByTestId('face-envelope-path-amp')).toBeInTheDocument();
  });
});
