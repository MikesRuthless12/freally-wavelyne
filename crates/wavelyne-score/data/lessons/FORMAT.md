# The lesson Day format (`core/data/lessons/<course>/<section>/day-NNN.toml`)

One file per Day (owner instruction 106). Text is the course's own words. Every step may carry a `text`: for a `read` step it is the lesson; for any other, the short instruction shown (and read aloud) with it.

```toml
day = 4
title = "The right hand in C position"
minutes = 20
# The Day's target: the exercise whose check passes the Day (research § 7.10).
gate = "c-five-rh"

[[step]]
kind = "read"            # read | watch | try | timed | perform | review | break | free
text = """
Paragraphs, separated by a blank line. Plain words; *emphasis* allowed.
"""

[[step]]
kind = "watch"           # the stage plays it; `view` front | top | side; `slow` true halves the tempo
exercise = "c-five-rh"
view = "side"

[[step]]
kind = "try"             # Wait mode
exercise = "c-five-rh"

[[step]]
kind = "timed"           # Timed mode, after a bar's count-in
exercise = "c-five-rh"
reps = 3                 # correct in a row to pass (default 3)

[[step]]
kind = "perform"         # Performance mode, a summary at the end
exercise = "c-five-rh"

[[step]]
kind = "review"          # an earlier Day's item, when due (FR-099)
item = "day-003/letters" # day-NNN/<exercise id>

[[step]]
kind = "break"
text = "Stand up, roll your shoulders, shake your hands out."

[[step]]
kind = "free"            # play freely; nothing is checked
text = "…"
seconds = 60
# exercise = "backing"  # optional: the stage plays it, looping, as a backing

# Any step that plays or checks an exercise may set `memory = true`: the sheet and the key guides
# are hidden (playing from memory, or listening and playing back).

[[exercise]]
id = "c-five-rh"
tempo = 60               # ♩ = 60
meter = [4, 4]
pickup = 1               # beats before the first full bar (an upbeat), optional
ladder = { from = 50, to = 66, step = 4 }   # the tempo ladder for timed steps, optional (FR-098)
# One of the sources below.
```

## Exercise sources

