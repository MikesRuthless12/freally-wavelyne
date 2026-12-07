# Freally Wavelyne — design system: MASTER (THE LAYOUT PASS)

**Direction C · Hardware Modern**, picked by the owner on 2026-11-04 from three clickable mock-ups (TASK-437A). The mock-up it was picked from is `private/design/direction-c-hardware-modern.html` (kept out of git), and it is the visual reference wherever this file is silent. Page overrides are in `pages/`: where a page file speaks, it wins over this one.

It was made with the UI/UX Pro Max skill (`.claude/skills/ui-ux-pro-max/`). The skill's product profile for this app is *Music Creation & Beat Maker* (dark, motion-driven). Its accessibility and interaction rules bind. Its generated palette (purple), display fonts (Poppins/Righteous) and landing-page patterns do **not**: the brand's own tokens win. Its output was not persisted raw for that reason.

**Freally's hardware soul in a modern frame.**
- **Dark:** matte graphite.
- **Light:** brushed aluminium, designed in its own right, not dark inverted.
- **Controls:** sit in recessed wells with a 1 px lit lower edge.
- **Labels:** engraved small caps.
- **Status:** LED dots that always carry a word or a shape.
- **Readouts:** recessed display windows with tabular mono digits.
- **Icon buttons:** flush caps that sink 1 px when pressed.
- **The panel's one main action:** the rendered 3D key.

Motion is minimal and mechanical.

---

## 1. Tokens

### Brand tokens (unchanged; `src/styles` already holds them)

| Token | Dark | Light |
|---|---|---|
| `--bg` / `--bg-dim` | `#090c09` / `#060806` | `#eef1ec` / `#e2e6df` |
| `--surface` / `--surface-2` | `#131813` / `#1a211a` | `#f8faf6` / `#e8ece5` |
| `--border` | `#27302a` | `#cfd7ca` |
| `--primary` / `--primary-hot` | `#79d920` / `#8cf523` | `#79d920` / `#6cc81a` |
| `--primary-ink` (green text, lines) | `#79d920` | `#2d6a06` |
| `--on-primary` (ink on a green fill: black, never white) | `#090c09` | `#090c09` |
| `--focus` | `#79d920` | `#2d6a06` |
| `--signal` / `--stop` | `#22d3ee` / `#f25555` | `#0c6b85` / `#c81e1e` |
| `--text` / `--text-2` / `--text-3` | `#e8eaf0` / `#9aa3b2` / `#858fa0` | `#111611` / `#465045` / `#545e53` |
| success / warning / error | `#4ade80` / `#fbbf24` / `#f87171` | `#126b34` / `#8a5205` / `#b42318` |

Lime `--primary` is never text on a light ground: use `--primary-ink`.

### Derived tokens (direction C; each defined for BOTH themes, contrast noted)

