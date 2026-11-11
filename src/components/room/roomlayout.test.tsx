/**
 * ⛔⛔ **THE ROOM PANEL, LAID OUT** — THE LAYOUT PASS, TASK-437I (the owner,
 * 2026-11-04: *"you just need to overall adjust the layout for "EVERY" panel so
 * that they are all modern and sleek, not just a bunch of buttons"*), in his
 * picked direction (`design-system/freally-wavelyne/MASTER.md`).
 *
 * | **One main key per state** | idle: *Create a room code*; the host's code out (in a room too, for the next joiner): *Let them in*; a failure: *Try again*; everything else is none |
 * | **The rest small** | Copy, Send, Take back, Kumite's start and end: named icons with their names as tooltips; *Join*, *Start over*, *Leave the room*: text buttons |
 * | **On and off are icon toggles** | the microphone, the camera, the shared screen, a peer's silence — `aria-pressed`, the LED pip |
 * | **The state, said at the top** | an LED and its word, never the LED alone |
 *
 * ⚠ Nothing lost: every test id, every name, every handler is the one the long
 * keys had. ⚠ The phone's section (MixSir, TASK-437) is another panel's and is
 * not counted here.
 */

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import '../../i18n';

const { callBackendResult } = vi.hoisted(() => ({
  callBackendResult: vi.fn(() => Promise.resolve({})),
}));

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult,
  hasBackend: vi.fn(() => false),
}));

const { resetRoom, useRoom } = await import('../../state/room');
const { resetCaptureForTest, useCapture } = await import('../../state/capture');
const { RoomPanel } = await import('./RoomPanel');
const { Roster } = await import('./Roster');

import type { Member } from '../../state/room';
import { expectTextButton } from '../../test/kit';

const ME: Member = { id: 'me00000000000000', handle: 'me', colour: 1, link: 'open' };
const ADA: Member = { id: 'ada0000000000000', handle: 'Ada', colour: 2, link: 'open' };

beforeAll(() => {
  // ⚠ jsdom has no layout, so no `scrollIntoView`; the chat log calls it.
  Element.prototype.scrollIntoView = vi.fn();
});

afterEach(() => {
  resetRoom();
  act(() => {
    useRoom.setState({ members: [] });
  });
  resetCaptureForTest();
});

/** The rendered keys in the room panel — the phone's section is MixSir's, not this panel's. */
function keys(): HTMLElement[] {
  const panel = screen.getByTestId('room-panel');
  return [...panel.querySelectorAll<HTMLElement>('.wavelyne-hard-button')].filter(
    (key) => key.closest('[data-testid="phone"]') === null,
  );
}

function expectIcon(id: string, name: string): HTMLElement {
  const icon = screen.getByTestId(id);
  expect(icon, id).toHaveClass('wavelyne-kit-cap');
  expect(icon, id).toHaveAccessibleName(name);
  expect(icon.getAttribute('data-tip'), id).toBe(name);
  return icon;
}

