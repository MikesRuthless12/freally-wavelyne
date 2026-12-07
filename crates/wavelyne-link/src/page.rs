//! ⛔⛔ **THE PHONE PAGE — MIXSIR PROMPTS 6, 8 AND 9.**
//!
//! `docs/build-mixsir-prompts.md` § 6: *"modern and sleek"*, and the spec's own
//! gloss on what that means — *"sleek here means fast and thumb-sized, not
//! decorated. The page is opened one-handed, often in a loud room, sometimes by
//! someone who has never seen this app. Judge every element against that."*
//!
//! ## ⛔ Why the page is a Rust string and not a file
//!
//! ⚠ **It ships inside the sidecar binary**, so there is no asset to resolve, no
//! `bundle.resources` entry, and no `_up_` directory to get wrong — this project
//! has already lost the one-shots that way once. The page is a few kilobytes;
//! the alternative costs a build step and a class of bug. ⚠ The files it is
//! drawn with — the Freally hardware renders and the UI kit — are compiled in
//! beside it for the same reason ([`crate::assets`]).
//!
//! ## ⛔ § 6's list, and where each line of it is honoured
//!
//! | § 6 says | Where |
//! |---|---|
//! | **One screen, no navigation** | There is one `<main>`, no router, no tabs |
//! | **Touch targets at least 44px** | `--touch: 44px`, and every control is at least that in its smaller dimension |
//! | **The mix is the default object** | The mix strip is first and is the only one open on load; parts are one tap below it |
//! | ⛔ **Dark AND light, both first-class** | The Freally UI kit's two themes, the phone's preference resolved in script and followed as it changes, plus an explicit override — see below |
//! | **It must survive a bad network** | A stall shows as a stall: every fetch has a visible pending state and a failure says so rather than going quiet |
//! | ⚠ **Say what each file is before it is saved** | *"Drums — WAV — 4.2 MB"*, from the manifest, before a tap |
//!
//! ## ⛔⛔ THE CONTROLS ARE THE FAMILY'S
//!
//! The owner, 2026-10-06: *"all my apps will have the same exact blender based
//! controls across all aspects of my Freally Products"*, and *"that same
//! mixer/knobs/buttons/etc. all go to MixSir as well"*. So every control on this
//! page is drawn the way Wavelyne's window draws it (`src/components/hardware/`
//! and `src/styles/controls.css`), ported to plain script:
//!
//! | Control | The render | Wavelyne's original |
//! |---|---|---|
//! | Gain and pan | the knob: shadow, cap at the atlas frame for its turn, pointer turned to the value, the travel arc in tokens | `Knob.tsx` |
//! | Play, and each download | the command key, three slices, its press played frame by frame — **one width for every key** | `HardButton` |
//! | Mute and solo | the toggle key: off, on, and each pressed | `HardToggle` |
//! | Light or dark | the on/off switch: the pill track on or off, the knob over its shadow | `Toggle.tsx` |
//!
//! ⚠ **The palette is the Freally UI kit**, served by the sidecar as it is
//! (`/ui-kit/theme.css`). Dark is `:root`, light is `[data-theme='light']`, and
//! there is no colour-scheme media query anywhere: the page resolves what the
//! phone prefers and writes the attribute. Lime is a fill; green words and lines
//! are `--color-primary-ink`.
//!
//! ## ⛔ THE KNOBS ARE DRAWN, NOT STYLED
//!
//! § 7: *"draw them, do not style an `<input type=range>`. The host draws its
//! knobs; a companion that looks like a web form does not read as the same
//! product."* ⚠ And its harder half: *"a knob is a poor touch target on its own.
//! Give each strip a large invisible drag area — vertical drag changes the
//! value, and the knob is the READOUT of that gesture, not the hit box."*
//!
//! ## ⛔ EVERYTHING AFTER THE STEMS ARRIVE IS LOCAL
//!
//! § 7's decisive point: *"once the stems are on the phone, the mixer and the
//! export keep working off the network, at your friend's house, on the bus."*
//! So the mixer is Web Audio over buffers already in memory, and the export is
//! `OfflineAudioContext`. ⛔ **No fader move is a network event**, and there is
//! no code path in this page that could make one. ⚠ **And the art is held on
//! the phone before the stems are asked for** — both themes' renders, as local
//! copies — so a theme switch at a friend's house still has every control to
//! draw.

/// ⛔ **The page, ready to serve.**
///
/// ⚠ `&'static str` rather than a file read: it is compiled in, so there is
/// nothing to resolve at runtime and nothing to go missing from a bundle.
#[must_use]
pub const fn html() -> &'static str {
    PAGE
}

/// ⚠ The content type this is served with, in one place so the server and the
/// page cannot disagree.
pub const CONTENT_TYPE: &str = "text/html; charset=utf-8";

const PAGE: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<!-- ⛔ `viewport-fit=cover` and `user-scalable=no`: this is a control surface,
     and a pinch-zoom on a fader is a fader that does not move. -->
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover,user-scalable=no">
<!-- ⚠ Both, so the browser's own chrome follows the page rather than fighting it. -->
<meta name="color-scheme" content="dark light">
<title>MixSir</title>
<!-- ⛔⛔ THE FREALLY UI KIT — the two themes every Freally app wears, Freally
     green in both. Served by this sidecar exactly as `src/ui-kit/theme.css`
     is, never restated here. -->
<link rel="stylesheet" href="/ui-kit/theme.css">
<!-- ⛔⛔ THE HARDWARE SET — the Freally playbook's Blender renders, the same
     files Wavelyne's window draws with, on each theme's own ground.
     ⚠ This sheet is the one list of them: `holdArt()` reads its addresses and
     rewrites them to copies held on the phone. -->
<style id="hardware">
:root,
:root[data-theme='dark'] {
  --hw-art-button_atlas: url('/ui/fader/dark/button_atlas.webp');
  --hw-art-knob_atlas: url('/ui/fader/dark/knob_atlas.webp');
  --hw-art-knob_pointer: url('/ui/fader/dark/knob_pointer.webp');
  --hw-art-knob_shadow: url('/ui/fader/dark/knob_shadow.webp');
  --hw-art-switch_knob: url('/ui/fader/dark/switch_knob.webp');
  --hw-art-switch_knob_shadow: url('/ui/fader/dark/switch_knob_shadow.webp');
  --hw-art-switch_track_off: url('/ui/fader/dark/switch_track_off.webp');
  --hw-art-switch_track_on: url('/ui/fader/dark/switch_track_on.webp');
  --hw-art-toggle_atlas: url('/ui/fader/dark/toggle_atlas.webp');
}
:root[data-theme='light'] {
  --hw-art-button_atlas: url('/ui/fader/light/button_atlas.webp');
  --hw-art-knob_atlas: url('/ui/fader/light/knob_atlas.webp');
  --hw-art-knob_pointer: url('/ui/fader/light/knob_pointer.webp');
  --hw-art-knob_shadow: url('/ui/fader/light/knob_shadow.webp');
  --hw-art-switch_knob: url('/ui/fader/light/switch_knob.webp');
  --hw-art-switch_knob_shadow: url('/ui/fader/light/switch_knob_shadow.webp');
  --hw-art-switch_track_off: url('/ui/fader/light/switch_track_off.webp');
  --hw-art-switch_track_on: url('/ui/fader/light/switch_track_on.webp');
  --hw-art-toggle_atlas: url('/ui/fader/light/toggle_atlas.webp');
}
</style>
<style>
/* ⛔⛔ DARK AND LIGHT ARE BOTH FIRST-CLASS — § 6.
   "Not a dark app with a light afterthought: a studio is a dark room and a bus
   at midday is not, and this is the one Freally surface that gets used in both
   within the same hour."
   ⚠ The palette is the kit's and only the kit's. What this sheet adds per
   theme is what Wavelyne's `tokens.css` adds beside the kit: the colours
   sampled from the switch's render, so its word is read against what a person
   sees. Dark on `:root`, light on the attribute — and no colour-scheme media
   query: the script below resolves the phone's preference. */
