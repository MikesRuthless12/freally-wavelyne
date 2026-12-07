# Freally Wavelyne — Build File Explorer Prompts

How the File Explorer becomes **a place you navigate** rather than a set of
tabs, and what an agent building it is held to.

`docs/product-roadmap.md` **TASK-091D** points here. This file is the
specification; the roadmap is the checkbox. Read this once, then work the
prompts in § 8 in order.

⛔⛔ **THIS IS WAVELYNE'S COPY OF A SPEC AUTHORED IN FREALLY MIDI MASTER.** The
original is that project's `docs/build-explorer-prompts.md`, written to be
portable — *"it names behaviour and the reasoning behind it, not one codebase's
symbols, because it is handed to Freally Wavelyne (the DAW) as well"*. Copied here
on the owner's instruction, 2026-08-29.

⚠ **What was adapted, and nothing else:** the destination kinds and category
names (§ 1, § 3) are Wavelyne's, the two bounds (§ 6) are re-measured against
Wavelyne's own poll rate as that section demands, and the removal gesture (§ 5)
names the binding this product already ships. ⛔ **§ 0 and § 2 are byte-for-byte
the original**, because § 1 says in as many words that a second set of history
semantics is how two Back buttons start disagreeing.

▶ **If the original changes, this file is the copy that goes stale.** It is the
same hazard `ronin-synth` has and the same answer: the spec is authored once and
adapted at the wrapper, so a divergence is a deliberate edit here rather than a
drift nobody notices.

---

## ⛔ 0. THE ONE RULE THAT OUTRANKS EVERYTHING ELSE HERE

**The browser has a location, and the two arrows are how you move between
locations. It is not a tab strip, not a master–detail split, and not a tree with
a filter on top.**

Owner's instruction, 2026-08-29: *"it needs to work like an 'Undo/Redo' feature
except you are going back and forth from the 'Categories' to the actual
'Explorer'."*

Everything below follows from that one sentence. The failure this replaces is
specific and worth naming, because it is the shape every file browser drifts
into: **controls that describe a place get drawn as controls that describe a
view.** A tab strip of eight folders above a tree says "these are eight views of
one browser" when the truth is "these are eight places, and you are in one of
them." The moment that is admitted, the eight-folder limit, the truncated names,
the duplicate category pills and the missing Back button all dissolve together —
they were all symptoms of drawing places as views.

⚠ **A location is not a filter.** Filtering narrows what is on screen and leaves
you where you are; navigating changes where you are and is undoable with an
arrow. Anything that changes what the pane is *about* is navigation.

---

## 1. Where this lives, and what Wavelyne changes

| | Freally MIDI Master | **Freally Wavelyne (this project)** |
|---|---|---|
| Destinations | Categories, a folder, an instrument category | Categories, a folder, **a device category** |
| What "Categories" lists | Instrument categories, then the user's folders | **The four device categories below**, then `+ Add Folder`, then the folders |
| History model | § 2 | ⛔ § 2, **unchanged** |
| Removal gesture | § 5 | § 5, bound to this product's own `editor.delete` chord pair |
| Bounds | § 6 — 128 added / 256 carried | § 6, **re-measured** — see that section |

### ⛔ Wavelyne's categories, in alphabetical order

**Owner instruction, 2026-08-29:** *"it will have the 'Plug-Ins' Category, the
'Audio Effects', 'Instruments', 'MIDI Effects', etc., as categories for this
project in alphabetical order"*.

| Shown | What it holds | Count |
|---|---|---:|
| **Audio Effects** | `Category::CoreEffect` **and** `Category::Signature` | 45 |
| **Drum Packs** | ⛔ **The kits Wavelyne ships** — see the correction below | *varies* |
| **Instruments** | `Category::Instrument` | 14 |
| **MIDI Effects** | `Category::NoteEffect` | 16 |
| **Plug-Ins** | What the scanner found on disk — VST 3 and CLAP | *varies* |

