/**
 * ⛔ TASK-679K: the set's LEDs, as every meter of the app takes them (`led.ts`).
 */
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { LedLadder } from './LedLadder';
import { METER, ledFile, ledRuns, ledTile, ledTileUrl, zoneAt, zoneOfCell } from './led';

const PUBLIC = join(__dirname, '..', '..', '..', 'public', 'ui', 'fader');
const bytes = (variant: string, file: string) =>
  createHash('sha256')
    .update(readFileSync(join(PUBLIC, variant, file)))
    .digest('hex');

describe('the set’s LEDs', () => {
  it('turns yellow above −12 dBFS and red above −3, as the set says', () => {
    expect(METER.zones).toEqual({ yellowFromDb: -12, redFromDb: -3 });
    expect(zoneAt(-60)).toBe('green');
    expect(zoneAt(-12)).toBe('green');
    expect(zoneAt(-11.9)).toBe('yellow');
    expect(zoneAt(-3)).toBe('yellow');
    expect(zoneAt(-2.9)).toBe('red');
    expect(zoneAt(6)).toBe('red');
  });

  it('colours a cell by the level it lights at, from the foot', () => {
    // 20 cells over −60…0: the top one lights at 0 (red), the sixteenth at −12 (green).
    expect(zoneOfCell(19, 20, -60, 0)).toBe('red');
    expect(zoneOfCell(15, 20, -60, 0)).toBe('green');
    expect(zoneOfCell(16, 20, -60, 0)).toBe('yellow');
    expect(zoneOfCell(0, 20, -60, 0)).toBe('green');
  });

  it('lays a ladder out as runs of one zone, foot first, covering every cell once', () => {
    const runs = ledRuns(20, -60, 0);
    expect(runs.map((run) => run.zone)).toEqual(['green', 'yellow', 'red']);
    expect(runs.reduce((sum, run) => sum + run.cells, 0)).toBe(20);
    expect(
      runs.every(
        (run, at) =>
          at === 0 || run.from === (runs[at - 1]?.from ?? 0) + (runs[at - 1]?.cells ?? 0),
      ),
    ).toBe(true);
    expect(ledRuns(0, -60, 0)).toEqual([]);
  });

  it('names a file the set has, lit or dark, up or across, in both variants', () => {
    for (const lit of [false, true]) {
      for (const zone of ['green', 'yellow', 'red'] as const) {
        for (const across of [false, true]) {
          const file = ledFile(lit, zone, across);
          expect(file).toMatch(/^meter_cell_(on|off)_(green|yellow|red)(_across)?\.webp$/);
          expect(existsSync(join(PUBLIC, 'dark', file)), file).toBe(true);
          expect(existsSync(join(PUBLIC, 'light', file)), file).toBe(true);
          // ⛔ The same bytes in both variants: the dark folder's address serves either theme.
          expect(bytes('dark', file), file).toBe(bytes('light', file));
        }
      }
    }
    expect(ledTile(true, 'red')).toBe('var(--hw-art-meter_cell_on_red)');
    expect(ledTileUrl(false, 'green')).toBe('/ui/fader/dark/meter_cell_off_green.webp');
  });
});

describe('a ladder of the set’s LEDs', () => {
  it('says the level’s share and lights nothing for no level', () => {
    const { getByTestId, rerender } = render(<LedLadder db={-15} testId="led" />);
    expect(getByTestId('led').getAttribute('data-share')).toBe('0.750');
    expect(Number(getByTestId('led').getAttribute('data-lit'))).toBeGreaterThan(0);
    rerender(<LedLadder db={null} testId="led" />);
    expect(getByTestId('led').getAttribute('data-lit')).toBe('0');
    rerender(<LedLadder db={-200} testId="led" />);
    expect(getByTestId('led').getAttribute('data-lit')).toBe('0');
  });

  it('draws each run twice, dark under and lit over, in the set’s tiles, across when asked', () => {
    const { container } = render(<LedLadder db={0} across testId="led" />);
    const runs = [...container.querySelectorAll<HTMLElement>('.wavelyne-led-run')];
    expect(runs.length).toBeGreaterThanOrEqual(2);
    expect(runs.some((run) => run.style.backgroundImage.includes('meter_cell_off_'))).toBe(true);
    expect(runs.some((run) => run.style.backgroundImage.includes('meter_cell_on_'))).toBe(true);
    expect(runs.every((run) => run.style.backgroundImage.includes('_across'))).toBe(true);
  });
});
