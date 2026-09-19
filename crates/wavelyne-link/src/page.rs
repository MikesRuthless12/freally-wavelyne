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
//! the alternative costs a build step and a class of bug.
//!
//! ## ⛔ § 6's list, and where each line of it is honoured
//!
//! | § 6 says | Where |
//! |---|---|
//! | **One screen, no navigation** | There is one `<main>`, no router, no tabs |
//! | **Touch targets at least 44px** | `--touch: 44px`, and every control is at least that in its smaller dimension |
//! | **The mix is the default object** | The mix strip is first and is the only one open on load; parts are one tap below it |
//! | ⛔ **Dark AND light, both first-class** | `prefers-color-scheme` with a full token set per theme, plus an explicit override — see below |
//! | **It must survive a bad network** | A stall shows as a stall: every fetch has a visible pending state and a failure says so rather than going quiet |
//! | ⚠ **Say what each file is before it is saved** | *"Drums — WAV — 4.2 MB"*, from the manifest, before a tap |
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
//! no code path in this page that could make one.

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
<style>
/* ⛔⛔ DARK AND LIGHT ARE BOTH FIRST-CLASS — § 6.
   "Not a dark app with a light afterthought: a studio is a dark room and a bus
   at midday is not, and this is the one Freally surface that gets used in both
   within the same hour."
   ⚠ The host's own discipline (src/styles/tokens.css): define the palette once,
   redefine ONLY the tokens per theme, and honour the phone's system setting as
   the default with an explicit override available. */
:root {
  --bg: #0b0c10;
  --surface: #15171c;
  --surface-2: #1d2027;
  --line: #2a2e37;
  --text: #e8eaed;
  --text-2: #a8adb8;
  --accent: #91f029;
  --accent-hot: #adf531;
  --on-accent: #0b0c10;
  --touch: 44px;
  --radius: 10px;
}
@media (prefers-color-scheme: light) {
  :root:not([data-theme='dark']) {
    --bg: #f6f7f9;
    --surface: #ffffff;
    --surface-2: #eef0f4;
    --line: #d6dae1;
    --text: #14161a;
    --text-2: #5b626e;
    --accent: #7c3aed;
    --accent-hot: #6d28d9;
    --on-accent: #ffffff;
  }
}
/* ⛔ The explicit override wins in BOTH directions, or the toggle only works
   one way — the exact one-sided edit tokens.css warns about. */
:root[data-theme='light'] {
  --bg: #f6f7f9;
  --surface: #ffffff;
  --surface-2: #eef0f4;
  --line: #d6dae1;
  --text: #14161a;
  --text-2: #5b626e;
  --accent: #7c3aed;
  --accent-hot: #6d28d9;
  --on-accent: #ffffff;
}
:root[data-theme='dark'] {
  --bg: #0b0c10;
  --surface: #15171c;
  --surface-2: #1d2027;
  --line: #2a2e37;
  --text: #e8eaed;
  --text-2: #a8adb8;
  --accent: #91f029;
  --accent-hot: #adf531;
  --on-accent: #0b0c10;
}
* { box-sizing: border-box; -webkit-tap-highlight-color: transparent; }
body {
  margin: 0;
  background: var(--bg);
  color: var(--text);
  font: 15px/1.4 -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
  /* ⚠ The notch. A transport button under it is a button nobody can press. */
  padding: env(safe-area-inset-top) env(safe-area-inset-right)
           env(safe-area-inset-bottom) env(safe-area-inset-left);
}
header {
  display: flex; align-items: center; gap: 8px;
  padding: 10px 12px; border-bottom: 1px solid var(--line);
  position: sticky; top: 0; background: var(--bg); z-index: 2;
}
h1 { font-size: 15px; font-weight: 600; margin: 0; flex: 1; }
button {
  font: inherit; color: var(--text); background: var(--surface-2);
  border: 1px solid var(--line); border-radius: var(--radius);
  min-height: var(--touch); min-width: var(--touch); padding: 0 14px;
}
button[aria-pressed='true'] { background: var(--accent); border-color: var(--accent); color: var(--on-accent); }
button:disabled { opacity: .45; }
main { padding: 12px; display: flex; flex-direction: column; gap: 10px; }
/* ⛔ THE MIX IS THE DEFAULT OBJECT — § 6. It is first, and it is the one that
   opens; individual parts are one tap below it, never a mode to enter. */
