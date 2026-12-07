/**
 * ⛔⛔ **WHAT A DEVICE OFFERS, ON ITS CARD AND ON ITS PANEL — AND WHAT IT NO
 * LONGER OFFERS.**
 *
 * ▶ **Owner, 2026-09-05, on the switch:** *"for the audio/midi effects...i do
 * not need a 'Bypass' button or label, and i just need the one dot on the top
 * left which enables it to turn on and off when you click the dot for the
 * bypass and the dot either fills in when it is on or is hollow when it is
 * bypassing."*
 *
 * ▶ **And on `Open`:** *"why is there an 'Open' label on the midi effects if you
 * cannot make some of them bigger than they appear as the UI card that is
 * already there, it should only have the 'Open' there if you can expand it to a
 * bigger view, not if there is only the same view with the UI card that you can
 * already see"* — and, on follow-up, *"and on the audio effects too."*
 *
 * ## ⛔ Why these are asserted as GESTURES rather than as identifiers
 *
 * A test that queried `device-bypass-…` and expected `null` would go green the
 * day somebody renamed the test id, with the button still on the card. So the
 * removal is asserted the only way that cannot lie: **every button is clicked,
 * and exactly one of them is allowed to switch the device off.** ⚠ Two controls
 * for one act is what the owner asked to be rid of, and it is also what
 * `DeviceCard`'s own note calls "two answers to one question".
 *
 * ## ⛔⛔ AND BOTH PLACES THE DOT LIVES ARE DRIVEN HERE
 *
 * The word `Bypass` was on the card **and** on the open panel's header, and the
 * header's dot was an `aria-hidden` `<span>` — a picture of the state next to
 * the control for it. Promoting that span to the panel's only switch is the
 * larger accessibility change of the two, so `DevicePanel` is rendered and
 * clicked here exactly as the card is. ⚠ A change guarded on one of two callers
 * is this project's recorded signature defect; see `MEMORY.md`.
 */

import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { CardKnob } from '../../bindings/CardKnob';
import type { DeviceCard as DeviceCardData } from '../../bindings/DeviceCard';
import type { DevicePanelView } from '../../bindings/DevicePanelView';

import { DeviceCardView } from './DeviceCard';
import { DevicePanel } from './DevicePanel';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

const ID = 'device-1';

/**
 * One control on a card, shaped as `card_knobs` produces them.
 *
 * ⛔ **`at` is the DEVICE's index and does not start at 0**, because
 * `card_knobs` skips choices — `Wavelyne Compressor` opens with a circuit selector.
 */
function knob(at: number, id: string, name: string): CardKnob {
  return {
    at,
    param: {
      id,
      name,
      labelKey: id,
      unit: 'dB',
      min: -60,
      max: 0,
      default: -18,
      taper: 'linear',
      decimals: 1,
      choices: [],
      choiceKeys: [],
      value: -18,
      travel: 0.7,
      readout: '-18.0 dB',
      readoutFine: '-18.00 dB',
      detent: null,
    },
  };
}

/**
 * ⚠ **A declared, built stock device by default** — `Wavelyne Compressor`, the Studio
 * Compressor: `Face::showing(Visual::GainReduction, 4)`, eight controls, four of
 * them on its card. A fixture that defaulted to a device with nothing behind it
 * would make the interesting case the easy one.
 */
function card(overrides: Partial<DeviceCardData> = {}): DeviceCardData {
  return {
    id: ID,
    name: 'Wavelyne Compressor',
    vendor: '',
    badge: 'STOCK',
    domain: 'audio',
    enabled: true,
    presetName: null,
    latencySamples: 0,
    latencyMs: 0,
    missing: false,
    foundByName: false,
    hasEditor: false,
    face: { visual: 'gainReduction', width: 'normal', headline: 4 },
    group: null,
    knobs: [knob(1, 'threshold', 'Threshold'), knob(2, 'ratio', 'Ratio')],
    ...overrides,
  };
}

function show(overrides: Partial<DeviceCardData> = {}) {
  const spies = {
    onBypass: vi.fn(),
    onRemove: vi.fn(),
    onOpenEditor: vi.fn(),
    onReload: vi.fn(),
    onLocate: vi.fn(),
    onParam: vi.fn(),
  };
  const { unmount } = render(
    <DeviceCardView
      card={card(overrides)}
      index={0}
      onBypass={spies.onBypass}
      onRemove={spies.onRemove}
      onOpenEditor={spies.onOpenEditor}
      onReload={spies.onReload}
      onLocate={spies.onLocate}
      onParam={spies.onParam}
      reorder={{ group: 'device-card' }}
      dragging={false}
    />,
  );
  return { ...spies, unmount };
}