⛔⛔ **CORRECTED 2026-09-02 — THERE ARE FIVE, NOT FOUR.** This section said four
while the product had been shipping **five** since the drum-pack work. `Place` is
`instruments | drumPacks | audioEffects | midiEffects | plugins`, and it has its
own `the_drum_packs_are_reachable` gate. ▶ Owner instruction, 2026-09-02:
*"don't forget the 'Drum Packs' and 'Drum One Shots' libraries."*

⚠ **The spec was stale, not the code.** A shipped, reachable library is not
deleted to satisfy a document — § 9 gate 12 was corrected the same day instead.

⚠ **A pack counts itself.** `devices_in` answers zero for that place because a
pack is a *folder*, not a device, so `home()` counts the kits instead — a place
reading "0" beside eleven kits would read as an empty library.

⛔ **Two registry categories become one producer-facing name, and that is the
right way round.** *"Signature"* is a claim **this project makes about a
device** — that it does something no plugin could. It is not a place a producer
looks for a compressor. A browser that split effects by how proud the roster is
of them would be a browser organised around the maker.

⚠ **`NoteEffect` is shown as MIDI Effects.** Every DAW calls them that; the
roster's own word is not what a producer would type. The code keeps its name and
the screen keeps theirs, which is the same split `Category` already makes
between `type_id` and `name`.

⚠ **Alphabetical is the ORDER, not a sort of whatever is present.** A category
added by a later version lands where the alphabet puts it rather than at the
end — see § 9 gate 11.

⛔ **The navigation model in § 2 is the part that must not be re-derived.** A DAW
browser has more destination *kinds* than a plugin's does, and that is the only
axis on which the two differ. If Wavelyne writes its own history semantics, the two
products will disagree about what the right arrow does — and a producer who uses
both will be wrong half the time in whichever one they used second.

▶ **This is the same rule the synth crate already follows** (`build-instruments-prompts.md`
§ 1): author once, adapt the wrapper. *Writing a violin twice is how the two
violins start differing*; writing a Back button twice is how two Back buttons
start differing, and this one has a state machine in it.

### ⚠ What Wavelyne already has, so it is not built twice

| Exists | Where | What it means for this build |
|---|---|---|
| The index, the peak cache, the preview player | `crates/wavelyne-explorer/` | The Folder view's contents are largely there; § 4 is mostly a subtraction |
| The scanned-plugin list | `wavelyne_app::plugins`, `PluginScan::index()` | **Plug-Ins** is a view over this, not a second scan |
| The device roster | `wavelyne_dsp::registry::ALL` | The other three categories are views over this, filtered by `Category` |
| `Delete` **and** `Backspace` on one action | `lib/shortcuts.ts`, `editor.delete` with `also` | § 5's pair is the binding this product already ships |

---

## 2. The model — three destination kinds, one history cursor

A destination is one of:

| Kind | What the pane shows |
|---|---|
| **Categories** (home) | The instrument categories as a **list**, then `+ Add Folder`, then the user's folders **by name** |
| **Folder** | One library root's tree — root name first, subfolders and files expanding and retracting beneath it |
| **Category** | The contents of one category |

The history is **a cursor into a list, not a stack of one.** That distinction is
the whole of "undo/redo-shaped", and every rule below falls out of it:

1. **Back moves the cursor toward the start and leaves the forward entries in
   place**, so Forward can return to them. This is *"the right arrow takes you
   back forward to where you were last."* A Back button that popped would make
   Forward impossible.
2. **A new destination truncates everything after the cursor.** Go back to
   Categories, then open a *different* folder: the folder you came from is no
   longer "forward", because forward now has to mean the branch you are actually
   on. A history that kept it would send the right arrow somewhere the user
   never was.
3. **Navigating to the destination you are already on is not a new entry.**
   Clicking the same folder twice must not make Back need two presses to leave
   it — that is "the button did nothing", arriving one press later.
4. **Both arrows are always drawn, disabled at the ends.** A control that appears
   and disappears is one a user has to look for twice.
5. **The history is bounded and drops the oldest first.** It is a cursor over an
   array that only ever grows; a user clicking between two folders for an hour
   would otherwise carry every visit. Fifty is what FMM ships.
