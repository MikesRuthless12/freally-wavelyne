import { describe, expect, it } from 'vitest';

import { parseAtCentre, passesClicks, WS_EX_LAYERED, WS_EX_TRANSPARENT } from './probe-screen.mjs';

describe('the window at the screen’s centre', () => {
  it('reads the line the platform printed', () => {
    expect(parseAtCentre('\r\n655432|1234|524416|2560|1440|Tauri Window\r\n')).toEqual({
      handle: 655432,
      pid: 1234,
      exStyle: 524416,
      width: 2560,
      height: 1440,
      className: 'Tauri Window',
    });
  });

  it('answers null for a line that does not read', () => {
    expect(parseAtCentre('')).toBeNull();
    expect(parseAtCentre('a|b|c|d|e|f')).toBeNull();
  });

  it('⛔ a window passes clicks through only with both styles', () => {
    expect(passesClicks(WS_EX_TRANSPARENT | WS_EX_LAYERED | 0x8)).toBe(true);
    expect(passesClicks(WS_EX_LAYERED)).toBe(false);
    expect(passesClicks(WS_EX_TRANSPARENT)).toBe(false);
    expect(passesClicks(0)).toBe(false);
  });
});