- **Written notes**, a hand per line, bars by `|`:
  `right = "C4 q 1, D4 q 2, E4 q 3, F4 q 4 | G4 h 5, r h"`
  - a note is `<pitch> <length> [finger]`; a chord joins pitches and fingers with `+`: `C3+E3+G3 h 5+3+1`;
  - lengths: `w` whole, `h` half, `q` quarter, `e` eighth, `s` sixteenth; a `.` after one dots it (`h.`);
  - `r <length>` is a rest; fingers are optional (the hands' own planner fingers what is not given);
  - a `~` after a note ties it to the next note, which must be the same pitch: `G4 h 5 ~ | G4 q 5` is played once and held for both;
  - a `>` after a note accents it (`E5 q 3 >`): the check expects it clearly louder than the notes around it;
  - `(` before a note starts a slur and `)` after one ends it: `(E4 q 3, D4 q 2)` — the slur's notes are joined and its last is let go a little early.
- **A classic's bars:** `classic = "ode-to-joy"`, `bars = [1, 4]`, `hands = "right"` (right | left | both), `shift = -12` to move it by semitones (an octave, or into another position).
  `bars` counts the classic's own bars, from 1; silence before the first note becomes the upbeat (a part-bar), so a pickup stays a pickup. `left` and `both` take the left hand from the classic's chords part.
- **Five-finger pattern:** `five = { key = "C", mode = "major", hand = "right", pattern = "up-down" }` — the right hand's thumb on the key's root in octave 4, the left hand's little finger on its root in octave 3 for C to F and octave 2 for G to B
  (`up-down`, `up`, `down`, `thirds`, `each` — each finger alone four times).
  `mode` is `major` or `minor`.
- **Scale:** `scale = { key = "G", mode = "major", octaves = 1, hand = "right", length = "e" }`
  (`hand` right | left | both — both is hands together; `contrary = true` for contrary motion;
  `mode` major | natural-minor | harmonic-minor | melodic-minor | chromatic | major-pentatonic | minor-pentatonic; the standard fingerings.
  One octave: the right hand from the root in octave 4, the left in octave 3. Two octaves: the right hand from octave 4 for C to F
  and octave 3 for G to B, the left hand an octave below; contrary motion starts both hands on the same root.
- **Arpeggio / broken chord:** `arpeggio = { key = "C", mode = "major", octaves = 1, hand = "left", span = "fifth" }`
  (`span` fifth — over a fifth, C-E-G-E-C — or octave; `hand` right | left | both).
- **Chord pattern:** `chords = { key = "C", progression = "I V7 I", hand = "left", pattern = "blocked" }`
  (`blocked`, `broken` 1-3-5-3, `waltz` root then the chord twice, `alberti` 1-5-3-5, `fifths` the root and fifth together,
  `sixeight` the root on beat one and the chord on beat four of a 6/8 bar). `mode` major (the default) or minor. One chord per bar, by Roman numeral (`i` `iv` lower case for minor);
  two chords sharing a bar are joined by `-` (`"I IV-V7 I"`). When the exercise also has a `right` line, it plays over the pattern;
  the chord symbols (C, F, G7 …) are printed above the staff.
  `lead = true` prints only the `right` line and the symbols (a lead sheet): the left hand reads the chords from the symbols.
  A classic can be a lead sheet too: `lead = true` with `classic` prints its tune and the symbols of its chords part.
- **Drill:** `drill = { find = ["C"], range = ["A0", "C8"], hand = "any", count = 8 }` — play any key named so
  (`find` letters check the pitch class; exact keys like `"E4"` check the key; `range` may be left out — the whole keyboard).
- **Rhythm on one key:** `rhythm = { key = "C4", pattern = "q q h | q rq q q" }` — timing only; a length after `r` is a rest (`rq`, `rh`).
- **Sight-reading:** `read = { hand = "right", position = "C", bars = 4, lengths = ["q", "h"], seed = 1 }` —
  generated by rule, new each time the Day is opened past the seed; `hand = "both"` writes a line for each hand. `range` (default 5) is how many scale steps the line may span —
  above 5 it leaves the position and the thumb passes under.

## Other exercise fields

- `swing = true` — eighths are played long–short (2:1) and the timing check expects them so;
- `ottava = true` — very high or low passages print under 8va / 8vb instead of many ledger lines;
- `along = "right"` (or `"left"`) — the stage plays that hand while you play the other (accompanying, or hands-separate practice inside the whole);
- `round = 2` — a round: the stage starts the tune and you come in with it this many bars later;
- `pattern = "fifths"` — with a classic lead sheet, the left-hand pattern to play from its symbols (without it, any voicing of the chord counts);
- `drop = true` — recovery practice: the stage stops the music at a random bar, and the learner comes back in at the next bar line;
- `breathe = [8]` — after these bars a small breath (a moment of *rubato*) is allowed, and the timing check waits for the next bar;
- `rit = 2` — the last two bars slow gradually (*ritardando*) and the last note is held (a fermata); the timing check follows the slowing.

A `read` source may also take `start = "C5"` (its first note), `marks = true` (dynamics, slurs and staccatos written in to be played), `syncopation = true`, and `high` and `low`: the highest and lowest notes it may use (for ledger-line reading).

A `review` step's `item` may be `"due"`: the item the spaced review (FR-099) says is due next, from the learner's progress.

## Checks (per exercise, optional — defaults from the section)

```toml
check = { notes = 0.9, window = 120, touch = "legato", soft_loud = "soft", balance = 10, pedal = false, held = 0.8, spread = 40 }
```

- `hand` — `"right"` or `"left"`: check only that hand (the other is free, as in your own arrangement);
- `notes` — share of notes right to pass a take (default 0.9; 1.0 in Wait mode, where wrong keys simply do not advance);
- `window` — timing window, ms either side (default by section: Beginner 120, Elementary 80);
- `touch` — `legato` (no gap, overlap under 50 ms) or `staccato` (under half a beat); or one per hand: `touch = { right = "staccato", left = "legato" }`;
- `soft_loud` — the take's velocity in the soft or the loud band (`soft`, `loud`);
- `balance` — the right hand's mean velocity at least this much above the left's (negative: the left hand this much above the right, for a tune in the bass);
- `accents` — `"one"`: the first beat of every bar clearly the strongest (feeling the pulse);
- `top` — in each chord one hand plays, the highest note at least this much louder than the rest (voicing a melody inside one hand);
- `dynamics` — the take's loudness shape: `"crescendo"` (rising), `"diminuendo"` (falling), `"swell"` (rising to the high point, then falling), `"echo"` (the second half clearly softer than the first, each half even — terraced dynamics) — not judged on a take whose notes all carry one velocity (the mouse, the computer's keys);
- `held` — each note held to at least this share of its length;
- `spread` — a chord's notes within this many ms of each other;
- `pedal` — the damper pedal: `"down-up"` down with each chord and up before the next; `"legato"` up and down again just after each new chord.

---

# Lessons II additions (v0.9.0)

## Courses

Every course is a folder: `core/data/lessons/<course>/<section>/day-NNN.toml`, Days numbered from 1 with no gap, each its own file. The courses and their sections (Day ranges):

| Course | Folder | Sections |
|---|---|---|
| Piano | `piano` | beginner 1–90, elementary 91–400, intermediate 401–1300 |
| Reading | `reading` | beginner 1–30, elementary 31–150 |
| Rhythm | `rhythm` | beginner 1–30, elementary 31–120 |
| Ear training | `ear` | beginner 1–30, elementary 31–150 |
| Theory for producers | `theory` | beginner 1–20, elementary 21–80 |
| Songwriting | `songwriting` | beginner 1–60, elementary 61–240 |
| Lyric Writing | `lyrics` | beginner 1–40, elementary 41–200 |
| Rap & Flow (after Lyric Writing's Day 14; shown as R1, R2 …) | `rap` | beginner 1–60, elementary 61–200 |
| Song Arrangement | `arrangement` | beginner 1–40, elementary 41–160 |
| Mixing | `mixing` | beginner 1–30, elementary 31–90 |
| Finger Drumming | `fingerdrumming` | beginner 1–30, elementary 31–150 |
| Drum Kit | `drumkit` | beginner 1–30, elementary 31–150 |
| Guitar (contemporary) | `guitar` | beginner 1–30, elementary 31–150 |
| Classical Guitar | `classicalguitar` | beginner 1–30, elementary 31–150 |
| Keys & Organ | `keys` | beginner 1–30, elementary 31–150 |
| Accordion & Harmonica | `reeds` | beginner 1–30, elementary 31–150 |
| Folk Strings | `folkstrings` | beginner 1–30, elementary 31–150 |
| Harp | `harp` | beginner 1–30, elementary 31–150 |
| Mallets & Tuned Percussion | `mallets` | beginner 1–30, elementary 31–150 |
| Bowed Strings | `bowed` | beginner 1–30, elementary 31–150 |
| Woodwinds | `woodwinds` | beginner 1–30, elementary 31–150 |
| Brass | `brass` | beginner 1–30, elementary 31–150 |
| Hand Percussion | `handpercussion` | beginner 1–30, elementary 31–150 |

A review step's `item` (`day-NNN/<id>`) names an earlier Day **of the same course**.

Check a course from disk while writing it (no rebuild needed after the first):
`cargo run -q -p handscore-core --example lessons_check -- <course> [first] [last]`

⛔ Never in a Day's text: an exam board, a method book, a course or a school's name, a creator, the words "research" or "source", a roster artist's or producer's name (name genres only), and nothing about how the course was made.

## More note lengths

`t` is an eighth-note triplet (three to a beat): `C4 t, D4 t, E4 t` fills one beat, and the sheets bracket it. Triplets come in threes on a beat.

## More exercise fields

- `given = "first"` — with `memory = true` (sheet and key guides hidden), the first note of every bar is still lit: the given note an ear drill starts from.
- `click = "all" | "two-four" | "one" | "bar-two" | "first" | "none"` — where the click sounds while a take is played in tempo: every beat; beats two and four (every beat but the first in other meters); the first beat of every bar; the first beat of every other bar; the count-in only; none. The timing check is the same in every stage.

## More sources

- **Rhythm on two keys:** `rhythm = { key = "C4", pattern = "q q q q", left = "h h", left_key = "C3" }` — the left hand's rhythm on its own key (`left_key` defaults to C3): two hands, polyrhythm (`t` triplets against eighths).
- **Chords in Nashville numbers:** `chords = { key = "G", numbers = "1 4 6- 5", hand = "left", pattern = "blocked" }` — a number 1–7 per bar (from the key's home note), `-` minor, `7` a seventh, two chords in one bar joined by `_` (`"1 4_5 1"`). Use `numbers` or `progression`, never both. In a minor key's lesson, number from the relative major (A minor's home chord is 6- in C), as Nashville charts do.
- **Scales a third or sixth apart:** `scale = { …, hand = "both", apart = 3 }` (a tenth apart: left from the root, right from the third above) or `apart = 6` (left from the third, right from the root above). Major or a minor mode, one or two octaves.
- **Arpeggios:** `chord = "dominant-7" | "diminished-7"` (four notes an octave on the key's root), `inversion = 1 | 2` (a triad from its first or second inversion; 3 for a seventh's third inversion), `length = "s"` (the notes' length; eighths by default). Every key: white-key roots carry the standard fingering, black-key roots and inversions are fingered by the hands' planner.
- **The sight-reading stream:** `sight = { seed = 4 }` reads at the Day's level (Reading Days 1–30 climb levels 1–4, 31–150 levels 5–12), or `sight = { level = 6, seed = 2 }`. The levels:

| Level | Hands | Position | Span (steps) | Lengths | Meter | Bars |
|---|---|---|---|---|---|---|
| 1 | right | C | 5 | q h | 4/4 | 4 |
| 2 | left | C | 5 | q h | 4/4 | 4 |
| 3 | right | G | 5 | q h w | 3/4 | 4 |
| 4 | both | C | 5 | q h | 4/4 | 4 |
| 5 | right | F | 6 | q h e | 4/4 | 4 |
| 6 | both | G | 5 | q h e | 3/4 | 4 |
| 7 | right | A minor | 6 | q e h. | 3/4 | 6 |
| 8 | left | F | 7 | q e h | 4/4 | 6 |
| 9 | both | D | 5 | q e h (dynamics marked) | 4/4 | 6 |
| 10 | right, an octave up (ledger lines) | C | 8 | q e q. | 6/8 | 8 |
| 11 | both | D minor | 6 | q e h | 4/4 | 8 |
| 12 | both | E minor | 7 | q e q. h | 3/4 | 8 |

- **Ear drills:** `ear = { kind = "...", seed = 3, count = 6, … }` — `count` questions, a bar each (a melody or a progression a phrase). Ask them with an **`ask` step** (`kind = "ask"`, `exercise = "…"`, optional `text`): the stage plays question 1, the learner answers it on the keys (the sheet and the key guides hidden; `given = "first"` on the exercise lights each question's first note), then question 2, and so on; the step passes when at least 80 % of the questions are answered right first time (`check = { notes = 0.9 }` asks more). A `watch` step with `memory = true` plays the whole drill as a demonstration. Kinds:
  - `higher` — two notes of the key's scale; answer: the higher one. Fields: `key`, `range`.
  - `echo` — the key's home note, then one note of its scale within a fifth; answer: both.
  - `interval` — `intervals = ["M3", "P5"]` (`m2 M2 m3 M3 P4 TT P5 m6 M6 m7 M7 P8`), `direction = "up" | "down" | "both" | "together"` (together: harmonic); answer: both notes.
  - `chord` — `qualities = ["major", "minor"]` (also `diminished augmented dominant-7 major-7 minor-7`), `inversions = true`; the bass note, then the chord; answer: both.
  - `third` — `qualities = ["major", "minor"]` only; a chord heard; answer: its third.
  - `progression` — `progressions = ["I IV V I", "I vi IV V"]` (Roman numerals, a bar each), in `key`; the chords heard; answer: the bass line.
  - `melody` — `bars = 2`, `span = 5` (scale steps from home), `lengths = ["q", "h"]`, `key`; answer: the melody (it ends home).
  - `rhythm` — `rhythms = ["q q h", "e e q h"]`, one drawn per question, on the home note; answer: tap it back in time (asked question by question; the timing counts as well as the notes).
  - `range = ["C3", "C6"]` (the default) bounds every note; `key` defaults to C (`"Am"` is A minor).

## Making steps (Songwriting, Lyric Writing, Rap & Flow, Song Arrangement, Mixing)

A creative or mixing Day is *made*, not played. A making step opens a tool under the stage and is checked by its targets when the learner presses Check. ⛔ Never gated on taste: every target can be marked *intended* by the learner, and then it passes.

```toml
[[step]]
kind = "make"
id = "chorus"            # the Day's gate may name it (gate = "chorus")
tool = "lyrics"          # song | lyrics | flow | mixer | notebook
text = "Write a four-line chorus with the title in its first line …"
minutes = 10             # optional timer
start = { style = "pop-2020s", seed = 4, song = true }   # optional: the example it starts from
targets = ["lines:hook:4", "title:first", "scheme:hook:AABB", "fits"]
```

- `tool`: `song` — the Song view with the learner's own working song (kept with their progress, never in a project); `lyrics` — the same with the lyric lane open (words a line to a bar under the Melody row); `flow` — the same with the flow grid (rap: a sixteenth grid per bar); `mixer` — the Mixer over a lesson loop; `notebook` — a page of free writing (title lists, object writing).
- `start`: a style's id (a genre: `pop-2020s`, `pop-2000s`, `dance-pop`, `trap`, `boom-bap`, `lofi-hiphop`, `country-pop`, `rnb-2000s`, `neo-soul`, `rock`, `house`, `uk-garage`, `funk`, `jazz`, `afrobeats`, `reggaeton`, `disco`, `techno`, `liquid-dnb`, `g-funk` …), a seed, `song = true` for a whole song in the style's form (else its loop), `bars = 4 | 8 | 16` for a loop. Loaded when the learner's work is empty, or when they ask for the example.
- A creative Day's `gate` names its main making step. A Day with only reading and making steps is fine.

**Targets** (`name`, `name:arg`, `name:arg:arg`). Section kinds: `intro verse pre-chorus hook (or chorus) bridge outro`. Strips: `melody chords counter bass drums`.

| Target | Tools | Passes when |
|---|---|---|
| `words:N` | notebook | at least N words written |
| `items:N` | notebook | at least N lines with something on them (a list) |
| `timer` | any | the step's `minutes` were spent with it open |
| `song` | song lyrics flow | the working song has a section |
| `sections:N` | song lyrics flow | at least N sections |
| `has:KIND` | song lyrics flow | a section of that kind |
| `form:verse-chorus` / `verse-chorus-bridge` / `aaba` / `blues` | song lyrics flow | the sections make that form |
| `bars:KIND:N` | song lyrics flow | every section of that kind is N bars |
| `fours` | song lyrics flow | every section a multiple of 4 bars |
| `intro:N` | song lyrics flow | an intro of at most N bars, or none |
| `melody:KIND` | song lyrics flow | the first section of that kind has melody notes |
| `ends-home:KIND` | song lyrics flow | its melody ends on the key's home note |
| `phrases:KIND:N` | song lyrics flow | its melody falls into N phrases (parted by a rest of a beat or more) |
| `chord-tones:P` | song lyrics flow | at least P % of the melody's strong-beat notes are chord tones |
| `peak:KIND` | song lyrics flow | the song's highest melody note is in that kind of section |
| `range:LO:HI` | song lyrics flow | the melody spans LO to HI semitones |
| `parts:KIND:N` | song lyrics flow | at most N parts play in each section of that kind |
| `more-parts:A:B` | song lyrics flow | the first A has more parts playing than the first B |
| `energy:A:B` | song lyrics flow | the first A's energy (1–5) is above the first B's |
| `drop-out` | song lyrics flow | a part sits out a section between two it plays in |
| `lines:KIND:N` | song lyrics flow | the first section of that kind has N lines of words |
| `fits` | song lyrics flow | every line of words fits its bar |
| `title:hook` / `first` / `last` | song lyrics flow | the song's title is in the first hook, or is its first or last line |
| `stress:P` | song lyrics flow | at least P % of stressed syllables land on strong positions |
| `scheme:KIND:LETTERS` | song lyrics flow | that section rhymes in the scheme (`AABB ABAB XAXA ABBA`, `X` rhymes with none) |
| `rhyme:perfect` / `family` / `additive` / `subtractive` / `assonance` / `consonance` | song lyrics flow | at least one line-end pair of that type |
| `cliches:N` | song lyrics flow | at most N stock phrases or stock rhyme pairs |
| `pov:KIND:first` / `second` / `third` | song lyrics flow | the person that section mostly speaks in |
| `syllables:LO:HI` | lyrics flow | every bar of words has LO to HI syllables |
| `on-four:N` | lyrics flow | at least N bars end on a rhyme on beat four |
| `multis:N` | lyrics flow | at least N multisyllabic rhymes |
| `pocket:MS` | lyrics flow | the tapped onsets sit within MS ms of the sixteenth grid on average |
| `grade:CHECK` | song lyrics flow | that hit-readiness check passes: `hookReturns chorusEarly introLength variety contrast tempo hookStrength melodyRange melodyContour syllables rhyme refrain` |
| `peak-db:N` | mixer | the loop's print peaks at or under N dBFS (e.g. `peak-db:-6`) |
| `lead:STRIP:N` | mixer | that strip is at least N LU louder than every other |
| `pan:STRIP:centre` / `left` / `right` / `wide` | mixer | its pan (wide: at least 30 % either way) |
| `eq:STRIP:low-cut` / `mid-boost` / `high-cut` … | mixer | that band turned that way |
| `comp:STRIP` | mixer | its compressor is on |
| `send:STRIP:room` / `echo` | mixer | that effect turned up on it |
| `muted:STRIP` | mixer | it is muted |
| `lufs:N:T` | mixer | the print's integrated loudness within T LU of N LUFS (e.g. `lufs:-14:1`) |
| `true-peak:N` | mixer | the print's true peak at or under N dBTP |

## Chart steps (Theory)

```toml
[[step]]
kind = "chart"
style = "country-pop"   # the song generated in that style
seed = 7
text = "Here is a whole song as a Nashville chart …"
```

Shows the Nashville chart of a song generated in the style at the seed: the key (a minor key as "Am (C)"), the tempo, the sections boxed, a number a bar, split bars underlined, `-` minor, pushes as `>` above the number (an eighth early). Nothing is checked; pair it with a `chords` exercise in `numbers` to play it.

---

# Finger Drumming additions (v0.10.0)

The `fingerdrumming` course is played on a pad controller (the stage puts one up for its lessons; the learner plays a MIDI pad controller, clicks the pads on screen, or uses the computer's keys with *Keys play pads*). Its exercises are drum patterns on the pads, made into the Drums part, played on the drum machine and checked as the piano's are: the right pad is the right note, inside the timing window.

## The pads source

```toml
[[exercise]]
id = "backbeat"
tempo = 80
meter = [4, 4]
fingers = "index"            # one-index | index | thumbs | index-middle | full (the default)
pads = { steps = 16, kick = "x.......x.......", snare = "....X.......X...", hat = "x.x.x.g.x.x.x.x." }
check = { window = 100, accents = "written" }
```

- A **grid line per kit piece**, a character a step: `x` a hit, `X` an accent, `g` a ghost note, `.` a rest. `|` and spaces are only for the eye (`"x... x... | x... x..."`).
- `steps` — steps to a bar: `16` sixteenths (the default), `8` eighths, `4` quarters, `12` eighth-note triplets (4/4). In 3/4, `12` is sixteenths and `6` eighths.
- Every line is the same length, a whole number of bars. The exercise is as long as its grid, rests at its end and all.
- **The pieces** (only those both pad layouts carry, so a Day plays the same in either): `kick` 36, `sidestick` 37, `snare` 38, `clap` 39, `floor` 41 (floor tom), `hat` 42 (closed hi-hat), `tom3` 45 (low tom), `openhat` 46, `tom2` 47 (mid tom), `crash` 49, `tom1` 50 (high tom), `ride` 51.
- `sticking = "RLRR LRLL"` — the hands for the hits in time order (at one moment, from the lowest note up), one token a hit: `R` or `L`, a finger after it when the Day names one (`R2`, `L1`; 1 thumb … 5 little), `-` for the planner's choice. Spaces between tokens are optional (`RLRR` is four). Without a sticking the finger planner chooses every hit's hand and finger.
- `fingers` — the fingers the planner may use (FR-139): `one-index` (the right index alone), `index` (both index fingers), `thumbs` (index fingers and thumbs), `index-middle` (index and middle of each hand), `full` (all of them).
- `check = { accents = "written" }` — every `X` clearly louder than the plain hits, every `g` clearly softer. Without it the weights are not checked (the timing and the pads always are). A take whose hits all carry one velocity — the mouse, the computer's keys, a controller without velocity — is not judged on its weights: there is no loudness in it to judge.
- Wait mode (`try`) waits for the right pad of each hit (both pads of a pair at one moment); a wrong pad flashes red. In tempo (`timed`, `perform`) each pad glows faintly from a beat before it is due until it is hit, and the take's summary says how far the hits sat from the grid on average, and their spread (quantise as a diagnosis).
- `click` works as everywhere: drop it in stages (`all`, `two-four`, `one`, `bar-two`, `first`, `none`).

---

# Drum Kit additions (v0.11.0)

The `drumkit` course is played on the drum kit (the stage puts the kit and the drummer's hands and feet up for its lessons, and the drums play on the acoustic kit; the learner plays an electronic drum kit over MIDI, the mouse or the computer's keys — Phase 4G hears an acoustic kit through a microphone). Its exercises are drum patterns for hands and feet, made into the Drums part, planned by the kit's sticking planner with the Day's sticking (FR-149), heard on the kit and checked as the pads' are: the right piece — an e-kit's notes read through the Drum Map's General MIDI reading, so a snare's rim is a rimshot and a hi-hat's edge a closed hat — inside the timing window, and the weights where a Day asks.

## The kit source

```toml
[[exercise]]
id = "rock-beat"
tempo = 80
meter = [4, 4]
kit = { steps = 8, hat = "xxxxxxxx", snare = "..x...x.", kick = "x...xx.." }
check = { window = 100 }
```

- A **grid line per kit piece**, as the pads source's: `x` a hit, `X` an accent, `g` a ghost note, `.` a rest; `|` and spaces for the eye; `steps` to a bar (16, 8, 12, 4 …); every line the same whole number of bars.
- **The pieces:** `kick` 36, `crossstick` 37, `snare` 38, `rimshot` 40, `tom4` 41 (the low floor tom), `hat` 42 (closed), `pedalhat` 44 (the left foot's chick), `tom3` 45 (the floor tom), `openhat` 46, `tom2` 48, `crash` 49 (left), `tom1` 50 (the high rack tom), `ride` 51, `china` 52, `bell` 53 (the ride's bell), `splash` 55, `cowbell` 56, `crash2` 57 (right).
- `sticking = "RLRR LRLL"` — the **hands** for the hand hits (everything but the kick and the pedal hat) in time order, at one moment from the lowest note up: `R`, `L`, or `-` for the planner's choice; no fingers. Without it the planner sticks every hand hit (crossed hands: the right on the hats and ride, the left on the snare; a run hand to hand from the leading hand).
- `feet = "R L R L"` — the **feet** for the kick hits, on a double pedal (`L` the left foot on its second pedal). Without it the right foot plays every kick, unless they come too fast for one foot.
- `implement = "brushes"` (or `"rods"`; `"sticks"` the default) — what the hands hold; with brushes the left hand's snare notes are sweeps.
- `open_handed = true` — the left hand on the hats, the hands uncrossed.
- `check = { accents = "written" }` judges the weights as the pads' do; the timing and the pieces are always checked. Wait mode, the guide and the click's stages work as everywhere.

---

# Guitar additions (v0.13.0)

Two courses are played on the guitars, the stage putting the course's guitar and the guitarist's two hands up for its lessons (the hands end at the wrist):

| Course | Folder | Played on | Sections |
|---|---|---|---|
| Guitar (contemporary) | `guitar` | the steel-string, the electric and the muted guitar | beginner 1–30, elementary 31–150 |
| Classical Guitar | `classicalguitar` | the nylon guitar | beginner 1–30, elementary 31–150 |

The learner plays along on their own guitar with Listen on (a microphone or an instrument cable: the notes, and a strummed chord's names), or a MIDI guitar. The contemporary course teaches **shapes and TAB before standard notation**; the classical course reads notation from early on, with the TAB under it as a help.

## The TAB source

```toml
[[exercise]]
id = "first-notes"
tempo = 60
meter = [4, 4]
picking = "pick"          # strum | pick | fingers | palmMute (the guitar's own way when not said)
tab = "1:0 q, 1:1 q 1, 1:3 q 3, r q | 2:1 q 1, 2:3 q 3 H, 2:1 q 1 P, 3:0 q"
```

- A note is `<string>:<fret> <length> [finger] [pluck] [rest|free] [H|P|S]`. **Strings as TAB numbers them: 1 the high E … 6 the low E.** Frets 0 (open) to 20.
- A chord joins its places, and its fingers, with `+`: `5:3+4:2+3:0+2:1+1:0 h 3+2+0+1+0` (C, from the A string up). One note a string.
- Fingers: 1 index, 2 middle, 3 ring, 4 little, 0 an open string — optional; a finger written is the stage's, and the fretting planner fingers what is not written (a chord that is a shape of the table takes the table's fingers — `core/src/arrange/shapes.rs`).
- `H` hammers on, `P` pulls off, `S` slides from the note before on the same string (never inside a chord). Written legato is played as written at any tempo; the picking hand does not strike those notes.
- With `picking = "fingers"`, `p` `i` `m` `a` name the finger that plucks a note (a chord's joined with `+`, one a place: `6:3+1:3 h p+a`), and `rest` or `free` its stroke. The stage plays them as written. Unwritten, the thumb takes the three bass strings and `i` `m` `a` the G, B and high E, never one finger twice running on a string; a note that rings on is a free stroke, one let go by the next a rest stroke. A line of TAB cannot tell a melody from an arpeggio, so write `i m i m` where a melody alternates across the strings.
- `~` ties, `>` accents, `(` `)` slurs and `r <length>` rests as the written notes'; lengths as everywhere (`w h q e s t`, `.` dots).
- A line with a chord in it is the Chords part; a single line the Melody.

## The shape source

```toml
[[exercise]]
id = "g-strum"
tempo = 72
shape = { chord = "G", strum = "D D U U D U", bars = 2 }
```

- `chord`: a root `C` … `B` (with `#` or `b`) and a quality: (none) major, `m`, `7`, `maj7`, `m7`, `dim`, `aug`, `sus2`, `sus4`, `5` (a power chord).
- `kind`: `open` (the first-position shapes), `barre` (the E- and A-shape barres; `string = 6` or `5` for the root string), `power`, `triad` (the top three strings), `shell` (root, third and seventh). Without it: the open shape, else a barre. The shape is fingered as the table's diagram, strummed or picked string by string.
- `strum`: a token an eighth note, repeated through the bars: `D` a down-strum, `U` an up-strum, `.` the hand passing over without a strum (it keeps moving: down on the beat, up between). Without a strum or a pattern, one down-strum a bar.
- `pattern`: fingerpicking, a token an eighth: `p` the thumb on the shape's bass string, `i` `m` `a` the top three strings (low to high), `p+a` a pinch, `.` none. Each note rings until its string is played again.
- `bars` (default 1). The chord's name is printed above each bar; its diagram is drawn from the shape.

## Notes for the guitar courses

- Written notes (`right = "E4 q …"`) work on a guitar too: the fretting planner finds their strings and frets (the classical course's reading). TAB pins them where the Day wants them played.
- Checks work as everywhere; a strummed chord's notes arrive 8–25 ms apart, so a chord's `spread` check should allow 150 ms or more.
- ⛔ The same words rules as every course: no exam board, method book, school or creator named, no artist's name, nothing about how the course was made.

# Bass additions (v0.14.0)

One course is played on the basses, the stage putting the bass up for its lessons with the bassist's two hands (they end at the wrist):

| Course | Folder | Played on | Sections |
|---|---|---|---|
| Bass | `bass` | the Pluck Bass (fingerstyle), the Slap Bass (the slap Days), the Upright Bass when it is on stage (pizzicato) | beginner 1–30, elementary 31–150, intermediate 151–180 |

The learner plays along on their own bass with Listen on (a microphone or an instrument cable). The course teaches **TAB and the bass clef together**, fingerstyle first; slap comes in Intermediate.

## The bass source

```toml
[[exercise]]
id = "root-fifth"
tempo = 72
meter = [4, 4]
picking = "fingerBass"    # fingerBass | slap | pizzicato (the bass's own way when not said)
bass = "3:3 q 1 i, 2:5 q 4 m, 3:3 q 1 i, 2:5 q 4 m | 4:3 q 2 i, 3:5 q 4 m rake, 4:3 h 2 i"
```

- A note is `<string>:<fret> <length> [finger] [pluck] [stroke] [H|P|S] [x]`. **Strings as bass TAB numbers them: 1 the G … 4 the E.** Frets 0 (open) to 20. One note at a time (a bass line), never a chord.
- Fingers: 1 index, 2 middle, 3 ring, 4 little, 0 an open string — optional; the planner fingers what is not written: **1-2-4 below the 5th fret** (the index, the middle and the little finger a fret apart, the ring beside the little), **one finger a fret from the 5th fret up**.
- The plucking hand: `i` or `m` the finger (unwritten, they take turns; the finger already resting on the next lower string plays it, a rake); `rest` or `rake` the stroke.
- Slap (`picking = "slap"`): `T` the thumb slapping (the E and the A strings), `pop` a finger popping (the D and the G, `i` or `m`); unwritten, the thumb takes the two low strings and the fingers pop the two high ones.
- `x` a **ghost note**: the fretting hand only touches the string, so it sounds a dead thud. Write it after the length: `4:5 s x T`.
- `H`, `P`, `S`, `~`, `>`, `(` `)` and `r <length>` as the guitar's TAB.

## Notes for the bass course

- Lessons are written for the 4-string; on stage the course's bass plays them on four strings whatever the producer chose in Settings.
- Checks work as everywhere. A bass's low notes take Listen a little longer to name: allow a `window` of 150 ms or more in Beginner.
- ⛔ The same words rules as every course: no exam board, method book, school or creator named, no artist's name, nothing about how the course was made.