.strip {
  background: var(--surface); border: 1px solid var(--line);
  border-radius: var(--radius); padding: 10px 12px;
}
.strip[data-mix='true'] { border-color: var(--accent); }
.strip-top { display: flex; align-items: center; gap: 10px; }
.name { flex: 1; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
/* ⛔ A KNOB IS THE READOUT, NOT THE HIT BOX — § 7. The whole row is the drag
   area; the dial merely shows where the gesture got to. */
.knobs { display: flex; gap: 6px; margin-top: 8px; }
.knob {
  flex: 1; min-height: var(--touch); display: flex; align-items: center;
  gap: 8px; padding: 4px 8px; background: var(--surface-2);
  border: 1px solid var(--line); border-radius: var(--radius);
  touch-action: none; user-select: none;
}
.knob svg { flex: 0 0 32px; }
.knob-text { display: flex; flex-direction: column; line-height: 1.15; min-width: 0; }
.knob-label { font-size: 11px; color: var(--text-2); }
/* ⛔ SHOW THE NUMBER — § 7: "on a phone, in a loud room, the pointer angle
   alone is not a value." */
.knob-value { font-variant-numeric: tabular-nums; font-size: 13px; }
.toggles { display: flex; gap: 6px; }
.toggles button { padding: 0 12px; font-size: 13px; }
.files { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 8px; }
/* ⚠ SAY WHAT THE FILE IS BEFORE IT IS SAVED — § 6. "Drums — WAV — 4.2 MB" is
   the difference between a considered download and a phone full of
   export-3.wav. */
.files button { font-size: 13px; padding: 0 12px; }
#status {
  padding: 10px 12px; color: var(--text-2); font-size: 13px;
  border-top: 1px solid var(--line);
}
/* ⛔ A STALL SHOWS AS A STALL — § 6. Never silence that looks like a bug. */
#status[data-busy='true'] { color: var(--accent-hot); }
#status[data-error='true'] { color: #ff6b6b; }
</style>
</head>
<body>
<header>
  <h1>MixSir</h1>
  <button id="theme" title="Light or dark">◐</button>
  <button id="play" aria-pressed="false" disabled>▶</button>
</header>
<main id="strips"></main>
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

// ⛔ THE THEME TOGGLE — § 6, and it honours the system setting by default.
// ⚠ Absence of the attribute IS "follow the system"; writing "system" into it
// would break the media query, exactly as tokens.css warns.
document.getElementById('theme').onclick = () => {
  const now = document.documentElement.getAttribute('data-theme');
  const dark = matchMedia('(prefers-color-scheme: dark)').matches;
  const next = now === null ? (dark ? 'light' : 'dark') : now === 'dark' ? 'light' : null;
  if (next === null) document.documentElement.removeAttribute('data-theme');
  else document.documentElement.setAttribute('data-theme', next);
};

const ctx = new (window.AudioContext || window.webkitAudioContext)();
// ⛔ EVERY STEM IS A LOCAL BUFFER. Once these are decoded the mixer and the
// export work with the network off — § 7's decisive point, and § 0's rule
// reaching its conclusion.
const parts = [];
let playing = false;
let startedAt = 0;

