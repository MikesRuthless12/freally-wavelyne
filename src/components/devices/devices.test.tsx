/**
 * ⛔ **The device rack** — TASK-071A.
 *
 * ⚠ **What is worth testing here is what a card SAYS**, not that React renders.
 * Every claim below is one a producer relies on and one that a plausible
 * implementation gets wrong:
 *
 *  - Bypass and Remove are different gestures with different consequences, and
 *    the card has to make that visible.
 *  - A missing plugin keeps its name and offers *Locate…* — FR-042's rule that
 *    a device never disappears.
 *  - The latency readout is the number the compensation uses.
 *  - A reorder drag lands where the producer pointed, in **both** directions —
 *    the off-by-one every hand-rolled reorder ships with once.
 */

import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { DeviceCard } from '../../bindings/DeviceCard';
import type { RackView } from '../../bindings/RackView';
import { resetPluginsForTest, useRack } from '../../state/plugins';
import { useMixer } from '../../state/seam';

import { DeviceRack } from './DeviceRack';

const { callBackend, hasBackend } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined as unknown),
  ),
  hasBackend: vi.fn(() => true),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult: (command: string, args?: Record<string, unknown>) =>
    callBackend(command, args).then((value) => ({ value })),
  hasBackend,
}));

/**
 * Real UUIDs, because Rust parses them and refuses anything else — a fixture
 * with a fake id would pass here and fail against the real seam.
 */
const TRACK = '11111111-1111-4111-8111-111111111111';
const EQ = '22222222-2222-4222-8222-222222222222';
const REVERB = '33333333-3333-4333-8333-333333333333';

function card(id: string, name: string, extra: Partial<DeviceCard> = {}): DeviceCard {
  return {
    id,
    name,
    vendor: 'Example',
    badge: 'CLAP',
    domain: 'audio',
    enabled: true,
    presetName: null,
    latencySamples: 0,
    latencyMs: 0,
    missing: false,
    foundByName: false,
    hasEditor: true,
    // ⚠ **Empty unless a test says otherwise.** These fixtures are hosted
    // plugins (`badge: 'CLAP'`), and a hosted plugin genuinely carries no knobs
    // of ours — so the default here is the real default, not a convenience.
    // ⚠ A plain face — TASK-101. A fixture that declared a picture would be
    // ⚠ Ungrouped — TASK-102. A fixture in a group would be asserting about a
    // header this card's test never renders.
    group: null,
    // asserting about a device that does not exist.
    face: { visual: 'none', width: 'normal', headline: 3 },
    knobs: [],
    ...extra,
  };
}

function show(cards: DeviceCard[], extra: Partial<RackView> = {}): void {
  useMixer.setState({ selected: TRACK });
  useRack.setState({
    view: {
      track: TRACK,
      cards,
      totalLatencySamples: 0,
      totalLatencyMs: 0,
      collapsed: false,
      // ⚠ No producer-defined groups — TASK-102 has its own tests.
      groups: [],
      drops: [],
      ...extra,
    },
    collapsed: extra.collapsed ?? false,
    refusal: undefined,
  });
}

/** Every gap in a chain of `count` devices takes a device of `domain`. */
function allGapsOpen(count: number): RackView['drops'] {
  const gaps = Array.from({ length: count + 1 }, (_unused, index) => ({
    index,
    refusal: null,
  }));
  return [
    { domain: 'note', gaps },
    { domain: 'instrument', gaps },
    { domain: 'audio', gaps },
  ];
}

/**
 * Drags one card onto another, the way a mouse does.
 *
 * ⛔ Pointer events, not HTML5 drag — WebView2 hands every in-page drag to
 * Tauri's file-drop handler before the page sees it. ⚠ The move must clear
 * `THRESHOLD_PX` or nothing has been dragged at all.
 */
function drag(from: HTMLElement, to: HTMLElement): void {
  fireEvent.pointerDown(from, { button: 0, pointerId: 1, clientX: 0, clientY: 0 });
  fireEvent.pointerMove(to, { pointerId: 1, clientX: 0, clientY: 40 });
  fireEvent.pointerUp(to, { pointerId: 1, clientX: 0, clientY: 40 });
}

