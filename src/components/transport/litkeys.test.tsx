/**
 * ⛔⛔ **PLAY, STOP AND RECORD SHOW WHAT THE TRANSPORT IS DOING** — TASK-902 (the owner,
 * 2026-11-16: *"ensure that when you hit the play/stop/record buttons that there is a toggled
 * look to them so you know what it's doing"*).
 *
 * ▶ What it was (the release build over CDP, both themes): Stop never had a state at all — no
 * `aria-pressed`, no lit look — so a stopped transport was three keys with nothing lit; Play
 * went dark the moment a take began, with the transport still rolling; and counting in looked
 * exactly like recording.
 *
 * Each key is lit from the state the ENGINE published (`useAudioStatus`), never from the press:
 *
 * | the transport | Play | Stop | Record |
 * |---|---|---|---|
 * | stopped | – | lit | – |
 * | playing | lit | – | – |
 * | counting in | – | – | its own look (the ring) |
 * | recording | lit (it rolls) | – | filled |
 *
 * Coverage id: `@arrange.transport-lit-keys`.
 */

import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { AudioStatus } from '../../bindings/AudioStatus';
import { useAudioStatus } from '../../state/audio';
import { resetTransportForTest } from '../../state/transport';
import { stripComments } from '../../styles/tokens.parse';

import { TransportBar } from './TransportBar';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

function seed(overrides: Partial<AudioStatus> = {}): void {
  act(() => {
    useAudioStatus.setState({
      status: {
        running: true,
        failure: null,
        device: 'Scarlett 2i2',
        sampleRate: 48_000,
        position: 0,
        xruns: 0,
        stopped: false,
        inputChannels: 2,
        transport: 'stopped',
        ...overrides,
      },
    });
  });
}

const key = (role: 'play' | 'stop' | 'record'): HTMLElement =>
  screen.getByTestId(`transport-${role}`);

beforeEach(() => {
  render(<TransportBar />);
});

afterEach(() => {
  act(() => {
    resetTransportForTest();
    useAudioStatus.setState({ status: null });
  });
});

describe('⛔ each key is lit by what the transport is doing', () => {
  it.each([
    ['stopped', { play: 'false', stop: 'true', record: 'false' }],
    ['playing', { play: 'true', stop: 'false', record: 'false' }],
    // ⚠ A take rolls: Play stays lit beside Record, as on every hardware transport.
    ['recording', { play: 'true', stop: 'false', record: 'true' }],
    // ⚠ Counting in: the take is committed (Record is pressed), nothing rolls yet.
    ['countingIn', { play: 'false', stop: 'false', record: 'true' }],
  ] as const)('⛔ %s: which keys say they are on', (transport, pressed) => {
    seed({ transport });
    for (const role of ['play', 'stop', 'record'] as const) {
      expect(key(role), `${role} while ${transport}`).toHaveAttribute(
        'aria-pressed',
        pressed[role],
      );
    }
  });

  it('⛔ Record is the filled key only while a take is written; counting in has its own look', () => {
    seed({ transport: 'countingIn' });
    expect(key('record')).toHaveAttribute('data-counting', 'true');
    expect(key('record')).toHaveAttribute('data-capturing', 'false');
    seed({ transport: 'recording' });
    expect(key('record')).toHaveAttribute('data-counting', 'false');
    expect(key('record')).toHaveAttribute('data-capturing', 'true');
    seed({ transport: 'stopped' });
    expect(key('record')).toHaveAttribute('data-counting', 'false');
    expect(key('record')).toHaveAttribute('data-capturing', 'false');
  });

  it('⛔ the press alone lights nothing: Stop stays lit until the ENGINE says it plays', () => {
    seed();
    fireEvent.click(key('play'));
    // ⚠ The press is acknowledged (`data-pending`), and that is all it is.
    expect(key('play')).toHaveAttribute('data-pending', 'true');
    expect(key('play')).toHaveAttribute('aria-pressed', 'false');
    expect(key('stop')).toHaveAttribute('aria-pressed', 'true');
    seed({ transport: 'playing' });
    expect(key('play')).toHaveAttribute('aria-pressed', 'true');
    expect(key('stop')).toHaveAttribute('aria-pressed', 'false');
  });

  it('⛔ with no device open it is stopped, and Stop says so', () => {
    seed({ running: false, device: null });
    expect(key('stop')).toBeDisabled();
    expect(key('stop')).toHaveAttribute('aria-pressed', 'true');
  });

  it('⛔ Play and Stop carry the kit’s LED pip, a second cue beside the colour; Record its dot', () => {
    seed();
    expect(key('play').querySelector('.wavelyne-kit-pip')).not.toBeNull();
    expect(key('stop').querySelector('.wavelyne-kit-pip')).not.toBeNull();
    expect(key('record').querySelector('.wavelyne-kit-pip')).toBeNull();
    expect(key('record').querySelector('.wavelyne-transport-dot')).not.toBeNull();
  });
});

/**
 * ⛔ **And the looks are drawn**: an attribute nothing styles is a state nobody sees. The
 * sheet's own rules, read as text — jsdom computes none of this.
 */
describe('⛔ the looks are in the stylesheet', () => {
  const css = stripComments(
    readFileSync(join(__dirname, '..', '..', 'styles', 'layout.css'), 'utf8'),
  );
  /** The declarations of the first rule whose selector list holds `selector`. */
  const rule = (selector: string): string => {
    for (const match of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
      const list = (match[1] ?? '').split(',').map((each) => each.trim().replace(/\s+/g, ' '));
      if (list.includes(selector)) return match[2] ?? '';
    }
    return '';
  };

  it('⛔ a lit Play or Stop lights its pip in Freally green', () => {
    const lit = rule(
      ".wavelyne-transport-button:not([data-role='record'])[aria-pressed='true'] > .wavelyne-kit-pip",
    );
    expect(lit, 'no rule lights the pip').toMatch(/background:\s*var\(--color-primary\)/);
    expect(lit).toMatch(/border-color:\s*var\(--color-primary-ink\)/);
  });

  it('⛔ the pip sits on its own key: the key is what it is placed against', () => {
    // ⚠ The pip is placed absolutely (`kit.css`); on a key that is not positioned it would
    // land on whatever ancestor is, somewhere off the transport.
    expect(rule('.wavelyne-transport-button')).toMatch(/position:\s*relative/);
  });

  it('⛔ counting in is drawn, in the record red, and is not the filled key', () => {
    const counting = rule(".wavelyne-transport-button[data-role='record'][data-counting='true']");
    expect(counting, 'no rule draws the count-in').toMatch(/var\(--color-error\)/);
    // ⚠ The fill is recording's alone: the ring is what says *about to*.
    expect(counting).not.toMatch(/(?:^|;)\s*background(?:-color)?:/);
    const recording = rule(
      ".wavelyne-transport-button[data-role='record'][data-capturing='true']",
    );
    expect(recording).toMatch(/background:\s*var\(--color-error\)/);
  });
});