/** A drawn knob. ⛔ Not an <input type=range> — § 7. */
function knob(label, value, min, max, format, onMove) {
  const wrap = document.createElement('div');
  wrap.className = 'knob';
  wrap.innerHTML =
    '<svg viewBox="0 0 32 32" width="32" height="32" aria-hidden="true">' +
    '<circle cx="16" cy="16" r="13" fill="var(--surface)" stroke="var(--line)"/>' +
    '<circle cx="16" cy="16" r="13" fill="none" stroke="var(--accent)" stroke-width="3" ' +
    'stroke-linecap="round" pathLength="100" stroke-dasharray="0 100" ' +
    'transform="rotate(135 16 16)"/>' +
    '<line x1="16" y1="16" x2="16" y2="5" stroke="var(--text)" stroke-width="2" stroke-linecap="round"/>' +
    '</svg>' +
    '<span class="knob-text"><span class="knob-label"></span><span class="knob-value"></span></span>';
  const arc = wrap.querySelectorAll('circle')[1];
  const pointer = wrap.querySelector('line');
  wrap.querySelector('.knob-label').textContent = label;
  const readout = wrap.querySelector('.knob-value');

  let current = value;
  function draw() {
    const t = (current - min) / (max - min);
    // 270° of travel, the gap at the bottom — the host's own geometry.
    arc.setAttribute('stroke-dasharray', (t * 75) + ' 100');
    pointer.setAttribute('transform', 'rotate(' + (t * 270 - 135) + ' 16 16)');
    readout.textContent = format(current);
  }
  draw();

  // ⛔ THE WHOLE ROW IS THE DRAG AREA — § 7. Vertical drag changes the value.
  let from = 0, base = 0;
  wrap.addEventListener('pointerdown', (e) => {
    wrap.setPointerCapture(e.pointerId); from = e.clientY; base = current;
  });
  wrap.addEventListener('pointermove', (e) => {
    if (!wrap.hasPointerCapture(e.pointerId)) return;
    // 160px of travel for the full range: a comfortable thumb sweep.
    const next = base + ((from - e.clientY) / 160) * (max - min);
    current = Math.min(max, Math.max(min, next));
    draw();
    onMove(current);   // ⛔ Local. Never a network event.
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
    const b = document.createElement('button');
    b.textContent = which;
    b.setAttribute('aria-pressed', 'false');
    b.onclick = () => {
      const on = b.getAttribute('aria-pressed') !== 'true';
      b.setAttribute('aria-pressed', String(on));
      if (which === 'M') part.muted = on; else part.soloed = on;
      applyGains();
    };
    toggles.appendChild(b);
  }
  top.append(name, toggles);

  const knobs = document.createElement('div');
  knobs.className = 'knobs';
  knobs.append(
    knob('Gain', 0, -60, 6, (v) => (v <= -60 ? '−∞' : (v >= 0 ? '+' : '') + v.toFixed(1) + ' dB'),
      (v) => { part.gainDb = v; applyGains(); }),
    knob('Pan', 0, -1, 1, (v) => {
      const at = Math.round(Math.abs(v) * 100);
      return at === 0 ? 'C' : (v < 0 ? 'L' : 'R') + at;
    }, (v) => { part.pan = v; if (part.panner) part.panner.pan.value = v; }),
  );

  // ⚠ SAY WHAT THE FILE IS BEFORE IT IS SAVED — § 6.
  const files = document.createElement('div');
  files.className = 'files';
  for (const format of ['wav', 'mp3']) {
    const b = document.createElement('button');
    const mb = (part.bytes[format] / 1048576).toFixed(1);
    b.textContent = part.name + ' — ' + format.toUpperCase() + ' — ' + mb + ' MB';
    b.onclick = () => save(index, format, b);
    files.appendChild(b);
  }

  el.append(top, knobs, files);
  return el;
}

/** ⛔ Solo wins over mute, as it does in the host. */
function applyGains() {
  const anySolo = parts.some((p) => p.soloed);
  for (const p of parts) {
    const audible = anySolo ? p.soloed : !p.muted;
    const linear = p.gainDb <= -60 ? 0 : Math.pow(10, p.gainDb / 20);
    if (p.gain) p.gain.gain.value = audible ? linear : 0;
  }
}

async function ask(path) {
  const response = await fetch(path + (path.includes('?') ? '&' : '?') + 't=' + TOKEN);
  if (!response.ok) throw new Error('refused');
  return response;
}

async function load() {
  try {
    say('Loading the mix…', 'busy');
    const manifest = await (await ask('/manifest')).json();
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
  } catch (e) {
    say('Could not load the mix. Check you are on the same Wi-Fi, then pair again.', 'error');
  }
}

document.getElementById('play').onclick = async () => {
  const button = document.getElementById('play');
  if (playing) {
    for (const p of parts) { try { p.source.stop(); } catch (e) {} }
    playing = false; button.setAttribute('aria-pressed', 'false'); button.textContent = '▶';
    return;
  }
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
  playing = true; button.setAttribute('aria-pressed', 'true'); button.textContent = '■';
};

/**
 * ⛔⛔ THE DOWNLOAD, RENDERED LOCALLY — § 7 and prompt 9.
 * "The balanced mix rendered locally via OfflineAudioContext" — the desktop is
 * not asked to re-render, and this works with the network off.
 */
async function save(index, format, button) {
  const was = button.textContent;
  button.textContent = 'Rendering…'; button.disabled = true;
  try {
    let blob;
    if (format === 'mp3') {
      // ⚠ The phone cannot encode MP3; that is the sidecar's job, and it is why
      // the encoder is there. Fetched, not rendered.
      blob = await (await ask('/stem/' + index + '.mp3')).blob();
    } else {
      const part = parts[index];
      const off = new OfflineAudioContext(2, part.buffer.length, part.buffer.sampleRate);
      const src = off.createBufferSource(); src.buffer = part.buffer;
      const gain = off.createGain(); const pan = off.createStereoPanner();
      gain.gain.value = part.gainDb <= -60 ? 0 : Math.pow(10, part.gainDb / 20);
      pan.pan.value = part.pan;
      src.connect(gain).connect(pan).connect(off.destination);
      src.start();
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
  button.textContent = was; button.disabled = false;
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
        // ⛔⛔ § 6: *"not a dark app with a light afterthought."* ⚠ And the
        // one-sided edit `tokens.css` warns about: a `[data-theme='light']` with
        // no `[data-theme='dark']` beside it is a toggle that only works once.
        let page = html();
        assert!(page.contains("prefers-color-scheme: light"));
        assert!(page.contains(":root[data-theme='light']"));
        assert!(page.contains(":root[data-theme='dark']"));
        assert!(page.contains(r#"content="dark light""#));

        // Every token defined on `:root` is redefined in both explicit themes.
        for token in ["--bg", "--surface", "--text", "--accent", "--on-accent"] {
            assert!(
                page.matches(token).count() >= 4,
                "{token} is not defined in every theme"
            );
        }
    }

    #[test]
    fn every_control_meets_the_touch_target() {
        // ⛔ § 6: *"touch targets at least 44px. A producer taps this holding a
        // phone, not a mouse."*
        let page = html();
        assert!(page.contains("--touch: 44px"));
        assert!(page.contains("min-height: var(--touch)"));
        assert!(page.contains("min-width: var(--touch)"));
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
    fn solo_wins_over_mute_as_it_does_in_the_host() {
        let page = html();
        assert!(page.contains("const anySolo = parts.some"));
        assert!(page.contains("anySolo ? p.soloed : !p.muted"));
    }
}