describe('the device rack', () => {
  beforeEach(() => {
    callBackend.mockClear();
    resetPluginsForTest();
    useMixer.setState({ selected: null });
  });

  it('says to select a track rather than drawing an empty rack for nothing', () => {
    render(<DeviceRack />);
    expect(screen.getByTestId('rack-no-track')).toBeInTheDocument();
  });

  it('is honest about a track with no devices on it', () => {
    show([]);
    render(<DeviceRack />);
    expect(screen.getByTestId('rack-empty')).toBeInTheDocument();
  });

  it('draws a card per device, in chain order', () => {
    show([card(EQ, 'EQ'), card(REVERB, 'Reverb')]);
    render(<DeviceRack />);
    const cards = screen.getAllByTestId(/^device-card-/);
    expect(cards).toHaveLength(2);
    expect(cards[0]?.getAttribute('data-index')).toBe('0');
    expect(cards[1]?.getAttribute('data-index')).toBe('1');
  });

  it('⛔ bypass keeps the device on the card and remove is a different button', async () => {
    // The difference users notice: a bypassed device is still there, still
    // declaring its delay. Two gestures, two commands, two outcomes.
    show([card(EQ, 'EQ', { latencySamples: 512, latencyMs: 10.7 })]);
    render(<DeviceRack />);

    // ⛔⛔ **THE DOT IS THE BYPASS, AND IT IS THE ONLY ONE.** ▶ Owner,
    // 2026-09-05: *"i do not need a 'Bypass' button or label, and i just need
    // the one dot on the top left which enables it to turn on and off when you
    // click the dot for the bypass"*. There used to be a `Bypass` button in the
    // actions row calling the same handler; this line used to click it.
    // ⚠ **And this is the only test that drives the dot through the RACK**, so
    // it is what proves `onBypass` is wired to `device_set_enabled` at all —
    // `cardaffordances.test.tsx` and `power.test.tsx` both render the card on
    // its own and can only see that a prop was called.
    fireEvent.click(screen.getByTestId(`device-power-${EQ}`));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('device_set_enabled', {
        track: TRACK,
        device: EQ,
        enabled: false,
      });
    });
    expect(screen.getByTestId(`device-card-${EQ}`)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(`device-remove-${EQ}`));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('device_remove', {
        track: TRACK,
        device: EQ,
      });
    });
  });

  it('⛔ shows the delay a device costs, in samples and in milliseconds', () => {
    // ⚠ No host shows this well, and a producer tracking vocals needs it.
    show([card(EQ, 'Linear EQ', { latencySamples: 1920, latencyMs: 40 })]);
    render(<DeviceRack />);
    const readout = screen.getByTestId(`device-latency-${EQ}`).textContent ?? '';
    expect(readout).toContain('1920');
    expect(readout).toContain('40.0');
  });

  it('⛔ a missing plugin keeps its name and offers Locate rather than disappearing', () => {
    // FR-042 and § 12: a device that vanishes takes its automation's meaning
    // with it.
    show([card(EQ, 'Supermassive', { missing: true })]);
    render(<DeviceRack />);

    expect(screen.getByTestId(`device-card-${EQ}`)).toHaveAttribute('data-missing', 'true');
    expect(screen.getByTestId(`device-missing-${EQ}`).textContent).toContain('Supermassive');
    expect(screen.getByTestId(`device-locate-${EQ}`)).toBeInTheDocument();
    // ⚠ And it offers neither Open nor Reload: there is nothing to open.
    expect(screen.queryByTestId(`device-open-${EQ}`)).toBeNull();
  });

  it('⚠ says when a plugin was matched by name rather than by id', () => {
    show([card(EQ, 'Vital', { foundByName: true })]);
    render(<DeviceRack />);
    expect(screen.getByTestId(`device-guess-${EQ}`)).toBeInTheDocument();
  });

  it('⛔ a device with no window of its own is offered no Open, and the rack says why', () => {
    // ▶ **Owner, 2026-09-05:** *"it should only have the 'Open' there if you can
    // expand it to a bigger view"*. ⚠ It used to be drawn DISABLED with a
    // sentence in its tooltip (§ F-34) — and a greyed button is still a label,
    // which is what the owner asked to be rid of. See `opensToMore`.
    //
    // ⛔ **But the sentence outlives the button**, and that is the half worth
    // gating: deleting both would leave a hosted plugin that has a real
    // interface sitting on a card that never mentions the interface exists.
    // ⚠ These fixtures are CLAP plugins, and this is what a producer on macOS or
    // Linux sees for every one of them — `Embedding::can_show_editors()` is
    // `cfg!(windows)`.
    show([card(EQ, 'EQ', { hasEditor: false })]);
    render(<DeviceRack />);
    expect(screen.queryByTestId(`device-open-${EQ}`)).toBeNull();
    expect(screen.getByTestId(`device-no-editor-${EQ}`).textContent ?? '').not.toBe('');
    // ⚠ And the card keeps its other acts — the device is still loaded, and its
    // dot still switches it off.
    expect(screen.getByTestId(`device-reload-${EQ}`)).toBeInTheDocument();
    expect(screen.getByTestId(`device-power-${EQ}`)).toBeInTheDocument();
  });

  it('⛔ dragging a card forward lands it AFTER the target', async () => {
    // The off-by-one every hand-rolled reorder ships with once.
    show([card(EQ, 'EQ'), card(REVERB, 'Reverb')]);
    render(<DeviceRack />);
    drag(screen.getByTestId(`device-card-${EQ}`), screen.getByTestId(`device-card-${REVERB}`));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('device_move', {
        track: TRACK,
        device: EQ,
        to: 2,
      });
    });
  });

  it('⛔ dragging a card back lands it BEFORE the target', async () => {
    show([card(EQ, 'EQ'), card(REVERB, 'Reverb')]);
    render(<DeviceRack />);
    drag(screen.getByTestId(`device-card-${REVERB}`), screen.getByTestId(`device-card-${EQ}`));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('device_move', {
        track: TRACK,
        device: REVERB,
        to: 0,
      });
    });
  });

  it('⚠ a drag that ends on nothing changes nothing', () => {
    show([card(EQ, 'EQ'), card(REVERB, 'Reverb')]);
    render(<DeviceRack />);
    const source = screen.getByTestId(`device-card-${EQ}`);
    fireEvent.pointerDown(source, { button: 0, pointerId: 1, clientX: 0, clientY: 0 });
    fireEvent.pointerMove(document.body, { pointerId: 1, clientX: 0, clientY: 40 });
    fireEvent.pointerUp(document.body, { pointerId: 1, clientX: 0, clientY: 40 });
    expect(callBackend).not.toHaveBeenCalledWith('device_move', expect.anything());
  });

  it('⛔ shows the whole chain’s delay, which is what the mixer compensates by', () => {
    show([card(EQ, 'EQ')], { totalLatencySamples: 2048, totalLatencyMs: 42.7 });
    render(<DeviceRack />);
    const readout = screen.getByTestId('rack-latency').textContent ?? '';
    expect(readout).toContain('2048');
    expect(readout).toContain('42.7');
  });

  it('⚠ a rack past a few devices draws collapsed, and can be opened', () => {
    // The thing a producer looks at a rack for is the order, and twelve cards
    // at full height is a scroll.
    show([card(EQ, 'A'), card(REVERB, 'B')], { collapsed: true });
    render(<DeviceRack />);
    expect(screen.getByTestId('device-rack')).toHaveAttribute('data-collapsed', 'true');
    fireEvent.click(screen.getByTestId('rack-collapse'));
    expect(screen.getByTestId('device-rack')).toHaveAttribute('data-collapsed', 'false');
  });

  it('⛔ shows the sentence a refused drop produced rather than doing nothing', () => {
    // § F-34: a control that will not accept something explains why.
    show([card(EQ, 'Synth')]);
    useRack.setState({ refusal: 'a note device has to come before the instrument' });
    render(<DeviceRack />);
    expect(screen.getByTestId('rack-refusal').textContent).toContain('before the instrument');
  });

  it('⛔ offers a gap before every card and one after the last', () => {
    // A chain a producer can only ever add to the *front* of is not a chain,
    // and one they can only add to the end of is not either.
    show([card(EQ, 'EQ'), card(REVERB, 'Reverb')], { drops: allGapsOpen(2) });
    render(<DeviceRack />);
    expect(screen.getByTestId('chain-gap-0')).toBeInTheDocument();
    expect(screen.getByTestId('chain-gap-1')).toBeInTheDocument();
    expect(screen.getByTestId('chain-gap-2')).toBeInTheDocument();
  });

  it('⛔ a gap that will not take what is being dragged says why, before the drop', () => {
    // § F-34, and the sentence is Rust's — computing it here would be a second
    // implementation of § 2.4a's rule.
    show([card(EQ, 'Synth')], {
      drops: [
        {
          domain: 'note',
          gaps: [
            { index: 0, refusal: null },
            { index: 1, refusal: 'a note device has to come before the instrument' },
          ],
        },
      ],
    });
    useRack.setState({ picked: { uid: 'com.example.arp', domain: 'note' } });
    render(<DeviceRack />);

    const allowed = screen.getByTestId('chain-gap-0');
    const refused = screen.getByTestId('chain-gap-1');
    expect(allowed).toHaveAttribute('data-refused', 'false');
    expect(refused).toHaveAttribute('data-refused', 'true');
    expect(refused.getAttribute('title')).toContain('before the instrument');
    expect(refused.textContent).toContain('before the instrument');
  });

  it('⚠ the gaps are dark until something is picked up', () => {
    show([card(EQ, 'EQ')], { drops: allGapsOpen(1) });
    render(<DeviceRack />);
    expect(screen.getByTestId('chain-gap-0')).toHaveAttribute('data-active', 'false');
  });

  it('opens a hosted plugin’s own window through the seam', async () => {
    show([card(EQ, 'Surge XT')]);
    render(<DeviceRack />);
    fireEvent.click(screen.getByTestId(`device-open-${EQ}`));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('device_open_editor', {
        track: TRACK,
        device: EQ,
      });
    });
  });

  it('⛔ offers Reload, which is FR-042’s way back from a crash', async () => {
    show([card(EQ, 'Surge XT')]);
    render(<DeviceRack />);
    fireEvent.click(screen.getByTestId(`device-reload-${EQ}`));
    await waitFor(() => {
      expect(callBackend).toHaveBeenCalledWith('device_reload', {
        track: TRACK,
        device: EQ,
      });
    });
  });

  it('groups the rack by domain, and heads each group once', () => {
    // ⛔⛔ **THE GROUPING** — owner, 2026-09-02: the cards *"be grouped"*.
    //
    // ⚠ **Derived from the order, not stored.** § 2.4a guarantees the domains
    // cannot interleave, so "did the domain change since the card above?" is the
    // whole rule — and a stored grouping would be a second opinion about a
    // structure the chain already enforces.
    show([
      card(EQ, 'Wavelyne Scale', { domain: 'note' }),
      card(REVERB, 'Wavelyne Modelled Synth', { domain: 'instrument' }),
      card('44444444-4444-4444-8444-444444444444', 'Wavelyne EQ', { domain: 'audio' }),
      card('55555555-5555-4555-8555-555555555555', 'Wavelyne Reverb', { domain: 'audio' }),
    ]);
    render(<DeviceRack />);

    expect(screen.getByTestId('device-group-note')).toBeInTheDocument();
    expect(screen.getByTestId('device-group-instrument')).toBeInTheDocument();
    // ⚠ **One heading for two effects, not two.** A heading per card would be
    // a label, not a group.
    expect(screen.getAllByTestId('device-group-audio')).toHaveLength(1);
  });
});
