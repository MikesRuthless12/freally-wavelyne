/**
 * ⛔⛔ **THE TIMELAPSE DIALOG SAYS WHAT IT IS AND WHAT IT COSTS** — TASK-120,
 * FR-060, § F-25.
 *
 * Three things this gate exists for, and every one of them has a shipped
 * precedent in this repository:
 *
 * 1. ⛔ **The modal's keyboard contract is BOUND.** `SessionCard` called
 *    `useModalKeys` and threw the return value away — Escape did nothing and Tab
 *    walked the chrome behind the scrim. 153 green e2e tests did not see it.
 * 2. ⛔ **The APNG warning is on screen, not in a tooltip.** § F-25's Q5 answer
 *    costs the producer something real, and a cost discovered at somebody else's
 *    upload box is the failure the sentence exists to prevent.
 * 3. ⛔ **The empty state refuses rather than offering a dead button.** A session
 *    with no span cannot be exported, and an enabled Export over it is this
 *    project's signature defect with a different label.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { TimelapsePlan } from '../../bindings/TimelapsePlan';
// ⚠ The real catalogues, so the assertions below read the words that ship
// rather than the keys. A test that matched a key would pass over a sentence
// that had lost the two platforms it exists to name.
import '../../i18n';
import { DEFAULT_OPTIONS, resetTimelapseForTest, useTimelapse } from '../../state/timelapse';

import { Timelapse } from './Timelapse';

afterEach(() => {
  resetTimelapseForTest();
  vi.restoreAllMocks();
});

/** A plan with chapters on it, the way the backend answers for a real session. */
function planned(over: Partial<TimelapsePlan> = {}): TimelapsePlan {
  return {
    frames: 180,
    operations: 412,
    sessionMs: 3_600_000,
    width: 640,
    height: 360,
    exportable: true,
    chapters: [
      { cause: 'sessionStart', atMs: 0, through: 0, lamport: 1 },
      { cause: 'firstMidiClip', atMs: 600_000, through: 0.25, lamport: 40 },
      { cause: 'firstMixerTouch', atMs: 1_800_000, through: 0.5, lamport: 200 },
    ],
    ...over,
  };
}

function open(plan: TimelapsePlan | null) {
  useTimelapse.setState({
    open: true,
    plan,
    options: DEFAULT_OPTIONS,
    working: false,
    report: null,
    problem: undefined,
  });
}

describe('the timelapse dialog is a modal, and behaves like one', () => {
  it('⛔⛔ closes on Escape', () => {
    open(planned());
    render(<Timelapse />);

    expect(screen.getByTestId('timelapse')).toBeInTheDocument();
    fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' });

    expect(useTimelapse.getState().open).toBe(false);
  });

  it('⛔ moves focus into the dialog when it opens', () => {
    open(planned());
    render(<Timelapse />);

    const dialog = screen.getByRole('dialog');
    // ⛔ **Where focus LANDS, not merely that it is inside.** With no handler
    // bound focus does not move at all — so it is still inside the dialog by
    // default, and `contains` passes over the exact defect it was written for.
    // That is how the SessionCard version of this test shipped un-failable.
    expect(dialog.contains(document.activeElement)).toBe(true);
    expect(document.activeElement).not.toBe(document.body);
  });

  it('closes on its Close button', () => {
    open(planned());
    render(<Timelapse />);

    fireEvent.click(screen.getByTestId('timelapse-close'));
    expect(useTimelapse.getState().open).toBe(false);
  });
});

describe('it is honest about what it makes', () => {
  it('⛔ says an APNG is not a video, on the dialog itself', () => {
    open(planned());
    render(<Timelapse />);

    const warning = screen.getByTestId('timelapse-not-a-video');
    expect(warning).toBeVisible();
    // ⚠ Against the catalogue's own words, so a translation that quietly
    // dropped the two platforms would be caught rather than the key's presence.
    expect(warning.textContent).toMatch(/YouTube/);
    expect(warning.textContent).toMatch(/TikTok/);
  });

  it('⛔ says nothing was recorded, so a producer does not look for a recording', () => {
    open(planned());
    render(<Timelapse />);
    expect(screen.getByTestId('timelapse-derived')).toBeVisible();
  });
});

