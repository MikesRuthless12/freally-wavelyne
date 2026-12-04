import { expect, test } from '@playwright/test';

import { Camera, openApp } from './director';
import { soundingTrack, tap } from './steps';

/**
 * The feature video of the performance meter (TASK-679B; M12–M14's meter in
 * the titlebar, `src/components/titlebar/PerfMeter.tsx`): silent and in
 * English, for the docs site. `npm run showcase -- perf-meter`. Off camera: a
 * piano figure looping, so the audio thread has work to show.
 */
test('the performance meter', async () => {
  const { browser, page, director } = await openApp();
  const camera = new Camera(page);
  director.films(camera);
  try {
    await soundingTrack(page, { search: 'piano' });
    const meter = page.getByTestId('perf-meter');
    await expect(meter).toBeVisible();

    await camera.roll();
    await director.hold(700);
    await director.point(meter, 1200);
    await director.point(page.getByTestId('perf-audio'), 900);
    await director.point(page.getByTestId('perf-cpu'), 900);
    await tap(director, page.getByTestId('perf-open'));
    const detail = page.getByTestId('perf-detail');
    await expect(detail).toBeVisible();
    await director.point(detail, 2400);
    camera.poster();
    await tap(director, page.getByTestId('perf-open'));
    await expect(detail).toBeHidden();
    await director.hold(900);
    await camera.cut('perf-meter');
  } finally {
    await browser.close();
  }
});
