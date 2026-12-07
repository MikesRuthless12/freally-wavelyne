/**
 * ⛔⛔ **THE WALKTHROUGH, FROM HELP TO FINISH** — TASK-361G.
 *
 * Help ▸ *Tutorial: MIDI Master, Flipcopy and Takelight* opens one card over the
 * window and a ring round a real control. These cases drive it as a producer
 * does: open it from the menu, step forward and back, close it with `Esc` and
 * with ✕, finish it and find the ✓ on the menu item — and open it again.
 *
 * ⚠ **The ring never covers what it points at**: it takes no pointer, and the
 * card is placed off the control (`place.test.ts` holds the placement). ⛔ And a
 * press on the card never starts a window drag, although the card is mounted
 * from the titlebar's menu bar.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import i18n from '../../i18n';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => false),
}));

const { MenuBar } = await import('../menus/MenuBar');
const { resetMenusForTest } = await import('../menus/openMenu');
const { resetPreferencesForTest, usePreferences } = await import('../../state/preferences');
const { TUTORIAL_STEPS, openTutorial, resetTutorialForTest, useTutorial } =
  await import('../../state/tutorial');

/**
 * ⚠ jsdom lays nothing out, so every box is 0 × 0 and nothing would count as
 * on screen. Every element is given the same honest-looking box instead.
 */
function giveEverythingABox(): void {
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(
    () => new DOMRect(100, 100, 120, 30),
  );
}

