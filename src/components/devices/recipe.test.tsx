/**
 * ⛔ **Copy recipe / Paste recipe** — TASK-084, `build-prompts-guide.md` § F-18.
 *
 * ▶ The format, the validation and every refusal are gated in
 * `wavelyne_dsp::preset` and `wavelyne_app::recipe`. What is gated here is the part
 * only the interface can get wrong: **that nothing is applied until a producer
 * has read what would change, and that a refusal is shown rather than
 * swallowed.**
 */

import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { RecipePreview } from '../../bindings/RecipePreview';

import { DeviceRecipe } from './DeviceRecipe';

const LINE = 'wavelyne:1:channel_strip:MTAwLDAuNw';

/** The device's line, as the rack would fetch it. */
const loadLine = (): Promise<string | undefined> => Promise.resolve(LINE);

function preview(overrides: Partial<RecipePreview> = {}): RecipePreview {
  return {
    typeId: 'channel_strip',
    name: 'Wavelyne Channel Strip',
    matches: true,
    changes: [
      { name: 'Low Cut', from: '20 Hz', to: '120 Hz', moves: true },
      { name: 'Resonance', from: '0.70', to: '0.70', moves: false },
    ],
    ...overrides,
  };
}

describe('the recipe control', () => {
  it('shows the device its own line, selectable', async () => {
    render(<DeviceRecipe load={loadLine} onPreview={vi.fn()} onApply={vi.fn()} />);
    await userEvent.click(screen.getByTestId('device-recipe-open'));
    await waitFor(() => expect(screen.getByTestId('device-recipe-line')).toHaveValue(LINE));
  });

  it('⛔ asks for the line only once it is opened', async () => {
    // ▶ The rack used to ask `device_recipe` on every reply to a knob move,
    // whether or not anybody had the recipe open — and nobody has, until they
    // press it.
    const load = vi.fn(loadLine);
    render(<DeviceRecipe load={load} onPreview={vi.fn()} onApply={vi.fn()} />);
    expect(load).not.toHaveBeenCalled();
    await userEvent.click(screen.getByTestId('device-recipe-open'));
    await waitFor(() => expect(screen.getByTestId('device-recipe-line')).toHaveValue(LINE));
    expect(load).toHaveBeenCalled();
  });

  it('applies nothing until the preview has been read', async () => {
    // ⛔⛔ **THE ONE THAT MATTERS.** § F-18: *"a preview of what will change is
    // shown before applying."* A producer pasting a line from a chat is about
    // to replace every control on a device they may have spent an hour on.
    const onApply = vi.fn();
    render(
      <DeviceRecipe
        load={loadLine}
        onPreview={vi.fn().mockResolvedValue(preview())}
        onApply={onApply}
      />,
    );
    await userEvent.click(screen.getByTestId('device-recipe-open'));
    await userEvent.type(screen.getByTestId('device-recipe-input'), LINE);
    // ⚠ There is no Apply button at all yet — not a disabled one, because a
    // disabled button is something to try clicking.
    expect(screen.queryByTestId('device-recipe-apply')).toBeNull();
    await userEvent.click(screen.getByTestId('device-recipe-preview'));
    await screen.findByTestId('device-recipe-apply');
    expect(onApply).not.toHaveBeenCalled();
    await userEvent.click(screen.getByTestId('device-recipe-apply'));
    expect(onApply).toHaveBeenCalledWith(LINE);
  });

  it('lists what moves and leaves out what does not', async () => {
    render(
      <DeviceRecipe
        load={loadLine}
        onPreview={vi.fn().mockResolvedValue(preview())}
        onApply={vi.fn()}
      />,
    );
    await userEvent.click(screen.getByTestId('device-recipe-open'));
    await userEvent.type(screen.getByTestId('device-recipe-input'), LINE);
    await userEvent.click(screen.getByTestId('device-recipe-preview'));
    const changes = await screen.findByTestId('device-recipe-changes');
    expect(changes).toHaveTextContent('Low Cut');
    expect(changes).toHaveTextContent('120 Hz');
    // ⚠ A row that says "0.70 → 0.70" and calls itself a change is a preview a
    // producer stops reading.
    expect(changes).not.toHaveTextContent('Resonance');
  });

  it('shows the backend sentence when a line is refused', async () => {
    // ⛔ The refusal is what `wavelyne_dsp::preset` wrote, which names what is
    // wrong. "Invalid" would tell a producer nothing about whether to ask for
    // the line again.
    const said = 'that recipe sets Low Cut to 90000, and it goes from 20 to 2000';
    render(
      <DeviceRecipe
        load={loadLine}
        onPreview={vi.fn().mockResolvedValue(said)}
        onApply={vi.fn()}
      />,
    );
    await userEvent.click(screen.getByTestId('device-recipe-open'));
    await userEvent.type(
      screen.getByTestId('device-recipe-input'),
      'wavelyne:1:channel_strip:bad',
    );
    await userEvent.click(screen.getByTestId('device-recipe-preview'));
    expect(await screen.findByTestId('device-recipe-refusal')).toHaveTextContent(said);
    expect(screen.queryByTestId('device-recipe-apply')).toBeNull();
  });

  it('drops a preview when the line under it is edited', async () => {
    // ⛔⛔ **A PREVIEW OF A LINE THAT IS NO LONGER IN THE FIELD IS A LIE**, and
    // it is the kind that gets clicked: the changes are on screen, the Apply
    // button is under them, and what would be applied is something else.
    render(
      <DeviceRecipe
        load={loadLine}
        onPreview={vi.fn().mockResolvedValue(preview())}
        onApply={vi.fn()}
      />,
    );
    await userEvent.click(screen.getByTestId('device-recipe-open'));
    await userEvent.type(screen.getByTestId('device-recipe-input'), LINE);
    await userEvent.click(screen.getByTestId('device-recipe-preview'));
    await screen.findByTestId('device-recipe-apply');
    await userEvent.type(screen.getByTestId('device-recipe-input'), 'X');
    await waitFor(() => expect(screen.queryByTestId('device-recipe-apply')).toBeNull());
  });

  it('offers to add the device when the recipe is for another one', async () => {
    // ⚠ § F-18: pasting onto a track *creates* the device, so a recipe that
    // does not match what it was dropped on is a thing to offer, not an error.
    render(
      <DeviceRecipe
        load={loadLine}
        onPreview={vi
          .fn()
          .mockResolvedValue(preview({ matches: false, name: 'Wavelyne Program EQ' }))}
        onApply={vi.fn()}
      />,
    );
    await userEvent.click(screen.getByTestId('device-recipe-open'));
    await userEvent.type(screen.getByTestId('device-recipe-input'), LINE);
    await userEvent.click(screen.getByTestId('device-recipe-preview'));
    // ⚠ Asserted on WHICH message is shown, not on its words: the test
    // environment renders keys rather than the catalog, and a gate that read
    // the copy would be a gate on the copy.
    await screen.findByTestId('device-recipe-other');
    expect(screen.queryByTestId('device-recipe-apply')).toBeNull();
  });

  it('says nothing would change rather than offering to change nothing', async () => {
    render(
      <DeviceRecipe
        load={loadLine}
        onPreview={vi
          .fn()
          .mockResolvedValue(
            preview({ changes: [{ name: 'Low Cut', from: '20 Hz', to: '20 Hz', moves: false }] }),
          )}
        onApply={vi.fn()}
      />,
    );
    await userEvent.click(screen.getByTestId('device-recipe-open'));
    await userEvent.type(screen.getByTestId('device-recipe-input'), LINE);
    await userEvent.click(screen.getByTestId('device-recipe-preview'));
    await screen.findByTestId('device-recipe-same');
    expect(screen.queryByTestId('device-recipe-apply')).toBeNull();
  });

  it('never reads the clipboard', async () => {
    // ⛔⛔ **`readText()` asks the operating system for whatever the producer
    // last copied** — a password, a message, a document — and raises a
    // permission prompt to say so. The paste is a text field for exactly this
    // reason, and this gate is here so a later "convenience" cannot quietly
    // change it.
    const readText = vi.fn();
    Object.assign(navigator, { clipboard: { readText, writeText: vi.fn() } });
    render(<DeviceRecipe load={loadLine} onPreview={vi.fn()} onApply={vi.fn()} />);
    await userEvent.click(screen.getByTestId('device-recipe-open'));
    await userEvent.type(screen.getByTestId('device-recipe-input'), LINE);
    expect(readText).not.toHaveBeenCalled();
  });

  it('leaves the line on screen when the clipboard refuses the copy', async () => {
    // ⚠ A webview that was not granted the clipboard is a reason to select the
    // line by hand, not a failure of the feature — and certainly not an
    // unhandled rejection.
    Object.assign(navigator, {
      clipboard: { writeText: vi.fn().mockRejectedValue(new Error('denied')) },
    });
    render(<DeviceRecipe load={loadLine} onPreview={vi.fn()} onApply={vi.fn()} />);
    await userEvent.click(screen.getByTestId('device-recipe-open'));
    await waitFor(() => expect(screen.getByTestId('device-recipe-line')).toHaveValue(LINE));
    await userEvent.click(screen.getByTestId('device-recipe-copy'));
    expect(screen.getByTestId('device-recipe-line')).toHaveValue(LINE);
  });
});