/** The card element itself, so nothing outside it is ever counted. */
function theCard(): HTMLElement {
  return screen.getByTestId(`device-card-${ID}`);
}

describe('⛔ the Bypass button is gone and the dot is the whole switch', () => {
  it('draws no control called Bypass, on a stock device or a hosted one', () => {
    // ▶ *"i do not need a 'Bypass' button or label"*. ⚠ Asserted on the
    // accessible name and on the card's own text, because either one of those
    // is what a producer actually reads.
    for (const badge of ['STOCK', 'VST3'] as const) {
      const { unmount } = show({ badge, vendor: badge === 'STOCK' ? '' : 'Example' });
      expect(within(theCard()).queryByRole('button', { name: /bypass/i })).toBeNull();
      expect(theCard().textContent ?? '').not.toMatch(/bypass/i);
      unmount();
    }
  });

  it('⛔⛔ leaves EXACTLY ONE control that switches the device off', () => {
    // ⛔ **The gesture, not the identifier.** Every button on the card is
    // clicked in turn; only one of them may reach `onBypass`. A second one —
    // the button this change removes — would make this two.
    const spies = show({ enabled: true });
    const buttons = within(theCard()).getAllByRole('button');
    const switches = buttons.filter((button) => {
      spies.onBypass.mockClear();
      fireEvent.click(button);
      return spies.onBypass.mock.calls.length > 0;
    });
    expect(switches).toHaveLength(1);
    // ⚠ And it is the DOT — a control with no label of its own, which is what
    // the owner asked for: *"just...the one dot on the top left"*. ⛔ And the dot is
    // the LIGHT itself now, the hardware set's rendered lamp, no key round it (the owner,
    // 2026-11-17: *"you should just have to click the light to turn on and off the plugin
    // … just like Ableton's"*).
    expect(switches[0]?.className).toContain('wavelyne-lamp-toggle');
    expect(switches[0]?.textContent).toBe('');
  });

  it('⛔ clicking the dot switches the device off, and again switches it on', () => {
    const off = show({ enabled: true });
    fireEvent.click(screen.getByTestId(`device-power-${ID}`));
    expect(off.onBypass).toHaveBeenCalledWith(ID, false);
    off.unmount();

    const on = show({ enabled: false });
    fireEvent.click(screen.getByTestId(`device-power-${ID}`));
    expect(on.onBypass).toHaveBeenCalledWith(ID, true);
  });

  it('⛔ the dot FILLS when it is on and is HOLLOW when it is bypassing', () => {
    // ⚠ The fill is a data attribute — the stylesheet owns what *filled* looks
    // like, and this owns what it MEANS. ⛔ And `aria-pressed` beside it,
    // because filled-against-hollow is a shape a screen reader cannot see, and
    // the dot is now the ONLY affordance for this act.
    const first = show({ enabled: true });
    const on = screen.getByTestId(`device-power-${ID}`);
    expect(on.dataset.on).toBe('true');
    expect(on.getAttribute('aria-pressed')).toBe('true');
    expect(on.getAttribute('aria-label')).toBe('Switch off');
    first.unmount();

    show({ enabled: false });
    const off = screen.getByTestId(`device-power-${ID}`);
    expect(off.dataset.on).toBe('false');
    expect(off.getAttribute('aria-pressed')).toBe('false');
    expect(off.getAttribute('aria-label')).toBe('Switch on');
  });
});

/**
 * ⛔⛔ **THE SAME RULE ON THE OPEN PANEL, WHICH IS THE OTHER HALF OF THE
 * CHANGE.**
 *
 * ⚠ `DevicePanel` and not `DeviceShell`, because the panel is what the rack
 * actually renders and the shell is what it renders *through*: driving the pair
 * is what proves a producer with a panel open can still switch the device off.
 */
function panelOf(): DevicePanelView {
  return {
    id: ID,
    typeId: 'compressor',
    name: 'Wavelyne Compressor',
    whatItIs: 'clean compressor, four modelled circuits',
    latencySamples: 0,
    latencyMs: 0,
    params: [],
    face: { visual: 'none', width: 'normal', headline: 3 },
    curve: [],
    reductionDb: null,
    correlation: null,
    transfer: [],
    movedNotes: null,
    voiceOverflow: null,
  };
}

function openPanel(enabled: boolean) {
  const onBypass = vi.fn();
  const onParam = vi.fn();
  const { unmount } = render(
    <DevicePanel panel={panelOf()} enabled={enabled} onBypass={onBypass} onParam={onParam} />,
  );
  return { onBypass, unmount };
}

/** The panel's chassis, so nothing outside it is ever counted. */
function thePanel(): HTMLElement {
  return screen.getByTestId('device-panel-compressor');
}

