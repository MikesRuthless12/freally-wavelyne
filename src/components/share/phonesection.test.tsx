/**
 * ⛔⛔ **THE PHONE SECTION — MIXSIR PAIRED** (TASK-437). The page's half of
 * *Send to my phone*: one main key, disabled (and why) while the song renders;
 * the QR drawn module for module from Rust's own `Qr`, on white with a quiet
 * zone, in both themes; the address to copy; the LED's word; *Stop*; and a
 * pairing that ended from the inside shown as ended.
 *
 * ⚠ The backend is the seam's mock (`callBackendResult`): what Rust answers is
 * `src-tauri/src/phone.rs`'s, tested there against the real sidecar.
 */

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import i18n from '../../i18n';
import type { PhonePairing } from '../../bindings/PhonePairing';

const { callBackendResult } = vi.hoisted(() => ({
  callBackendResult: vi.fn<(command: string) => Promise<{ value?: unknown; error?: string }>>(() =>
    Promise.resolve({}),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult,
  hasBackend: vi.fn(() => true),
}));

const { PhoneSection } = await import('./PhoneSection');
const { resetPhoneForTest } = await import('../../phone/state');

/** A 5 × 5 code whose modules spell a shape the test can read back. */
const DARK = [
  [1, 1, 1, 0, 1],
  [1, 0, 0, 0, 1],
  [0, 1, 1, 1, 0],
  [0, 0, 0, 0, 0],
  [1, 1, 0, 1, 1],
].flat();

const PAIRING: PhonePairing = {
  url: 'http://192.168.1.23:7434/?t=00ff',
  qr: { width: 5, dark: DARK.map((module) => module === 1) },
  parts: ['My Song', 'Drums', 'Bass'],
};

/** Answers each command as `table` says; an unknown command answers `{}`. */
function answering(table: Record<string, () => Promise<{ value?: unknown; error?: string }>>) {
  callBackendResult.mockImplementation((command: string) =>
    (table[command] ?? (() => Promise.resolve({})))(),
  );
}

/** ⚠ The dark modules a path's `M x y h n v 1 h -n z` runs paint, as a grid. */
function painted(d: string, side: number): boolean[] {
  const grid = new Array<boolean>(side * side).fill(false);
  for (const [, x, y, run] of d.matchAll(/M(\d+) (\d+)h(\d+)v1h-\d+z/g)) {
    for (let at = 0; at < Number(run); at += 1) grid[Number(y) * side + Number(x) + at] = true;
  }
  return grid;
}

afterEach(() => {
  resetPhoneForTest();
  callBackendResult.mockReset();
  vi.useRealTimers();
});

describe('the phone section', () => {
  it('⛔ draws every module of the QR, dark on white inside a four-module quiet zone', async () => {
    await i18n.changeLanguage('en');
    answering({ phone_pair: () => Promise.resolve({ value: PAIRING }) });
    render(<PhoneSection />);
    fireEvent.click(screen.getByTestId('phone-send'));

    const qr = await screen.findByTestId('phone-qr');
    const side = 5 + 8;
    expect(qr.getAttribute('viewBox')).toBe(`0 0 ${side} ${side}`);
    expect(qr).toHaveAccessibleName('QR code for the address below');
    // ⛔ The light ground covers the whole drawing — the quiet zone included.
    const ground = qr.querySelector('rect');
    expect(ground?.getAttribute('width')).toBe(String(side));
    expect(ground?.getAttribute('class')).toBe('wavelyne-phone-qr-light');
    const path = qr.querySelector('path');
    expect(path?.getAttribute('class')).toBe('wavelyne-phone-qr-dark');
    // ⛔ Module for module: Rust's `dark`, offset by the quiet zone, and nothing else.
    const grid = painted(path?.getAttribute('d') ?? '', side);
    for (let row = 0; row < side; row += 1) {
      for (let column = 0; column < side; column += 1) {
        const inside = row >= 4 && row < 9 && column >= 4 && column < 9;
        const wanted = inside && DARK[(row - 4) * 5 + (column - 4)] === 1;
        expect(grid[row * side + column], `module ${column},${row}`).toBe(wanted);
      }
    }

    // And the address to copy, the parts, and the LED's word.
    expect(screen.getByTestId('phone-url')).toHaveTextContent(PAIRING.url);
    expect(screen.getByTestId('phone-copy')).toHaveAccessibleName('Copy the address');
    expect(screen.getByTestId('phone-led')).toHaveTextContent('Ready on your network');
    expect(screen.getByText('My Song (the mix)')).toBeInTheDocument();
    expect(screen.getByText('Drums')).toBeInTheDocument();
  });

  it('⛔ disables its one key while the song renders, and says why', async () => {
    await i18n.changeLanguage('en');
    let finish: (answer: { value: PhonePairing }) => void = () => {};
    answering({
      phone_pair: () =>
        new Promise((resolve) => {
          finish = resolve;
        }),
    });
    render(<PhoneSection />);
    const key = screen.getByTestId('phone-send');
    expect(key).toBeEnabled();
    expect(screen.getByTestId('phone-led')).toHaveTextContent('Stopped');

    fireEvent.click(key);
    await waitFor(() => {
      expect(key).toBeDisabled();
    });
    expect(screen.getByTestId('phone-led')).toHaveTextContent('Rendering…');
    expect(screen.getByTestId('phone-why')).toHaveTextContent(
      'Rendering the mix and each part for your phone…',
    );
    expect(key).toHaveAttribute('aria-describedby', 'phone-why');
    // ⛔ A second press while it renders asks nothing more of Rust.
    fireEvent.click(key);
    expect(
      callBackendResult.mock.calls.filter(([command]) => command === 'phone_pair'),
    ).toHaveLength(1);

    await act(async () => {
      finish({ value: PAIRING });
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(key).toBeEnabled();
    });
    expect(screen.queryByTestId('phone-why')).not.toBeInTheDocument();
  });

  it('⛔ stops: the sidecar is told, the QR goes and the LED says Stopped', async () => {
    await i18n.changeLanguage('en');
    answering({
      phone_pair: () => Promise.resolve({ value: PAIRING }),
      phone_state: () => Promise.resolve({ value: PAIRING }),
      phone_stop: () => Promise.resolve({ value: null }),
    });
    render(<PhoneSection />);
    fireEvent.click(screen.getByTestId('phone-send'));
    await screen.findByTestId('phone-qr');

    const stop = screen.getByTestId('phone-stop');
    expect(stop).toHaveAccessibleName('Stop sending to the phone');
    fireEvent.click(stop);
    await waitFor(() => {
      expect(screen.queryByTestId('phone-qr')).not.toBeInTheDocument();
    });
    expect(callBackendResult).toHaveBeenCalledWith('phone_stop');
    expect(screen.getByTestId('phone-led')).toHaveTextContent('Stopped');
    expect(screen.queryByTestId('phone-stop')).not.toBeInTheDocument();
  });

  it('⛔ shows a pairing that ended from the inside as Stopped', async () => {
    // ▶ Five bad tokens close the pairing in the sidecar (`pair::MAX_ATTEMPTS`);
    // a QR left on screen would lead a phone nowhere.
    await i18n.changeLanguage('en');
    let serving: PhonePairing | null = PAIRING;
    answering({
      phone_pair: () => Promise.resolve({ value: PAIRING }),
      phone_state: () => Promise.resolve({ value: serving }),
    });
    vi.useFakeTimers({ shouldAdvanceTime: true });
    render(<PhoneSection />);
    fireEvent.click(screen.getByTestId('phone-send'));
    await screen.findByTestId('phone-qr');

    serving = null;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(5_000);
    });
    await waitFor(() => {
      expect(screen.queryByTestId('phone-qr')).not.toBeInTheDocument();
    });
    expect(screen.getByTestId('phone-led')).toHaveTextContent('Stopped');
  });

  it('⛔ says a refusal in the producer’s words, and keeps the key', async () => {
    await i18n.changeLanguage('en');
    answering({
      phone_pair: () =>
        Promise.resolve({
          error: 'Another program is using port 7434, which the phone connects to.',
        }),
    });
    render(<PhoneSection />);
    fireEvent.click(screen.getByTestId('phone-send'));
    expect(await screen.findByRole('alert')).toHaveTextContent('port 7434');
    expect(screen.getByTestId('phone-send')).toBeEnabled();
    expect(screen.queryByTestId('phone-qr')).not.toBeInTheDocument();
  });

  it('⛔ says nothing of generating — that door is carried (TASK-437N)', async () => {
    await i18n.changeLanguage('en');
    answering({ phone_pair: () => Promise.resolve({ value: PAIRING }) });
    const { container } = render(<PhoneSection />);
    fireEvent.click(screen.getByTestId('phone-send'));
    await screen.findByTestId('phone-qr');
    expect(container.textContent?.toLowerCase()).not.toMatch(/generat/);
  });
});
