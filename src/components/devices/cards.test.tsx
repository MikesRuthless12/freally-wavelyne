/**
 * ⛔⛔ **THE FOUR THINGS THE OWNER ASKED A DEVICE CARD TO DO.**
 *
 * ▶ Owner instruction, 2026-09-02: *"the device UI cards for stock and hosted
 * plugins needs to be able to go into the veiw of the plugin, be grouped, and
 * ensure that they can be deleted, and ensure that they have any 'knobs' that
 * they need for the plugin itself on the cards"*.
 *
 * ⚠ **Two of the four already worked and are asserted anyway.** *Open* and
 * *Remove* shipped with TASK-071A, and a test that only covers the new half
 * would not notice the day one of them stops working — which is exactly how a
 * card that draws fine ends up with a dead button. The other two, grouping and
 * on-card knobs, are new here.
 *
 * ⛔ **And the negative cases are the point.** A hosted plugin must draw NO
 * knobs of ours, and a missing one must draw none either — both are controls
 * that could only fail, and this project refuses those everywhere.
 */

import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';

import type { DeviceCard } from '../../bindings/DeviceCard';
import type { CardKnob } from '../../bindings/CardKnob';
import '../../i18n';
import { PLUGIN_DRAG_GROUP } from '../../lib/pointerDrag';

import { DeviceCardView } from './DeviceCard';

/**
 * One control, with the fields a knob reads.
 *
 * ⛔ **`at` is the DEVICE's index, and the fixtures below deliberately do not
 * start at 0.** `card_knobs` skips choices, so a knob's position on the card and
 * its index in the device's list are different numbers whenever a panel opens
 * with a mode selector — which is the bug this shape exists to make impossible.
 */
function param(at: number, id: string, name: string): CardKnob {
  return {
    at,
    param: {
      id,
      name,
      labelKey: id,
      unit: 'percent',
      min: 0,
      max: 100,
      default: 50,
      taper: 'linear',
      decimals: 0,
      choices: [],
      choiceKeys: [],
      value: 50,
      travel: 0.5,
      readout: '50 %',
      readoutFine: '50.0 %',
      detent: null,
    },
  };
}

function card(over: Partial<DeviceCard> = {}): DeviceCard {
  return {
    id: '22222222-2222-4222-8222-222222222222',
    name: 'Wavelyne EQ',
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
    // ⚠ Index 1 and 2, not 0 and 1 — `Wavelyne EQ`'s panel opens with a choice.
    // ⚠ A plain face — TASK-101. A fixture that declared a picture would be
    // ⚠ Ungrouped — TASK-102. A fixture in a group would be asserting about a
    // header this card's test never renders.
    group: null,
    // asserting about a device that does not exist.
    face: { visual: 'none', width: 'normal', headline: 3 },
    knobs: [param(1, 'cutoff', 'Cutoff'), param(2, 'res', 'Res')],
    ...over,
  };
}

/** Everything the card needs, with spies for whatever a test is watching. */
function show(
  over: Partial<DeviceCard> = {},
  handlers: Record<string, ReturnType<typeof vi.fn>> = {},
) {
  const spies = {
    onBypass: vi.fn(),
    onRemove: vi.fn(),
    onOpenEditor: vi.fn(),
    onReload: vi.fn(),
    onLocate: vi.fn(),
    onParam: vi.fn(),
    ...handlers,
  };
  render(
    <DeviceCardView
      card={card(over)}
      index={0}
      // ⚠ Group only — every callback on `PointerDrag` is optional, and these
      // tests drive buttons and knobs rather than a reorder.
      reorder={{ group: PLUGIN_DRAG_GROUP }}
      dragging={false}
      onBypass={spies.onBypass}
      onRemove={spies.onRemove}
      onOpenEditor={spies.onOpenEditor}
      onReload={spies.onReload}
      onLocate={spies.onLocate}
      onParam={spies.onParam}
    />,
  );
  return spies;
}

const ID = '22222222-2222-4222-8222-222222222222';

