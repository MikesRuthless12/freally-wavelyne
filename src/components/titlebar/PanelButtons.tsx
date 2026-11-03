/**
 * The image-button row — § F-34, and FR-003.
 *
 * ⛔ **The button IS the state.** It reads the region's real visibility and
 * writes it; there is no copy kept beside it and no menu item that can
 * disagree. `aria-pressed` carries the same fact, so a screen reader and a
 * sighted user are told the same thing by the same variable.
 *
 * ⛔ **Never colour alone.** § F-34's on/off differ in *background* and *ring*
 * as well as in glyph colour, so the row still reads for somebody who cannot
 * separate purple from grey — which is most of the people who cannot see a
 * difference at all.
 *
 * ⚠ Every button carries the region's name **and its shortcut**, translated,
 * in the tooltip and in the accessible name. A glyph with no name is a puzzle;
 * a glyph whose tooltip omits the shortcut is a shortcut nobody discovers.
 */

import { useTranslation } from 'react-i18next';

import { formatChord, useChords } from '../../lib/shortcuts';
import {
  PANELS,
  togglePanel,
  useCollapsedPanels,
  useLitPanels,
  useSettingsOpen,
} from '../../state/layout';

import { Glyph } from '../glyphs/Glyph';
import type { GlyphName } from '../glyphs/geometry';

/**
 * One image button.
 *
 * ⚠ `pressed` rather than a boolean called `active`: the word is the ARIA
 * state, and naming the prop after it is what stops the two drifting apart.
 */
function ImageButton({
  glyph,
  label,
  hint,
  chord,
  pressed,
  disabledReason,
  onClick,
  testId,
}: {
  glyph: GlyphName;
  label: string;
  /**
   * The sentence for the status bar: what this button *does*, with its chord.
   *
   * ⚠ It is not the region's description. "Show or hide the Mixer" is what
   * the **button** does; "a channel strip for every track" is what the
   * **region** is, and the region's own header says that. A row of six glyphs
   * whose hints all describe panels rather than the act of toggling them would
   * leave a user who has never seen the row still guessing what pressing one
   * would do.
   */
  hint: string;
  /** The chord that does the same thing. */
  chord: string;
  pressed: boolean;
  /** ⛔ § F-34: a disabled glyph carries a tooltip saying **why**. */
  disabledReason?: string;
  onClick: () => void;
  testId: string;
}) {
  // ⚠ Name and shortcut in one string, for the tooltip and the accessible name
  // alike. Two different labels for the same button is two things to translate
  // and one of them will be missed.
  const description = `${label} · ${formatChord(chord)}`;
  // ⛔ The disabled tooltip replaces the name entirely rather than sitting
  // beside it: "why is this greyed out" is the only question a user has about a
  // control they cannot press, and the name is already in the glyph they
  // recognise.
  const title = disabledReason ?? description;
  // ⛔ The same substitution as the tooltip's, for the same reason: "why is
  // this greyed out" is the only question a user has about a control they
  // cannot press, and answering it with what the button would have done is
  // answering a question nobody asked.
  const line = disabledReason ?? hint;
  return (
    <button
      type="button"
      onClick={onClick}
      aria-pressed={pressed}
      aria-label={description}
      title={title}
      data-hint={line}
      disabled={disabledReason !== undefined}
      data-testid={testId}
      className="wavelyne-panel-button"
    >
      <Glyph name={glyph} size={18} />
    </button>
  );
}

/**
 * ⚠ **Settings is in the row and it is not a region.** Its `aria-pressed` means
 * "the modal is open", which is exactly what the lit state shows — so the rule
 * still holds: the button IS the state. It was deliberately absent until
 * TASK-020 built the modal it opens, because a lit toggle that opens nothing is
 * the decorative control § F-34 is written against.
 */
export function PanelButtons() {
  const { t } = useTranslation();
  // ⛔⛔ **LIT WHEREVER THE PANEL IS ON SCREEN** — TASK-398B. A panel that
  // lives in a window of its own is lit while that window shows (Rust's
  // answer), so the Mixer's button is lit over a mixer the frame does not draw.
  const lit = useLitPanels();
  const collapsed = useCollapsedPanels();
  // ⚠ One call for the whole table rather than a hook per region: hooks cannot
  // be called in a loop, and five named calls would be five places to forget
  // when a sixth region arrives.
  const chords = useChords();
  const settingsOpen = useSettingsOpen((state) => state.open);
  const toggleSettings = useSettingsOpen((state) => state.toggle);

  return (
    <div
      // ⛔ `role="group"` with a name, not a bare div. Announced as "panels", a
      // screen-reader user knows the eight buttons belong together; without it
      // they are eight unrelated toggles somewhere in a banner.
      role="group"
      aria-label={t('panels.group')}
      data-testid="panel-buttons"
      className="wavelyne-panel-row"
    >
      {/*
        ⛔⛔ **A COLLAPSED REGION IS MARKED, NOT DISABLED** — TASK-116.

        ▶ The button carried a `disabledReason`, which is § F-34's own disabled
        state and the right shape for a control that can do nothing. ⚠ But a
        collapsed region whose only opener is dead is a region a producer
        **cannot reach**. Below 1180 CSS px that was the room — and an ordinary
        1280-physical-pixel laptop at the 150 % scaling Windows ships with sits
        at about 853 — so § F-07's sixty-second target was unreachable rather
        than merely slow.

        ⚠ **The sentence is kept as a hint rather than a refusal**: the region
        will be cramped, and saying so before the press is the honest half of
        what `disabledReason` was doing. Pressing it insists — see
        `insistOnPanel`.
      */}
      {/* ⛔⛔ **EVERY PANEL IS A TOGGLE, THE RACK INCLUDED, AND THE ARRANGEMENT
          HAS NO BUTTON** — TASK-398B/C. ▶ From 2026-09-16 the row began with a
          radio pair, *Arrangement* and *Pattern Rack*, that swapped the centre
          between them. The rack docks above the arrangement now (owner,
          2026-10-31), so its button shows and hides it like the rest, and the
          timeline — which has no hide — has nothing to toggle. ⚠ The order is
          `PANELS`', so the row and `Mod`+`1`…`7` are one sequence. */}
      {PANELS.map((panel) => (
        <ImageButton
          key={panel.id}
          glyph={panel.glyph}
          label={t(panel.labelKey)}
          hint={
            // ⚠ The narrow sentence REPLACES the chord hint rather than sitting
            // beside it: at this width the useful thing to say is that the
            // region will be cramped, not which key opens it.
            collapsed.includes(panel.id)
              ? t('panels.tooNarrow', { region: t(panel.labelKey) })
              : t('hints.panel', {
                  region: t(panel.labelKey),
                  chord: formatChord(chords[panel.shortcut]),
                })
          }
          chord={chords[panel.shortcut]}
          pressed={lit[panel.id]}
          onClick={() => {
            togglePanel(panel.id);
          }}
          testId={`panel-button-${panel.id}`}
        />
      ))}
      <ImageButton
        glyph="settings"
        label={t('panels.settings')}
        hint={t('hints.settings', { chord: formatChord(chords['app.settings']) })}
        chord={chords['app.settings']}
        pressed={settingsOpen}
        onClick={toggleSettings}
        testId="panel-button-settings"
      />
    </div>
  );
}
