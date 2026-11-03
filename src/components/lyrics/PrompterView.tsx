/**
 * ⛔⛔ **THE PROMPTER, IN ALL THREE OF § F-14'S DISPLAY MODES** — TASK-119.
 *
 * § F-14: *"Three display modes: inline in the lane · a large floating prompter
 * · a detached window for a second display. Font size, scroll speed, mirror, and
 * a high-contrast mode — ⚠ a vocalist reads this from two metres away."*
 *
 * ```
 *  inline            floating                     window
 *  ┌───────────┐     ┌───────────────────────┐    ┌───────────────────┐
 *  │ Ver·ses   │     │   the line before      │    │  the line before  │
 *  └───────────┘     │ ▓ THE LINE BEING SUNG ▓│    │▓ THE LINE SUNG   ▓│
 *   in the lane      │   the line after      │    │  the line after   │
 *                    │  [size][speed][⇄][◐]✕ │    │ [size][speed][⇄]  │
 *                    └───────────────────────┘    └───────────────────┘
 * ```
 *
 * # ⛔⛔ ONE COMPONENT, THREE MODES, AND AN EXHAUSTIVE SWITCH
 *
 * Build Philosophy § 5. Three copies of "which words are on screen right now"
 * would be three places for the highlight to disagree, and the producer with the
 * lane open *and* the prompter up is the one person certain to see it. The
 * `default` arm binds `mode` to `never`: a fourth mode cannot be added to
 * [`PrompterMode`] without a rendering for it, and `tsc` is what says so rather
 * than a test somebody has to remember to write.
 *
 * # ⛔⛔ THE TICK IS THE PLAYHEAD'S, IN EVERY MODE — INCLUDING THE DETACHED ONE
 *
 * § F-14: *"never by a timer."* The words come from `useLit`, which reads the
 * binary meter snapshot. ⛔ **This is also the whole reason the detached window
 * works at all in this product.** There are no Tauri capabilities here and
 * `app.emit` reaches nobody — `state/windows.ts` records the event version being
 * written, wired, unit-tested green and doing *nothing* in the shipped binary.
 * What crosses instead is `connectWindows`, which every window runs and which
 * takes an unconditional `watchMeters()`; the transport rides that snapshot, and
 * `apply()` in the same file hands this window the selected track. ⚠ So the
 * detached prompter needed **no new channel, no new command and no new
 * capability** — which is exactly why it was safe to build.
 *
 * # ⛔ Scroll speed is a transition, never a clock
 *
 * *Which* line is current is computed from the tick on the frame it moved and is
 * never eased. `--prompter-glide` is a `transition-duration` on the column's
 * travel and nothing else. A "speed" that advanced the words would be § F-14's
 * forbidden lag with a slider on it. ⚠ It is also why nothing here runs a
 * `requestAnimationFrame` of its own: `meters.ts` already stops at
 * `isPanelAwake()`, and a private loop would keep animating a hidden window on
 * the machine whose audio thread must not starve.
 */

import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import type { LyricLine } from '../../bindings/LyricLine';
import { useLyricCraft, watchCraft } from '../../lyrics/craft';
import { marks } from '../../lyrics/marks';
import { refreshLyrics, useLyrics } from '../../state/lyrics';
import {
  PROMPTER_GLIDE_MAX_MS,
  PROMPTER_MAX_PX,
  PROMPTER_MIN_PX,
  usePreferences,
  type PrompterSettings,
} from '../../state/preferences';
import {
  dismissFloatingPrompter,
  setPrompterGlide,
  setPrompterSettings,
  setPrompterSize,
  usePrompter,
} from '../../state/prompter';
import { useArrangement, useMixer } from '../../state/seam';

import { HardToggle } from '../hardware/HardButton';
import { Range } from '../hardware/Range';
import { focusedLine, useLit } from './highlight';

/**
 * ⛔ **Where the words are being drawn.**
 *
 * ⚠ **A closed union, and the `default: never` arm below is what makes it
 * load-bearing.** `regionContent.tsx` carries the same guard one level up, for
 * the same reason: this project's most-recorded defect is a branch that quietly
 * renders nothing.
 */
export type PrompterMode = 'inline' | 'floating' | 'window';

/**
 * How many lines of lead and trail the stage shows either side of the current
 * one.
 *
 * ⚠ **Two, and it is not a taste decision.** One line is a prompter that tells a
 * singer nothing about what is coming; a whole sheet is a wall of type at 64 px
 * with no way to tell which line is now. Two is what fits either side of the
 * current line in a 520 px window at the default size.
 */