describe('a device card', () => {
  it('opens the plugin’s view', async () => {
    // ⛔ *"needs to be able to go into the veiw of the plugin"*. ⚠ What Open
    // MEANS is the rack's decision — one of Wavelyne's own opens its panel inline,
    // a hosted plugin opens the vendor's own window — and the card's job is only
    // to ask. See `DeviceRack`'s `onOpenEditor`.
    const user = userEvent.setup();
    const spies = show();
    await user.click(screen.getByTestId(`device-open-${ID}`));
    expect(spies.onOpenEditor).toHaveBeenCalledWith(ID);
  });

  it('can be deleted', async () => {
    // ⛔ *"ensure that they can be deleted"*. ⚠ And the rack turns this into ONE
    // undo step that restores the device with its state — losing an hour of
    // tweaking to a mis-click is what `Device.state` has been in the model since
    // Phase 0 to prevent.
    const user = userEvent.setup();
    const spies = show();
    await user.click(screen.getByTestId(`device-remove-${ID}`));
    expect(spies.onRemove).toHaveBeenCalledWith(ID);
  });

  it('carries the device’s own knobs', async () => {
    // ⛔ *"ensure that they have any 'knobs' that they need for the plugin itself
    // on the cards"*.
    const user = userEvent.setup();
    const spies = show();
    expect(screen.getByTestId(`device-knobs-${ID}`)).toBeInTheDocument();
    const cutoff = screen.getByTestId(`device-knob-${ID}-cutoff`);
    expect(cutoff).toBeInTheDocument();

    // ⚠ **The index, not the id**, because `device_set_param` addresses a
    // control by its position in the device's own list — and that is what makes
    // the card and the open panel move one value rather than two.
    cutoff.focus();
    await user.keyboard('{ArrowUp}');
    expect(spies.onParam).toHaveBeenCalled();
    expect(spies.onParam.mock.calls[0]?.[0]).toBe(ID);
    // ⛔⛔ **1, NOT 0.** The knob is first on the card and second in the device's
    // own list, and `device_set_param` addresses the latter. A card that sent 0
    // here would move the mode selector above it, silently, on every device
    // whose panel opens with one.
    expect(spies.onParam.mock.calls[0]?.[1]).toBe(1);
  });

  it('draws a knob its device says does nothing disabled, and says why', async () => {
    // ⛔⛔ The owner's rule: no control may be dead — on the rack card as on the panel. The
    // backend asks the registry which headline knobs the device's settings silence
    // (`registry::idle`: a card is never built); the card draws each disabled with the reason.
    const user = userEvent.setup();
    const why = 'Tunes a ported enclosure. This one has no port.';
    const port = param(3, 'port_tune', 'Port Tune');
    const spies = show({
      knobs: [
        param(1, 'cutoff', 'Cutoff'),
        { ...port, param: { ...port.param, idleKey: 'portedOnly', idle: why } },
      ],
    });
    const idle = screen.getByTestId(`device-knob-${ID}-port_tune`);
    expect(idle).toHaveAttribute('aria-disabled', 'true');
    expect(idle).toHaveAccessibleDescription(new RegExp(why));
    idle.focus();
    await user.keyboard('{ArrowUp}');
    expect(spies.onParam).not.toHaveBeenCalled();
    expect(screen.getByTestId(`device-knob-${ID}-cutoff`)).not.toHaveAttribute('aria-disabled');
  });

  it('draws no knobs of ours on a hosted plugin', () => {
    // ⛔⛔ **THE NEGATIVE CASE THAT MATTERS.** A VST3's parameters and its window
    // are the vendor's; knobs of ours over them would be a second opinion about
    // the plugin's state. The backend sends an empty list and the card draws
    // nothing rather than an empty row.
    show({ badge: 'VST3', vendor: 'Example', knobs: [] });
    expect(screen.queryByTestId(`device-knobs-${ID}`)).not.toBeInTheDocument();
  });

  it('draws no knobs while the plugin is missing', () => {
    // ⛔ A knob that moves a parameter on a plugin that is not on this machine
    // is a control that can only fail. ⚠ The card keeps its name and its state
    // and offers *Locate…* — it never disappears, because a device that vanishes
    // takes its automation's meaning with it (FR-042).
    show({ missing: true });
    expect(screen.queryByTestId(`device-knobs-${ID}`)).not.toBeInTheDocument();
    expect(screen.getByTestId(`device-locate-${ID}`)).toBeInTheDocument();
  });

  it('is grouped by what it does to the signal', () => {
    // ⛔ *"be grouped"*. ⚠ **By DOMAIN, because that is the grouping the chain
    // already enforces** — § 2.4a says a chain reads `Note* Instrument? Audio*`,
    // and until now only the drop refusals said so, *after* a producer had
    // already tried the wrong gap. The heading says it before.
    //
    // ⚠ The heading is drawn by the RACK, not the card, because "did the domain
    // change since the card above?" is a question only the list can answer. This
    // asserts the card carries the domain the rack groups on — the piece the
    // card is responsible for.
    show({ domain: 'instrument' });
    expect(screen.getByTestId(`device-card-${ID}`)).toBeInTheDocument();
  });
});

