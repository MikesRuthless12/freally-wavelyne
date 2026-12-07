# Page override: the editor (TASK-437D–437G)

Wins over `MASTER.md` where it speaks. Reference: `private/design/direction-c-hardware-modern.html`, the *Editor* panel.

**The editor has no main key.** Everything is icons, and the roll gets the room.

## The toolbar: one row

The toolbar sits on the chassis (dark graphite, or brushed in light), with a 1 px `--ctl-line` and a lit edge under it. Its groups are split by vertical rules. In order:

1. **the clip display**: a strip with the clip's name and length;
2. **the tools**: Select · Draw · Erase, a segmented switch of caps (TASK-437E: these pick only what a plain left-drag on empty grid does);
3. **Snap**: a dropdown (its label in the tooltip);
4. **the note actions**: icon caps for Quantize, Humanize, Legato, Reverse, To the scale, Invert, Flam and Glue;
5. **the shaping menus**: icon caps that open a menu, for Stretch, Arpeggiate, Strum, Chop and Chord;
6. **the switches**: icon toggles with an LED pip, for Repeat, Lock to key, Fold to scale, Velocity, Chance and Velocity range (disabled while Velocity is off);
7. **the view**: Ghost notes as an icon menu with an LED, and the root/scale dropdown.

*Add a lane* lives in the lanes' header, not the top row. At narrower widths the row may wrap to a second row, but never more.

## The roll

- **Height:** the roll takes the height the toolbar frees. Rows are taller by default (the zoom is kept).
- **Keyboard:** a 64 px keyboard column at the start.
- **The lanes below:** a splitter, 10 px tall with a 44 px grip, sits above the lanes (Velocity, CC and automation). The grip lights green on hover or while dragged, and arrow keys move it. Its position is remembered per machine.

## The grid shows the snap (TASK-437F)

| Token | Dark | Light |
|---|---|---|
| `--roll-bg` | `#0e120e` | `#f5f7f2` |
| `--roll-row-black` | `#0a0d0a` | `#e7ece3` |
| `--roll-row-scale` / `--roll-row-root` | `rgba(121,217,32,.045)` / `.10` | `rgba(45,106,6,.055)` / `.12` |
| `--roll-bar-shade` (alternate bars) | `rgba(255,255,255,.028)` | `rgba(17,22,17,.03)` |
| `--grid-bar` | `rgba(232,234,240,.46)` | `rgba(17,22,17,.52)` |
| `--grid-half` | `.30` | `.34` |
| `--grid-beat` | `.19` | `.22` |
| `--grid-step` (the snap) | `.085` | `.10` |
| `--grid-row` / `--grid-oct` | `.045` / `.16` | `.05` / `.17` |
| `--note-fill` / `--note-edge` / `--note-sel` | `#79d920` / `#2c5508` / `#f4f6fa` | `#79d920` / `#2d6a06` / `#111611` |

- **Line strength:** bars strongest, then half-bars, then beats, then the snap's steps.
- **When steps show:** the snap's steps are drawn at every zoom where they are 6 px apart or more.
- **Shading:** alternate bars are shaded (beats, when zoomed in).
- **Special snaps:** triplets are drawn as thirds of a beat; *Off* shows bars and beats only.
- **The bar** is the metre's, read from the time-signature map.

## The automation lanes

The automation lanes stay as they are (owner). Only their row of actions becomes icons: Erase the curve, Save as Kata and Detach.