describe('the states a session can be in', () => {
  it('⛔ a session with no span refuses, and the Export button is disabled', () => {
    open(planned({ exportable: false, chapters: [], frames: 2 }));
    render(<Timelapse />);

    expect(screen.getByTestId('timelapse-too-short')).toBeVisible();
    expect(screen.getByTestId('timelapse-export')).toBeDisabled();
    // ⚠ And the controls are gone: offering a length for a file that cannot be
    // written is a choice with no consequence.
    expect(screen.queryByTestId('timelapse-length')).not.toBeInTheDocument();
  });

  it('⛔ a plan that has not arrived yet does not offer Export either', () => {
    open(null);
    render(<Timelapse />);
    expect(screen.getByTestId('timelapse-export')).toBeDisabled();
  });

  it('lists every chapter the plan carries, in order, with a stamp in the output’s time', () => {
    open(planned());
    render(<Timelapse />);

    const items = screen.getByTestId('timelapse-chapter-list').querySelectorAll('li');
    expect(items).toHaveLength(3);
    // ⚠ `through` 0, 0.25 and 0.5 of a 15-second default: 00:00, 00:03, 00:07.
    expect(items[0]?.textContent).toContain('00:00');
    expect(items[1]?.textContent).toContain('00:03');
    expect(items[2]?.textContent).toContain('00:07');
  });

  it('says so when a session has nothing that marks a chapter', () => {
    open(planned({ chapters: [] }));
    render(<Timelapse />);
    expect(screen.getByTestId('timelapse-no-chapters')).toBeVisible();
  });

  it('⛔ reports a refusal rather than swallowing it', () => {
    open(planned());
    useTimelapse.setState({ problem: 'the timelapse could not be written: disk full' });
    render(<Timelapse />);

    const problem = screen.getByTestId('timelapse-problem');
    expect(problem).toHaveAttribute('role', 'alert');
    expect(problem.textContent).toContain('disk full');
  });

  it('⛔ says the chapter list went beside it only when one was written', () => {
    open(planned());
    useTimelapse.setState({
      report: { path: 'C:/x/song-timelapse.png', frames: 180, bytes: 4096, chaptersPath: null },
    });
    const { rerender } = render(<Timelapse />);
    const withoutList = screen.getByTestId('timelapse-saved').textContent;

    useTimelapse.setState({
      report: {
        path: 'C:/x/song-timelapse.png',
        frames: 180,
        bytes: 4096,
        chaptersPath: 'C:/x/song-timelapse.chapters.txt',
      },
    });
    rerender(<Timelapse />);

    expect(screen.getByTestId('timelapse-saved').textContent).not.toBe(withoutList);
  });

  it('⛔ TASK-437I: Export is its one rendered key; Close an icon in its bar', () => {
    open(planned());
    render(<Timelapse />);
    const keys = screen.getByRole('dialog').querySelectorAll('.wavelyne-hard-button');
    expect([...keys].map((key) => key.getAttribute('data-testid'))).toEqual(['timelapse-export']);
    const close = screen.getByTestId('timelapse-close');
    expect(close).toHaveClass('wavelyne-kit-cap');
    expect(close.closest('header')).not.toBeNull();
  });

  it('⛔ SB9 — its three pickers are the styled selector, under the ids they always had', () => {
    // ⚠ They were bare `<select>`s: the platform's unstyled default inside a
    // dialog whose every other control is the product's own.
    open(planned());
    render(<Timelapse />);
    for (const id of ['timelapse-length', 'timelapse-rate', 'timelapse-size']) {
      expect(screen.getByTestId(id), id).toHaveClass('wavelyne-select');
    }
  });

  it('⚠ shows the frame count the BACKEND planned, never seconds × fps computed here', () => {
    // ⛔ The plan clamps against MAX_FRAMES; a page that multiplied would promise
    // 3 600 over a file holding 1 800.
    open(planned({ frames: 1_800 }));
    useTimelapse.setState({ options: { ...DEFAULT_OPTIONS, seconds: 120, fps: 30 } });
    render(<Timelapse />);

    expect(screen.getByTestId('timelapse-frames').textContent).toContain('1800');
  });
});