const CONTEXT_LINES = 2;

/** No stress marks. */
const NONE: readonly number[] = [];

/**
 * One line's words, with the sung syllable lit.
 *
 * ⚠ **`prefix` rather than two copies.** The lane's testids are TASK-118's and
 * `lyricsync.test.tsx` reads them by name; the stage needs its own so that a
 * producer with both open does not give `getByTestId` two answers.
 */
function Words({
  line,
  syllable,
  prefix,
  stressed = NONE,
}: {
  line: LyricLine;
  /** Which syllable is lit, or `-1` when this is not the line being sung. */
  syllable: number;
  prefix: 'lyric' | 'prompter';
  /**
   * ⛔ TASK-395: **which syllables carry a word's stress** (`lyrics_craft`), by
   * their place among the line's marks — drawn heavier for a singer, and only
   * where the stored syllables are the typed line's own.
   */
  stressed?: readonly number[];
}) {
  const marked = stressed.length > 0 && marks(line.text).length === line.syllables.length;
  // ⚠ A line with no syllables highlights whole. An imported `.txt` has no
  // timings in it, and inventing them would be a guess.
  if (line.syllables.length === 0) {
    return (
      <span
        className="wavelyne-lyric-word"
        data-active={syllable >= 0}
        data-testid={syllable >= 0 ? `${prefix}-syllable-active` : `${prefix}-syllable`}
      >
        {line.text}
      </span>
    );
  }
  return (
    <>
      {line.syllables.map((word, index) => (
        <span
          key={`${word.tick}-${index}`}
          className="wavelyne-lyric-word"
          data-active={index === syllable}
          data-stressed={marked && stressed.includes(index) ? true : undefined}
          data-testid={index === syllable ? `${prefix}-syllable-active` : `${prefix}-syllable`}
        >
          {word.text}
        </span>
      ))}
    </>
  );
}