beforeEach(() => {
  resetMenusForTest();
  resetPreferencesForTest();
  resetTutorialForTest();
  giveEverythingABox();
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** Help ▸ Tutorial, pressed as a producer presses it. */
function openFromHelp(): void {
  fireEvent.click(screen.getByTestId('help-menu-button'));
  fireEvent.click(screen.getByTestId('menu-help-tutorial'));
}

/** The three, as step 1's sentences name them: one list, in the language. */
const THREE = new Intl.ListFormat('en', { type: 'conjunction' }).format([
  'MIDI Master',
  'Flipcopy',
  'Takelight',
]);

const title = () => screen.getByTestId('tutorial-title').textContent;
const titleOf = (at: number) => i18n.t(TUTORIAL_STEPS[at]?.title ?? '');

describe('⛔⛔ Help ▸ Tutorial opens the walkthrough', () => {
  it('is an item of the Help menu, named in the language', () => {
    render(<MenuBar />);
    fireEvent.click(screen.getByTestId('help-menu-button'));
    expect(screen.getByTestId('menu-help-tutorial')).toHaveTextContent(i18n.t('tutorial.menu'));
  });

  it('opens at the first step, with its card and its ring', () => {
    render(<MenuBar />);
    expect(screen.queryByTestId('tutorial')).toBeNull();
    openFromHelp();
    expect(screen.getByTestId('tutorial')).toBeInTheDocument();
    expect(title()).toBe(titleOf(0));
    expect(screen.getByTestId('tutorial-count')).toHaveTextContent(
      i18n.t('tutorial.step', { step: 1, steps: TUTORIAL_STEPS.length }),
    );
    // ⚠ Focus moves into the card, so `Esc` closes it at once.
    expect(screen.getByTestId('tutorial').contains(document.activeElement)).toBe(true);
  });

  it("⚠ with none of a step's controls drawn, it rings nothing rather than a guess", () => {
    // ⚠ Only the menu bar is drawn here — not the panel buttons beside it in
    // the real titlebar — so none of step 1's targets exists. The card still
    // says what the step is about; it never rings an invented spot.
    render(<MenuBar />);
    openFromHelp();
    expect(screen.getByTestId('tutorial').getAttribute('data-target')).toBe('');
    expect(screen.queryByTestId('tutorial-ring')).toBeNull();
    expect(screen.getByTestId('tutorial-about')).toHaveTextContent(
      i18n.t('tutorial.find.about', { name: THREE }),
    );
  });

  it('⛔ rings the control a step names once it is drawn, and says what to do there', async () => {
    render(<MenuBar />);
    openFromHelp();
    // ⚠ Drawn AFTER the walkthrough opened — the explorer button of a
    // titlebar that just appeared. The ring follows on its next look.
    const late = document.createElement('button');
    late.dataset.testid = 'panel-button-explorer';
    document.body.append(late);
    await waitFor(() => {
      expect(screen.getByTestId('tutorial').getAttribute('data-target')).toBe(
        'panel-button-explorer',
      );
    });
    expect(screen.getByTestId('tutorial-ring')).toBeInTheDocument();
    expect(screen.getByTestId('tutorial-say')).toHaveTextContent(
      i18n.t('tutorial.say.showExplorer', { name: THREE }),
    );
    late.remove();
  });
});

describe('⛔ Back, Next, Esc and ✕', () => {
  it('⛔⛔ Next is the card’s ONE rendered key; Back and ✕ are the kit’s icons (TASK-437I)', () => {
    // ⚠ THE LAYOUT PASS (the owner's pick, direction C): one main key per panel.
    render(<MenuBar />);
    openFromHelp();
    const card = screen.getByTestId('tutorial');
    const keys = card.querySelectorAll('.wavelyne-hard-button');
    expect(keys).toHaveLength(1);
    expect(keys[0]).toBe(screen.getByTestId('tutorial-next'));
    expect(keys[0]).toHaveAttribute('data-primary', 'true');
    for (const [id, name, glyph] of [
      ['tutorial-back', i18n.t('tutorial.back'), 'stepLess'],
      ['tutorial-close', i18n.t('tutorial.close'), 'cancel'],
    ] as const) {
      const icon = screen.getByTestId(id);
      expect(icon, id).toHaveClass('wavelyne-kit-cap');
      expect(icon, id).toHaveAccessibleName(name);
      expect(icon, id).toHaveAttribute('data-tip', name);
      expect(icon.querySelector(`[data-glyph="${glyph}"]`), id).not.toBeNull();
    }
  });

  it('goes forward and back one step at a time', () => {
    render(<MenuBar />);
    openFromHelp();
    expect(screen.getByTestId('tutorial-back')).toBeDisabled();
    fireEvent.click(screen.getByTestId('tutorial-next'));
    expect(title()).toBe(titleOf(1));
    fireEvent.click(screen.getByTestId('tutorial-next'));
    expect(title()).toBe(titleOf(2));
    fireEvent.click(screen.getByTestId('tutorial-back'));
    expect(title()).toBe(titleOf(1));
  });

  it('closes with Esc, unfinished', () => {
    render(<MenuBar />);
    openFromHelp();
    fireEvent.keyDown(screen.getByTestId('tutorial-next'), { key: 'Escape' });
    expect(screen.queryByTestId('tutorial')).toBeNull();
    expect(usePreferences.getState().tutorialFinished).toBe(false);
  });

  it('⛔ closes with Esc after the producer works the window, and the key is the walkthrough’s alone', () => {
    // ▶ Review, 2026-10-30 (C-4): Esc was heard only on the card, and the
    // walkthrough is non-modal so the producer clicks the ringed controls —
    // which takes focus out of it. The key then went to the window's
    // dispatcher, which cleared the arrangement's selection instead.
    render(
      <>
        <button type="button" data-testid="elsewhere" />
        <MenuBar />
      </>,
    );
    openFromHelp();
    const dispatcher = vi.fn((event: KeyboardEvent) => event.defaultPrevented);
    window.addEventListener('keydown', dispatcher);
    const elsewhere = screen.getByTestId('elsewhere');
    elsewhere.focus();
    fireEvent.keyDown(elsewhere, { key: 'Escape' });
    window.removeEventListener('keydown', dispatcher);
    expect(screen.queryByTestId('tutorial')).toBeNull();
    expect(dispatcher).toHaveReturnedWith(true);
  });

  it('⛔ gives focus back to where it was when it closes', () => {
    // ▶ Review, 2026-10-30 (C-8): ✕ and Finish left a keyboard user on `body`.
    render(
      <>
        <button type="button" data-testid="before" />
        <MenuBar />
      </>,
    );
    const before = screen.getByTestId('before');
    before.focus();
    act(() => openTutorial());
    fireEvent.click(screen.getByTestId('tutorial-close'));
    expect(document.activeElement).toBe(before);
  });

  it('closes with ✕, unfinished', () => {
    render(<MenuBar />);
    openFromHelp();
    fireEvent.click(screen.getByTestId('tutorial-close'));
    expect(screen.queryByTestId('tutorial')).toBeNull();
    expect(usePreferences.getState().tutorialFinished).toBe(false);
  });

  it('⛔ a press on the card never reaches the titlebar it is mounted from', () => {
    // ▶ The card is a portal from `MenuBar`, and React carries a portal's events
    // up ITS tree — to the titlebar's `onMouseDown`, which starts a window drag
    // on anything that is not a control. The card's words are not a control.
    const titlebarPress = vi.fn();
    render(
      <header onMouseDown={titlebarPress}>
        <MenuBar />
      </header>,
    );
    openFromHelp();
    titlebarPress.mockClear();
    fireEvent.mouseDown(screen.getByTestId('tutorial-title'));
    expect(titlebarPress).not.toHaveBeenCalled();
  });
});

describe('⛔⛔ Finish is remembered, and the walkthrough opens again', () => {
  it('Finish on the last step closes it, marks Help ▸ Tutorial with ✓, and it reopens', () => {
    render(<MenuBar />);
    openFromHelp();
    for (let step = 1; step < TUTORIAL_STEPS.length; step += 1) {
      fireEvent.click(screen.getByTestId('tutorial-next'));
    }
    expect(screen.getByTestId('tutorial-next')).toHaveTextContent(i18n.t('tutorial.finish'));
    fireEvent.click(screen.getByTestId('tutorial-next'));

    expect(screen.queryByTestId('tutorial')).toBeNull();
    expect(usePreferences.getState().tutorialFinished).toBe(true);

    fireEvent.click(screen.getByTestId('help-menu-button'));
    expect(screen.getByTestId('menu-help-tutorial-done')).toHaveAttribute(
      'aria-label',
      i18n.t('tutorial.finished'),
    );
    fireEvent.click(screen.getByTestId('menu-help-tutorial'));
    expect(title()).toBe(titleOf(0));
  });

  it('carries no ✓ before it has been finished', () => {
    render(<MenuBar />);
    fireEvent.click(screen.getByTestId('help-menu-button'));
    expect(screen.queryByTestId('menu-help-tutorial-done')).toBeNull();
  });

  it('a ✓ from another window arrives with the preferences', () => {
    render(<MenuBar />);
    act(() => {
      usePreferences.setState({ tutorialFinished: true });
    });
    fireEvent.click(screen.getByTestId('help-menu-button'));
    expect(screen.getByTestId('menu-help-tutorial-done')).toBeInTheDocument();
    expect(useTutorial.getState().open).toBe(false);
  });
});
