# The docs site — plan

**Tasks:** TASK-130 – TASK-133, TASK-154 · **Rung:** `v1.0.0b` (site) / `v1.0.0` (downloads)
⛔ Private (`.gitignore`). The *site itself* is public; this plan is not.

---

## The rule that shapes everything

⛔ **No downloads and no installers appear anywhere on this site until
`v1.0.0`.** The download page is built at `v1.0.0b` and hidden behind a flag;
TASK-154 flips it. Until then the site's honest answer to "where do I get it" is
**"you build it, and here is exactly how"**.

---

## Shape — the same as the other Freally sites

Freally MIDI Master's and Freally Teleprompt's sites share a structure and Wavelyne
uses it, so the family reads as a family.

```
docs/
  index.html            Home — hero, formats, feature grid, the ladder
  documentation.html    The manual, with annotated screenshots (§ F-33)
  download.html         Hidden until v1.0.0
  changelog.html        Generated from CHANGELOG.md
  styles.css            The same token values as the app
  search.js
  search-index.js       Built from the pages
  img/                  Annotated screenshots + manifest.json
  i18n/                 18 locales
  favicon.ico  favicon-32/48/96/192.png  apple-touch-icon.png  ronin-icon.png
```

**Nav:** Home · Documentation · Changelog · GitHub *(+ Download from v1.0.0)*.

## Home page

1. **Hero** — the Ronin icon, the name, the tagline *"A DAW where four producers
   work in the same session at once."*, and the sub-line *"Free, offline-first,
   and 100% AI-free. Windows · macOS · Linux."*
2. **Platform chips** — Windows · macOS · Linux · VST3 · CLAP.
3. **Feature grid** — eight cards, same styling as Freally MIDI Master's: the
   room · the arrangement view · the piano roll · plugin hosting · the
   generators · the Cut · Kumite and the Split Sheet · free with no AI.
4. **The road to 1.0** — ⛔ **one line per rung, matching the private roadmap's
   ladder exactly.** If one moves, both move.
5. **The honest section** — four peers and why; ~10 % of connections will fail
   and what to do; no downloads before 1.0; what a room code contains. ⚠ Putting
   the limits on the *front page* is the brand.
6. **Build from source** — a first-class path, not a fallback.

## Documentation

One page, deep-linkable, client-side search. Sections: getting started ·
the window and its panels · the arrangement · the piano roll and the keyboard ·
the drum grid · automation · recording and comping · the mixer · plugins ·
the stock devices · the generators · the File Explorer · the room ·
Kumite and the Split Sheet · the Lyric Lane · export · settings · shortcuts ·
privacy and the network · building from source · troubleshooting.

⛔ **Every procedure is illustrated by an annotated screenshot from § F-33** —
red box, numbered where there is more than one step, alt text that describes the
whole frame.

## Localisation

18 locales, English first in the switcher and the other 17 alphabetically,
always. The switcher persists. RTL is real.

## Constraints

- ⛔ **No CDN, no analytics, no tracker, no embedded font, no third-party
  script.** The site is as offline-honest as the app.
- Static HTML and CSS, published from `main` by GitHub Pages.
- Contrast-checked to WCAG 2.1 AA, in both themes, from the same token values.
- ⛔ **Never generate a public page by copying a private document.** That is how
  a roadmap ends up on a website.