export function PrompterView({ mode }: { mode: PrompterMode }) {
  const { t } = useTranslation();
  const view = useLyrics((state) => state.view);
  const selected = useMixer((state) => state.selected);
  // ⚠ Re-read when the clips change, exactly as `LyricLane` does: a landed take
  // stamps its own `lyricSnapshot`, and the seam bump that carries it is what
  // reaches a detached window. See `state/windows.ts`.
  const clips = useArrangement((state) => state.clips);
  const settings = usePreferences((state) => state.prompter);
  // TASK-395: the stress marks, when the lane's Stress toggle shows them.
  const craft = useLyricCraft((state) => (state.stress ? state.craft : null));
  const stressedOf = (index: number): readonly number[] =>
    craft !== null && craft.track === view?.track ? (craft.lines[index]?.stressed ?? NONE) : NONE;

  const lines = view?.lyrics?.lines ?? [];
  const lit = useLit(lines);
  const focus = focusedLine(lines, lit.line, view?.punch ?? null);
  // ⛔ **Where the column sits, which is not what it lights.** In a gap between
  // two lines nothing is sung (`focus` is `-1`) and the stage used to fall back
  // to line 0 — the top of the song — on every instrumental break. It stays on
  // the line just sung instead; see `Lit.passed`.
  const anchor = focus >= 0 ? focus : lit.passed;

  useEffect(() => {
    // ⛔ **The stage reads the words for itself, and that is what makes the
    // detached window work.** In the inline mode `LyricLane` has already asked —
    // asking twice would be two `lyrics_view` round trips per selection — but a
    // floating prompter over a closed lane, and a prompter in a window of its
    // own, have nobody else to ask.
    if (mode === 'inline') return;
    void refreshLyrics(selected);
  }, [mode, selected, clips]);

  // ⚠ And the stress marks follow the words it reads — one subscription shared
  // with the lane (`watchCraft`), so the two never ask twice.
  useEffect(() => {
    if (mode === 'inline') return;
    return watchCraft();
  }, [mode]);

  // ⛔ **`Esc` dismisses the floating prompter** — the same rule § F-15 states
  // for Iaido: *"never trap the user"*. ⚠ Only the floating one. The detached
  // window's way back is its own ⇲ button, and the inline lane's is the toolbar
  // toggle that opened it; an `Esc` that closed a window would be a keystroke
  // with a different meaning on each display.
  //
  // ⛔⛔ **SB16 — AND THE `Esc` IS THE PROMPTER'S ALONE.** ▶ This listener put the
  // prompter away and let the key go on to the window's shortcut dispatcher,
  // where `Escape` is `editor.clearSelection` — so closing the prompter also
  // threw away the producer's arrangement selection. ⚠ `preventDefault` is the
  // stand-down that dispatcher already honours for editor chords (`if
  // (event.defaultPrevented) return`), and this document listener runs before
  // its window one. ⚠ Still on the DOCUMENT rather than the layer's own
  // `onKeyDown`: the floating layer never takes focus, so a layer handler would
  // hear no `Esc` at all with focus on the arrangement — a prompter that could
  // not be put away from the keyboard, which is the trap this exists to avoid.
  // ⚠ And an `Esc` something else already claimed — a menu, a modal — is theirs.
  useEffect(() => {
    if (mode !== 'floating') return;
    const listener = (event: KeyboardEvent): void => {
      if (event.key !== 'Escape' || event.defaultPrevented) return;
      event.preventDefault();
      dismissFloatingPrompter();
    };
    document.addEventListener('keydown', listener);
    return () => {
      document.removeEventListener('keydown', listener);
    };
  }, [mode]);

  const current = focus >= 0 ? lines[focus] : undefined;
  // ⚠ The syllable is only lit on the line actually being sung. Under a punch
  // the stage shows the line *ahead*, and lighting a word in it would be the
  // prompter claiming the song is somewhere it is not.
  const litSyllable = focus === lit.line ? lit.syllable : -1;

  /** What the stage says when there is nothing to sing. */
  const rest =
    view === null
      ? t('lyrics.noTrack')
      : view.lyrics === null
        ? t('lyrics.none')
        : t('lyrics.rest');

  switch (mode) {
    // ⛔ **The lane's own line, unchanged from TASK-118.** Its testids and its
    // class are read by `lyricsync.test.tsx` and by `arrangement.css`; this arm
    // exists so the lane and the stage cannot compute the highlight differently,
    // not to redesign the lane.
    case 'inline':
      return (
        <p className="wavelyne-lyric-prompter" data-testid="lyric-prompter">
          {current === undefined ? (
            <span className="wavelyne-lyric-rest">{rest}</span>
          ) : (
            <Words
              line={current}
              syllable={litSyllable}
              prefix="lyric"
              stressed={stressedOf(focus)}
            />
          )}
        </p>
      );
    case 'floating':
      return (
        <div className="wavelyne-prompter-float" data-testid="prompter-float-layer">
          <Stage
            mode={mode}
            lines={lines}
            focus={focus}
            anchor={anchor}
            syllable={litSyllable}
            rest={rest}
            settings={settings}
            stressedOf={stressedOf}
          />
        </div>
      );
    case 'window':
      return (
        <Stage
          mode={mode}
          lines={lines}
          focus={focus}
          anchor={anchor}
          syllable={litSyllable}
          rest={rest}
          settings={settings}
          stressedOf={stressedOf}
        />
      );
    default: {
      // ⛔⛔ **A MODE WITH NO RENDERING IS A COMPILE ERROR, NOT AN EMPTY BOX.**
      // The same guard `regionContent.tsx` carries, and for the same recorded
      // reason.
      const unreached: never = mode;
      return unreached;
    }
  }
}

/**
 * ⛔ **What the singer actually reads** — the column and the four controls.
 *
 * ⚠ **Shared by the floating and the detached modes on purpose.** They differ
 * only in what surrounds them: a layer over the application, or a window of its
 * own. § F-14's ⛔ *"never require the second window"* is only true if the two
 * are the *same* prompter, and a second implementation is how they stop being.
 */