/**
 * ⛔⛔ **WHAT A LINE LEAVES OUT IS SAID, FOR EVERY DEVICE THAT SAYS SO** — R5-3 of 488.2.
 *
 * ▶ Wavelyne Grain Layers answers `factoryLayers` while a factory preset's layers sound under its
 * slots (TASK-466), and every catalogue has the sentence — but this control knew only three
 * reasons, so its line was offered as the whole sound: pasted elsewhere, the layers were silence.
 */
describe('⛔ what the line leaves out', () => {
  it.each([
    ['drawnEnvelope', /drawn/i],
    ['drumPads', /pads/i],
    ['sirenPattern', /siren/i],
    ['factoryLayers', /factory preset's layers/i],
  ])('⛔ says %s in words beside the line', async (reason, words) => {
    render(
      <DeviceRecipe load={loadLine} onPreview={vi.fn()} onApply={vi.fn()} leavesOut={reason} />,
    );
    await userEvent.click(screen.getByTestId('device-recipe-open'));
    expect((await screen.findByTestId('device-recipe-leaves-out')).textContent).toMatch(words);
  });
});

/**
 * ⛔⛔ **THE RECIPE, LAID OUT** — THE LAYOUT PASS, TASK-437I: *Recipe*, *Copy*
 * and *What would change* are small named icons; the move itself (*Move 3
 * controls*) a worded text button. No rendered key is left in it.
 */
describe('the recipe, laid out (TASK-437I)', () => {
  it('⛔ draws its acts as named icons and the move as a text button, no key among them', async () => {
    const onPreview = vi.fn().mockResolvedValue(preview());
    const { container } = render(
      <DeviceRecipe load={loadLine} onPreview={onPreview} onApply={vi.fn()} />,
    );
    const open = screen.getByTestId('device-recipe-open');
    expect(open).toHaveClass('wavelyne-kit-cap');
    expect(open).toHaveAccessibleName('Recipe');
    expect(open).toHaveAttribute('aria-expanded', 'false');
    await userEvent.click(open);
    expect(open).toHaveAttribute('aria-expanded', 'true');
    expect(screen.getByTestId('device-recipe-copy')).toHaveClass('wavelyne-kit-cap');
    expect(screen.getByTestId('device-recipe-copy')).toHaveAccessibleName('Copy');
    await userEvent.type(screen.getByTestId('device-recipe-input'), LINE);
    const look = screen.getByTestId('device-recipe-preview');
    expect(look).toHaveClass('wavelyne-kit-cap');
    expect(look).toHaveAccessibleName('What would change');
    await userEvent.click(look);
    expect(await screen.findByTestId('device-recipe-apply')).toHaveClass('wavelyne-textbutton');
    expect(container.querySelectorAll('.wavelyne-hard-button')).toHaveLength(0);
  });
});