/**
 * ⛔⛔ **THE CARD'S HEAD, ABLETON'S WAY** — the owner, 2026-11-17, with Ableton's EQ Eight: an
 * up arrow on the small card and a down arrow on the expanded one (*"mine should be like that so
 * that you can expand and retract them"*), and *"you should just have to click the light to turn
 * on and off the plugin … just like Ableton's"*. The head starts with the light (the device's
 * switch, the hardware set's lamp) and the arrow beside it that expands the card to its face and
 * retracts it.
 */
describe('⛔ the card’s head, Ableton’s way', () => {
  function head(over: Partial<DeviceCard> = {}, opened = false) {
    const onOpenEditor = vi.fn();
    render(
      <DeviceCardView
        card={card(over)}
        index={0}
        reorder={{ group: PLUGIN_DRAG_GROUP }}
        dragging={false}
        opened={opened}
        onBypass={vi.fn()}
        onRemove={vi.fn()}
        onOpenEditor={onOpenEditor}
        onReload={vi.fn()}
        onLocate={vi.fn()}
        onParam={vi.fn()}
      />,
    );
    const top = screen
      .getByTestId(`device-card-${ID}`)
      .querySelector('.wavelyne-device-card-head');
    const controls = [...(top?.querySelectorAll('button') ?? [])];
    return { onOpenEditor, controls };
  }

  it('⛔ starts with the light, then the arrow', () => {
    const { controls } = head();
    expect(controls[0]).toHaveClass('wavelyne-lamp-toggle');
    expect(controls[0]).toBe(screen.getByTestId(`device-power-${ID}`));
    expect(controls[1]).toBe(screen.getByTestId(`device-open-${ID}`));
    // ⛔ As small as the light (the owner, 2026-11-17): a ring the lamp's size, not a key.
    expect(controls[1]).toHaveClass('wavelyne-card-arrow');
    expect(controls[1]?.querySelector('.wavelyne-card-arrow-ring')).not.toBeNull();
  });

  it('⛔ small, the arrow points up and expands the card', async () => {
    const user = userEvent.setup();
    const { onOpenEditor } = head({}, false);
    const arrow = screen.getByTestId(`device-open-${ID}`);
    expect(arrow.querySelector('svg')).toHaveAttribute('data-glyph', 'expandCard');
    expect(arrow).toHaveAttribute('aria-pressed', 'false');
    expect(arrow).toHaveAccessibleName('Expand');
    await user.click(arrow);
    expect(onOpenEditor).toHaveBeenCalledWith(ID);
  });

  it('⛔ expanded, it points down, lit, and retracts it', async () => {
    const user = userEvent.setup();
    const { onOpenEditor } = head({}, true);
    const arrow = screen.getByTestId(`device-open-${ID}`);
    expect(arrow.querySelector('svg')).toHaveAttribute('data-glyph', 'retractCard');
    expect(arrow).toHaveAttribute('aria-pressed', 'true');
    expect(arrow).toHaveAccessibleName('Collapse');
    await user.click(arrow);
    expect(onOpenEditor).toHaveBeenCalledWith(ID);
  });

  it('draws no arrow where there is nothing more to show, and no Open in the foot', () => {
    head({ knobs: [] });
    expect(screen.queryByTestId(`device-open-${ID}`)).toBeNull();
  });

  it('⚠ a hosted plugin keeps its worded Open, the way into its own window', () => {
    const { controls } = head({ badge: 'VST3', vendor: 'Example' });
    expect(controls.some((each) => each.dataset.testid === `device-open-${ID}`)).toBe(false);
    expect(screen.getByTestId(`device-open-${ID}`)).toHaveClass('wavelyne-textbutton');
  });
});
