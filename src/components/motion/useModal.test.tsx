/**
 * The keyboard contract every modal owes its user — `useModalKeys`.
 *
 * ⛔ **Written because two of the three modals did not have it.** Settings
 * solved focus properly; the agreement's review mode and the crash report each
 * implemented only `Esc`, so a keyboard user could `Tab` off the end of a
 * dialog that was still covering the window. Nothing failed, because nothing
 * asked.
 */

import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { describe, expect, it, vi } from 'vitest';

import { useModalKeys } from './useModal';

function Dialog({ onClose, open = true }: { onClose?: () => void; open?: boolean }) {
  const keys = useModalKeys<HTMLDivElement>(open, onClose);
  if (!open) return <button data-testid="outside">outside</button>;
  return (
    <div ref={keys.ref} onKeyDown={keys.onKeyDown} data-testid="dialog">
      <button data-testid="first">first</button>
      <button data-testid="middle" disabled>
        disabled
      </button>
      <button data-testid="last">last</button>
    </div>
  );
}

describe('the modal keyboard contract', () => {
  it('focuses the first thing in it, so it is usable without a mouse', () => {
    render(<Dialog />);
    expect(screen.getByTestId('first')).toHaveFocus();
  });

  it('wraps Tab from the last control back to the first', async () => {
    const user = userEvent.setup();
    render(<Dialog />);
    screen.getByTestId('last').focus();
    await user.keyboard('{Tab}');
    expect(screen.getByTestId('first')).toHaveFocus();
  });

  it('wraps Shift+Tab from the first control back to the last', async () => {
    const user = userEvent.setup();
    render(<Dialog />);
    screen.getByTestId('first').focus();
    await user.keyboard('{Shift>}{Tab}{/Shift}');
    expect(screen.getByTestId('last')).toHaveFocus();
  });

  it('never parks focus on a disabled control', async () => {
    // ⚠ The agreement's *Agree* button is disabled until the text has been
    // read, so a trap that counted it would put focus on a button that cannot
    // be pressed and looks like a dead dialog.
    const user = userEvent.setup();
    render(<Dialog />);
    screen.getByTestId('last').focus();
    await user.keyboard('{Tab}');
    expect(screen.getByTestId('middle')).not.toHaveFocus();
  });

  it('closes on Esc when it has somewhere to go', async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    render(<Dialog onClose={onClose} />);
    await user.keyboard('{Escape}');
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('⛔ does NOT close on Esc when it was given no way out', async () => {
    // § F-27's first-run gate. It gets the trap and the focus handling; it
    // deliberately gets no dismissal, and a stray key press must not be one.
    const user = userEvent.setup();
    render(<Dialog />);
    await user.keyboard('{Escape}');
    expect(screen.getByTestId('dialog')).toBeInTheDocument();
  });

  it('stops the application dispatcher seeing keys meant for the dialog', async () => {
    // ⛔ Otherwise `Mod+1` toggles a panel behind an open modal.
    const user = userEvent.setup();
    const heard = vi.fn();
    window.addEventListener('keydown', heard);
    render(<Dialog />);
    await user.keyboard('a');
    window.removeEventListener('keydown', heard);
    expect(heard).not.toHaveBeenCalled();
  });

  it('gives focus back to whatever opened it', async () => {
    const user = userEvent.setup();
    function Harness() {
      const [open, setOpen] = useState(false);
      return (
        <>
          <button
            data-testid="opener"
            onClick={() => {
              setOpen(true);
            }}
          >
            open
          </button>
          {open && (
            <Dialog
              onClose={() => {
                setOpen(false);
              }}
            />
          )}
        </>
      );
    }
    render(<Harness />);
    await user.click(screen.getByTestId('opener'));
    expect(screen.getByTestId('first')).toHaveFocus();
    await user.keyboard('{Escape}');
    // ⚠ Without this a keyboard user lands at the top of the document and has
    // to find their place again.
    expect(screen.getByTestId('opener')).toHaveFocus();
  });
});

/**
 * ⛔⛔ **FOCUS LOST TO `<body>` COMES BACK INTO THE MODAL** — M3's closeout
 * probe (2026-10-31).
 *
 * ▶ Settings ▸ MIDI's *Learn* replaced the focused key with a prompt, focus
 * fell to `<body>`, and Settings — which hears `Esc` and `Tab` on itself — was
 * deaf to both with the dialog still covering the window. The agreement (CRB18)
 * and the update prompt had each patched the same fall for themselves; this is
 * the one place every modal shares.
 */
describe('⛔ focus that falls out of an open modal', () => {
  /** A dialog whose first press swaps the focused control for another. */
  function Swapping({ onClose }: { onClose: () => void }) {
    const keys = useModalKeys<HTMLDivElement>(true, onClose);
    const [swapped, setSwapped] = useState(false);
    return (
      <div ref={keys.ref} onKeyDown={keys.onKeyDown} data-testid="dialog">
        <button data-testid="first">first</button>
        {swapped ? (
          <p data-testid="prompt">listening…</p>
        ) : (
          <button
            data-testid="swap"
            onClick={() => {
              setSwapped(true);
            }}
          >
            swap
          </button>
        )}
      </div>
    );
  }

  it('is put back inside, so Esc still closes it', async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    render(<Swapping onClose={onClose} />);
    await user.click(screen.getByTestId('swap'));
    await screen.findByTestId('prompt');
    await waitFor(() => {
      expect(
        screen.getByTestId('dialog').contains(document.activeElement),
        `focus fell to ${document.activeElement?.tagName ?? 'nothing'}`,
      ).toBe(true);
    });
    await user.keyboard('{Escape}');
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('⛔ is put back inside when the focused control is switched off under it', async () => {
    // ⚠ React reuses a button across two branches of the same shape — Learn's
    // Cancel became Forget, disabled, still holding focus. A disabled control
    // takes no keys, so it is as lost as `<body>`.
    function Disabling({ onClose }: { onClose: () => void }) {
      const keys = useModalKeys<HTMLDivElement>(true, onClose);
      const [off, setOff] = useState(false);
      return (
        <div ref={keys.ref} onKeyDown={keys.onKeyDown} data-testid="dialog">
          <button data-testid="first">first</button>
          <button
            data-testid="once"
            disabled={off}
            onClick={() => {
              setOff(true);
            }}
          >
            once
          </button>
        </div>
      );
    }
    const user = userEvent.setup();
    const onClose = vi.fn();
    render(<Disabling onClose={onClose} />);
    await user.click(screen.getByTestId('once'));
    await waitFor(() => {
      expect(screen.getByTestId('first')).toHaveFocus();
    });
    await user.keyboard('{Escape}');
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('⚠ leaves focus alone when it went somewhere on purpose', async () => {
    const user = userEvent.setup();
    render(
      <>
        <button data-testid="elsewhere">elsewhere</button>
        <Swapping onClose={vi.fn()} />
      </>,
    );
    await user.click(screen.getByTestId('swap'));
    screen.getByTestId('elsewhere').focus();
    await screen.findByTestId('prompt');
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(screen.getByTestId('elsewhere')).toHaveFocus();
  });
});