function Stage({
  mode,
  lines,
  focus,
  anchor,
  syllable,
  rest,
  settings,
  stressedOf,
}: {
  mode: PrompterMode;
  lines: readonly LyricLine[];
  focus: number;
  /** The line the column is positioned on — `focus`, or in a gap the line just sung. */
  anchor: number;
  syllable: number;
  rest: string;
  settings: PrompterSettings;
  /** TASK-395: each line's stressed syllables, by its index in the sheet. */
  stressedOf: (index: number) => readonly number[];
}) {
  const { t } = useTranslation();

  // ⚠ **A window over the sheet, not the whole sheet.** A song with three
  // hundred lines would otherwise put three hundred elements at 64 px into the
  // document, all but five of them off screen — the same reason the arrangement
  // virtualises its track headers.
  const at = Math.max(anchor, 0);
  const from = Math.max(0, at - CONTEXT_LINES);
  const shown = lines.slice(from, at + CONTEXT_LINES + 1);

  return (
    <section
      className="wavelyne-prompter"
      data-testid="prompter-view"
      data-mode={mode}
      data-mirror={settings.mirror}
      data-contrast={settings.contrast}
      aria-label={t('regions.prompter')}
      style={
        {
          '--prompter-size': `${settings.size}px`,
          '--prompter-glide': `${settings.glideMs}ms`,
          // ⚠ How far down the shown window the current line sits — an index,
          // not a pixel count, so the travel is one `calc` in the stylesheet and
          // every measurement stays in `tokens.css`.
          '--prompter-at': at - from,
        } as React.CSSProperties
      }
    >
      <div className="wavelyne-prompter-stage">
        <div className="wavelyne-prompter-column">
          {shown.length === 0 ? (
            <p className="wavelyne-prompter-line" data-current="true" data-testid="prompter-line">
              {rest}
            </p>
          ) : (
            shown.map((line, index) => (
              <p
                key={`${line.startTick}-${from + index}`}
                className="wavelyne-prompter-line"
                data-current={from + index === focus}
                data-testid={from + index === focus ? 'prompter-line' : 'prompter-line-context'}
              >
                <Words
                  line={line}
                  syllable={from + index === focus ? syllable : -1}
                  prefix="prompter"
                  stressed={stressedOf(from + index)}
                />
              </p>
            ))
          )}
        </div>
      </div>

      {/* ⛔ **The controls are NOT mirrored and NOT scaled**, and both are
          deliberate. A mirrored slider is a control nobody can aim, and a ✕ at
          64 px is a button that has eaten the words it closes. Only
          `.wavelyne-prompter-line` takes the type size and the flip. */}
      <div className="wavelyne-prompter-controls" data-testid="prompter-controls">
        <label className="wavelyne-prompter-control">
          <span className="wavelyne-prompter-control-name">{t('prompter.size')}</span>
          <Range
            min={PROMPTER_MIN_PX}
            max={PROMPTER_MAX_PX}
            step={2}
            value={settings.size}
            aria-label={t('prompter.size')}
            data-testid="prompter-size"
            onChange={(event) => {
              setPrompterSize(Number(event.target.value));
            }}
          />
        </label>
        <label className="wavelyne-prompter-control">
          <span className="wavelyne-prompter-control-name">{t('prompter.speed')}</span>
          <Range
            min={0}
            max={PROMPTER_GLIDE_MAX_MS}
            step={20}
            value={settings.glideMs}
            aria-label={t('prompter.speed')}
            data-testid="prompter-speed"
            onChange={(event) => {
              setPrompterGlide(Number(event.target.value));
            }}
          />
        </label>
        {/* ⛔ Mirror and contrast are on or off, so they are the toggle keys
            (owner, 2026-10-06: Freally Flipcopy's on/off toggles all across
            the app) — the glyph the legend, the LED the state. */}
        <HardToggle
          on={settings.mirror}
          label={t('prompter.mirror')}
          title={t('prompter.mirror')}
          data-testid="prompter-mirror"
          onClick={() => {
            setPrompterSettings({ mirror: !settings.mirror });
          }}
        >
          ⇄
        </HardToggle>
        <HardToggle
          on={settings.contrast}
          label={t('prompter.contrast')}
          title={t('prompter.contrast')}
          data-testid="prompter-contrast"
          onClick={() => {
            setPrompterSettings({ contrast: !settings.contrast });
          }}
        >
          ◐
        </HardToggle>
        {/* ⚠ Only the floating layer closes itself. The detached window's way
            back is `PanelWindow`'s own ⇲, which HIDES it — so it comes back with
            its geometry, its scroll and its type size intact. */}
        {mode === 'floating' && (
          <button
            type="button"
            className="wavelyne-strip-button"
            aria-label={t('prompter.close')}
            title={t('prompter.close')}
            data-testid="prompter-close"
            onClick={dismissFloatingPrompter}
          >
            ✕
          </button>
        )}
      </div>
    </section>
  );
}

/**
 * ⛔⛔ **THE FLOATING PROMPTER'S MOUNT POINT** — and it is `AppFrame`.
 *
 * ⚠ **A component that reads the flag rather than a `&&` in `AppFrame`.** The
 * frame would otherwise have to subscribe to the prompter store and re-render
 * the whole application layout every time a singer pressed the button.
 *
 * ⛔ It draws **over** the arrangement and **under** `.wavelyne-modal-scrim` — see
 * `prompter.css`. Settings, the agreement and a confirmation all still cover it,
 * because a prompter that covered the EULA would be a product that cannot be
 * agreed to.
 */
export function FloatingPrompter() {
  const floating = usePrompter((state) => state.floating);
  if (!floating) return null;
  return <PrompterView mode="floating" />;
}