:root {
  --touch: 44px;
  --radius: 10px;
  /* ⛔⛔ EVERY COMMAND KEY IS ONE WIDTH (owner, 2026-10-06: "ensure that all
     button widths are wide enough to carry all translations and that they are
     all the same width for every single button"). This page is English only,
     and its longest label is a download at the largest stem the sidecar
     accepts (ten minutes of 16-bit stereo): "WAV — 109.9 MB". 152 px carries
     it with room to spare inside the key's rounded ends, and two keys side by
     side still fit a 360 px phone. Every download wears this width. */
  --key-w: 152px;
  /* The family's key type (Wavelyne's `--hard-key-type`, 0.75rem). */
  --key-type: 12px;
}
:root,
:root[data-theme='dark'] {
  --switch-lit: #c0ff60;
  --switch-unlit: #707275;
  --switch-ink-on: #0b0c10;
  --switch-ink-off: #ffffff;
}
:root[data-theme='light'] {
  --switch-lit: #cfff6c;
  --switch-unlit: #caced2;
  --switch-ink-on: #0b0c10;
  --switch-ink-off: #14161c;
}
* { box-sizing: border-box; -webkit-tap-highlight-color: transparent; }
body {
  margin: 0;
  background: var(--color-bg);
  color: var(--color-text);
  font: 15px/1.4 -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
  /* ⚠ The notch. A transport button under it is a button nobody can press. */
  padding: env(safe-area-inset-top) env(safe-area-inset-right)
           env(safe-area-inset-bottom) env(safe-area-inset-left);
}
header {
  display: flex; align-items: center; gap: 8px;
  padding: 0 12px; border-bottom: 1px solid var(--color-border);
  position: sticky; top: 0; background: var(--color-bg); z-index: 2;
}
h1 {
  font-size: 15px; font-weight: 600; margin: 0; flex: 1; min-width: 0;
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
main { padding: 12px; display: flex; flex-direction: column; gap: 10px; }
/* ⛔ THE MIX IS THE DEFAULT OBJECT — § 6. It is first, and it is the one that
   opens; individual parts are one tap below it, never a mode to enter.
   ⚠ Each strip is the kit's chassis: a panel raised off the ground. */
.strip {
  background: var(--chassis-fill); border: 1px solid var(--chassis-edge);
  box-shadow: var(--chassis-shadow); border-radius: var(--radius); padding: 10px;
}
.strip[data-mix='true'] { border-color: var(--color-primary-ink); }
.strip-top { display: flex; align-items: center; gap: 10px; }
.name { flex: 1; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.toggles { display: flex; gap: 4px; }
.files { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 8px; }
#status {
  padding: 10px 12px; color: var(--color-text-2); font-size: 13px;
  border-top: 1px solid var(--color-border);
}
/* ⚠ The stream's row: under the parts, because it is the bonus (§ 0). */
#desk-row { padding: 0 12px 12px; }
#listen { display: inline-flex; align-items: center; gap: 8px; }
#listen svg { flex: none; }
/* ⛔ TASK-617: the phone's Generate, shown only while MIDI Master has the door. */
#generate-row { padding: 0 12px 12px; }
#generate-row[hidden] { display: none; }
/* ⛔ A STALL SHOWS AS A STALL — § 6. Never silence that looks like a bug. */
#status[data-busy='true'] { color: var(--color-primary-ink); }
#status[data-error='true'] { color: var(--color-error); }

/* ── The knob ──────────────────────────────────────────────────────────────
   ⛔ A KNOB IS THE READOUT, NOT THE HIT BOX — § 7. The whole well is the drag
   area; the dial merely shows where the gesture got to. The dial is
   Wavelyne's `Knob.tsx`: the render's shadow, its cap at the atlas frame for
   this turn (the knurl turns, the light baked into the render never does), its
   pointer turned to the value, and the travel drawn in tokens. */
.knobs { display: flex; gap: 6px; margin-top: 8px; }
.knob {
  flex: 1; min-width: 0; min-height: var(--touch); display: flex; align-items: center;
  gap: 8px; padding: 4px 8px; background: var(--well-bg);
  box-shadow: var(--well-shadow); border-radius: var(--radius);
  touch-action: none; user-select: none; -webkit-user-select: none; cursor: ns-resize;
}
.knob:focus-visible { outline: 2px solid var(--color-focus); outline-offset: 2px; }
.dial { position: relative; flex: 0 0 48px; width: 48px; height: 48px; }
.dial svg { position: absolute; inset: 0; width: 100%; height: 100%; overflow: visible; }
/* The cap fills the inner 30 of Wavelyne's 48 units, inside the ticks; its
   shadow reaches past it, cast down from the key light. */
.dial-shadow, .dial-cap, .dial-pointer {
  position: absolute; inset: 18.75%; background-repeat: no-repeat; pointer-events: none;
}
.dial-shadow { inset: 12%; background-image: var(--hw-art-knob_shadow); background-size: 100% 100%; }
.dial-cap { background-image: var(--hw-art-knob_atlas); background-size: 400% 400%; }
.dial-pointer {
  background-image: var(--hw-art-knob_pointer); background-size: 100% 100%;
  transform-origin: 50% 50%;
}
.dial-track { fill: none; stroke: var(--color-border); stroke-width: 2; stroke-linecap: round; }
/* ⛔ The fill is a line, so it is green ink — the kit's rule: lime is never ink. */
.dial-fill { fill: none; stroke: var(--color-primary-ink); stroke-width: 2; stroke-linecap: round; }
.knob[data-dragging='true'] .dial-fill { stroke: var(--color-focus); }
/* ⚠ The ends of travel, so a thumb can find them without reading a number. */
.dial-tick { stroke: var(--color-text-3); stroke-width: 1; stroke-linecap: round; }
.knob-text { display: flex; flex-direction: column; line-height: 1.15; min-width: 0; }
.knob-label { font-size: 11px; color: var(--color-text-2); }
/* ⛔ SHOW THE NUMBER — § 7: "on a phone, in a loud room, the pointer angle
   alone is not a value." */
.knob-value { font-variant-numeric: tabular-nums; font-size: 13px; }

/* ── The command key ───────────────────────────────────────────────────────
   ⛔⛔ Wavelyne's `HardButton`, which is Freally Flipcopy's: the rendered key
   (eight frames in one column: rest, hover, and the press down and back)
   behind a real <button>'s label. The frame is 400 × 180 render px around a
   320 × 100 cap; three slices keep the rounded ends at the render's
   proportions — an end is 64 of the frame's 400 px at the key's height, and
   the middle stretches to the one width every key shares. The kit's
   `--hard-key-h` is 44 px, which is also § 6's touch target. */
/* ⛔ The transport — play and stop — is a plain icon button, not a rendered
   key (owner, 2026-10-06: "keep the add folder and stuff, do not keep the play
   stop pause"). Thumb-sized, on the kit's palette: lime is its fill when on,
   with the ink that sits on a green fill. */
.icon-button {
  font: inherit; color: var(--color-text); background: var(--color-surface-2);
  border: 1px solid var(--color-border); border-radius: var(--radius);
  min-height: var(--touch); min-width: var(--touch); padding: 0 14px; cursor: pointer;
}
.icon-button[aria-pressed='true'] {
  background: var(--color-primary); border-color: var(--color-primary); color: var(--color-on-primary);
}
.icon-button:focus-visible { outline: 2px solid var(--color-focus); outline-offset: 2px; }
.icon-button:disabled { cursor: default; opacity: 0.45; }
.key {
  position: relative; display: inline-flex; flex: none; align-items: center;
  justify-content: center;
  inline-size: var(--key-w); block-size: var(--hard-key-h);
  min-width: var(--touch); min-height: var(--touch);
  padding: 0 calc(var(--hard-key-h) * 64 / 180);
  border: 0; background: none; color: var(--color-text);
  font: inherit; font-size: var(--key-type); font-weight: 600;
  letter-spacing: 0.06em; text-transform: uppercase; cursor: pointer;
  touch-action: manipulation;
  /* the atlas row on show: rest, until the script plays the press */
  --key-row: 0%;
}
/* A key that is on: its label in green ink. */
.key[aria-pressed='true'] { color: var(--color-primary-ink); }
.key:focus-visible {
  border-radius: var(--radius); outline: 2px solid var(--color-focus);
  outline-offset: calc(var(--hard-key-h) * -30 / 180);
}
.key:disabled { cursor: default; opacity: 0.5; }
.key-face {
  position: absolute; inset: 0; display: flex; pointer-events: none;
  /* a picture of a physical key: its ends and its light fall the same way in
     every language */
  direction: ltr;
}
.key-end, .key-middle {
  block-size: 100%; background-image: var(--hw-art-button_atlas); background-repeat: no-repeat;
}
.key-end {
  flex: none; inline-size: calc(var(--hard-key-h) * 64 / 180);
  background-size: calc(var(--hard-key-h) * 400 / 180) calc(var(--hard-key-h) * 8);
}
.key-end:first-child { background-position: 0 var(--key-row); }
.key-end:last-child { background-position: 100% var(--key-row); }
/* the middle 272 render px, stretched to the key's width */
.key-middle {
  flex: 1; background-size: calc(100% * 400 / 272) calc(var(--hard-key-h) * 8);
  background-position: 50% var(--key-row);
}
.key-label {
  position: relative; overflow: hidden; max-inline-size: 100%;
  text-overflow: ellipsis; white-space: nowrap;
  /* the cap is below the frame's centre: the render is lit and seen from above */
  translate: 0 calc(var(--hard-key-h) * -4 / 180);
}
.key[data-held='true'] .key-label { translate: 0 calc(var(--hard-key-h) * 2 / 180); }
/* ⚠ What a download key says, and the strip already shows: the part's name,
   for a screen reader — "Drums — WAV — 4.2 MB" — and not drawn twice. */
.key-name {
  position: absolute; width: 1px; height: 1px; overflow: hidden;
  clip-path: inset(50%); white-space: nowrap;
}
/* ⚠ reduced motion keeps the press — the cap down — without the bloom */
@media (prefers-reduced-motion: reduce) {
  .key[data-held='true'] .key-face { scale: 0.985; }
}

/* ── The toggle key (M, S) ─────────────────────────────────────────────────
   Wavelyne's `HardToggle`: the playbook's square key with an LED window,
   four frames in one row — off, on, and each pressed. ⛔ § 6: 44 px. */
.toggle-key {
  position: relative; flex: none;
  inline-size: var(--touch); block-size: var(--touch);
  min-width: var(--touch); min-height: var(--touch);
  padding: 0; border: 0; background-color: transparent;
  background-image: var(--hw-art-toggle_atlas); background-repeat: no-repeat;
  background-size: 400% 100%; background-position: 0% 0%;
  color: var(--color-text-2); font: inherit; font-size: 11px; font-weight: 700;
  cursor: pointer; touch-action: manipulation;
}
.toggle-key[aria-pressed='true'] { color: var(--color-text); }
/* ⛔ Never colour alone: the LED is lit AND the letter changes tone, and solo
   keeps its own — a strip left soloed must not look like every other lit key. */
.toggle-key[data-role='solo'][aria-pressed='true'] { color: var(--color-warning); }
.toggle-key:focus-visible {
  border-radius: var(--radius); outline: 2px solid var(--color-focus); outline-offset: 1px;
}
.toggle-key-label { position: relative; }

/* ── The on/off switch ─────────────────────────────────────────────────────
   Wavelyne's `Toggle.tsx`, which is Freally Flipcopy's: the pill track is
   the playbook's render, on or off, stretched by its middle (its rounded ends
   kept); the knob slides end to end over its rendered shadow; the word is
   pressed into the free side. ⚠ On is to the right, as on the object. */
.switch-row {
  display: inline-flex; align-items: center; gap: 6px;
  color: var(--color-text-2); font-size: 13px;
}
.switch {
  position: relative; display: inline-flex; flex: none; align-items: center;
  justify-content: center; min-width: var(--touch); min-height: var(--touch);
  padding: 0; border: 0; background: none; font: inherit; cursor: pointer;
  direction: ltr; touch-action: manipulation;
}
.switch-body {
  position: relative; display: inline-flex; box-sizing: border-box; align-items: center;
  justify-content: flex-end; block-size: var(--switch-h);
  min-inline-size: calc(var(--switch-h) * 2.2);
  /* room for the knob at the start, where it rests when off */
  padding-inline: calc(var(--switch-h) * var(--switch-knob-share) / 2 + 2px) 3px;
  border-style: solid; border-width: 0 calc(var(--switch-h) * var(--switch-end));
  border-image-source: var(--hw-art-switch_track_off);
  border-image-slice: 0 var(--switch-slice) fill;
  border-image-width: 0 calc(var(--switch-h) * var(--switch-end));
  border-image-repeat: stretch;
}
.switch[aria-checked='true'] .switch-body {
  justify-content: flex-start;
  padding-inline: 3px calc(var(--switch-h) * var(--switch-knob-share) / 2 + 2px);
  border-image-source: var(--hw-art-switch_track_on);
}
.switch:focus-visible { outline: none; }
.switch:focus-visible .switch-body {
  border-radius: calc(var(--switch-h) / 2); outline: 2px solid var(--color-focus);
  outline-offset: 2px;
}
/* the knob: its shadow's frame, the knob drawn in the middle of it; its centre
   on the pill's end — the padding box's start when off, its end when on */
.switch-knob {
  position: absolute; inset-block-start: 50%; inset-inline-start: 0;
  inline-size: calc(var(--switch-h) * var(--switch-shadow-share)); aspect-ratio: 1;
  translate: -50% -50%;
  background:
    var(--hw-art-switch_knob) center /
      calc(var(--switch-knob-share) / var(--switch-shadow-share) * 100%) no-repeat,
    var(--hw-art-switch_knob_shadow) center / 100% 100% no-repeat;
  pointer-events: none; transition: inset-inline-start 120ms ease;
}
.switch[aria-checked='true'] .switch-knob { inset-inline-start: 100%; }
/* ⚠ The words sit on a backing the colour of the track's centre: invisible on
   the render, and what a contrast check measures the word against. */
.switch-words {
  display: grid; padding-inline: 2px; border-radius: 2px;
  background-color: var(--switch-unlit);
}
.switch[aria-checked='true'] .switch-words { background-color: var(--switch-lit); }
.switch-word {
  grid-area: 1 / 1; justify-self: center; color: var(--switch-ink-off);
  font-size: calc(var(--switch-h) * 0.4); font-weight: 800; letter-spacing: 0.06em;
  line-height: 1; text-transform: uppercase; white-space: nowrap;
}
/* both words laid in one place, one shown: the pill is as wide as the longer,
   so turning it never moves anything beside it */
.switch[aria-checked='true'] .switch-word[data-word='off'],
.switch:not([aria-checked='true']) .switch-word[data-word='on'] { visibility: hidden; }
.switch[aria-checked='true'] .switch-word { color: var(--switch-ink-on); }
</style>
<script>
'use strict';
// ⛔⛔ THE THEME — the Freally kit's rule, and § 6's.
// The kit has no colour-scheme media query: dark is `:root`, light is
// `[data-theme='light']`, and the PAGE resolves what the phone prefers and
// writes the attribute — following the phone as it changes, unless the page's
// own switch has been set. ⚠ Here in the head, so the first paint is already
// the right theme.
const phoneLight = matchMedia('(prefers-color-scheme: light)');
// ⚠ The explicit override: 'light', 'dark', or null to follow the phone.
let themeChoice = null;
function applyTheme() {
  const theme = themeChoice || (phoneLight.matches ? 'light' : 'dark');
  document.documentElement.setAttribute('data-theme', theme);
  const control = document.getElementById('theme');
  if (control) control.setAttribute('aria-checked', String(theme === 'light'));
}
if (phoneLight.addEventListener) phoneLight.addEventListener('change', applyTheme);
else phoneLight.addListener(applyTheme);   // ⚠ Safari before 14
applyTheme();
</script>
</head>
<body>
<header>
  <h1>MixSir</h1>
  <label class="switch-row">
    <span>Light</span>
    <button id="theme" type="button" class="switch" role="switch" aria-checked="false"
            aria-label="Light theme" title="Light or dark">
      <span class="switch-body" aria-hidden="true">
        <span class="switch-words"><span class="switch-word" data-word="on">On</span><span class="switch-word" data-word="off">Off</span></span>
        <span class="switch-knob"></span>
      </span>
    </button>
  </label>
  <!-- ⛔ The transport is a plain icon button, never a rendered key (owner,
       2026-10-06: "do not keep the play stop pause"). -->
  <button id="play" type="button" class="icon-button" aria-pressed="false" aria-label="Play" disabled>
    <span class="icon-label">▶&#xFE0E;</span>
  </button>
</header>
<main id="strips"></main>
<!-- ⛔⛔ THE LIVE STREAM AT THE DESK (TASK-437, prompt 10). § 0: the download
     is the product and the stream is the bonus, so it sits under the parts,
     not above them: the mix, streamed, for hearing it on the phone's speaker
     at the desk. ⚠ Nothing is saved; it stops working off this Wi-Fi, and the
     files above do not. A transport control, so the plain icon button. -->
<div id="desk-row">
  <button id="listen" type="button" class="icon-button" aria-pressed="false" disabled
          title="Listen at the desk: the mix, streamed. Nothing is saved.">
    <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true" focusable="false"
         fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
      <path d="M4 9.5h3l4.5-3.5v12L7 14.5H4z"/><path d="M15 9a4 4 0 0 1 0 6"/><path d="M17.5 6.5a7.5 7.5 0 0 1 0 11"/>
    </svg>
    <span class="icon-label">Listen at the desk</span>
  </button>
  <audio id="desk" preload="none"></audio>
</div>
<!-- ⛔⛔ THE PHONE'S GENERATE (TASK-617, TASK-437N). Hidden, and the page
     says nothing of generating, until the desk's MIDI Master answers that it
     has the command door (`/door`). A command, so a rendered key. -->
<div id="generate-row" hidden></div>
<div id="status" role="status" aria-live="polite">Connecting…</div>
<script>
'use strict';
// ⛔ The secret rides in the URL the QR carried; every request re-presents it.
const TOKEN = new URLSearchParams(location.search).get('t') || '';
const status = document.getElementById('status');
const strips = document.getElementById('strips');

function say(text, kind) {
  status.textContent = text;
  status.dataset.busy = kind === 'busy' ? 'true' : 'false';
  status.dataset.error = kind === 'error' ? 'true' : 'false';
}

// ⛔ THE THEME SWITCH — § 6's explicit override, drawn as the family's switch.
// ⚠ It shows the theme in force. Flipping it back to what the phone prefers IS
// following the phone again, so the override wins both ways and never sticks.
document.getElementById('theme').onclick = () => {
  const next = document.documentElement.getAttribute('data-theme') === 'light' ? 'dark' : 'light';
  themeChoice = next === (phoneLight.matches ? 'light' : 'dark') ? null : next;
  applyTheme();
};
applyTheme();

// ⛔⛔ THE RENDERS' ANCHORS — `hardware.json`, the playbook's own numbers, which
// `the_controls_keep_the_renders_anchors` holds this page to.
const KNOB = { frames: 16, cols: 4, rows: 4, periodDeg: 9, stepDeg: 0.5625 };
const KEY_FRAMES = ['rest', 'hover', 'press0', 'press1', 'press2', 'press3', 'press4', 'press5'];
const TOGGLE_FRAMES = ['off', 'on', 'offPressed', 'onPressed'];
// The key's press, in order: down (the bloom swelling) to press2, then back.
const PRESS_DOWN = ['press0', 'press1', 'press2'];
const PRESS_UP = ['press3', 'press4', 'press5'];
// How long each frame of the press shows: six frames, ~0.2 s down and back.
const FRAME_MS = 33;
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
const FACE = '<span class="key-face" aria-hidden="true"><span class="key-end"></span>' +
  '<span class="key-middle"></span><span class="key-end"></span></span>';

/** The atlas frame for a cap turned to `angle` degrees (0 is straight up). */
function capFrame(angle) {
  const within = ((angle % KNOB.periodDeg) + KNOB.periodDeg) % KNOB.periodDeg;
  return Math.round(within / KNOB.stepDeg) % KNOB.frames;
}

/** Where frame `frame` sits in the knob atlas, as a CSS background-position. */
function framePosition(frame) {
  const col = frame % KNOB.cols;
  const row = Math.floor(frame / KNOB.cols);
  return (col * 100) / (KNOB.cols - 1) + '% ' + (row * 100) / (KNOB.rows - 1) + '%';
}

/**
 * ⛔ A COMMAND KEY — the family's rendered key, its press played frame by
 * frame. Hover lifts the cap's sheen; a press plays the cap down and back with
 * a ring of light blooming round it; ⚠ reduced motion keeps the press (the cap
 * down) without the bloom.
 */
function wireKey(b) {
  let timers = [];
  let hover = false;
  let down = false;
  const show = (name) => {
    b.dataset.frame = name;
    b.style.setProperty('--key-row', (KEY_FRAMES.indexOf(name) * 100) / (KEY_FRAMES.length - 1) + '%');
  };
  const clear = () => { for (const t of timers) clearTimeout(t); timers = []; };
  const play = (frames, then) => {
    clear();
    frames.forEach((name, i) => timers.push(setTimeout(() => show(name), i * FRAME_MS)));
    timers.push(setTimeout(() => show(then()), frames.length * FRAME_MS));
  };
  const settled = () => (hover ? 'hover' : 'rest');
  const press = () => {
    if (b.disabled) return;
    down = true; b.dataset.held = 'true';
    if (!reducedMotion.matches) play(PRESS_DOWN, () => PRESS_DOWN[PRESS_DOWN.length - 1]);
  };
  const release = () => {
    down = false; b.dataset.held = 'false';
    if (reducedMotion.matches) { clear(); show(settled()); } else play(PRESS_UP, settled);
  };
  b.addEventListener('pointerenter', () => {
    hover = true;
    if (!b.disabled && b.dataset.frame === 'rest') show('hover');
  });
  b.addEventListener('pointerleave', () => {
    hover = false;
    // ⛔ pressed, slid off and let go elsewhere: the key comes back up
    if (down) release(); else if (b.dataset.frame === 'hover') show('rest');
  });
  b.addEventListener('pointerdown', (e) => { if (e.button === 0) press(); });
  b.addEventListener('pointerup', () => { if (down) release(); });
  b.addEventListener('pointercancel', () => { if (down) release(); });
  b.addEventListener('keydown', (e) => { if ((e.key === 'Enter' || e.key === ' ') && !e.repeat) press(); });
  b.addEventListener('keyup', (e) => { if ((e.key === 'Enter' || e.key === ' ') && down) release(); });
  show('rest');
  return b;
}

/** A command key wearing `text`. ⛔ One width, whatever it says. */
function key(text) {
  const b = document.createElement('button');
  b.type = 'button';
  b.className = 'key';
  b.innerHTML = FACE + '<span class="key-label"></span>';
  b.querySelector('.key-label').textContent = text;
  return wireKey(b);
}

/**
 * ⛔ A TOGGLE KEY (M, S) — the playbook's square key with an LED window: off,
 * on, and each pressed. A real <button aria-pressed>.
 */
function toggleKey(letter, name, role, onToggle) {
  const b = document.createElement('button');
  b.type = 'button';
  b.className = 'toggle-key';
  b.dataset.role = role;
  b.setAttribute('aria-pressed', 'false');
  b.setAttribute('aria-label', name);
  const label = document.createElement('span');
  label.className = 'toggle-key-label';
  label.textContent = letter;
  b.appendChild(label);
  let pressed = false;
  const draw = () => {
    const on = b.getAttribute('aria-pressed') === 'true';
    const frame = Math.max(0, TOGGLE_FRAMES.indexOf((on ? 'on' : 'off') + (pressed ? 'Pressed' : '')));
    b.dataset.frame = String(frame);
    b.style.backgroundPosition = (frame * 100) / (TOGGLE_FRAMES.length - 1) + '% 0%';
  };
  const up = () => { pressed = false; draw(); };
  b.addEventListener('pointerdown', () => { pressed = true; draw(); });
  b.addEventListener('pointerup', up);
  b.addEventListener('pointerleave', up);
  b.addEventListener('pointercancel', up);
  b.onclick = () => {
    const on = b.getAttribute('aria-pressed') !== 'true';
    b.setAttribute('aria-pressed', String(on));
    draw();
    onToggle(on);
  };
  draw();
  return b;
}

const ctx = new (window.AudioContext || window.webkitAudioContext)();
// ⛔ EVERY STEM IS A LOCAL BUFFER. Once these are decoded the mixer and the
// export work with the network off — § 7's decisive point, and § 0's rule
// reaching its conclusion.
const parts = [];
let playing = false;
let startedAt = 0;

/**
 * A drawn knob. ⛔ Not an <input type=range> — § 7. The dial is the family's
 * render (Wavelyne's `Knob.tsx`); the well around it is the hit box.
 */
function knob(label, value, min, max, step, format, onMove) {
  const wrap = document.createElement('div');
  wrap.className = 'knob';
  wrap.tabIndex = 0;
  wrap.setAttribute('role', 'slider');
  wrap.setAttribute('aria-label', label);
  wrap.setAttribute('aria-valuemin', String(min));
  wrap.setAttribute('aria-valuemax', String(max));
  wrap.innerHTML =
    '<span class="dial" aria-hidden="true">' +
    '<span class="dial-shadow"></span><span class="dial-cap"></span><span class="dial-pointer"></span>' +
    '<svg viewBox="0 0 32 32" width="48" height="48" aria-hidden="true" focusable="false">' +
    // The travel — 270°, the gap at the bottom, the host's own geometry — and
    // the filled part of it.
    '<circle class="dial-track" cx="16" cy="16" r="14" pathLength="100" ' +
    'stroke-dasharray="75 100" transform="rotate(135 16 16)"/>' +
    '<circle class="dial-fill" cx="16" cy="16" r="14" pathLength="100" ' +
    'stroke-dasharray="0 100" transform="rotate(135 16 16)"/>' +
    // Ticks at both ends of travel, between the cap and the track.
    '<line class="dial-tick" x1="8.22" y1="23.78" x2="7.28" y2="24.72"/>' +
    '<line class="dial-tick" x1="23.78" y1="23.78" x2="24.72" y2="24.72"/>' +
    '</svg></span>' +
    '<span class="knob-text"><span class="knob-label"></span><span class="knob-value"></span></span>';
  const cap = wrap.querySelector('.dial-cap');
  const pointer = wrap.querySelector('.dial-pointer');
  const arc = wrap.querySelector('.dial-fill');
  wrap.querySelector('.knob-label').textContent = label;
  const readout = wrap.querySelector('.knob-value');

  let current = value;
  function draw() {
    const t = (current - min) / (max - min);
    // The pointer's turn, 0 straight up: −135° at the bottom of travel, +135° at the top.
    const angle = t * 270 - 135;
    const frame = capFrame(angle);
    cap.style.backgroundPosition = framePosition(frame);
    cap.dataset.frame = String(frame);
    pointer.style.transform = 'rotate(' + angle.toFixed(2) + 'deg)';
    arc.setAttribute('stroke-dasharray', (t * 75) + ' 100');
    arc.style.opacity = t > 0 ? '1' : '0';
    readout.textContent = format(current);
    wrap.setAttribute('aria-valuenow', current.toFixed(2));
    wrap.setAttribute('aria-valuetext', format(current));
  }
  draw();

  // ⛔ THE WHOLE WELL IS THE DRAG AREA — § 7. Vertical drag changes the value.
  let from = 0, base = 0;
  wrap.addEventListener('pointerdown', (e) => {
    wrap.setPointerCapture(e.pointerId); from = e.clientY; base = current;
    wrap.dataset.dragging = 'true';
  });
  wrap.addEventListener('pointermove', (e) => {
    if (!wrap.hasPointerCapture(e.pointerId)) return;
    // 160px of travel for the full range: a comfortable thumb sweep.
    const next = base + ((from - e.clientY) / 160) * (max - min);
    current = Math.min(max, Math.max(min, next));
    draw();
    onMove(current);   // ⛔ Local. Never a network event.
  });
  const letGo = () => { wrap.dataset.dragging = 'false'; };
  wrap.addEventListener('pointerup', letGo);
  wrap.addEventListener('pointercancel', letGo);
  // ⚠ And from a keyboard, because a slider that can be focused must be movable.
  wrap.addEventListener('keydown', (e) => {
    const by = { ArrowUp: step, ArrowRight: step, ArrowDown: -step, ArrowLeft: -step }[e.key];
    if (by === undefined) return;
    e.preventDefault();
    current = Math.min(max, Math.max(min, current + by));
    draw();
    onMove(current);
  });
  return wrap;
}

function stripFor(part, index) {
  const el = document.createElement('section');
  el.className = 'strip';
  el.dataset.mix = part.mix ? 'true' : 'false';

  const top = document.createElement('div');
  top.className = 'strip-top';
  const name = document.createElement('span');
  name.className = 'name';
  name.textContent = part.name;
  const toggles = document.createElement('div');
  toggles.className = 'toggles';
  for (const which of ['M', 'S']) {
    toggles.appendChild(toggleKey(
      which,
      (which === 'M' ? 'Mute ' : 'Solo ') + part.name,
      which === 'M' ? 'mute' : 'solo',
      (on) => {
        if (which === 'M') part.muted = on; else part.soloed = on;
        applyGains();
      },
    ));
  }
  top.append(name, toggles);

  const knobs = document.createElement('div');
  knobs.className = 'knobs';
  knobs.append(
    knob('Gain', 0, -60, 6, 0.5, (v) => (v <= -60 ? '−∞' : (v >= 0 ? '+' : '') + v.toFixed(1) + ' dB'),
      (v) => { part.gainDb = v; applyGains(); }),
    knob('Pan', 0, -1, 1, 0.05, (v) => {
      const at = Math.round(Math.abs(v) * 100);
      return at === 0 ? 'C' : (v < 0 ? 'L' : 'R') + at;
    }, (v) => { part.pan = v; if (part.panner) part.panner.pan.value = v; applyGains(); }),
  );

  // ⚠ SAY WHAT THE FILE IS BEFORE IT IS SAVED — § 6.
  // ⛔ Every key is one width, and a part's name is any length — so the key
  // draws the format and the size under the strip's own name, and still SAYS
  // the whole "Drums — WAV — 4.2 MB" (the name rides hidden in its text).
  const files = document.createElement('div');
  files.className = 'files';
  for (const format of ['wav', 'mp3']) {
    const mb = (part.bytes[format] / 1048576).toFixed(1);
    const b = key(format.toUpperCase() + ' — ' + mb + ' MB');
    const said = document.createElement('span');
    said.className = 'key-name';
    said.textContent = part.name + ' — ';
    b.insertBefore(said, b.querySelector('.key-label'));
    b.onclick = () => save(index, format, b);
    files.appendChild(b);
  }

  el.append(top, knobs, files);
  return el;
}

/**
 * ⛔⛔ WHICH STRIPS ARE HEARD — the mix OR its stems, never both (488.2, R7-8).
 * § 7: the mix is the stems at unity, so the two together are the song twice
 * over itself, and a stem's knob moves a copy the mix drowns. ▶ The mix is the
 * default object (§ 6): heard while the stems are as they came. Touch a stem —
 * mute, solo, gain or pan — and the stems are what play, balanced; the mix
 * muted is the stems at unity, the mix soloed the mix alone. ⛔ Among the
 * stems, solo wins over mute, as it does in the host.
 */
function heard(parts) {
  const mix = parts.find((p) => p.mix);
  const stems = parts.filter((p) => !p.mix);
  const touched = stems.some((p) => p.muted || p.soloed || p.gainDb !== 0 || p.pan !== 0);
  const onStems = mix === undefined || (!mix.soloed && (mix.muted || touched));
  const anySolo = stems.some((p) => p.soloed);
  return parts.map((p) => (p.mix ? !onStems : onStems && (anySolo ? p.soloed : !p.muted)));
}

function applyGains() {
  const audible = heard(parts);
  parts.forEach((p, at) => {
    const linear = p.gainDb <= -60 ? 0 : Math.pow(10, p.gainDb / 20);
    if (p.gain) p.gain.gain.value = audible[at] ? linear : 0;
  });
}

async function ask(path) {
  const response = await fetch(path + (path.includes('?') ? '&' : '?') + 't=' + TOKEN);
  if (!response.ok) throw new Error('refused');
  return response;
}

/**
 * ⛔⛔ THE ART IS HELD ON THE PHONE BEFORE THE STEMS ARRIVE — § 0.
 * The sidecar answers every request with `no-store`, and a theme switch at a
 * friend's house would ask it for the other theme's renders when nothing is
 * there to answer. So both themes' renders are fetched now, while the sidecar
 * is here, and the hardware sheet is rewritten to point at copies in memory.
 */
async function holdArt() {
  const sheet = document.getElementById('hardware');
  let css = sheet.textContent;
  const paths = Array.from(new Set(css.match(/\/ui\/fader\/(?:dark|light)\/\w+\.webp/g) || []));
  const held = await Promise.all(paths.map(async (path) => {
    const response = await fetch(path);
    if (!response.ok) throw new Error('refused');
    return [path, URL.createObjectURL(await response.blob())];
  }));
  for (const [path, local] of held) css = css.split("'" + path + "'").join("'" + local + "'");
  sheet.textContent = css;
}

async function load() {
  try {
    say('Loading the mix…', 'busy');
    // ⛔ The art first: everything after the stems must work with the network
    // off. ⚠ A render that will not come is not a reason to refuse the mix —
    // the sheet still draws from the sidecar while it is here.
    try { await holdArt(); } catch (e) { /* drawn from the sidecar instead */ }
    const manifest = await (await ask('/manifest')).json();
    // ⚠ The secret worked, so the stream can be asked for — while the stems
    // are still arriving, if the producer wants to hear it now.
    document.getElementById('listen').disabled = false;
    for (let i = 0; i < manifest.parts.length; i++) {
      const part = manifest.parts[i];
      say('Loading ' + part.name + ' (' + (i + 1) + ' of ' + manifest.parts.length + ')…', 'busy');
      const bytes = await (await ask('/stem/' + i + '.wav')).arrayBuffer();
      part.buffer = await ctx.decodeAudioData(bytes);
      part.gainDb = 0; part.pan = 0; part.muted = false; part.soloed = false;
      parts.push(part);
      strips.appendChild(stripFor(part, i));
    }
    document.getElementById('play').disabled = false;
    // ⛔ § 0's rule, said out loud: the file survives leaving the building.
    say('Ready — this works with the network off.');
    watchDoor();
  } catch (e) {
    say('Could not load the mix. Check you are on the same Wi-Fi, then pair again.', 'error');
  }
}

const PLAY = '▶︎';   // ⚠ text presentation: never an emoji
const STOP = '■';
const playKey = document.getElementById('play');
const playLabel = playKey.querySelector('.icon-label');
/** The phone's own mixer, stopped. */
function stopMixer() {
  if (!playing) return;
  for (const p of parts) { try { p.source.stop(); } catch (e) {} }
  playing = false; playKey.setAttribute('aria-pressed', 'false'); playLabel.textContent = PLAY;
}
playKey.onclick = async () => {
  if (playing) { stopMixer(); return; }
  // ⚠ One sound at a time: the stream at the desk stops for the mixer.
  stopDesk();
  await ctx.resume();
  startedAt = ctx.currentTime + 0.05;
  for (const p of parts) {
    p.source = ctx.createBufferSource(); p.source.buffer = p.buffer;
    p.gain = ctx.createGain(); p.panner = ctx.createStereoPanner();
    p.source.connect(p.gain).connect(p.panner).connect(ctx.destination);
    p.panner.pan.value = p.pan;
    p.source.start(startedAt);   // ⛔ All at one time, so the parts stay in sync.
  }
  applyGains();
  playing = true; playKey.setAttribute('aria-pressed', 'true'); playLabel.textContent = STOP;
};

// ⛔⛔ LISTEN AT THE DESK — TASK-437. The mix from `/stream` (Ogg Opus, behind
// the secret like every stem), played in the page's <audio>. ⚠ Held in memory
// and played from there, never pointed at the address: the sidecar answers one
// request at a time and no byte ranges, which some phones' players insist on.
// ⛔ Nothing is saved — the downloads above are the product (§ 0).
const desk = document.getElementById('desk');
const deskKey = document.getElementById('listen');
let deskHeld = null;
/** The stream, stopped. */
function stopDesk() {
  desk.pause();
  deskKey.setAttribute('aria-pressed', 'false');
}
desk.onended = stopDesk;
deskKey.onclick = async () => {
  if (deskKey.getAttribute('aria-pressed') === 'true') { stopDesk(); say('Stopped listening.'); return; }
  // ⚠ One sound at a time: the phone's own mixer stops for the stream.
  stopMixer();
  try {
    if (deskHeld === null) {
      say('Fetching the stream…', 'busy');
      deskHeld = URL.createObjectURL(await (await ask('/stream')).blob());
      desk.src = deskHeld;
    }
    await desk.play();
    deskKey.setAttribute('aria-pressed', 'true');
    say('Listening at the desk. Nothing is saved.');
  } catch (e) {
    stopDesk();
    // ⚠ A phone may refuse to play once the fetch has taken its time (the tap's
    // permission to start sound lapses on some). The stream is held by then, so
    // a second tap plays it at once.
    if (deskHeld !== null && e && e.name === 'NotAllowedError') {
      say('The stream is here. Tap Listen at the desk again to hear it.');
    } else {
      say('Could not play the stream. Check you are on the same Wi-Fi as the desk.', 'error');
    }
  }
};

// ⛔⛔ GENERATE — TASK-617 (TASK-437N). The desk's MIDI Master makes a new
// take, as a click on its own Generate does, and it lands in its own history
// there. ⚠ The key exists only while `/door` says the plugin has the door:
// asked once the mix has loaded and every few seconds after, and hidden again
// the moment the answer is no (or the desk is gone).
const generateRow = document.getElementById('generate-row');
const generateKey = key('Generate');
generateKey.id = 'generate';
generateRow.appendChild(generateKey);
async function door() {
  try {
    generateRow.hidden = (await (await ask('/door')).json()).generate !== true;
  } catch (e) {
    generateRow.hidden = true;
  }
}
generateKey.onclick = async () => {
  try {
    await ask('/generate');
    say('Asked MIDI Master for a new take. It is in its window at the desk.');
  } catch (e) {
    say('MIDI Master is not there to ask.', 'error');
    door();
  }
};
function watchDoor() {
  door();
  setInterval(() => { if (!document.hidden) door(); }, 4000);
}

/**
 * ⛔ What strip `index`'s download renders (Gemini's review, B-12): a stem, itself; the Mix, what
 * the Mix strip plays — the mix as it came, or, once the stems are what play (heard), the audible
 * stems, each through its own knob. So a download is what the phone was playing.
 */
function rendered(index) {
  const part = parts[index];
  if (!part.mix) return [part];
  const audible = heard(parts);
  if (audible[index]) return [part];
  return parts.filter((p, at) => !p.mix && audible[at]);
}

/**
 * ⛔⛔ THE DOWNLOAD, RENDERED LOCALLY — § 7 and prompt 9.
 * "The balanced mix rendered locally via OfflineAudioContext" — the desktop is
 * not asked to re-render, and this works with the network off.
 */
async function save(index, format, button) {
  const label = button.querySelector('.key-label');
  const was = label.textContent;
  label.textContent = 'Rendering…'; button.disabled = true;
  try {
    let blob;
    if (format === 'mp3') {
      // ⚠ The phone cannot encode MP3; that is the sidecar's job, and it is why
      // the encoder is there. Fetched, not rendered.
      blob = await (await ask('/stem/' + index + '.mp3')).blob();
    } else {
      // ⛔ B-12: every part the strip plays, summed, each through its own knob.
      const part = parts[index];
      const chosen = rendered(index);
      const length = Math.max(part.buffer.length, ...chosen.map((p) => p.buffer.length));
      const off = new OfflineAudioContext(2, length, part.buffer.sampleRate);
      for (const each of chosen) {
        const src = off.createBufferSource(); src.buffer = each.buffer;
        const gain = off.createGain(); const pan = off.createStereoPanner();
        gain.gain.value = each.gainDb <= -60 ? 0 : Math.pow(10, each.gainDb / 20);
        pan.pan.value = each.pan;
        src.connect(gain).connect(pan).connect(off.destination);
        src.start();
      }
      blob = wav(await off.startRendering());
    }
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    // ⚠ Named so it is identifiable a week later on a phone — § 9.
    a.href = url; a.download = parts[index].name + '.' + format;
    a.click(); URL.revokeObjectURL(url);
    say('Saved ' + a.download);
  } catch (e) {
    say('Could not save that one.', 'error');
  }
  label.textContent = was; button.disabled = false;
}

/** An AudioBuffer to a 16-bit WAV blob, on the phone. */
function wav(buffer) {
  const n = buffer.length, ch = buffer.numberOfChannels;
  const out = new DataView(new ArrayBuffer(44 + n * ch * 2));
  const put = (at, text) => { for (let i = 0; i < text.length; i++) out.setUint8(at + i, text.charCodeAt(i)); };
  put(0, 'RIFF'); out.setUint32(4, 36 + n * ch * 2, true); put(8, 'WAVEfmt ');
  out.setUint32(16, 16, true); out.setUint16(20, 1, true); out.setUint16(22, ch, true);
  out.setUint32(24, buffer.sampleRate, true); out.setUint32(28, buffer.sampleRate * ch * 2, true);
  out.setUint16(32, ch * 2, true); out.setUint16(34, 16, true);
  put(36, 'data'); out.setUint32(40, n * ch * 2, true);
  let at = 44;
  const lanes = []; for (let c = 0; c < ch; c++) lanes.push(buffer.getChannelData(c));
  for (let i = 0; i < n; i++) for (let c = 0; c < ch; c++) {
    // ⚠ Clamped before the cast, for the reason `encode.rs` records: a value
    // past full scale wraps to a click at the loudest moment of the mix.
    const s = Math.max(-1, Math.min(1, lanes[c][i]));
    out.setInt16(at, s * 32767, true); at += 2;
  }
  return new Blob([out], { type: 'audio/wav' });
}

load();
</script>
</body>
</html>
"##;

#[cfg(test)]
mod tests {
    use super::*;

    /// The kit's sheet, exactly as the sidecar serves it.
    fn kit() -> &'static str {
        let asset = crate::assets::find("/ui-kit/theme.css").expect("the kit is not served");
        std::str::from_utf8(asset.bytes).expect("the kit is not UTF-8")
    }

    /// Every `<style>` block in the page — the CSS, and only the CSS.
    fn style_blocks(page: &str) -> Vec<&str> {
        page.split("<style")
            .skip(1)
            .filter_map(|rest| rest.split_once("</style>").map(|(css, _)| css))
            .collect()
    }

    /// Every custom property read through `var(--…)` in `text`.
    fn tokens_read(text: &str) -> Vec<String> {
        let mut out: Vec<String> = text
            .split("var(--")
            .skip(1)
            .map(|rest| {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                    .collect();
                format!("--{name}")
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// The custom properties a CSS block declares.
    fn declared(css: &str, token: &str) -> bool {
        css.contains(&format!("{token}:"))
    }

    /// A number from the playbook's `hardware.json`, read from inside `section`.
    fn anchor(json: &str, section: &str, key: &str) -> f64 {
        let at = json
            .find(&format!("\"{section}\": {{"))
            .unwrap_or_else(|| panic!("hardware.json has no {section}"));
        let rest = &json[at..];
        let field = format!("\"{key}\": ");
        let start = rest
            .find(&field)
            .unwrap_or_else(|| panic!("{section} has no {key}"))
            + field.len();
        let value: String = rest[start..]
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
            .collect();
        value
            .parse()
            .unwrap_or_else(|_| panic!("{section}.{key} is not a number"))
    }

    /// A list of names from `hardware.json` (`"frames": ["rest", …]`), as the
    /// page writes it in script: `['rest', …]`.
    fn names(json: &str, section: &str, key: &str) -> String {
        let at = json
            .find(&format!("\"{section}\": {{"))
            .unwrap_or_else(|| panic!("hardware.json has no {section}"));
        let rest = &json[at..];
        let field = format!("\"{key}\": [");
        let start = rest
            .find(&field)
            .unwrap_or_else(|| panic!("{section} has no {key} list"))
            + field.len();
        let end = start + rest[start..].find(']').expect("an unclosed list");
        let items: Vec<String> = rest[start..end]
            .split(',')
            .map(|item| format!("'{}'", item.trim().trim_matches('"')))
            .collect();
        format!("[{}]", items.join(", "))
    }

    #[test]
    fn the_page_is_one_screen_with_no_navigation() {
        // ⛔ § 6: *"one screen, no navigation. If it needs a menu, it is doing
        // too much."*
        let page = html();
        assert_eq!(page.matches("<main").count(), 1);
        assert!(!page.contains("<nav"));
        assert!(!page.contains("history.pushState"));
    }

    #[test]
    fn dark_and_light_are_both_complete_and_the_override_wins_both_ways() {
        // ⛔⛔ § 6: *"not a dark app with a light afterthought."* ⚠ The palette
        // is now the Freally UI kit's, so "complete in both" is asked of the
        // kit and of the few tokens this page adds beside it.
        let page = html();
        let kit = kit();
        assert!(page.contains(r#"<link rel="stylesheet" href="/ui-kit/theme.css">"#));
        assert!(page.contains(r#"content="dark light""#));

        // The kit: dark on `:root` and on the attribute, light on the attribute.
        let (dark, light) = kit
            .split_once(":root[data-theme='light'] {")
            .expect("the kit has no light theme");
        assert!(dark.contains(":root,\n:root[data-theme='dark'] {"));

        // ⛔ Every colour the page reads is the kit's, and is defined in BOTH
        // themes — a colour defined once is a colour that is wrong in one.
        let read = tokens_read(page);
        assert!(
            read.iter().any(|t| t == "--color-bg"),
            "the page reads no kit colour"
        );
        for token in read.iter().filter(|t| t.starts_with("--color-")) {
            assert!(
                declared(dark, token),
                "{token} is not in the kit's dark theme"
            );
            assert!(
                declared(light, token),
                "{token} is not in the kit's light theme"
            );
        }
        // And every other token it reads is declared — by the kit or by the page.
        let css = style_blocks(page).concat();
        for token in &read {
            assert!(
                declared(kit, token) || declared(&css, token),
                "{token} is read and declared nowhere"
            );
        }

        // ⛔ What the page adds per theme — the renders and the switch's
        // sampled colours — is declared in both, or one theme draws the other's.
        for sheet in style_blocks(page) {
            let Some((before, light)) = sheet.split_once(":root[data-theme='light'] {") else {
                continue;
            };
            let (_, dark) = before
                .rsplit_once(":root[data-theme='dark'] {")
                .expect("a light theme with no dark one beside it");
            let dark = dark.split('}').next().unwrap_or_default();
            let light = light.split('}').next().unwrap_or_default();
            for line in dark.lines().filter(|l| l.trim_start().starts_with("--")) {
                let token = line.trim_start().split(':').next().unwrap_or_default();
                assert!(declared(light, token), "{token} has no light value");
            }
        }
    }

    #[test]
    fn no_colour_scheme_media_query_remains_in_the_css() {
        // ⛔ The kit's rule: what the phone prefers changes nothing on its own;
        // the page resolves it and writes `data-theme`. A media query left in a
        // sheet would fight the page's own switch.
        let page = html();
        for css in style_blocks(page) {
            assert!(
                !css.contains("prefers-color-scheme"),
                "a <style> still switches on the phone's colour scheme"
            );
        }
        assert!(!page.contains("@media (prefers-color-scheme"));
        assert!(!kit().contains("prefers-color-scheme"));

        // ⚠ And the script does resolve it, follows it, and writes the attribute.
        assert!(page.contains("matchMedia('(prefers-color-scheme: light)')"));
        assert!(page.contains("phoneLight.addEventListener('change', applyTheme)"));
        assert!(page.contains("document.documentElement.setAttribute('data-theme', theme)"));
        // ⛔ Resolved in the head, so the first paint is already the right theme.
        let head = page.split("</head>").next().unwrap_or_default();
        assert!(head.contains("applyTheme();"));
    }

    #[test]
    fn the_theme_switch_is_a_real_switch() {
        // ⛔ A real `<button role="switch">` with `aria-checked`, as Wavelyne's
        // `Toggle.tsx` is — focus, keys and the announcement come free.
        let page = html();
        assert!(page.contains(
            r#"<button id="theme" type="button" class="switch" role="switch" aria-checked="false""#
        ));
        assert!(page.contains("control.setAttribute('aria-checked', String(theme === 'light'))"));
        assert!(page.contains("var(--hw-art-switch_track_on)"));
        assert!(page.contains("var(--hw-art-switch_track_off)"));
        assert!(page.contains("var(--hw-art-switch_knob)"));
        assert!(page.contains("var(--hw-art-switch_knob_shadow)"));
    }

    #[test]
    fn every_control_meets_the_touch_target() {
        // ⛔ § 6: *"touch targets at least 44px. A producer taps this holding a
        // phone, not a mouse."*
        let page = html();
        assert!(page.contains("--touch: 44px"));
        assert!(page.contains("min-height: var(--touch)"));
        assert!(page.contains("min-width: var(--touch)"));
        // ⚠ The key's height is the kit's, and the kit's is the touch target.
        assert!(kit().contains("--hard-key-h: 44px;"));
        assert!(page.contains("block-size: var(--hard-key-h)"));
    }

    #[test]
    fn every_command_key_is_one_width() {
        // ⛔⛔ The owner, 2026-10-06: *"all the same width for every single
        // button"*. One token, declared once, worn by the one key rule — and
        // every button on the page is one of the family's three controls.
        let page = html();
        assert_eq!(page.matches("--key-w:").count(), 1);
        assert!(page.contains("inline-size: var(--key-w); block-size: var(--hard-key-h);"));
        assert_eq!(
            page.matches("var(--key-w)").count(),
            1,
            "something else sizes by the key width"
        );
        let markup = page
            .split("<body>")
            .nth(1)
            .and_then(|body| body.split("<script>").next())
            .expect("the page has no body");
        assert_eq!(
            markup.matches("<button").count(),
            3,
            "a button outside the family's set"
        );
        assert!(markup.contains(r#"<button id="theme" type="button" class="switch""#));
        // ⛔ The transport stays a plain icon button (owner, 2026-10-06) — and
        // so does the stream at the desk (TASK-437), which is transport too.
        assert!(markup.contains(r#"<button id="play" type="button" class="icon-button""#));
        assert!(markup.contains(r#"<button id="listen" type="button" class="icon-button""#));
        assert_eq!(page.matches("document.createElement('button')").count(), 2);
        assert!(page.contains("b.className = 'key';"));
        assert!(page.contains("b.className = 'toggle-key';"));
        // ⚠ No key is ever relabelled by replacing its text — that would wipe
        // the rendered face along with it.
        assert!(!page.contains("button.textContent ="));
        assert!(!page.contains("b.textContent ="));
    }

    #[test]
    fn the_controls_keep_the_renders_anchors() {
        // ⛔ The page draws the playbook's renders, so it must address them
        // with the playbook's numbers. `hardware.json` is the one source; this
        // holds the page's copies of it.
        let json = include_str!("../../../public/ui/fader/dark/hardware.json");
        let page = html();

        let knob = format!(
            "const KNOB = {{ frames: {}, cols: {}, rows: {}, periodDeg: {}, stepDeg: {} }};",
            anchor(json, "knob", "frames"),
            anchor(json, "knob", "cols"),
            anchor(json, "knob", "rows"),
            anchor(json, "knob", "periodDeg"),
            anchor(json, "knob", "stepDeg"),
        );
        assert!(page.contains(&knob), "the knob's anchors moved: {knob}");
        let cells = anchor(json, "knob", "cols") * 100.0;
        assert!(page.contains(&format!("background-size: {cells}% {cells}%")));

        let frames = names(json, "button", "frames");
        assert!(
            page.contains(&format!("const KEY_FRAMES = {frames};")),
            "{frames}"
        );
        let rows = frames.matches(',').count() + 1;
        let (w, h) = (
            anchor(json, "button", "frameW"),
            anchor(json, "button", "frameH"),
        );
        let end = anchor(json, "slice", "inline");
        assert!(
            page.contains(&format!("* {end} / {h})")),
            "the key's end slice moved"
        );
        assert!(page.contains(&format!("* {w} / {h}) calc(var(--hard-key-h) * {rows})")));
        assert!(page.contains(&format!("calc(100% * {w} / {})", w - 2.0 * end)));

        let toggle = names(json, "toggle", "frames");
        assert!(
            page.contains(&format!("const TOGGLE_FRAMES = {toggle};")),
            "{toggle}"
        );
        let cols = anchor(json, "toggle", "cols") * 100.0;
        assert!(page.contains(&format!("background-size: {cols}% 100%")));
    }

    #[test]
    fn the_knobs_are_drawn_and_the_row_is_the_hit_box() {
        // ⛔ § 7: *"draw them, do not style an `<input type=range>`"*, and *"a
        // knob is a poor touch target on its own — give each strip a large
        // invisible drag area."*
        let page = html();
        assert!(!page.contains(r#"type="range""#));
        assert!(page.contains("<svg viewBox=\"0 0 32 32\""));
        assert!(page.contains("setPointerCapture"));
        assert!(page.contains("touch-action: none"));
        // ⚠ And the number, because *"the pointer angle alone is not a value"*.
        assert!(page.contains("knob-value"));
        // ⛔ The dial is the family's render: cap at its frame, pointer turned.
        assert!(page.contains("cap.style.backgroundPosition = framePosition(frame)"));
        assert!(page.contains("pointer.style.transform = 'rotate('"));
        assert!(page.contains("var(--hw-art-knob_atlas)"));
        assert!(page.contains("var(--hw-art-knob_pointer)"));
        assert!(page.contains("var(--hw-art-knob_shadow)"));
    }

    #[test]
    fn a_fader_move_is_never_a_network_event() {
        // ⛔⛔ § 7's decisive point: *"once the stems are on the phone, the mixer
        // and the export keep working off the network."* A `fetch` inside the
        // drag handler would undo the whole argument.
        let page = html();
        let drag = page
            .split("pointermove")
            .nth(1)
            .expect("there is no drag handler");
        let handler = &drag[..drag.len().min(600)];
        assert!(
            !handler.contains("fetch"),
            "a fader move reaches the network, so the mixer stops working at a \
             friend's house — which is the one thing § 0 exists to prevent"
        );
    }

    #[test]
    fn the_art_is_held_on_the_phone_before_the_stems_arrive() {
        // ⛔⛔ § 0, for the pictures: every response is `no-store`, so a theme
        // switch at a friend's house would ask a sidecar that is not there for
        // the other theme's renders. Both themes are fetched and held as local
        // copies — and that happens BEFORE the manifest is asked for.
        let page = html();
        let script = page
            .split("async function load()")
            .nth(1)
            .expect("no load()");
        let art = script
            .find("await holdArt()")
            .expect("the art is never held");
        let manifest = script.find("ask('/manifest')").expect("no manifest");
        assert!(
            art < manifest,
            "the stems are asked for before the art is held"
        );
        assert!(page.contains("URL.createObjectURL(await response.blob())"));
        assert!(page.contains("sheet.textContent = css;"));
        assert!(page.contains(r#"<style id="hardware">"#));
    }

    #[test]
    fn the_download_is_rendered_on_the_phone() {
        // ⛔ Prompt 9: *"the balanced mix rendered locally via
        // OfflineAudioContext"*. The desktop is not asked to re-render.
        let page = html();
        assert!(page.contains("OfflineAudioContext"));
        assert!(page.contains("startRendering"));
    }

    #[test]
    fn a_file_says_what_it_is_before_it_is_saved() {
        // ⚠ § 6: *"'Drums — WAV — 4.2 MB' is the difference between a considered
        // download and a phone full of `export-3.wav`."*
        let page = html();
        assert!(page.contains("1048576"), "no size is computed");
        assert!(page.contains("format.toUpperCase()"));
        // ⚠ The name is still said: it rides in the key's text.
        assert!(page.contains("said.textContent = part.name + ' — ';"));
        // ⚠ § 9: named so it is identifiable a week later.
        assert!(page.contains("a.download = parts[index].name"));
    }

    #[test]
    fn a_stall_shows_as_a_stall_and_a_failure_says_so() {
        // ⛔ § 6: *"it must survive a bad network — a stall shows as a stall,
        // never as silence that looks like a bug in the plugin."*
        let page = html();
        assert!(page.contains("data-busy"));
        assert!(page.contains("data-error"));
        assert!(page.contains("Could not load the mix"));
        assert!(page.contains(r#"aria-live="polite""#));
    }

    #[test]
    fn every_request_carries_the_secret() {
        // ⛔ § 5. The page is the only route served without one, and everything
        // it then asks for presents it.
        let page = html();
        assert!(page.contains("const TOKEN = new URLSearchParams(location.search).get('t')"));
        assert!(page.contains("'t=' + TOKEN"));
    }

    #[test]
    fn the_parts_start_at_one_time_so_they_stay_in_sync() {
        // ⚠ Prompt 7: *"all five arrive and play in sync."* Starting each source
        // when its own loop reaches it drifts them by milliseconds, which on a
        // drum stem is audible.
        let page = html();
        assert!(page.contains("startedAt = ctx.currentTime"));
        assert!(page.contains("p.source.start(startedAt)"));
    }

    #[test]
    fn the_desk_stream_is_heard_and_never_saved() {
        // ⛔⛔ TASK-437: **the live stream at the desk** — the one payoff § 0
        // says needs it (the reference check), and only that: the mix from
        // `/stream`, behind the secret, played in an `<audio>`. ⚠ Nothing in
        // its handler makes a file: the downloads stay the product.
        let page = html();
        assert!(page.contains(r#"<audio id="desk""#), "there is no player");
        let listen = page
            .split("const deskKey")
            .nth(1)
            .expect("⛔ there is no Listen at the desk control");
        let handler = &listen[..listen.find("\n};").expect("an unclosed handler")];
        assert!(handler.contains("ask('/stream')"), "{handler}");
        for saving in ["a.download", "save(", "OfflineAudioContext"] {
            assert!(
                !handler.contains(saving),
                "⛔ listening at the desk saves something ({saving})"
            );
        }
        assert!(page.contains("Listen at the desk"));
        // ⚠ One sound at a time: listening stops the phone's own mixer, and
        // the mixer stops the stream.
        assert!(handler.contains("stopMixer()"), "{handler}");
        let play = page
            .split("playKey.onclick")
            .nth(1)
            .expect("no play handler");
        assert!(play[..play.find("\n};").unwrap_or(play.len())].contains("stopDesk()"));
    }

    #[test]
    fn the_page_says_nothing_of_generating_until_the_door_answers() {
        // ⛔⛔ TASK-617 (TASK-437N, TASK-600's answer): the phone shows
        // *Generate* only when the desk's MIDI Master answers that it has the
        // command door; until then the page says nothing of it. ⚠ A control
        // that promised it would be a button that does nothing.
        let page = html();
        // ⚠ Hidden in the markup, so the first paint says nothing.
        assert!(
            page.contains("<div id=\"generate-row\" hidden></div>"),
            "⛔ the Generate row is not hidden until asked"
        );
        // ⚠ What `door()` does with each answer is run, not read: `src/phone/mixsirpage.test.ts`.
        // ⚠ Asked only once the mix has loaded with the secret.
        let load = page
            .split("async function load()")
            .nth(1)
            .expect("no load()");
        let ready = load.find("say('Ready").expect("no ready line");
        let watch = load
            .find("watchDoor();")
            .expect("⛔ the door is never asked");
        assert!(watch > ready, "the door is asked before the mix has loaded");
        // ⛔ And the one key there is lives in the hidden row.
        assert_eq!(page.matches("key('Generate')").count(), 1);
        assert!(page.contains("generateRow.appendChild(generateKey);"));
    }

    #[test]
    fn solo_wins_over_mute_as_it_does_in_the_host() {
        // ⚠ Among the stems: the mix is their alternative, never a strip under
        // them (488.2, R7-8 — `src/phone/mixsirpage.test.ts` runs this script).
        let page = html();
        assert!(page.contains("const anySolo = stems.some"));
        assert!(page.contains("anySolo ? p.soloed : !p.muted"));
        assert!(page.contains("const audible = heard(parts);"));
    }
}
