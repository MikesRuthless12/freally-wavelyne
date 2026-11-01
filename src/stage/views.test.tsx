/**
 * ⛔ The stage's cameras (TASK-377; Handscore's PRD FR-030, owner instructions 20, 135, 137): every
 * stand's Front, Top and Side and then its hand shots, in V's order; `V` and `Shift+V` stepping
 * round them while the stage has the focus — through the app's one dispatcher, never a listener of
 * the stage's own — and a hand shot of another stand read as Front.
 */

import { fireEvent, render } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import { useShortcuts } from '../lib/useShortcuts';
import { resetPreferencesForTest, usePreferences } from '../state/preferences';
import { shotOn, shotsOf, stepShot } from './camera/order';
import type { StageInstrument } from './input';
import { resetViewsForTest, setStand, setView, standOf, stepView, useStageShot } from './views';

beforeEach(() => {
  resetViewsForTest();
  resetPreferencesForTest();
});

/** `instrument` standing, as `StageView` stands it. */
function standing(instrument: StageInstrument): void {
  setStand(standOf(instrument));
}

describe('⛔ every stand’s shots, in V’s order (TASK-377)', () => {
  it('is Front, Top and Side, then the stand’s own hand shots', () => {
    expect(shotsOf('piano')).toEqual(['front', 'top', 'side', 'leftHand', 'rightHand']);
    expect(shotsOf('guitar')).toEqual(['front', 'top', 'side', 'frettingHand', 'pickingHand']);
    expect(shotsOf('pads')).toEqual(['front', 'top', 'side', 'hands']);
    expect(shotsOf('kit')).toEqual(['front', 'top', 'side', 'hands', 'feet']);
  });

  it('reads a hand shot another stand has as Front, and steps round from there', () => {
    expect(shotOn('piano', 'feet')).toBe('front');
    expect(shotOn('kit', 'feet')).toBe('feet');
    expect(stepShot('piano', 'feet', 1)).toBe('top');
    expect(stepShot('piano', 'front', -1)).toBe('rightHand');
    expect(stepShot('kit', 'feet', 1)).toBe('front');
  });

  it('stands what the bridge stood: the piano at rest, else its kind', () => {
    expect(standOf(null)).toBe('piano');
    expect(standOf({ kind: 'kit', leftHanded: false })).toBe('kit');
    expect(standOf({ kind: 'pads' })).toBe('pads');
  });
});

describe('⛔ V and Shift+V (TASK-377)', () => {
  it('steps round the shots of what stands, and back', () => {
    standing({ kind: 'piano', piano: 'grand' });
    const seen = [useStageShot.getState().view];
    for (let i = 0; i < 5; i++) {
      stepView(1);
      seen.push(useStageShot.getState().view);
    }
    expect(seen).toEqual(['front', 'top', 'side', 'leftHand', 'rightHand', 'front']);
    stepView(-1);
    expect(useStageShot.getState().view).toBe('rightHand');
    // ⚠ The kit stands now: a piano's hand is no shot of it, so the step starts from Front.
    standing({ kind: 'kit', leftHanded: false });
    stepView(-1);
    expect(useStageShot.getState().view).toBe('feet');
    setView('top');
    expect(useStageShot.getState().view).toBe('top');
  });

  /** The app's one dispatcher, and the stage panel's scope with a control in it. */
  function Keys() {
    useShortcuts(true);
    return (
      <>
        <div data-shortcut-scope="stage">
          <button type="button" data-testid="in-stage">
            stage
          </button>
        </div>
        <button type="button" data-testid="elsewhere">
          elsewhere
        </button>
      </>
    );
  }

  it('⛔ moves the camera only while the stage has the focus — the pointer’s V elsewhere', () => {
    standing({ kind: 'pads' });
    const { getByTestId } = render(<Keys />);
    fireEvent.keyDown(getByTestId('in-stage'), { key: 'v', code: 'KeyV' });
    expect(useStageShot.getState().view).toBe('top');
    fireEvent.keyDown(getByTestId('in-stage'), { key: 'V', code: 'KeyV', shiftKey: true });
    fireEvent.keyDown(getByTestId('in-stage'), { key: 'V', code: 'KeyV', shiftKey: true });
    expect(useStageShot.getState().view).toBe('hands');
    // ⚠ A held key is one step, not thirty: the glide is 1.4 s.
    fireEvent.keyDown(getByTestId('in-stage'), { key: 'v', code: 'KeyV', repeat: true });
    expect(useStageShot.getState().view).toBe('hands');
    // ⛔ Elsewhere V is the arrangement's pointer, and the stage's view stays.
    fireEvent.keyDown(getByTestId('elsewhere'), { key: 'v', code: 'KeyV' });
    expect(useStageShot.getState().view).toBe('hands');
  });
});

/**
 * ⛔⛔ **ALT+V AND ALT+SHIFT+V, WHEREVER THE FOCUS IS, WHILE THE STAGE SHOWS** — the owner,
 * 2026-10-31: *"i also need shortcut keys to change views of the instruments from front, to top,
 * to side, etc. while the stage is showing"*.
 */
describe('⛔ Alt+V and Alt+Shift+V (TASK-398D)', () => {
  function Anywhere() {
    useShortcuts(true);
    return (
      <button type="button" data-testid="elsewhere">
        elsewhere
      </button>
    );
  }
  const stageShown = (shown: boolean) =>
    usePreferences.setState({ panels: { ...usePreferences.getState().panels, stage: shown } });

  it('steps the view from outside the stage while it shows, and leaves it while it is hidden', () => {
    standing({ kind: 'pads' });
    stageShown(true);
    const { getByTestId } = render(<Anywhere />);
    const elsewhere = getByTestId('elsewhere');
    fireEvent.keyDown(elsewhere, { key: 'v', code: 'KeyV', altKey: true });
    expect(useStageShot.getState().view, '⛔⛔ Alt+V did not step the view').toBe('top');
    fireEvent.keyDown(elsewhere, { key: 'V', code: 'KeyV', altKey: true, shiftKey: true });
    expect(useStageShot.getState().view, '⛔⛔ Alt+Shift+V did not step back').toBe('front');
    // ⚠ A held key is one step.
    fireEvent.keyDown(elsewhere, { key: 'v', code: 'KeyV', altKey: true, repeat: true });
    expect(useStageShot.getState().view).toBe('front');
    // ⛔ With the stage hidden, nothing moves.
    stageShown(false);
    fireEvent.keyDown(elsewhere, { key: 'v', code: 'KeyV', altKey: true });
    expect(useStageShot.getState().view, '⛔⛔ Alt+V moved a hidden stage').toBe('front');
  });
});