| Token | Dark | Light | Note |
|---|---|---|---|
| `--ctl-line` | `#636e66` | `#7a8479` | a control's border, ≥ 3:1 on bg, surface and surface-2 |
| `--ctl-line-hover` | `#9aa3b2` | `#3a4339` | the border under the pointer |
| `--lit-edge` | `rgba(255,255,255,.075)` | `rgba(255,255,255,.95)` | the 1 px lit lower edge of a well or rule |
| `--well` | `#0b0f0b` | `#dfe5da` | a recessed well's floor |
| `--well-shadow` | `inset 0 1px 3px rgba(0,0,0,.75), inset 0 0 0 1px rgba(0,0,0,.25)` | `inset 0 1px 3px rgba(40,52,38,.32), inset 0 0 0 1px rgba(40,52,38,.06)` | |
| `--cap-top` / `--cap-bot` | `#20271f` / `#171c16` | `#ffffff` / `#e6eae3` | a flush cap's gradient |
| `--cap-hi` | `rgba(255,255,255,.06)` | `#ffffff` | a cap's top highlight |
| `--cap-latched` | `#0f130e` | `#e3e9de` | a latched (on) cap's floor |
| `--chassis` | `linear-gradient(180deg,#151a15,#121712)` | `linear-gradient(180deg,#fbfcfa,#f2f5ef)` | a panel's body |
| `--chassis-2` | `linear-gradient(180deg,#1b221b,#171d17)` | `linear-gradient(180deg,#eef1eb,#e5e9e1)` | a sub-band (lanes header) |
| `--brush` | `none` | brushed hairlines, far below text contrast | light only |
| `--raise` | `0 1px 0 rgba(255,255,255,.04) inset, 0 8px 24px rgba(0,0,0,.55), 0 1px 2px rgba(0,0,0,.6)` | `0 1px 0 #fff inset, 0 10px 28px rgba(40,52,38,.18), 0 1px 2px rgba(40,52,38,.22)` | floating layers only |
| `--display-bg` | `#040604` | `#cdd6c1` | a display window (light: a reflective LCD, no glow) |
| `--display-ink` | `#79d920` (11.3:1) | `#1c4204` (7.8:1) | |
| `--display-label` | `#9aa3b2` (7.6:1) | `#3c4639` (6.4:1) | |
| `--display-glow` | `0 0 6px rgba(121,217,32,.45)` | `none` | |
| `--led-on` | `#79d920` | `#79d920` | |
| `--led-glow` | `0 0 6px rgba(121,217,32,.75), 0 0 1px #79d920` | `0 0 0 1px #2d6a06, 0 0 5px rgba(108,200,26,.65)` | |
| `--led-off` / `--led-ring` | `#1e2620` / `#636e66` (3.4:1) | `#d3dacd` / `#6f7a6c` (4.0:1) | |
| `--menu-bg` / `--menu-hover` | `#161c16` / `#222b22` | `#fbfcfa` / `#e6ece1` | |
| `--tip-bg` / `--tip-ink` | `#e8eaf0` / `#0b0f0b` | `#111611` / `#f8faf6` | a tooltip is the inverse of its theme |

The roll's grid tokens (bar, half, beat, step, row, octave lines; scale and root rows; note fill, edge, selection) are in `pages/editor.md`.

### Type

- **Fonts:** the app's own system stacks: `--font-ui`, `--font-display`, `--font-mono`. No web fonts.
- **Scale:** 12 / 13 / 14 / 16 / 20 / 24 px. No text under 12 px.
- **Weights:** 400 body, 500 labels and controls, 600 headings and engraved labels.
- **Engraved label:** 12 px, weight 600, `letter-spacing: .12em`, uppercase, `--text-2`, `text-shadow: 0 1px 0 var(--lit-edge)`.
- **Panel title:** 20 px, weight 600, display stack.
- **Numbers** in tables and readouts are always `font-variant-numeric: tabular-nums`. Readouts use the mono stack.

### Spacing, radii and motion