6. **The pane names where it is, between the two arrows.** Two arrows with
   nothing between them do not say where you are, and an open folder and the
   Categories screen can look alike at a glance.

⚠ **The current destination is the single source of truth for what the pane
draws.** If a second piece of state also decides — an "active root", a selected
tab — the two can disagree, and the one that loses is the one naming the pane.
Where such a value already exists, set it *from* the navigation, never beside
it.

---

## 3. The Categories screen

- **The four categories of § 1 first, as a list, in alphabetical order.**
  ⛔ **Not pills.** The owner ruled twice: *"i do not want the pills above the
  'File Explorer'"*, then *"no pills, we have the instruments categories
  list."* A category is a **destination**, so a row of pills repeating that
  choice is a second control for a decision already made — and see § 2's warning
  about which one loses.
- **A category name is never clipped.** *"I want to ensure that you can always
  read the Instrument categories."* The name takes the width it needs and any
  decoration gives way. Do not ellipse a name to keep a chevron on screen.
  ⚠ In Wavelyne the longest is **Audio Effects**, and the rail is 280 px at its
  narrowest — so this is a rule with room to spare today and the one that breaks
  first when a category is added.
- ⚠ **A category shows how many it holds**, and the number comes from
  `registry::implemented_count()`-style counting rather than from a constant.
  ⛔ **A count in the browser that drifts from the roster is the same failure
  the registry's own header records about the 132,192-preset claim.**
- **`+ Add Folder` sits with the folders it adds to**, inside the pane, below the
  categories — not on a toolbar above a tree the user is already inside.
- **Folder NAMES, never paths.** A full path is not a label; it is a string that
  pushes every row off a 280px rail. The path belongs on the hover title, for the
  case where two folders share a name.
- **One scroller, categories first.** ⛔ **Deliberately not two panes with their
  own scrollbars.** Two would each take half the rail, which caps the category
  list at a height that cannot show its own names — the exact thing the owner
  asked to be sure of. One scroller lets the categories take the room they need
  and puts the folders below them, which is *"you have to scroll down … to see
  your folders if there are too many."*
- **Section headings are sticky.** With two lists in one scroller, an unlabelled
  row of folder names halfway down reads as more categories.
- **A folder whose drive is unplugged keeps its place and is marked**, never
  removed. A user who unplugged their sample disk has not left the library.

---

## 4. The Folder view

Unchanged from what the browser already does, with one addition and one
subtraction:

- ▶ **Added: the location bar from § 2** sits above it, as it does on every
  destination.
- ⛔ **Removed: the root tab strip and the `Add Folder` button.** Both moved to
  Categories. A toolbar above the tree that adds folders is a control about the
  *library* sitting on top of a view about *one folder*.

Everything else — the tree, the type-to-filter, the tag and star filters, the
preview strip, the keyboard walk — is untouched.

---

## ⛔ 4A. THE PREVIEW PLAYER — Wavelyne only, and it is NOT a destination

**Owner instruction, 2026-08-29:** *"i still need to have the preview player
underneath the 'File Explorer' for this project, so that i can view and play
files/instruments/midi to
⟦RECOVERY: 16384 bytes of this file could not be recovered here⟧
val of the tab strip, the toolbar button and the category pills (§ 4). | The two-bounds ordering test; a ninth folder is accepted; `Space` in the browser plays the transport (§ 7). |
| **EXP-06** | ⛔ **Wavelyne only.** The preview player of § 4A: it survives navigation, an audio file draws its waveform and plays, a `.mid` plays through the named default. ⚠ Instruments are NOT auditioned here. | Select a sample and press the left arrow — it keeps playing; its waveform is drawn from the peak cache; select a `.mid` and hear it. ⛔ And neither of TASK-091's two recorded bugs. |
| **EXP-05** | ⛔ **Wavelyne only.** The four category destinations actually list their devices — `Audio Effects` its 45, `Instruments` its 14, `MIDI Effects` its 16, `Plug-Ins` what the scanner found. | ⛔⛔ **Add one of each to a track from the browser.** Phase Gate 7's worst defect was a roster of 75 devices that was **unreachable from the browser** while every other gate was green. A category that lists a device nothing can add is that defect with a new screen on it. |

