/**
 * ⛔⛔ **A SUGGESTION ON EVERY CARD** — Phase M6, TASK-420 (FR-128).
 *
 * ▶ The measuring and the rules are Rust's, gated in
 * `crates/wavelyne-app/tests/a_suggestion_fixes_what_it_hears.rs` (each
 * planted problem fixed, measurably, and the same mix the same suggestion).
 * What is gated here is the part only the interface can get wrong: **nothing
 * changes until Apply**, Apply sends exactly the moves shown, a suggestion with
 * nothing to change offers no Apply, a refusal is said in the backend's words,
 * and every reason reads as a sentence with its numbers in the producer's
 * language — never a key, never a `{{hole}}`.
 */

import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import i18n from '../../i18n';

import type { Suggestion } from '../../bindings/Suggestion';
import type { WhyKind } from '../../bindings/WhyKind';

import { SuggestionBox, SuggestionKey } from './Suggestion';

const { suggestStrip, applyStripSuggestion } = vi.hoisted(() => ({
  suggestStrip: vi.fn(),
  applyStripSuggestion: vi.fn(),
}));
vi.mock('../../state/suggest', () => ({ suggestStrip, applyStripSuggestion }));

const { StripSuggestion } = await import('./StripSuggestion');

/** An Wavelyne EQ's suggestion for a planted 2.5 kHz ring. */
function resonance(): Suggestion {
  return {
    track: 'track-1',
    device: 'device-1',
    reasons: [{ kind: 'resonance', hz: 2_500, db: 14.24, value: null }],
    changes: [
      {
        id: 'freq3',
        labelKey: 'band3Frequency',
        name: 'Band 3 Frequency',
        from: 3_000,
        to: 2_500,
        fromText: '3.00 kHz',
        toText: '2.50 kHz',
      },
      {
        id: 'gain3',
        labelKey: 'band3Gain',
        name: 'Band 3 Gain',
        from: 0,
        to: -12,
        fromText: '0.0 dB',
        toText: '-12.0 dB',
      },
    ],
  };
}

const describeDevice = (change: Suggestion['changes'][number]) => ({
  label: change.name,
  from: change.fromText,
  to: change.toText,
});

