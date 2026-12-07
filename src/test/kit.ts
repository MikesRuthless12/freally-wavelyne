/**
 * ⛔ **THE KIT'S CONTROLS, AS A TEST DRIVES THEM** — TASK-437I. The layout pass moved native
 * `<select>`s onto the kit's `Dropdown` and `Segmented` (`src/components/kit/`), which a test
 * cannot `fireEvent.change` or read with `toHaveValue`. These are the one way every test reads
 * and works them, by the `data-value` the kit carries (the field, each option, each segment) —
 * the same attribute the app leg's sweep reads back.
 */

import { fireEvent, screen, within } from '@testing-library/react';
import { expect } from 'vitest';

/** A segmented switch's group (`role="radiogroup"`), or a dropdown's field. */
const control = (testId: string): HTMLElement => screen.getByTestId(testId);

const isGroup = (element: HTMLElement): boolean => element.getAttribute('role') === 'radiogroup';

/** The value `testId` holds: the checked segment's, or the dropdown field's. */
export function kitValue(testId: string): string | null {
  const element = control(testId);
  if (isGroup(element)) {
    return (
      element.querySelector<HTMLElement>('[role="radio"][aria-checked="true"]')?.dataset.value ??
      null
    );
  }
  return element.dataset.value ?? null;
}

/** A dropdown's list, opened when it is not. */
function listOf(testId: string): HTMLElement {
  const open = screen.queryByTestId(`${testId}-list`);
  if (open !== null) return open;
  fireEvent.click(control(testId));
  return screen.getByTestId(`${testId}-list`);
}

/** Closes a dropdown's list, if open (the field pressed again). */
function close(testId: string): void {
  if (screen.queryByTestId(`${testId}-list`) !== null) fireEvent.click(control(testId));
}

/** An option's own label, without its detail line. */
function labelOf(option: Element): string {
  const clone = option.cloneNode(true) as Element;
  clone.querySelectorAll('.wavelyne-kit-option-detail').forEach((detail) => {
    detail.remove();
  });
  return clone.textContent?.trim() ?? '';
}

/** Every choice `testId` offers, in its order: `[labels, values]`. */
export function kitOptions(testId: string): [string[], string[]] {
  const element = control(testId);
  if (isGroup(element)) {
    const radios = within(element).getAllByRole('radio');
    return [
      radios.map((radio) => radio.getAttribute('aria-label') ?? radio.textContent?.trim() ?? ''),
      radios.map((radio) => radio.dataset.value ?? ''),
    ];
  }
  const options = within(listOf(testId))
    .getAllByRole('option')
    .filter((option) => option.dataset.value !== undefined);
  const out: [string[], string[]] = [
    options.map(labelOf),
    options.map((option) => option.dataset.value ?? ''),
  ];
  close(testId);
  return out;
}

/** Each option's detail line (a dropdown's), `''` where it has none. */
export function kitDetails(testId: string): string[] {
  const options = within(listOf(testId))
    .getAllByRole('option')
    .filter((option) => option.dataset.value !== undefined);
  const out = options.map(
    (option) => option.querySelector('.wavelyne-kit-option-detail')?.textContent?.trim() ?? '',
  );
  close(testId);
  return out;
}

/** The element under `root` whose `data-value` is `value`. */
const valued = (root: HTMLElement, value: string): HTMLElement | undefined =>
  Array.from(root.querySelectorAll<HTMLElement>('[data-value]')).find(
    (element) => element.dataset.value === value,
  );

/**
 * ⚠ **What a multi-select dropdown has ticked**, in its order — its field carries no single
 * `data-value`, so its list is opened and read (and closed again if this opened it).
 */
export function kitTicked(testId: string): string[] {
  const wasOpen = screen.queryByTestId(`${testId}-list`) !== null;
  const ticked = within(listOf(testId))
    .getAllByRole('option')
    .filter(
      (option) =>
        option.dataset.value !== undefined && option.getAttribute('aria-selected') === 'true',
    )
    .map((option) => option.dataset.value ?? '');
  if (!wasOpen) close(testId);
  return ticked;
}

/** Chooses `value` on `testId`: its segment pressed, or its option pressed in the list. */
export function kitPick(testId: string, value: string): void {
  const element = control(testId);
  if (isGroup(element)) {
    const segment = valued(element, value);
    if (segment === undefined) throw new Error(`${testId} offers no ${value}`);
    fireEvent.click(segment);
    return;
  }
  const option = valued(listOf(testId), value);
  if (option === undefined) throw new Error(`${testId} offers no ${value}`);
  fireEvent.click(option);
}

/** ⛔ The layout pass's text button (`wavelyne-textbutton`) at `testId`, named `name`. */
export function expectTextButton(testId: string, name: string): HTMLElement {
  const button = screen.getByTestId(testId);
  expect(button, testId).toHaveClass('wavelyne-textbutton');
  expect(button, testId).toHaveAccessibleName(name);
  return button;
}
