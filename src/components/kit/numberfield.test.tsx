/**
 * ⛔ TASK-437T — **the kit's number field**: a number typed, in direction C's well, for the
 * piano roll's note properties (FL Studio's piano roll edits every number of a note in a
 * dialog; the kit had no field to type one in). A real control: its role (`spinbutton`), its
 * keys, its name, its range, its unit, a *mixed* state for notes that differ, and disabled
 * meaning disabled (TASK-430A).
 */

import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { NumberField } from './NumberField';

afterEach(cleanup);

function Held({
  start = 100,
  onCommit = (_: number) => {},
  disabled = false,
}: {
  start?: number | null;
  onCommit?: (value: number) => void;
  disabled?: boolean;
}) {
  const [value, setValue] = useState<number | null>(start);
  return (
    <NumberField
      label="Velocity"
      value={value}
      min={1}
      max={127}
      unit="vel"
      mixed="Mixed"
      testId="velocity"
      disabled={disabled}
      onCommit={(next) => {
        setValue(next);
        onCommit(next);
      }}
    />
  );
}

const field = (): HTMLInputElement => screen.getByTestId<HTMLInputElement>('velocity');

describe('the kit number field', () => {
  it('is a named spin button with its range and its unit', () => {
    render(<Held />);
    const input = screen.getByRole('spinbutton', { name: 'Velocity' });
    expect(input).toBe(field());
    expect(input.getAttribute('aria-valuemin')).toBe('1');
    expect(input.getAttribute('aria-valuemax')).toBe('127');
    expect(input.getAttribute('aria-valuenow')).toBe('100');
    expect(input.getAttribute('aria-valuetext')).toBe('100 vel');
    expect(screen.getByText('vel')).toBeTruthy();
  });

  it('steps with the arrows — ten at a time with Shift, the ends with Home and End', () => {
    const onCommit = vi.fn();
    render(<Held onCommit={onCommit} />);
    fireEvent.keyDown(field(), { key: 'ArrowUp' });
    expect(onCommit).toHaveBeenLastCalledWith(101);
    fireEvent.keyDown(field(), { key: 'ArrowDown', shiftKey: true });
    expect(onCommit).toHaveBeenLastCalledWith(91);
    fireEvent.keyDown(field(), { key: 'PageUp' });
    expect(onCommit).toHaveBeenLastCalledWith(101);
    fireEvent.keyDown(field(), { key: 'End' });
    expect(onCommit).toHaveBeenLastCalledWith(127);
    // ⚠ Never past an end.
    fireEvent.keyDown(field(), { key: 'ArrowUp' });
    expect(onCommit).toHaveBeenCalledTimes(4);
    fireEvent.keyDown(field(), { key: 'Home' });
    expect(onCommit).toHaveBeenLastCalledWith(1);
    expect(field().value).toBe('1');
  });

  it('commits what is typed on Enter, clamped and whole, and puts it back on Escape', () => {
    const onCommit = vi.fn();
    render(<Held onCommit={onCommit} />);
    fireEvent.change(field(), { target: { value: '300' } });
    fireEvent.keyDown(field(), { key: 'Enter' });
    expect(onCommit).toHaveBeenLastCalledWith(127);
    fireEvent.change(field(), { target: { value: '64.6' } });
    fireEvent.blur(field());
    expect(onCommit).toHaveBeenLastCalledWith(65);
    fireEvent.change(field(), { target: { value: '12' } });
    fireEvent.keyDown(field(), { key: 'Escape' });
    expect(field().value).toBe('65');
    // ⚠ An empty field, or a word, commits nothing.
    fireEvent.change(field(), { target: { value: 'loud' } });
    fireEvent.keyDown(field(), { key: 'Enter' });
    expect(onCommit).toHaveBeenCalledTimes(2);
    expect(field().value).toBe('65');
  });

  it('says notes that differ are mixed, and a number typed sets them all', () => {
    const onCommit = vi.fn();
    render(<Held start={null} onCommit={onCommit} />);
    expect(field().value).toBe('');
    expect(field().placeholder).toBe('Mixed');
    expect(field().getAttribute('aria-valuenow')).toBeNull();
    expect(field().getAttribute('aria-valuetext')).toBe('Mixed');
    // ⚠ Leaving a mixed field untouched changes nothing.
    fireEvent.blur(field());
    expect(onCommit).not.toHaveBeenCalled();
    fireEvent.change(field(), { target: { value: '80' } });
    fireEvent.keyDown(field(), { key: 'Enter' });
    expect(onCommit).toHaveBeenLastCalledWith(80);
  });

  it('keeps its keys from the page — an arrow in the field never nudges a note', () => {
    const outside = vi.fn();
    window.addEventListener('keydown', outside);
    render(<Held />);
    fireEvent.keyDown(field(), { key: 'ArrowUp' });
    fireEvent.keyDown(field(), { key: 'Delete' });
    window.removeEventListener('keydown', outside);
    expect(outside).not.toHaveBeenCalled();
  });

  it('⛔ 488.2: Escape in a field left as it was goes on to the dialog; one that put a number back does not', () => {
    const dialog = vi.fn();
    render(
      <div
        onKeyDown={(event) => {
          if (event.key === 'Escape') dialog();
        }}
      >
        <Held />
      </div>,
    );
    // ⚠ Typed, then Escape: the number put back — that Escape was the field's.
    fireEvent.change(field(), { target: { value: '12' } });
    fireEvent.keyDown(field(), { key: 'Escape' });
    expect(field().value).toBe('100');
    expect(dialog).not.toHaveBeenCalled();
    // ⚠ Nothing to put back: the dialog's own Escape, which closes it.
    fireEvent.keyDown(field(), { key: 'Escape' });
    expect(dialog).toHaveBeenCalledTimes(1);
  });

  it('disabled means disabled', () => {
    const onCommit = vi.fn();
    render(<Held onCommit={onCommit} disabled />);
    expect(field().disabled).toBe(true);
    fireEvent.keyDown(field(), { key: 'ArrowUp' });
    fireEvent.change(field(), { target: { value: '5' } });
    fireEvent.keyDown(field(), { key: 'Enter' });
    expect(onCommit).not.toHaveBeenCalled();
  });
});