beforeEach(async () => {
  await i18n.changeLanguage('en');
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe('⛔⛔ TASK-420: a suggestion on every card', () => {
  it('measures on the press, shows why and each move, and changes nothing until Apply', async () => {
    const measure = vi.fn().mockResolvedValue(resonance());
    const apply = vi.fn().mockResolvedValue(true);
    render(<SuggestionKey measure={measure} apply={apply} describe={describeDevice} testId="s" />);
    // ⚠ Nothing is measured until it is asked.
    expect(measure).not.toHaveBeenCalled();
    await userEvent.click(screen.getByTestId('s-ask'));
    const reason = await screen.findByTestId('s-reason-resonance');
    expect(reason.textContent).toContain('2.50 kHz');
    expect(reason.textContent).toContain('14.2 dB');
    // ⛔ Never what the track is: no role line (US 9,304,988 B2; `suggest/role.rs`).
    expect(screen.queryByTestId('s-role')).toBeNull();
    const gain = screen.getByTestId('s-change-gain3');
    expect(gain.textContent).toContain('Band 3 Gain');
    expect(gain.textContent).toContain('0.0 dB');
    expect(gain.textContent).toContain('-12.0 dB');
    expect(apply).not.toHaveBeenCalled();

    await userEvent.click(screen.getByTestId('s-apply'));
    expect(apply).toHaveBeenCalledTimes(1);
    expect(apply).toHaveBeenCalledWith(resonance());
    // ⚠ Applied, it is spent.
    await waitFor(() => expect(screen.queryByTestId('s-body')).toBeNull());
  });

  it('offers no Apply when there is nothing to change, and Dismiss puts it away', async () => {
    const taste: Suggestion = {
      ...resonance(),
      reasons: [{ kind: 'taste', hz: null, db: null, value: null }],
      changes: [],
    };
    render(
      <SuggestionKey
        measure={vi.fn().mockResolvedValue(taste)}
        apply={vi.fn()}
        describe={describeDevice}
        testId="s"
      />,
    );
    await userEvent.click(screen.getByTestId('s-ask'));
    await screen.findByTestId('s-reason-taste');
    expect(screen.queryByTestId('s-apply')).toBeNull();
    await userEvent.click(screen.getByTestId('s-dismiss'));
    expect(screen.queryByTestId('s-body')).toBeNull();
  });

  it("says a refusal in the backend's own words", async () => {
    render(
      <SuggestionKey
        measure={vi.fn().mockResolvedValue('that device is not on this track')}
        apply={vi.fn()}
        describe={describeDevice}
        testId="s"
      />,
    );
    await userEvent.click(screen.getByTestId('s-ask'));
    expect((await screen.findByTestId('s-refusal')).textContent).toBe(
      'that device is not on this track',
    );
  });

  it('a refused Apply keeps the suggestion on screen', async () => {
    const apply = vi.fn().mockResolvedValue(false);
    render(
      <SuggestionKey
        measure={vi.fn().mockResolvedValue(resonance())}
        apply={apply}
        describe={describeDevice}
        testId="s"
      />,
    );
    await userEvent.click(screen.getByTestId('s-ask'));
    await userEvent.click(await screen.findByTestId('s-apply'));
    await waitFor(() => expect(apply).toHaveBeenCalled());
    expect(screen.getByTestId('s-body')).toBeTruthy();
  });

  it('⛔ every reason reads as a sentence, its numbers filled, in every language', async () => {
    const kinds: WhyKind[] = [
      'silent',
      'taste',
      'fine',
      'resonance',
      'rumble',
      'mud',
      'reduction',
      'sibilance',
      'noSibilance',
      'gate',
      'noGap',
      'limit',
      'clip',
      'punch',
      'tame',
      'levelMatch',
      'echo',
      'space',
      'rate',
      'polarity',
      'width',
      'lowEnd',
      'doubleWide',
      'doubleNarrow',
      'duck',
      'noKey',
      'noise',
      'boom',
      'dull',
      'harsh',
    ];
    for (const language of ['en', 'de', 'ja', 'ar']) {
      await i18n.changeLanguage(language);
      const all: Suggestion = {
        ...resonance(),
        reasons: kinds.map((kind) => ({ kind, hz: 120, db: -6, value: 0.25 })),
      };
      render(
        <SuggestionBox
          suggestion={all}
          describe={describeDevice}
          onApply={vi.fn()}
          onDismiss={vi.fn()}
          applying={false}
          testId="s"
        />,
      );
      for (const kind of kinds) {
        const text = screen.getByTestId(`s-reason-${kind}`).textContent ?? '';
        expect(text, `${language} · ${kind}`).not.toContain('suggest.reason');
        expect(text, `${language} · ${kind}`).not.toContain('{{');
        expect(text.length, `${language} · ${kind}`).toBeGreaterThan(10);
      }
      cleanup();
    }
  });
});

describe("⛔ TASK-420: the strip's knobs, suggested", () => {
  it("reads each move in the strip's own words and readouts, and applies it", async () => {
    const strip: Suggestion = {
      track: 'track-1',
      device: null,
      reasons: [
        { kind: 'boom', hz: 120, db: -4, value: null },
        { kind: 'reduction', hz: null, db: 6, value: 0 },
      ],
      changes: [
        {
          id: 'eqLowDb',
          labelKey: 'eqLowDb',
          name: "the strip's low EQ",
          from: 0,
          to: -3,
          fromText: '',
          toText: '',
        },
        {
          id: 'compressorOn',
          labelKey: 'compressorOn',
          name: "the strip compressor's switch",
          from: 0,
          to: 1,
          fromText: '',
          toText: '',
        },
        {
          id: 'compressorRatio',
          labelKey: 'compressorRatio',
          name: "the strip compressor's ratio",
          from: 4,
          to: 3,
          fromText: '',
          toText: '',
        },
      ],
    };
    suggestStrip.mockResolvedValue(strip);
    applyStripSuggestion.mockResolvedValue(true);
    render(<StripSuggestion track="track-1" />);
    // ⛔ THE LAYOUT PASS (TASK-437I): a small named icon, its name what the key said.
    expect(screen.getByTestId('strip-suggest-ask')).toHaveClass('wavelyne-kit-cap');
    expect(screen.getByTestId('strip-suggest-ask')).toHaveAccessibleName(/strip's knobs/);
    await userEvent.click(screen.getByTestId('strip-suggest-ask'));
    expect(suggestStrip).toHaveBeenCalledWith('track-1');
    const low = await screen.findByTestId('strip-suggest-change-eqLowDb');
    expect(low.textContent).toContain('Low');
    expect(low.textContent).toContain('-3.0 dB');
    const on = screen.getByTestId('strip-suggest-change-compressorOn');
    expect(on.textContent).toContain('Off');
    expect(on.textContent).toContain('On');
    expect(screen.getByTestId('strip-suggest-change-compressorRatio').textContent).toContain(
      '3.0:1',
    );
    await userEvent.click(screen.getByTestId('strip-suggest-apply'));
    expect(applyStripSuggestion).toHaveBeenCalledWith('track-1', strip);
  });
});

/**
 * ⛔⛔ **THE SUGGESTION, LAID OUT** — THE LAYOUT PASS, TASK-437I. *Suggest* is a
 * small named icon (a wand), *Listening…* while it measures; *Dismiss* is a
 * worded text button; ⛔ *Apply* stays the card's ONE rendered key.
 */
describe('the suggestion, laid out (TASK-437I)', () => {
  it('⛔ asks from a named icon, dismisses from a text button, and applies from the one key', async () => {
    const measure = vi.fn().mockResolvedValue(resonance());
    render(
      <SuggestionKey measure={measure} apply={vi.fn()} describe={describeDevice} testId="s" />,
    );
    const ask = screen.getByTestId('s-ask');
    expect(ask).toHaveClass('wavelyne-kit-cap');
    expect(ask).toHaveAccessibleName('Suggest');
    expect(ask).toHaveAccessibleDescription(/Nothing changes until you press Apply/);
    await userEvent.click(ask);
    await screen.findByTestId('s-body');
    expect(screen.getByTestId('s-dismiss')).toHaveClass('wavelyne-textbutton');
    expect(screen.getByTestId('s-apply')).toHaveClass('wavelyne-hard-button');
    expect(screen.getByTestId('s-apply')).toHaveAttribute('data-primary', 'true');
    expect(document.querySelectorAll('.wavelyne-hard-button')).toHaveLength(1);
  });
});
