import { describe, expect, it } from 'vitest';

import { withWindowPicture } from './windowPicture';

/**
 * ⛔ The owner, 2026-12-03: the same picture in the GitHub issue and the email,
 * copied when the person sends a report. The report dialog steps aside while the
 * picture is taken: the picture is the app, not the dialog. It comes back
 * whatever happens.
 */
describe('withWindowPicture', () => {
  it('hides the dialog, lets it leave the screen, takes the picture, then shows it again', async () => {
    const steps: string[] = [];
    const ok = await withWindowPicture(
      (hidden) => steps.push(hidden ? 'hide' : 'show'),
      () => {
        steps.push('take');
        return Promise.resolve(true);
      },
      () => {
        steps.push('frame');
        return Promise.resolve();
      },
    );
    expect(ok).toBe(true);
    expect(steps).toEqual(['hide', 'frame', 'take', 'show']);
  });

  it('shows the dialog again and says no picture when taking one fails', async () => {
    const steps: string[] = [];
    const ok = await withWindowPicture(
      (hidden) => steps.push(hidden ? 'hide' : 'show'),
      () => Promise.reject(new Error('no window')),
      () => Promise.resolve(),
    );
    expect(ok).toBe(false);
    expect(steps).toEqual(['hide', 'show']);
  });
});