describe("⛔ the open panel's header carries the same one dot", () => {
  it('draws no control called Bypass on the panel either', () => {
    // ⚠ The header said the word a second time, over a dot that was an
    // `aria-hidden` <span>. The owner asked for one dot, not one dot and a word.
    openPanel(true);
    expect(within(thePanel()).queryByRole('button', { name: /bypass/i })).toBeNull();
    expect(thePanel().textContent ?? '').not.toMatch(/bypass/i);
  });

  it('⛔⛔ leaves EXACTLY ONE control on the panel that switches the device off', () => {
    // ⛔ The gesture again, not the identifier: every button in the panel is
    // clicked and only one may reach `onBypass`.
    const panel = openPanel(true);
    const switches = within(thePanel())
      .getAllByRole('button')
      .filter((button) => {
        panel.onBypass.mockClear();
        fireEvent.click(button);
        return panel.onBypass.mock.calls.length > 0;
      });
    expect(switches).toHaveLength(1);
    // ⚠ The same light as the card's: the set's lamp, clicked (2026-11-17).
    expect(switches[0]?.className).toContain('wavelyne-lamp-toggle');
    expect(switches[0]?.textContent).toBe('');
  });

  it('⛔ the panel dot sends the OPPOSITE of what the device is, both ways', () => {
    // ⛔ **A switch that re-sent the state it already had would never turn
    // anything off**, and the dot would never change — a defect a screenshot
    // cannot show, because the dot looks right in both frames.
    const off = openPanel(true);
    fireEvent.click(screen.getByTestId('device-power'));
    expect(off.onBypass).toHaveBeenCalledWith(false);
    off.unmount();

    const on = openPanel(false);
    fireEvent.click(screen.getByTestId('device-power'));
    expect(on.onBypass).toHaveBeenCalledWith(true);
  });

  it('⛔ it is a real button that announces its state, never a styled span', () => {
    // ⛔ § 9 forbids meaning by appearance alone, and this is the ONLY way to
    // bypass a device from its open panel — a span would put the act out of
    // reach of a keyboard entirely.
    const first = openPanel(true);
    const on = screen.getByTestId('device-power');
    expect(on.tagName).toBe('BUTTON');
    expect(on.getAttribute('aria-hidden')).toBeNull();
    expect(on.dataset.on).toBe('true');
    expect(on.getAttribute('aria-pressed')).toBe('true');
    expect(on.getAttribute('aria-label')).toBe('Switch off');
    first.unmount();

    openPanel(false);
    const off = screen.getByTestId('device-power');
    expect(off.dataset.on).toBe('false');
    expect(off.getAttribute('aria-pressed')).toBe('false');
    expect(off.getAttribute('aria-label')).toBe('Switch on');
  });
});