---

## 9. ⛔ THE GATE SUITE — what CI asserts

These are the assertions that must exist. They are written as claims rather than
as function names so they port.

**Navigation (§ 2)**

1. Back then Forward returns to the same destination.
2. Going back and then to a **new** destination leaves Forward disabled.
3. Navigating to the current destination does not lengthen the history.
4. Both arrows are disabled at their respective ends, and only there.
5. The history never exceeds its bound, and drops the **oldest** entry.

**Bounds (§ 6)**

6. ⛔ *May be carried* is **strictly greater than** *may be added*. This is the
   data-loss gate; it is one line and it is the most valuable test in the file.
7. A stored list longer than *may be carried* is truncated on read **without**
   being written back.

**Behaviour (§ 3, § 5, § 7)**

8. A folder is listed by its name, and its full path appears only as a title.
9. Removing a folder removes exactly that row and touches no file.
10. `Space` originating inside a browser row reaches the transport handler.
11. A category the producer has never seen — added by a later version —
    appears rather than vanishing, **and in its alphabetical place** rather than
    appended.

**Wavelyne's own (§ 1, § 8 EXP-05)**

12. ⛔ The **five** categories are exactly `Audio Effects`, `Drum Packs`,
    `Instruments`, `MIDI Effects`, `Plug-Ins`, **in that order**, and the order
    is asserted rather than assumed from insertion.
    ⛔⛔ **CORRECTED 2026-09-02 — this gate said four and the product ships
    five.** Drum Packs arrived with the kits work and this line was never
    updated, so the gate as written would have failed a correct screen.
    ⚠ **Assert the sequence, not membership.** `toContain` five times passes on
    any ordering at all — which is precisely how an ordering gate ships green
    while the screen is in the wrong order.
    ⛔ **And sort on the TRANSLATED name.** The keys (`places.audioEffects`,
    `places.drumPacks`, …) are *already* alphabetical, so a test running without
    an i18next instance compares echoed keys and passes whether the screen sorts
    or not. `categories.test.tsx` imports `src/i18n` for that reason.
13. Every category's count equals what `registry` reports for the categories it
    covers, so the browser and the roster cannot drift.
14. ⛔⛔ **Every device a category lists can be ADDED TO A TRACK from it.** This
    is Phase Gate 7's defect written as a gate: fifty-four devices, their panels
    and their curves, all built and all tested, and a producer could not add one
    — because every gate asked whether a device *worked* and none asked whether
    anybody could reach one.

**The preview player (§ 4A)**

15. Navigating with either arrow does not stop or reload what is previewing.
16. ⛔ An audio file draws a waveform with something in it. ⚠ An absence-shaped
    gate wearing a presence's clothes: assert the peaks are **not all zero**, or
    a strip that renders silence passes it.
17. Selecting an instrument or a device loads **nothing** into the preview
    player — it is auditioned in the Generators panel or the piano roll, by
    being played, not here.
18. One arrow press produces exactly **one** preview, not two.
19. Selecting a `.mid` after a `.wav` plays the `.mid`.

⚠ **Watch each of these fail before ticking its box.** Gate 6 in particular is
green by default on the day you write it, which is exactly the shape of the five
gates this project has shipped blind.

---

## 10. When you are stuck or unsure

- **The design seems to want a filter** → ask whether it changes what the pane is
  *about*. If it does, it is navigation and belongs in § 2's history.
- **A second piece of state also decides what is drawn** → set it from the
  navigation, never beside it (§ 2).
- **A bound feels arbitrary** → measure the thing it protects, write the number
  the measurement gives, and put the measurement in the comment. § 6 is the
  worked example.
- **Something is genuinely blocked** → finish everything that is not, and say
  plainly what you left and why. Scaling the work down is not the agent's call.