describe('the room panel, state by state (TASK-437I)', () => {
  it('⛔ idle: ONE rendered key, Create a room code; Join is a text button', () => {
    render(<RoomPanel />);
    expect(keys().map((key) => key.dataset['testid'])).toEqual(['room-make']);
    expect(screen.getByTestId('room-make')).toHaveAttribute('data-primary', 'true');
    expect(screen.getByTestId('room-make')).toHaveTextContent('Create a room code');

    const join = expectTextButton('room-join-go', 'Join');
    expect(join).toBeDisabled();
    fireEvent.change(screen.getByTestId('room-join'), { target: { value: 'WAVELYNE1 AAAA' } });
    expect(join).toBeEnabled();

    // ⛔ The state, as an LED and its word.
    expect(screen.getByTestId('room-state')).toHaveTextContent('Not in a room');
  });

  it('⛔ preparing: no rendered key; Start over is a text button', () => {
    act(() => {
      useRoom.setState({ phase: 'preparing', hosting: true });
    });
    render(<RoomPanel />);
    expect(keys()).toEqual([]);
    expectTextButton('room-start-over', 'Start over');
    expect(screen.getByTestId('room-state')).toHaveTextContent('Preparing a code');
  });

  it("⛔ the host's code out: ONE rendered key, Let them in; Copy is an icon beside the code", () => {
    act(() => {
      useRoom.setState({ phase: 'ready', hosting: true, code: 'WAVELYNE1-CODE' });
    });
    render(<RoomPanel />);
    expect(keys().map((key) => key.dataset['testid'])).toEqual(['room-answer-go']);
    expect(screen.getByTestId('room-answer-go')).toHaveAttribute('data-primary', 'true');
    expect(screen.getByTestId('room-answer-go')).toHaveTextContent('Let them in');

    expectIcon('room-code-copy', 'Copy code');
    // ⛔ § F-07: the warning still comes first, before the code and its copy.
    const warning = screen.getByTestId('room-code-password');
    const copy = screen.getByTestId('room-code-copy');
    expect(warning.compareDocumentPosition(copy) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

    expectTextButton('room-start-over', 'Start over');
    expect(screen.getByTestId('room-state')).toHaveTextContent('Waiting for their answer');
  });

  it("⛔ the joiner's answer out: no rendered key; Copy is an icon", () => {
    act(() => {
      useRoom.setState({ phase: 'ready', hosting: false, answerCode: 'WAVELYNE1-ANSWER' });
    });
    render(<RoomPanel />);
    expect(keys()).toEqual([]);
    expectIcon('room-answer-code-copy', 'Copy code');
    expect(screen.getByTestId('room-state')).toHaveTextContent('Send your answer back');
  });

  it('⛔ a failure: ONE rendered key, Try again', () => {
    act(() => {
      useRoom.setState({ phase: 'failed', hosting: false, refusal: 'that code is incomplete' });
    });
    render(<RoomPanel />);
    expect(keys().map((key) => key.dataset['testid'])).toEqual(['room-retry']);
    expect(screen.getByTestId('room-retry')).toHaveAttribute('data-primary', 'true');
    expect(screen.getByTestId('room-state')).toHaveTextContent('Not connected');
  });

  it('⚠ a host in a room keeps ONE key, Let them in, for whoever joins next', () => {
    // ⚠ A host makes a fresh code after every joiner, so the code and its
    // answer box stay — and with them that state's one key.
    act(() => {
      useRoom.setState({ phase: 'ready', hosting: true, code: 'C', members: [ME, ADA], me: ME.id });
    });
    render(<RoomPanel />);
    expect(keys().map((key) => key.dataset['testid'])).toEqual(['room-answer-go']);
    expectTextButton('room-leave', 'Leave the room');
    // ⛔ And no second way out beside Leave.
    expect(screen.queryByTestId('room-start-over')).toBeNull();
  });

  it('⛔ in a room: no rendered key — Leave is a text button, the rest icons and icon toggles', () => {
    act(() => {
      useRoom.setState({ phase: 'ready', hosting: false, members: [ME, ADA], me: ME.id });
    });
    render(<RoomPanel />);
    expect(keys()).toEqual([]);
    expect(screen.getByTestId('room-state')).toHaveTextContent('In a room');

    expectTextButton('room-leave', 'Leave the room');

    // ⛔ The microphone, the camera and the shared screen: icon toggles, off.
    const media = within(screen.getByRole('group', { name: 'Voice and video' }));
    for (const [id, name] of [
      ['room-mic', 'Talk'],
      ['room-camera', 'Camera'],
      ['room-screen', 'Share your screen'],
    ] as const) {
      expect(media.getByTestId(id)).toBe(expectIcon(id, name));
      expect(screen.getByTestId(id), id).toHaveAttribute('aria-pressed', 'false');
    }
    act(() => {
      useCapture.setState({ on: { voice: true, camera: false, screen: true } });
    });
    expect(screen.getByTestId('room-mic')).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByTestId('room-screen')).toHaveAttribute('aria-pressed', 'true');

    // ⛔ Chat's Send: an icon, disabled until there is something to send.
    const send = expectIcon('room-chat-send', 'Send');
    expect(send).toBeDisabled();
    fireEvent.change(screen.getByTestId('room-chat-input'), { target: { value: 'hello' } });
    expect(send).toBeEnabled();

    // ⛔ Kumite's start: an icon beside its title.
    expectIcon('room-kumite-start', 'Start a battle');
  });
});

describe("the roster's silence (TASK-437I)", () => {
  it('⛔ is an icon toggle, pressed while the peer is silenced', () => {
    const track = { enabled: true } as MediaStreamTrack;
    act(() => {
      useRoom.setState({
        media: new Map([[ADA.id, { voice: track, camera: null, screen: null }]]),
      });
    });
    render(<Roster members={[ME, ADA]} />);
    const mute = screen.getByTestId(`room-mute-${ADA.id}`);
    expect(mute).toHaveClass('wavelyne-kit-cap');
    expect(mute).toHaveAccessibleName('Silence');
    expect(mute).toHaveAttribute('aria-pressed', 'false');
    expect(document.querySelectorAll('.wavelyne-hard-button')).toHaveLength(0);

    fireEvent.click(mute);
    expect(useCapture.getState().muted.has(ADA.id)).toBe(true);
    expect(screen.getByTestId(`room-mute-${ADA.id}`)).toHaveAttribute('aria-pressed', 'true');
    expect(track.enabled).toBe(false);
  });
});