describe('⛔ Open is offered only where opening shows more than the card', () => {
  /**
   * Is there a way in on this card at all? ⚠ A stock card's is the arrow on its head, *Expand*
   * (2026-11-17, Ableton's way); a hosted plugin's the worded *Open* on its foot.
   */
  function hasOpen(): boolean {
    const card = within(theCard());
    return (
      card.queryByRole('button', { name: 'Open' }) !== null ||
      card.queryByRole('button', { name: 'Expand' }) !== null
    );
  }

  it('a built stock device opens, because its panel carries the rest of it', () => {
    // ⛔⛔ **AND THIS IS THE COMMON CASE, DELIBERATELY.** The roster was counted:
    // not one of the sixty-nine built devices has a card that is the whole view
    // — the narrowest is `Wavelyne Modelled Synth` at 3 controls against 2 on the card — so
    // every audio and note effect a producer can add keeps its `Open`. Taking it
    // off them would put `Wavelyne MPE Shaper`'s other seventeen controls out of reach, and an
    // unreachable control is worse than a spurious label.
    show();
    expect(hasOpen()).toBe(true);
  });

  it('⛔⛔ a device with NOTHING behind Open does not offer it', () => {
    // ⛔ **`panel::device_panel` refuses a device with no controls** — an
    // explicit `if spec.params.is_empty() { return None }` — and it answers
    // `None` for a type_id it has no spec for at all. Both shapes reach the card
    // as an EMPTY `knobs`, because `card_knobs` reads the very same spec.
    // ⚠ This is not hypothetical: the six `Status::Declared` devices — `Wavelyne Frequency Carve`,
    // `Wavelyne Reverse Reverb`, `Wavelyne Chain Morph`, `Wavelyne Hardware`, `Wavelyne Track Replay`, `Wavelyne Folder Kit` — are exactly this, and
    // `Open` on one of them opened nothing at all.
    show({
      name: 'Wavelyne Frequency Carve',
      knobs: [],
      face: { visual: 'eqCurve', width: 'wide', headline: 3 },
    });
    expect(hasOpen()).toBe(false);
    // ⚠ And nothing is left disabled in its place: § F-34 asks a disabled
    // control to explain itself, and the owner's answer is not to draw one.
    expect(within(theCard()).queryByRole('button', { name: /open/i })).toBeNull();
    // ⚠ The card itself does not disappear — FR-042 § 12.
    expect(theCard().textContent ?? '').toContain('Wavelyne Frequency Carve');
  });

  it('⛔⛔ a DECLARED PICTURE neither earns Open nor takes it away', () => {
    // ⛔⛔ **THE PICTURE IS NOT THE SIGNAL, AND THIS PINS IT FROM BOTH SIDES.**
    //
    // (i) `TransferCurve`, `Spectrum` and `Scope` are *declared and draw
    //     nothing* — `StockDevice` has no `transfer_at`, no live FFT tap and no
    //     sample tap, so `DeviceFace` returns `null` for all three. A rule that
    //     granted `Open` on the strength of one would put a producer on a panel
    //     showing the same card again. 14 devices declare `Scope`.
    // (ii) And a rule that granted it on a picture that DOES draw would be the
    //     same mistake with a nicer outcome, so `gainReduction` with nothing
    //     behind it is refused too — `device_panel` would answer `None` and
    //     there would be no panel to draw the meter on.
    // (iii) The other direction is the one that would have been a real
    //     regression: deciding on the visual *negatively* takes `Open` off the
    //     forty-nine devices that declare no drawable picture, `Wavelyne MPE Shaper` and
    //     `Wavelyne Range Avoid` among them, and puts twenty controls out of reach.
    for (const visual of ['scope', 'transferCurve', 'spectrum', 'gainReduction'] as const) {
      const undrawable = show({ knobs: [], face: { visual, width: 'compact', headline: 3 } });
      expect(hasOpen()).toBe(false);
      undrawable.unmount();

      const carrying = show({ face: { visual, width: 'compact', headline: 3 } });
      expect(hasOpen()).toBe(true);
      carrying.unmount();
    }
  });

  it('⛔ a hosted plugin opens where Wavelyne can show its window, and says so where it cannot', () => {
    // ⛔ `hasEditor` already answers the whole question — `descriptor.has_editor
    // && Embedding::can_show_editors()`. ✅ TASK-100 built the missing halves,
    // so the second half is `cfg!(windows)`: a GUI plugin on Windows keeps its
    // `Open`, and on macOS and Linux — where no plugin window can be shown —
    // none of them draws one.
    const can = show({ badge: 'VST3', vendor: 'Example', knobs: [], hasEditor: true });
    expect(hasOpen()).toBe(true);
    // ⚠ And a hosted card carries no knobs of ours, so `Open` there cannot be
    // reading `knobs` — the two branches are genuinely separate.
    expect(screen.queryByTestId(`device-knobs-${ID}`)).toBeNull();
    can.unmount();

    show({ badge: 'VST3', vendor: 'Example', knobs: [], hasEditor: false });
    expect(hasOpen()).toBe(false);
    // ⛔⛔ **AND THE SENTENCE SURVIVES THE BUTTON.** § F-34: the card used to
    // explain this through a disabled `Open`'s tooltip. Deleting both would
    // leave a plugin with a real interface on a card that never mentions it.
    expect(screen.getByTestId(`device-no-editor-${ID}`).textContent ?? '').not.toBe('');
  });

  it("⚠ and that sentence is never printed under one of Wavelyne's own devices", () => {
    // ⛔ Every stock device has `hasEditor: false` — Wavelyne's own open a panel in
    // the rack, not a window — so a test of `hasEditor` alone would print
    // *"This device has no window of its own"* under all sixty-nine of them.
    show({ hasEditor: false });
    expect(screen.queryByTestId(`device-no-editor-${ID}`)).toBeNull();
    expect(hasOpen()).toBe(true);
  });

  it('a missing plugin offers Locate rather than Open, and keeps its name', () => {
    // FR-042 § 12: a device never disappears, because one that vanishes takes
    // its automation's meaning with it.
    show({ badge: 'VST3', vendor: 'Example', name: 'Supermassive', missing: true, knobs: [] });
    expect(hasOpen()).toBe(false);
    expect(screen.getByTestId(`device-locate-${ID}`)).toBeInTheDocument();
    expect(theCard().textContent ?? '').toContain('Supermassive');
    // ⚠ And it is not also told it has no window: *Locate…* is the answer, and
    // two refusals about one device is one too many.
    expect(screen.queryByTestId(`device-no-editor-${ID}`)).toBeNull();
  });
});
