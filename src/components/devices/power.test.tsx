/**
 * ⛔⛔ **THE ON/OFF DOT** — owner instruction, 2026-09-04.
 *
 * ▶ *"On each audio effect/midi effect/vst/clap ui card for the device rack,
 * that it has a purple dot that is filled in when it is on and if you click it,
 * that it turns it off and is a hollow purple circle."*
 *
 * ⛔ **Every failure here is a silent one.** A dot that is drawn and does
 * nothing, a dot that says *on* while the device is bypassed, a dot that only
 * appears on Wavelyne's own devices and not on a VST 3 — none of them throws, and a
 * screenshot of the rack looks right in all three.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { DeviceCard as DeviceCardData } from '../../bindings/DeviceCard';

import { DeviceCardView } from './DeviceCard';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

function card(overrides: Partial<DeviceCardData> = {}): DeviceCardData {
  return {
    id: 'device-1',
    name: 'Wavelyne Limiter',
    vendor: '',
    badge: 'STOCK',
    domain: 'audio',
    enabled: true,
    presetName: null,
    latencySamples: 0,
    latencyMs: 0,
    missing: false,
    foundByName: false,
    hasEditor: true,
    face: { visual: 'gainReduction', width: 'normal', headline: 3 },
    // ⚠ Ungrouped — the group's own dot has its own test.
    group: null,
    knobs: [],
    ...overrides,
  };
}

function show(overrides: Partial<DeviceCardData> = {}) {
  const onBypass = vi.fn();
  render(
    <DeviceCardView
      card={card(overrides)}
      index={0}
      onBypass={onBypass}
      onRemove={() => {}}
      onOpenEditor={() => {}}
      onReload={() => {}}
      onLocate={() => {}}
      onParam={() => {}}
      reorder={{ group: 'rack' }}
      dragging={false}
    />,
  );
  return onBypass;
}

describe('the on/off dot', () => {
  it('⛔ is FILLED when the device is on and HOLLOW when it is off', () => {
    // ⚠ The fill is a data attribute rather than a class, so the stylesheet
    // owns what *filled* looks like and this owns what it MEANS.
    const { unmount } = render(<div />);
    unmount();

    show({ enabled: true });
    expect(screen.getByTestId('device-power-device-1').dataset.on).toBe('true');
    screen.getByTestId('device-power-device-1').remove();

    show({ enabled: false });
    expect(screen.getByTestId('device-power-device-1').dataset.on).toBe('false');
  });

  it('⛔⛔ clicking it switches the device off', () => {
    // ⚠ **The same act as Bypass, through the same handler.** Two controls that
    // both switch a device off would be two answers to one question.
    const onBypass = show({ enabled: true });
    fireEvent.click(screen.getByTestId('device-power-device-1'));
    expect(onBypass).toHaveBeenCalledWith('device-1', false);
  });

  it('and clicking it again switches it back on', () => {
    const onBypass = show({ enabled: false });
    fireEvent.click(screen.getByTestId('device-power-device-1'));
    expect(onBypass).toHaveBeenCalledWith('device-1', true);
  });

  it('⛔ a hosted VST 3 gets one too', () => {
    // ▶ The owner asked for it on *"each audio effect/midi effect/vst/clap"*.
    // A dot that appeared only on Wavelyne's own devices would be the rack telling
    // a producer their plugin is a different kind of thing.
    const onBypass = show({ badge: 'VST3', vendor: 'Example', enabled: true });
    fireEvent.click(screen.getByTestId('device-power-device-1'));
    expect(onBypass).toHaveBeenCalledWith('device-1', false);
  });

  it('⛔ says its state out loud, because filled-against-hollow is a shape', () => {
    // ⚠ § 9: no meaning by appearance alone. A screen reader cannot see a fill.
    show({ enabled: true });
    const dot = screen.getByTestId('device-power-device-1');
    expect(dot.getAttribute('aria-pressed')).toBe('true');
    expect(dot.getAttribute('aria-label')).toBe('Switch off');
  });

  it('is a real button, not a styled span', () => {
    // ⚠ A `<span>` with an onClick is unreachable from a keyboard, and this is
    // the control a producer uses most on the card.
    show();
    expect(screen.getByTestId('device-power-device-1').tagName.toLowerCase()).toBe('button');
  });
});
