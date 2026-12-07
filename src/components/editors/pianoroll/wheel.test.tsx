/**
 * ⛔⛔ **A WHEEL OVER THE PIANO ROLL IS THE ROLL'S** — M3's closeout
 * (2026-10-31), the arrangement's lesson carried to the editor.
 *
 * ▶ The roll moved its own notes on the wheel and never stopped the native
 * scroll, so in an editor taller than its region every notch also scrolled the
 * region under it — the toolbar and the lanes slid away with the notes.
 * ⚠ React's `onWheel` is passive, so nothing it does can stop the page; the
 * timeline (`scroll.test.tsx`) and the knobs (`gesture.tsx`) found the same.
 */

import { act, createEvent, fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../../i18n';

import { emptyClip, fixtureNote } from '../../../test/editor';

vi.mock('../../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
}));

// ⚠ A press sounds a note (B5-7); nothing here is about that.
vi.mock('../../../state/audition', () => ({ sound: vi.fn(), silence: vi.fn() }));

const { PianoRoll } = await import('./PianoRoll');
const { resetEditorForTest, useEditor } = await import('../../../state/editor');

function open(): HTMLElement {
  act(() => {
    useEditor.setState({
      view: emptyClip({ notes: [fixtureNote({ id: 'n1', startTick: 0, lengthTicks: 480 })] }),
      selection: [],
      pixelsPerTick: 0.1,
      scrollTicks: 0,
      scrollY: 0,
    });
  });
  render(<PianoRoll />);
  return screen.getByTestId('pianoroll-canvas');
}

/** A cancelable wheel on the roll; whether the page's own scroll was stopped. */
function wheel(surface: HTMLElement, init: WheelEventInit): boolean {
  const event = createEvent.wheel(surface, { ...init, cancelable: true });
  fireEvent(surface, event);
  return event.defaultPrevented;
}

beforeEach(() => {
  resetEditorForTest();
});

describe('⛔ the wheel over the piano roll', () => {
  it('⛔ stops the native scroll, so the editor region never moves under the notes', () => {
    const surface = open();
    expect(wheel(surface, { deltaY: 120 }), 'the editor region scrolled with the notes').toBe(true);
  });

  it('⛔ and sideways, and on either zoom', () => {
    const surface = open();
    expect(wheel(surface, { deltaX: 120, deltaY: 0 }), 'a sideways scroll leaked').toBe(true);
    expect(wheel(surface, { deltaY: -120, ctrlKey: true }), 'a time zoom leaked').toBe(true);
    expect(wheel(surface, { deltaY: -120, altKey: true }), 'a row zoom leaked').toBe(true);
  });

  it('⚠ still scrolls the notes it was always for', () => {
    const surface = open();
    wheel(surface, { deltaY: 120 });
    expect(useEditor.getState().scrollY).toBeGreaterThan(0);
    wheel(surface, { deltaX: 240, deltaY: 0 });
    expect(useEditor.getState().scrollTicks).toBeGreaterThan(0);
  });
});