- **Spacing:** a 4/8 px rhythm, with section tiers of 8 / 12 / 16 / 24.
- **Radii:** `--r-xs 3px` (option rows), `--r-sm 5px` (caps, selector windows, tabs), `--r-md 7px` (wells, displays, menus), `--r-lg 10px` (a window's corners).
- **Motion:**
  - press `--t-press 90ms`, hover `--t-hover 120ms`, open `--t-open 160ms`, close `--t-close 100ms`;
  - easing `--ease-mech: cubic-bezier(.2,.7,.2,1)`;
  - exits are faster than entries;
  - under `prefers-reduced-motion: reduce`, no transforms and no pulsing: state changes are instant.

---

## 2. Components (TASK-437B builds them; Wavelyne's own, beside the kit)

| Component | Look | Rules |
|---|---|---|
| **Well** | `--well` floor, 1 px `--ctl-line`, `--r-md`, `--well-shadow` plus `0 1px 0 var(--lit-edge)` | Holds segmented groups, tables, checkbox rows and the tab rail |
| **Icon button (cap)** | 30 × 30 (28 in dense rows, never under 24), 1 px `--ctl-line`, `--r-sm`, a `--cap-top`→`--cap-bot` gradient, an inset `--cap-hi` top line; icon `--color-text-2` at rest (the fleet's gray, which `toggles.test.ts` holds) | Hover: icon `--text`, border `--ctl-line-hover`. Press: `translateY(1px)` and an inset shadow, with no layout shift. 4 px or more between neighbours |
| **Icon toggle** | A cap with `aria-pressed` and an **LED pip** (5 px, top-end corner): a hollow ring when off, a lit dot when on | **The four looks:** off is gray; off under the pointer is white; on is `--primary-ink` icon and border on `--cap-latched`, and stays so under the pointer. The on rule has its own `:hover` selector: `.cap[aria-pressed="true"], .cap[aria-pressed="true"]:hover:not(:disabled)` |
| **Segmented switch** | Caps (or text caps, 28 px tall, 12 px inline padding) side by side inside a well, 4 px gap | One of 2–5 short choices that are all worth seeing at once. `role="radiogroup"`/`radio`, or `aria-pressed` per cap; arrow keys move |
| **Dropdown (selector window)** | A trigger 30 px tall in a well: the value, then a chevron behind a 1 px divider; border `--primary-ink` while open. The list: `--menu-bg`, 1 px `--ctl-line`, `--r-md`, `--raise`, rows 30 px tall, a tick on the chosen row | One of many. `aria-haspopup="listbox"`, `aria-expanded`, `role="listbox"`/`option`, `aria-selected`. Enter, Space or ArrowDown opens it; arrows, Home and End move; type-ahead; Enter or Space chooses; Escape closes and returns focus to the trigger; an outside click closes it. Opens with a fade and a 4 px drop in 160 ms, closes in 100 ms; opens upward near the window's foot |
| **Multi-select dropdown** | As above, with a checkbox well (16 px) per row; an **All** row on top (mixed state: a bar); a count badge in the trigger (`--primary` fill and `--on-primary` digits; zero is an outline) | Several of many. `aria-multiselectable="true"`. The closed box summarises: *Spotify, CD (Red Book)*, or *Spotify, CD + 2* |
| **Tabs** | A recessed rail (a well, 3 px padding); the chosen tab a raised cap with a lit 6 px LED | `role="tablist"`/`tab`/`tabpanel`, `aria-selected`; Left and Right move |
| **LED** | An 8 px dot: lit (`--led-on` plus glow), off (`--led-off` with a ring) or warn | **Never alone**: always with a word (`led-word`) or a shape |
| **Display strip** | A recessed window (`--display-bg`, inner shadow, lit edge), cells split by 1 px; a label of 12 px engraved caps; values in 16 px (or 13 px) mono, `--display-ink`, glowing in dark only | LUFS, dBTP, clocks, the playhead, a clip's name and length |
| **The rendered key** | The app's own `HardButton` from the kit: 260 × 44, uppercase 13 px weight 600, `letter-spacing .06em`, label `--primary-ink` | **One per panel**: its main action. Disabled shows the rest frame at opacity 0.5, with no hover, press or bloom. A line under it may say why it is disabled |
| **Tooltip** | Inverse colours (`--tip-bg`/`--tip-ink`), `--r-sm`, 12 px weight 500; a shortcut in mono | On every icon-only control: its name and shortcut (*Quantize · Q*). Shown on hover **and** on keyboard focus after about 400 ms; Escape dismisses it. A disabled control's tooltip says why, through a wrapper, since the control itself takes no pointer events |
| **Text button** | 28 px, 1 px `--ctl-line`, `--primary-ink` text weight 600 | A secondary action that has words (*Undo* in a toast) |
| **Link action** | `--primary-ink`, underlined 1 px (2 px on hover) | A tertiary action, such as *Where these numbers come from* |
| **Panel chassis and rule** | The body in `--chassis` (plus `--brush` in light). A rule is 1 px `--border` with a `--lit-edge` line under it | Groups are split by rules, never by boxes in boxes |
| **Toast** | `--menu-bg`, 1 px `--ctl-line`, `--raise`, an LED and a word | |

---

## 3. The pass's rules

1. **One main key per panel.** Each panel keeps ONE main action as the rendered key. Everything else is icons, dropdowns, segmented switches and toggles. ⛔ **The knobs and faders stay exactly as they are**, and so do the automation lanes.
2. **Which control:**
   - **one of many** (6 or more, or long labels) is a **dropdown**;
   - **one of 2–5 short** choices that are worth seeing at once is a **segmented switch**;
   - **on/off** is an **icon toggle**;
   - **several of many** is a **multi-select dropdown** with checkboxes;
   - **an action** is an **icon button**;
   - **an action with options** is an icon button that opens a menu (`role="menu"`).
3. **Icons:**
   - ONE family: the app's own glyphs (`src/components/glyphs/geometry.ts`, § F-34) — a 24 × 24 grid, `stroke: currentColor`, stroke 2, square caps (the mock-up drew 1.75 and round; the existing family is kept so the app has one set, not two — decided while building, 2026-11-04);
   - shown at 16–18 px in a 28–30 px cap;
   - original glyphs, never another program's artwork, no emoji;
   - an icon beside visible text is `aria-hidden`.
4. **The panel header:**
   - the title (20 px) at the start;
   - the tabs or the view's segmented switch beside it;
   - the panel's icon actions at the end;
   - the main key at the end of the header or the foot of the panel, wherever its action reads last;
   - a display strip where the panel has live figures.
5. **Groups:** an engraved label above or beside its controls, split from the next group by a rule (vertical in a toolbar: 1 px `--ctl-line`, 22 px tall, with a lit edge).
6. **Disabled means disabled** (TASK-430A):
   - the `disabled` attribute (or `aria-disabled` plus a guard on canvas-drawn targets);
   - opacity 0.42–0.5;
   - no hover, press, bloom or lift, and nothing reaches the handler.
7. **Accessible as drawn:**
   - real buttons, labels and inputs; every icon-only control has an accessible name;
   - Tab order is the visual order;
   - a 2 px `--focus` ring offset 2 px (inset 2 px inside scrollers);
   - text 4.5:1 and states, borders and icons 3:1 in **both** themes;
   - colour is never the only signal.
8. **The fleet's rules hold:**
   - the fleet cursor: the ring grows over every press target and shrinks while pressed; the arrow and hand come from stylesheets;
   - the toggles' four looks;
   - the WebKit rules: focus told by the press, never `:focus-visible` in a focus handler, and no 3D;
   - all 18 languages: the longest label fits, and Arabic runs right to left through logical properties. The roll's time axis stays left to right.
9. **Truncation:** wrap first. Where a label must truncate, use an ellipsis and give the full text in a tooltip.
10. **Original work.** No other program's look or artwork.

**TASK-437M** offers these components and rules to the fleet's kit (Flipcopy's session) once the owner is happy with them (TASK-437L).

## Built (TASK-437B, 2026-11-04)

The components are `src/components/kit/` (`IconButton`/`IconToggle`, `Dropdown`/`MultiDropdown`, `Segmented`, `IconMenu`, `Tabs`, `PanelHeader`/`Group`/`VRule`/`LedWord`/`Display`, `TooltipLayer`), styled by `src/styles/kit.css`; the tokens are `--color-ctl-line`, `--color-well`, `--color-cap-*`, `--color-display-*`, `--color-led-*`, `--color-menu-*`, `--color-tip-*` and `--kit-*` in `src/styles/tokens.css` (both themes). Tests: `kit.test.tsx` (keyboard, roles, disabled, axe in both themes), `kit.contrast.test.ts` (each pair, both themes), `toggles.test.ts`, `disabled.hover.test.ts`.
