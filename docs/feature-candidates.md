# Freally Wavelyne — feature candidates

Every feature idea researched for Wavelyne, in our own words, with what has been picked from it. The owner picks 100 at a time; each pick is checked in full for patents, copyright and trademarks before its first line of code, and built in the phases its status names.

## How the list was made

- **Researched 2026-12-07** from public sources: the 2025–26 releases of DAWs (FL Studio 2025 to 2026.2; Splice Create, released 2026-11-05; Ableton Live 12.3, 12.4 and the Live 13 beta; Logic Pro 12.0–12.4 and 13.0; Cubase 16; Fender Studio Pro 8.2; Pro Tools 2026.4 and 2026.11; Bitwig Studio 6 and 6.1; Reason 14; the MPC 3 releases), headline plugin releases (Serum 2, Pro-Q 4.10, Pro-C 3), producer wishlists on forums, video lessons and posts about music production.
- **514 ideas** that Wavelyne did not already have or plan: each was checked against the roadmap, the product records, the app's feature coverage list and the earlier changelog studies, and 79 that were already built, planned or turned down were removed. Every idea is written here in our own words.
- **Other products are named only as plain facts** (where an idea was seen). No other product's feature name is used as the name of one of ours, no person is named, and nothing is quoted.
- **Inside the charter:** free, nothing phones home, no AI (no model and no inference), MIDI Master the only generator of music.

## How to read an entry

- **ID** (`W-001` …): fixed for good. A later round never renumbers.
- **Area**: the part of Wavelyne it belongs to.
- **Size**: S, M or L, a rough build size.
- **Legal pre-screen**: a first look, not a clearance.
  - **Low**: a long-standing public technique; no live claim known.
  - **Watch**: filings nearby; the note states the design line that keeps outside them.
  - **Held**: a known live patent or one of Wavelyne's design rules shapes it; the workaround is part of the design.
  - Every pick is then checked in full before any code (for round 1: `docs/legal/decisions-2026-12-07-picks.md`).
- **Status**: `picked, round N, date → Phase …`, or `not picked yet`.

## Rounds

| Round | Date | Picked | For | Phases |
|---|---|---|---|---|
| 1 | 2026-12-07 | 100 | `v1.0.0` | M20 (`v0.26.0`), M21 (`v0.27.0`), M22 (`v0.28.0`) |
| 2 | 2026-12-07 | 414 picked (400 tagged, 14 placed by the coding session) | `v2.0.0`–`v5.0.0` | Phases: written by the coding session |

Each later round of 100 (for `v2.0.0`, `v3.0.0` and on) marks its picks in this same file and adds its row here.

## By area

| Area | Candidates | Picked in round 1 | Picked in round 2 |
|---|---|---|---|
| [Arrangement](#arrangement) | 25 | 16 | 9 |
| [Clips](#clips) | 13 | 13 | 0 |
| [Piano roll](#piano-roll) | 18 | 18 | 0 |
| [Steps](#steps) | 7 | 6 | 1 |
| [Drums](#drums) | 9 | 9 | 0 |
| [Sampling](#sampling) | 11 | 5 | 6 |
| [Recording](#recording) | 12 | 6 | 6 |
| [Mixing](#mixing) | 32 | 13 | 19 |
| [Routing](#routing) | 4 | 4 | 0 |
| [Effects](#effects) | 14 | 10 | 4 |
| [Instruments](#instruments) | 7 | 0 | 7 |
| [Library](#library) | 24 | 0 | 24 |
| [Projects](#projects) | 15 | 0 | 15 |
| [Export](#export) | 9 | 0 | 9 |
| [Live](#live) | 12 | 0 | 12 |
| [Collaboration](#collaboration) | 11 | 0 | 11 |
| [Learning](#learning) | 26 | 0 | 26 |
| [Accessibility](#accessibility) | 4 | 0 | 4 |
| [Wellbeing](#wellbeing) | 5 | 0 | 5 |
| [Interface](#interface) | 18 | 0 | 18 |
| [Hardware](#hardware) | 20 | 0 | 20 |
| [Engine](#engine) | 8 | 0 | 8 |
| [Mastering](#mastering) | 7 | 0 | 7 |
| [Stage](#stage) | 9 | 0 | 9 |
| [Sheets](#sheets) | 8 | 0 | 8 |
| [Lessons](#lessons) | 4 | 0 | 4 |
| [Rooms](#rooms) | 11 | 0 | 11 |
| [Identity](#identity) | 2 | 0 | 2 |
| [MIDI Master link](#midi-master-link) | 2 | 0 | 2 |
| [Editing](#editing) | 34 | 0 | 34 |
| [Transport](#transport) | 4 | 0 | 4 |
| [Modulation](#modulation) | 14 | 0 | 14 |
| [Hosting](#hosting) | 4 | 0 | 4 |
| [Analysis](#analysis) | 11 | 0 | 11 |
| [Delivery](#delivery) | 21 | 0 | 21 |
| [Courses](#courses) | 7 | 0 | 7 |
| [Devices](#devices) | 23 | 0 | 23 |
| [Vocals](#vocals) | 6 | 0 | 6 |
| [Editors](#editors) | 5 | 0 | 5 |
| [Safety](#safety) | 5 | 0 | 5 |
| [Onboarding](#onboarding) | 5 | 0 | 5 |
| [Rights](#rights) | 4 | 0 | 4 |
| [Workflow](#workflow) | 8 | 0 | 8 |
| [Writing](#writing) | 9 | 0 | 9 |
| [Speed](#speed) | 2 | 0 | 2 |
| [Finishing](#finishing) | 5 | 0 | 5 |
| **All** | **514** | **100** | **414** |

Pre-screen: Low 443, Watch 38, Held 33. Size: S 372, M 131, L 11.

## Arrangement

### W-001 · Song versions in one project

**Area:** Arrangement · **Size:** L · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Keep a radio edit, a clean edit, an extended mix and an instrumental as named versions of the same song. Each version has its own section order and its own copy of the automation, and the original is never touched.

- *Seen in the field:* One of the most-asked features on DAW forums in 2025–26: deliver many edits of one song without many project files.
- *Who it helps:* Producers who sell beats and deliver edits for artists.
- *Pre-screen note:* Arrangement data only; no known claim on keeping versions of a song. *If a claim turns up:* If a claim turns up, versions become separate project copies linked by a manifest.
- *Full check, 2026-12-07:* Builds on the several arrangements Wavelyne already has; each version gains its own automation. (`docs/legal/decisions-2026-12-07-picks.md` § W-001)

### W-002 · Render every song version in one pass

**Area:** Arrangement · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Export each song version to its own file in one go, with the version's name in the file name, using a naming pattern you set.

- *Seen in the field:* Forum wishlists 2025–26 (render several arrangements at once with their names).
- *Who it helps:* Producers delivering clean and dirty versions to labels and DJs.
- *Pre-screen note:* Batch rendering is decades-old practice.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-002)

### W-003 · Fold or open every folder at once

**Area:** Arrangement · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

One key or menu item collapses every folder track, and another opens them all again.

- *Seen in the field:* Added in FL Studio 2026.
- *Who it helps:* Big beat projects with many grouped tracks.
- *Pre-screen note:* Generic UI.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-003)

### W-004 · To-do notes on the timeline

**Area:** Arrangement · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Pin a note to a moment in the song (*fix the hat here*, *add a riser*). Each note has a checkbox, shows up in a to-do list, and you can jump to it.

- *Seen in the field:* Widely asked for so mix notes stay inside the project instead of on paper.
- *Who it helps:* Producers finishing songs, and learners who leave themselves reminders.
- *Pre-screen note:* Generic annotation.
- *Full check, 2026-12-07:* Named in plain words, not another company's product name. (`docs/legal/decisions-2026-12-07-picks.md` § W-004)

### W-005 · Busy-ness strip

**Area:** Arrangement · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

A thin colour strip above the arrangement shows how many tracks are playing in each bar. It is counted from your own clips and notes, with no audio analysis.

- *Seen in the field:* Producers often say they can't see where an arrangement is too thin or too full.
- *Who it helps:* Arrangement learners; loop-to-song work.
- *Pre-screen note:* Counts clips and notes only.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-005)

### W-006 · Energy plan lane

**Area:** Arrangement · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

A lane where you draw the song's intended energy curve by hand, intro to drop to outro, as a plan to build against. It is only shown, never applied to the sound.

- *Seen in the field:* Common arrangement teaching method (an energy map before you arrange).
- *Who it helps:* Learners and producers stuck in a loop.
- *Pre-screen note:* Hand-drawn planning lane; nothing is analysed or generated.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-006)

### W-007 · Reference song outline

**Area:** Arrangement · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Load a song you admire, mark its sections yourself, and see its section lengths as a faint ghost row above your own arrangement, so you can compare structure.

- *Seen in the field:* Mapping a reference song's sections is one of the most common arrangement tips in video lessons.
- *Who it helps:* Learners studying form; producers matching a genre's structure.
- *Pre-screen note:* Sections are marked by hand; no audio analysis; the reference audio is never saved into the project.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-007)

### W-008 · Section-level zoom

**Area:** Arrangement · **Size:** M · **Legal pre-screen:** Held · **Status:** picked, round 1, 2026-12-07 → Phase M20

Zoom the arrangement out until each section is a single block, then drag the blocks to reorder the song right on the timeline.

- *Seen in the field:* Asked for by people who reorder songs often; similar to arranger tracks elsewhere.
- *Who it helps:* Fast song-form edits.
- *Pre-screen note:* Apple US 8,769,421 B2 (to 2030-12-05): no separate list of sections drives the view. This works directly on the timeline, as the 2026-12-07 decision allows. *If a claim turns up:* Without a zoom level: drag sections in their own lane (already the rule).
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-008)

### W-009 · DJ-friendly intro and outro

**Area:** Arrangement · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Adds 16 or 32 bars of beat-only intro and outro by copying the drum and bass tracks you choose, ready for DJ mixing.

- *Seen in the field:* DJs and labels routinely ask producers for an extended mix.
- *Who it helps:* Dance producers; beat sellers.
- *Pre-screen note:* Copies the user's own clips; nothing is generated.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-009)

### W-010 · Clean edit from marked words

**Area:** Arrangement · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Mark words in the Lyric Lane as explicit. The clean version then mutes, reverses or bleeps those spans on the vocal tracks, and only in that version.

- *Seen in the field:* Radio and clean edits are a constant chore for rap and pop producers.
- *Who it helps:* Hip-hop and pop producers delivering radio edits.
- *Pre-screen note:* The user marks the spans; nothing is speech-recognised.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-010)

### W-011 · Song length target

**Area:** Arrangement · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Set a target length, such as 2:45, and a readout shows how far over or under the arrangement is, section by section.

- *Seen in the field:* Streaming-era advice about shorter songs is all over YouTube and X.
- *Who it helps:* Pop and rap producers.
- *Pre-screen note:* Arithmetic only.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-011)

### W-012 · Play sections in a different order without moving clips

**Area:** Arrangement · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 1, 2026-12-07 → Phase M20

Type a play order for your sections (A A B A C). The song plays in that order without any clips moving, so you can audition a new form.

- *Seen in the field:* Arranger chains have been in other DAWs for years and are still requested in the rest.
- *Who it helps:* Trying song forms quickly.
- *Pre-screen note:* Close to the segment-outline family: the order is set on the section lane itself, never in a separate list that changes the view. *If a claim turns up:* Keep it as a typed play-order field on the transport only.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-012)

### W-013 · Sketch areas beside the song

**Area:** Arrangement · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Side areas next to the main arrangement for trying ideas. Drag sections in and out, and they share the same tracks and devices as the song.

- *Seen in the field:* Shipped in another DAW for years and still raved about.
- *Who it helps:* Writers who try alternate choruses and bridges.
- *Pre-screen note:* No known claim. *If a claim turns up:* If needed: a second arrangement inside the same project.
- *Full check, 2026-12-07:* Named in our own words, not another DAW's name for it. (`docs/legal/decisions-2026-12-07-picks.md` § W-013)

### W-014 · Metric modulation helper

**Area:** Arrangement · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

When you change tempo or time signature, choose *keep the pulse* and the new tempo is set so a chosen note value lasts as long as before.

- *Seen in the field:* Prog and film composers ask for this often.
- *Who it helps:* Composers and advanced learners.
- *Pre-screen note:* Arithmetic on the tempo map.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-014)

### W-015 · A song inside a song

**Area:** Arrangement · **Size:** L · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Place a whole other Wavelyne project as a single clip on a track. Edit it in its own tab, and the parent song updates.

- *Seen in the field:* Long loved in one DAW and asked for in others.
- *Who it helps:* Albums, medleys, film cues, big orchestral works.
- *Pre-screen note:* No known claim. *If a claim turns up:* If needed: a rendered audio stem that opens its source on double-click.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-015)

### W-016 · Audio and notes on one track

**Area:** Arrangement · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

A track that holds both audio clips and note clips, so a vocal and its guide melody, or a sample and its MIDI layer, live together.

- *Seen in the field:* Much loved in the DAWs that have it.
- *Who it helps:* Sample-based producers.
- *Pre-screen note:* No known claim.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-016)

### W-371 · Section snippets

**Area:** Arrangement · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Save a whole section (every track's clips and automation in that span) as a snippet, and drop it into another song.

- *Seen in the field:* Producers reuse intros, breakdowns and drops.
- *Who it helps:* Faster song building from your own past work.
- *Pre-screen note:* The user's own content.

### W-372 · Your transition kit

**Area:** Arrangement · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Save your own transitions (a riser, a fill, a filter sweep, a reverse) with their automation, and drop them between any two sections.

- *Seen in the field:* Transitions are a top arrangement topic.
- *Who it helps:* EDM and pop producers.
- *Pre-screen note:* The user's own content.

### W-373 · Song map print

**Area:** Arrangement · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A one-page printable song map: sections, bar counts, chords, tempo and key, for sessions and rehearsals.

- *Seen in the field:* Session players and bands want song maps.
- *Who it helps:* Bands and sessions.
- *Pre-screen note:* Layout of the user's own data.

### W-374 · Where am I in the section

**Area:** Arrangement · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A large readout while recording or playing: *Verse 1 · bar 3 of 8*, readable from across the room.

- *Seen in the field:* Performers recording alone ask for this.
- *Who it helps:* Solo recording.
- *Pre-screen note:* UI.

### W-375 · Section-by-track play grid

**Area:** Arrangement · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A grid of sections against tracks. Click a cell to mute or unmute that track's clips in that section, as a fast arrangement sketch.

- *Seen in the field:* Muting by section is how many producers arrange from a loop.
- *Who it helps:* Loop-to-song arranging.
- *Pre-screen note:* Close to the segment-outline family. The grid changes clip mutes only and never navigates or redraws the timeline's segments (Apple US 8,769,421 B2). *If a claim turns up:* A per-clip mute shortcut on the timeline.

### W-376 · Loop to song length

**Area:** Arrangement · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Copy a loop out to a song length you choose, with section markers placed every 8 or 16 bars, ready for you to arrange by muting.

- *Seen in the field:* Loop-to-song is the number-one beginner struggle.
- *Who it helps:* Beginners stuck on an 8-bar loop.
- *Pre-screen note:* It copies the user's clips only. The owner decides whether placing markers counts as generating (it creates no music). *If a claim turns up:* Copies only, with no markers.

### W-493 · Count bars between two points

**Area:** Arrangement · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Drag between two points on the ruler to see the bars, beats and seconds between them.

- *Seen in the field:* A small, constant need.
- *Who it helps:* Arranging and editing.
- *Pre-screen note:* UI.

### W-494 · Insert bars at a section start

**Area:** Arrangement · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Add or remove bars at the start of any section across every track, with automation and markers kept in time.

- *Seen in the field:* A basic arrangement edit people do often.
- *Who it helps:* Arranging.
- *Pre-screen note:* Generic time insert at a section boundary.

### W-495 · Arrangement thumbnails in the project list

**Area:** Arrangement · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Recent projects show a tiny picture of their arrangement (track colours and sections) so you can recognise songs.

- *Seen in the field:* Visual recognition of projects is a common wish.
- *Who it helps:* Producers with many projects.
- *Pre-screen note:* Generic.

## Clips

### W-017 · Phase nudge with a live sum meter

**Area:** Clips · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Nudge one clip by single samples while a meter shows how loud it sums with another clip. The loudest sum is the best phase.

- *Seen in the field:* Asked for on forums (a fine nudge for phase alignment).
- *Who it helps:* Multi-mic drums, bass DI with amp, layered kicks.
- *Pre-screen note:* Manual nudge plus level metering; no automatic alignment.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-017)

### W-018 · Freeze a time range only

**Area:** Clips · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Print just a chosen span of the song, such as a heavy chorus, to a temporary cache so it plays light. Undo it at any time.

- *Seen in the field:* Asked for on forums (pre-render a timeline region).
- *Who it helps:* Big projects on modest laptops.
- *Pre-screen note:* Rendering and caching.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-018)

### W-019 · Waveforms coloured by frequency

**Area:** Clips · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Waveforms shaded by their frequency content: lows warm, highs cool. You can see a kick or a hat at a glance.

- *Seen in the field:* Standard in DJ software and loved by producers who DJ.
- *Who it helps:* Chopping, editing and arranging by eye.
- *Pre-screen note:* Band-energy colouring is long-standing DJ-software practice. *If a claim turns up:* If a claim turns up, colour by three fixed filter bands only.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-019)

### W-020 · Layer clip

**Area:** Clips · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Drop several audio files on one clip so they play together as a single clip, each with its own level, offset and pitch.

- *Seen in the field:* Layering kicks and snares is one of the most common beat-making steps.
- *Who it helps:* Beat makers layering drums.
- *Pre-screen note:* Mixing several files together.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-020)

### W-021 · Replace a sample everywhere it's used

**Area:** Clips · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Swap one sample for another in every clip and pad that uses it, keeping each clip's edits (start, fades, gain, pitch).

- *Seen in the field:* Asked for in several DAW wishlists.
- *Who it helps:* Trying kick or snare alternatives across a whole beat.
- *Pre-screen note:* Generic editing.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-021)

### W-022 · Place a clip at a typed time

**Area:** Clips · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Type an exact bar, beat or timecode and the selected clip lands there, by its start, its end or a sync point.

- *Seen in the field:* A post-production staple that music DAWs lack.
- *Who it helps:* Sound-to-picture, podcasts, precise edits.
- *Pre-screen note:* Generic editing.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-022)

### W-023 · Jump to the next hit

**Area:** Clips · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

A key that moves the cursor to the next hit (onset) inside the selected audio. Shift extends the selection.

- *Seen in the field:* A post-production staple; asked for by beat chopper users.
- *Who it helps:* Fast chopping and editing by keyboard (also helps keyboard-only users).
- *Pre-screen note:* Onset finding only describes the audio and changes nothing (outside the audio-event gain family by the 2026-12-05 reading).
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-023)

### W-024 · Overlapping clips shown as layers

**Area:** Clips · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

When clips overlap on a track, show them as stacked thin layers so you can see and pick the hidden one.

- *Seen in the field:* Free item positioning in another DAW; a common wish elsewhere.
- *Who it helps:* Layering and comping by hand.
- *Pre-screen note:* Display.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-024)

### W-025 · Resize or stretch, told apart

**Area:** Clips · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

The pointer shows a different cursor for resizing a clip and for stretching it, and holding a key swaps between the two.

- *Seen in the field:* Added in FL Studio 2026.
- *Who it helps:* Fewer accidental stretches.
- *Pre-screen note:* UI.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-025)

### W-026 · Pan and pitch shown on the clip

**Area:** Clips · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

When a clip's pan or pitch is not at default, its title bar shows it (for example *+3 st, L20*).

- *Seen in the field:* Added in FL Studio 2026.
- *Who it helps:* Seeing hidden changes at a glance.
- *Pre-screen note:* UI.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-026)

### W-027 · Loop point finder

**Area:** Clips · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

In the sampler or clip editor, suggests loop points where the two ends join most smoothly. You hear it and accept it.

- *Seen in the field:* Standard in hardware samplers; asked for in DAW samplers.
- *Who it helps:* Making sustained instruments from your own recordings.
- *Pre-screen note:* Correlation-based loop finding goes back to 1990s samplers. *If a claim turns up:* Manual loop points with zero-crossing snap only.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-027)

### W-028 · Trim silence when importing one-shots

**Area:** Clips · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

An import option that trims leading and trailing silence and adds tiny fades to every one-shot as it comes in.

- *Seen in the field:* A sample-library chore people complain about often.
- *Who it helps:* Beat makers building kits.
- *Pre-screen note:* Fixed threshold trim on import (a level against a fixed threshold, outside the event-gain family).
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-028)

### W-029 · Mono where the source is mono

**Area:** Clips · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Detects clips whose left and right channels are identical and offers to store them as mono, which halves the disk use.

- *Seen in the field:* Asked for on forums (make a sample mono).
- *Who it helps:* Tidier, lighter projects.
- *Pre-screen note:* Sample comparison only.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-029)

## Piano roll

### W-030 · Three-zone velocity click

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Click the bottom, middle or top third of a note to set it soft, medium or hard (three values you choose). Fast, consistent dynamics without a velocity lane.

- *Seen in the field:* A 2026 KVR thread asked for exactly this.
- *Who it helps:* Drums and quick melodic dynamics.
- *Pre-screen note:* UI gesture.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-030)

### W-031 · Your own names on the piano keys

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Rename any key in the roll (*Kick*, *Rim*, *Vox chop 3*) and save the names as label sets you can reuse per instrument.

- *Seen in the field:* Added in FL Studio 2026.
- *Who it helps:* Sample kits and chops played from the roll.
- *Pre-screen note:* UI.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-031)

### W-032 · Strum a chord

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Spread the notes of each selected chord in time, up or down, by a set amount and curve, for a guitar or harp feel.

- *Seen in the field:* Added in Cubase 16 (2026); common in other DAWs' MIDI tools.
- *Who it helps:* Programmed guitar, keys and pads.
- *Pre-screen note:* Timing offsets on the user's notes; long public practice.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-032)

### W-033 · Your own controller names

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Name MIDI controller numbers per instrument (*CC 74 = Brightness*) so lanes and menus show your words.

- *Seen in the field:* Added in Cubase 16 (2026).
- *Who it helps:* Hardware synth and orchestral library users.
- *Pre-screen note:* UI.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-033)

### W-034 · Voicing buttons

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

On a selected chord: invert up or down, drop-2, drop-3, spread, close. Each is one click and undoable.

- *Seen in the field:* Voicing tools are a staple of chord plugins producers rave about.
- *Who it helps:* Keys players and learners.
- *Pre-screen note:* Long-established music theory moves on the user's own notes.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-034)

### W-035 · Phrase brush

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Capture a short phrase you made, then paint it repeatedly as you drag across the roll. It snaps to the grid and is transposed to where you drag.

- *Seen in the field:* A drawing tool in the spirit of stamp and pattern brushes that producers love.
- *Who it helps:* Fast hat patterns, ostinatos and fills from your own phrase.
- *Pre-screen note:* A copy tool for the user's own notes; it creates nothing new.
- *Full check, 2026-12-07:* Renamed: the old word is a live trademark for synthesizers. (`docs/legal/decisions-2026-12-07-picks.md` § W-035)

### W-036 · Tidy notes

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

One click: remove exact duplicates, trim overlapping notes of the same pitch, delete notes shorter than a threshold, and join tied fragments. You see a report first.

- *Seen in the field:* A common complaint after recording from keyboards.
- *Who it helps:* Clean MIDI for sheets, the stage and lessons.
- *Pre-screen note:* Editing.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-036)

### W-037 · Playable range shading

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Shade the roll's keys that the track's instrument can't really play (a violin below G3, a flute above C7), using each instrument's range.

- *Seen in the field:* Orchestral composers ask for this constantly.
- *Who it helps:* Writing parts the stage and sheets can show truthfully.
- *Pre-screen note:* Instrument ranges are public knowledge.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-037)

### W-038 · Velocity shaper

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Draw a curve over the selection and every note's velocity follows it: a crescendo, an accent pattern or a fade.

- *Seen in the field:* MIDI transformation tools added across DAWs in 2024–26.
- *Who it helps:* Expressive programmed parts.
- *Pre-screen note:* Editing.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-038)

### W-039 · Speed curve over a selection

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 1, 2026-12-07 → Phase M21

Draw how a MIDI selection speeds up or slows down. Note starts and lengths are moved to follow the curve, for rubato.

- *Seen in the field:* Added to several DAWs' MIDI tools in 2024–26.
- *Who it helps:* Expressive piano and film parts.
- *Pre-screen note:* Design rule D21: MIDI only, never an audio clip's own tempo ramp. *If a claim turns up:* Already scoped to MIDI.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-039)

### W-040 · Rotate pitches or rhythms

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 1, 2026-12-07 → Phase M21

Keep a selection's rhythm and rotate or reverse its pitches, or keep the pitches and rotate the rhythm, by a fixed rule (nothing random). Variations made from your own notes.

- *Seen in the field:* MIDI transformations of this kind are trending in 2025–26.
- *Who it helps:* Writers looking for a variation of their own idea.
- *Pre-screen note:* Generator rule: it reorders the user's own notes and creates none; the owner decides whether that counts as generating. *If a claim turns up:* Rotation only, no reversal.
- *Full check, 2026-12-07:* Deterministic only: nothing is drawn at random. (`docs/legal/decisions-2026-12-07-picks.md` § W-040)

### W-041 · LFO painted onto note properties

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Apply a wave shape (sine, triangle, saw) across the selection's velocity, pan or fine pitch, or a seeded random shape across velocity or pan.

- *Seen in the field:* A long-loved tool in one beat-making DAW's piano roll.
- *Who it helps:* Hats, arps and movement.
- *Pre-screen note:* Editing.
- *Full check, 2026-12-07:* The random shape never reaches pitch. (`docs/legal/decisions-2026-12-07-picks.md` § W-041)

### W-042 · Fold notes into a range

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Every selected note outside a range you set is moved by octaves until it fits. Keeps a bass line in the bass, or a melody in a singer's range.

- *Seen in the field:* A long-loved piano-roll tool in one DAW.
- *Who it helps:* Quick fixes for range.
- *Pre-screen note:* Editing.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-042)

### W-043 · Fill every Nth step

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Fill a row with notes every 2, 3, 4… steps, starting at an offset you choose.

- *Seen in the field:* A long-loved step tool in one beat-making DAW.
- *Who it helps:* Quick hats and percussion.
- *Pre-screen note:* A drawing tool.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-043)

### W-044 · Spray notes

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Hold the pointer and notes appear at the grid rate where it moves, like an airbrush. Velocity follows the pointer's speed.

- *Seen in the field:* Added in Bitwig Studio 6 (2026).
- *Who it helps:* Rolls, glitchy hats and textures.
- *Pre-screen note:* A drawing tool.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-044)

### W-045 · Scale-degree labels

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 1, 2026-12-07 → Phase M21

Rows labelled by scale degree (1, b3, 5…) of the key you set, as well as by note name.

- *Seen in the field:* Learners ask for this so they can think in keys.
- *Who it helps:* Theory learning while producing.
- *Pre-screen note:* Shows one track against its own key only. Never a harmony indicator between two parts (Mixed In Key US 12,300,203 B2). *If a claim turns up:* Scale degrees only, no chord-tone mode.
- *Full check, 2026-12-07:* The chord-tone mode is left out: a live patent claims a chord-tone display between a part and the chord track. (`docs/legal/decisions-2026-12-07-picks.md` § W-045)

### W-046 · Microtonal tunings from tuning files

**Area:** Piano roll · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Load .scl or .tun tuning files for the whole project or per track. The roll shows the tuning's notes and hosted plugins get matching pitch bend.

- *Seen in the field:* Tuning systems arrived in major DAWs recently and draw a passionate niche.
- *Who it helps:* World music, experimental and educational use.
- *Pre-screen note:* Scala files are a decades-old open format.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-046)

### W-047 · Note range splitter

**Area:** Piano roll · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

A MIDI device that sends notes below and above a split point to different instruments or channels.

- *Seen in the field:* A standard live-keyboard need.
- *Who it helps:* Keyboard players: bass in the left hand, pad in the right.
- *Pre-screen note:* Generic.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-047)

## Steps

### W-048 · Per-step sound changes

**Area:** Steps · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 1, 2026-12-07 → Phase M21

Any step can change the instrument's settings for that step only, such as a filter, pitch, decay or sample, without automation lanes. A step can also change a setting without playing a note.

- *Seen in the field:* The most-loved trick of hardware groovebox sequencers; wished for in DAWs on forums.
- *Who it helps:* Beat makers who want movement inside a pattern.
- *Pre-screen note:* Per-step parameter changes are long-standing groovebox practice; claims to be searched at the check. *If a claim turns up:* Fallback: steps write ordinary automation points under the hood.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-048)

### W-049 · Step micro-timing

**Area:** Steps · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Nudge any step ahead of or behind the grid in 1/384 steps, drawn as a small offset marker on the step.

- *Seen in the field:* A groovebox staple.
- *Who it helps:* Off-grid feel inside a step pattern.
- *Pre-screen note:* Generic.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-049)

### W-050 · Step modulator

**Area:** Steps · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

A modulator that steps through values you draw (1–64 steps, tempo-synced, with glide) on any parameter.

- *Seen in the field:* Popular modulator in modern DAWs and synths.
- *Who it helps:* Rhythmic filter, pan and pitch movement.
- *Pre-screen note:* Classic step sequencing of a parameter.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-050)

### W-051 · Accent and glide rows

**Area:** Steps · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Bass and synth steps gain accent and glide rows, so a step can hit harder or slide into the next note: classic acid-line programming.

- *Seen in the field:* Acid revival content is everywhere on YouTube.
- *Who it helps:* Acid house, techno, trap 808 slides.
- *Pre-screen note:* The hardware it comes from is decades old; no model names used.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-051)

### W-052 · Tuplets per row

**Area:** Steps · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

One row can run in triplets or quintuplets against another's sixteenths, so you see the polyrhythm on the grid.

- *Seen in the field:* Polyrhythm content is popular with learners.
- *Who it helps:* Afrobeat, jazz and drill patterns.
- *Pre-screen note:* Generic.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-052)

### W-053 · Pattern chains with repeats

**Area:** Steps · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Chain patterns in the Pattern Rack as A×2 B×1 A×2 C×4, and play the chain as one.

- *Seen in the field:* A groovebox staple; asked for in step-based DAWs.
- *Who it helps:* Sketching a beat's form before arranging.
- *Pre-screen note:* Generic.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-053)

### W-502 · Step input from the typing keyboard with chords

**Area:** Steps · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

In the Pattern Rack and roll, type notes or whole chords from the computer keyboard into steps, advancing automatically.

- *Seen in the field:* Laptop beat makers ask for this.
- *Who it helps:* Laptop producers.
- *Pre-screen note:* Generic.

## Drums

### W-054 · One sound, sixteen steps

**Area:** Drums · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Spread one sample over 16 pads, each a step of tune, filter, decay or level. You play the variation by pad.

- *Seen in the field:* A beat-making staple from classic samplers.
- *Who it helps:* Finger drummers; sub-bass melodies on pads.
- *Pre-screen note:* Long-standing; plain name, no maker's feature name.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-054)

### W-055 · Rudiments on a pad

**Area:** Drums · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Set a pad to play a flam, drag, ruff or roll from one hit, with the spacing and accent pattern you set.

- *Seen in the field:* Added to a hardware sampler platform in 2025 (drum articulations).
- *Who it helps:* Realistic programmed drums.
- *Pre-screen note:* Rudiments are centuries-old drum technique.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-055)

### W-056 · Tune the kick to the key

**Area:** Drums · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 1, 2026-12-07 → Phase M21

Reads a one-shot's pitch and offers to transpose it to the nearest note of the song's key (which you set).

- *Seen in the field:* Tuning the kick and the sub to the key is one of the most-watched production tips.
- *Who it helps:* Hip-hop and trap.
- *Pre-screen note:* Pitch read with YIN (searched clear). Tunes to a key number, never to another recording (D16). Key detection is never used. *If a claim turns up:* Show the pitch and let the user transpose by hand.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-056)

### W-057 · Riser to the downbeat

**Area:** Drums · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Pick a crash or swell. It is reversed, faded and placed so its end lands exactly on the next downbeat or marker.

- *Seen in the field:* A classic transition trick taught in countless videos.
- *Who it helps:* EDM, pop and trap transitions.
- *Pre-screen note:* Editing.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-057)

### W-058 · Layer aligner for one-shots

**Area:** Drums · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Line up layered drum one-shots by their first peak, with a polarity flip and a live sum readout to pick the punchiest blend.

- *Seen in the field:* Layering kicks and snares is a top beat-making topic.
- *Who it helps:* Punchy layered drums.
- *Pre-screen note:* Alignment by peak and manual sum readout; no audio-to-audio pitch matching. *If a claim turns up:* Manual nudge only.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-058)

### W-059 · See the duck on the bass

**Area:** Drums · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

When a track is ducked by another, draw the gain reduction as a shaded curve over its clips, so you see the pump.

- *Seen in the field:* Sidechain visualisation is one of the most-wanted mixing aids.
- *Who it helps:* Learning and checking sidechain.
- *Pre-screen note:* Display of an existing gain.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-059)

### W-060 · Hit and tail split

**Area:** Drums · **Size:** M · **Legal pre-screen:** Held · **Status:** picked, round 1, 2026-12-07 → Phase M21

A device that splits a sound into its hit and its tail on two outputs, so each can be treated (reverb only the tail, saturate only the hit).

- *Seen in the field:* A new plugin in FL Studio 2026, and a much-loved effect type.
- *Who it helps:* Drum and percussion design.
- *Pre-screen note:* The split is a continuous fast/slow envelope ratio that marks no events (outside the Dolby audio-event family to 2027/2029), never a spectral-peak split (D10). *If a claim turns up:* A crossover of two envelope followers only.
- *Full check, 2026-12-07:* Built as a new mode of Wavelyne Transient Split, not a second device. (`docs/legal/decisions-2026-12-07-picks.md` § W-060)

### W-061 · Drum bus multi-effect

**Area:** Drums · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

One device for a drum group: low-end boom tuned to a note, crunch, transient emphasis, a compressor and a soft clipper, each with one knob.

- *Seen in the field:* Drum-chain plugins were 2026 additions in two DAWs.
- *Who it helps:* Fast drum glue for beat makers.
- *Pre-screen note:* Each block is a long-standing technique; transient part as above.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-061)

### W-062 · Velocity layers sorted by loudness

**Area:** Drums · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M21

Drop several takes of a hit and they are sorted into velocity layers by measured loudness.

- *Seen in the field:* Added in a 2025 DAW update (zones by level).
- *Who it helps:* Building realistic multi-velocity drums.
- *Pre-screen note:* Loudness measurement plus sorting. *If a claim turns up:* Manual layer assignment.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-062)

## Sampling

### W-063 · Record the computer's sound

**Area:** Sampling · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Record what the computer itself is playing into a track, through the operating system's own capture: for example a sound from a video call, or from a web tool you own the rights to.

- *Seen in the field:* Producers ask for this constantly. It usually needs a third-party virtual audio driver.
- *Who it helps:* Grabbing sounds without extra software.
- *Pre-screen note:* The operating system's own capture (Windows, macOS and Linux each have one). What is recorded is the user's responsibility, and a notice says so; protected content is never captured.
- *Full check, 2026-12-07:* Renamed: the old word is a live trademark for audio-routing software. (`docs/legal/decisions-2026-12-07-picks.md` § W-063)

### W-064 · Bounce to a pad

**Area:** Sampling · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M20

Render a sound, effects and tail included, straight onto an empty pad of the drum device.

- *Seen in the field:* Common resampling request.
- *Who it helps:* Sound designers and beat makers.
- *Pre-screen note:* Rendering.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-064)

### W-065 · Scratch a sample

**Area:** Sampling · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v2.0.0–v5.0.0 (placed by the coding session)

Move a sample back and forth with the mouse, a controller wheel or a jog wheel like a record, and record the result as a clip.

- *Seen in the field:* Turntablism is having a moment on social media.
- *Who it helps:* Hip-hop producers.
- *Pre-screen note:* Generic varispeed playback; DJ-vinyl-control patents to be searched at the check. *If a claim turns up:* Record the scratch as varispeed automation on a sampler.

### W-066 · Vocal chop maker

**Area:** Sampling · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 1, 2026-12-07 → Phase M20

Cuts a vocal at its phrase gaps and syllable onsets, maps the chops to pads, and adds tiny fades.

- *Seen in the field:* Vocal chops are a core modern-pop and EDM technique.
- *Who it helps:* Pop, EDM, future bass.
- *Pre-screen note:* Slices are cut, never classified (the Sunhouse rule); onsets only describe and never change gain (outside the Dolby event family). *If a claim turns up:* Grid slicing plus manual nudge.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-066)

### W-067 · Loop player instrument

**Area:** Sampling · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 1, 2026-12-07 → Phase M20

Each key plays a loop or a slice of one, and modifier keys change it while you hold them (half speed, reverse, filter, stutter).

- *Seen in the field:* Loop-player instruments are among the most-raved plugins of recent years.
- *Who it helps:* Fast idea starting from loops.
- *Pre-screen note:* Loop-instrument maker patents to be searched at the check. *If a claim turns up:* Plain key-mapped loops without modifier keys.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-067)

### W-068 · Read loop formats with tempo

**Area:** Sampling · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 1, 2026-12-07 → Phase M20

Import loops that carry tempo and slice metadata in their file chunks, with the tempo honoured on drop.

- *Seen in the field:* Asked for by people with old loop libraries.
- *Who it helps:* Using old libraries.
- *Pre-screen note:* Only openly documented chunks. Proprietary sliced-loop formats are left out (their SDK is the maker's). *If a claim turns up:* Plain WAV with the tempo typed in.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-068)

### W-345 · Chop recorder

**Area:** Sampling · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Play chops on pads and record the performance straight to a new audio clip (not only MIDI), effects included.

- *Seen in the field:* Resampling chop performances is a classic hardware-sampler favourite.
- *Who it helps:* Sample flippers.
- *Pre-screen note:* Rendering.

### W-346 · Sample flip view

**Area:** Sampling · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A focused view for flipping one sample: the waveform on top, pads below, slices, key and tempo, and a quick arrange strip.

- *Seen in the field:* Sample flipping is a core beat-making genre.
- *Who it helps:* Sample-based producers.
- *Pre-screen note:* UI over existing tools.

### W-347 · Half-time and double-time buttons

**Area:** Sampling · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Buttons on a clip or pad that halve or double its speed (with or without pitch), synced to the tempo.

- *Seen in the field:* A beat-making staple.
- *Who it helps:* Quick flips.
- *Pre-screen note:* Generic.

### W-348 · Duplicate cleanup report

**Area:** Sampling · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Find exact duplicate files (same audio, different names or folders) across your libraries, and free the space safely.

- *Seen in the field:* Sample hoarders need this.
- *Who it helps:* Library cleanup.
- *Pre-screen note:* Content hashing.

### W-503 · Sample start finder

**Area:** Sampling · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0–v5.0.0 (placed by the coding session)

Snaps a sample's start to just before its first sound, so pads trigger tight with no silent lead-in.

- *Seen in the field:* Loose sample starts are a common timing problem.
- *Who it helps:* Tight drums and chops.
- *Pre-screen note:* A level against a fixed threshold; it trims and changes no gain over time. *If a claim turns up:* Manual start with a zoomed view.

## Recording

### W-069 · Take colours across tracks

**Area:** Recording · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

Take 3 is the same colour on every track of a multi-mic recording, so a comp across the drum kit is easy to follow.

- *Seen in the field:* Added in Pro Tools 2026.11.
- *Who it helps:* Drums, ensembles, multi-mic.
- *Pre-screen note:* UI.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-069)

### W-070 · Input sets

**Area:** Recording · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

Save a group of armed inputs (*Drum kit 8 mics*, *Vocal + DI*) and arm the whole set with one click.

- *Seen in the field:* Studio users ask for this often.
- *Who it helps:* Home studios with several setups.
- *Pre-screen note:* Generic.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-070)

### W-071 · Talkback

**Area:** Recording · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

Hold a key and your mic goes to the performers' cue mixes only, never to the recording.

- *Seen in the field:* A studio staple.
- *Who it helps:* Recording other people.
- *Pre-screen note:* Generic.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-071)

### W-072 · Rehearsal headroom check

**Area:** Recording · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

Record-arm and play a rehearsal pass. Wavelyne reports the loudest peak and the average level, and tells you how far to turn your interface's gain. It never changes the gain itself.

- *Seen in the field:* Gain-staging confusion is a top beginner topic.
- *Who it helps:* Beginners and home vocal recording.
- *Pre-screen note:* Metering against a fixed target, which is a continuous level function.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-072)

### W-073 · Phone voice memo import

**Area:** Recording · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 1, 2026-12-07 → Phase M22

Import voice memos from your phone: WAV, FLAC, Opus and lossless ALAC (a phone recorder's lossless setting) open directly. AAC is not decoded.

- *Seen in the field:* AAC/M4A import was added in a 2026 DAW update.
- *Who it helps:* Writers capturing ideas on the go.
- *Pre-screen note:* AAC sits in a paid patent pool, which the rule forbids. Decoding only through the operating system's own decoder, and only if the owner rules that the OS's licence covers it. *If a claim turns up:* A guide on exporting memos as WAV or FLAC from the phone; Wavelyne reads WAV, FLAC and Opus natively.
- *Full check, 2026-12-07:* No AAC: it sits in a paid patent pool. (`docs/legal/decisions-2026-12-07-picks.md` § W-073)

### W-074 · A punch-in for each lyric line

**Area:** Recording · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

Click a line in the Lyric Lane and the loop and punch range jump to that line, with a pre-roll.

- *Seen in the field:* Vocal producers ask for faster line-by-line recording.
- *Who it helps:* Vocal sessions.
- *Pre-screen note:* Generic.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-074)

### W-441 · Vocal booth view

**Area:** Recording · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

A big, simple recording screen for the singer: lyrics, a countdown, a take counter, input meters and a single record button, on a second screen or tablet.

- *Seen in the field:* Producers recording artists want a performer-facing view.
- *Who it helps:* Home studios recording artists.
- *Pre-screen note:* UI over existing parts.

### W-442 · Take counter and take notes

**Area:** Recording · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Each take shows its number and a one-tap note (*good energy*, *pitchy end*) written while recording.

- *Seen in the field:* Engineers keep take notes on paper.
- *Who it helps:* Faster comping.
- *Pre-screen note:* UI.

### W-443 · Latency-safe monitoring warning

**Area:** Recording · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Warns when monitoring through plugins adds noticeable delay, and offers the low-latency path in one click.

- *Seen in the field:* Latency confusion is a top beginner problem.
- *Who it helps:* Beginners recording vocals.
- *Pre-screen note:* Generic.

### W-444 · Silence-skipping record

**Area:** Recording · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v5.0.0

An option to record only while sound is present (above a level you set), with a pre-roll buffer, for long jam sessions.

- *Seen in the field:* Long-session recording request.
- *Who it helps:* Jams and rehearsals.
- *Pre-screen note:* A level against a fixed threshold that changes no gain (recording only). Event-family claims are read at the check. *If a claim turns up:* Record everything, then strip silence (already planned).

### W-500 · Input monitoring per take lane

**Area:** Recording · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Hear a chosen earlier take while recording a new one (for doubles), on a take lane, without un-muting the track.

- *Seen in the field:* Recording doubles is a daily vocal task.
- *Who it helps:* Vocal doubles.
- *Pre-screen note:* Generic.

### W-501 · Record a reference guide first

**Area:** Recording · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

One click records a quick guide take on a dedicated guide track, which is muted automatically in exports.

- *Seen in the field:* Guide vocals and guitars are standard.
- *Who it helps:* Recording sessions.
- *Pre-screen note:* Generic.

## Mixing

### W-075 · Dim solo

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

Soloing turns the other tracks down by an amount you set instead of muting them, so you hear the part in context.

- *Seen in the field:* Added in Fender Studio Pro 8.2 (2026).
- *Who it helps:* Mixing in context.
- *Pre-screen note:* Generic monitoring.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-075)

### W-076 · Every copy of a device, in one window

**Area:** Mixing · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 1, 2026-12-07 → Phase M22

Open one window that shows every instance of a device across the project (say, all the EQs), each live and editable, with search and jump.

- *Seen in the field:* The headline of a top EQ plugin's 2024–26 versions.
- *Who it helps:* Mixing many tracks from one place.
- *Pre-screen note:* Plugin-maker patents on a multi-instance view to be searched at the check. *If a claim turns up:* A list with one editor at a time instead of all live.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-076)

### W-077 · Strip width per strip

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

Drag any mixer strip wider or narrower, so important strips can be big.

- *Seen in the field:* A wish voiced in a mixing magazine column.
- *Who it helps:* Mixing on small screens.
- *Pre-screen note:* UI.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-077)

### W-078 · One-click gain staging

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

Sets every track's input trim so its loudest part sits at a level you choose. Faders and the mix balance stay where they are.

- *Seen in the field:* Gain staging is a top mixing-tutorial topic.
- *Who it helps:* Beginners and messy imported projects.
- *Pre-screen note:* A fixed numeric target the producer sets; no genre or name mapped to settings (Landr rule). *If a claim turns up:* Show a suggested trim per track; the producer applies it.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-078)

### W-079 · What's clipping the master

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

When the master overs, a badge points to the tracks that contribute most at that moment.

- *Seen in the field:* Common beginner question.
- *Who it helps:* Learners and fast troubleshooting.
- *Pre-screen note:* Level metering.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-079)

### W-080 · Level-matched A/B of two mix states

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

Store mix A and mix B, then flip between them with the louder one turned down to match, so loudness doesn't fool you.

- *Seen in the field:* A/B with level matching is a top mixing tip.
- *Who it helps:* Honest mix decisions.
- *Pre-screen note:* Integrated-loudness matching (BS.1770, public). *If a claim turns up:* Manual trim matching.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-080)

### W-081 · Favourite devices on an empty slot

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

Clicking an empty insert slot shows your favourite devices first. Alt-click opens the full list.

- *Seen in the field:* Added in FL Studio 2026.2.
- *Who it helps:* Speed.
- *Pre-screen note:* UI.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-081)

### W-082 · Tidy the project

**Area:** Mixing · **Size:** M · **Legal pre-screen:** Held · **Status:** picked, round 1, 2026-12-07 → Phase M22

One action: delete empty tracks, park muted ones, number unnamed tracks by their sound file, colour tracks by kind, group related tracks, and save as a new copy. You see a preview first.

- *Seen in the field:* Asked for in a 2026 KVR wishlist.
- *Who it helps:* Imported and old projects.
- *Pre-screen note:* Colour by track kind only, never by a name mapped to settings (Landr rule). *If a claim turns up:* Each step a separate command.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-082)

### W-083 · Mix stage map

**Area:** Mixing · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v2.0.0–v5.0.0 (placed by the coding session)

Every track shown as a dot on a pan-by-depth stage. Drag a dot to set pan and level, with a hint for front and back.

- *Seen in the field:* Visual mixers are popular in mixing suites.
- *Who it helps:* Visual thinkers and learners.
- *Pre-screen note:* Mixing-suite patents on a visual mixer to be searched at the check. *If a claim turns up:* A read-only map; adjust on the strips.

### W-084 · Monitor section

**Area:** Mixing · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

A control-room panel: speaker set A/B, sub on or off, dim, mono, left or right only, mute, a reference level, and monitor-only correction.

- *Seen in the field:* A pro-studio staple most DAWs leave to hardware.
- *Who it helps:* Home studios with two speaker pairs.
- *Pre-screen note:* Generic.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-084)

### W-085 · Effects that are never printed

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v2.0.0

A place in the monitor path for effects you hear but never export (a room correction or a check filter).

- *Seen in the field:* A listen-only bus from another DAW, widely praised.
- *Who it helps:* Safe monitoring corrections.
- *Pre-screen note:* Correction only from the producer's own curve file (Sonarworks rule of 2026-12-05). *If a claim turns up:* Already scoped.

### W-086 · Turn an insert into a send

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

Right-click a reverb or delay on a track and move it to a new return, with the send set to keep the same sound.

- *Seen in the field:* Common mixing chore.
- *Who it helps:* Cleaner sessions.
- *Pre-screen note:* Generic.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-086)

### W-087 · Meter bridge

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

A big, resizable wall of meters for every track and bus, for a second screen.

- *Seen in the field:* Studios love meter walls.
- *Who it helps:* Tracking and mixing.
- *Pre-screen note:* Generic.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-087)

### W-088 · Separate undo for the mixer

**Area:** Mixing · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

Undo mixer moves without undoing edits, and the other way round.

- *Seen in the field:* A pro DAW feature asked for elsewhere.
- *Who it helps:* Mixing safely while editing.
- *Pre-screen note:* Generic.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-088)

### W-089 · Smooth bypass

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

Bypassing any device crossfades over a few milliseconds, so there are never clicks.

- *Seen in the field:* Asked for in plugin forums.
- *Who it helps:* Clean live and automated bypass.
- *Pre-screen note:* Generic.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-089)

### W-377 · Bus starter set

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

One click adds a drum bus, a music bus, a vocal bus and two reverb and one delay returns, routed and named, with an undo.

- *Seen in the field:* Session-setup chore.
- *Who it helps:* Faster mix setup.
- *Pre-screen note:* Templating.

### W-378 · Returns named by their effect

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

New return tracks take the name of their first device (*Plate*, *1/4 Delay*) unless you rename them.

- *Seen in the field:* Small tidiness request.
- *Who it helps:* Tidy mixers.
- *Pre-screen note:* UI.

### W-379 · Mute groups

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Group tracks so that muting one mutes or unmutes the others (or mutes its opposites), for A/B arrangements.

- *Seen in the field:* A console staple.
- *Who it helps:* A/B arrangement tests.
- *Pre-screen note:* Generic.

### W-402 · Insert slots without a limit

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Add as many device slots per track as you need, with the default count for new tracks set in Settings.

- *Seen in the field:* A 2026 beat-making DAW update raised its slot limit.
- *Who it helps:* Heavy chains.
- *Pre-screen note:* UI.

### W-403 · Gain-reduction history on every compressor

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Every dynamics device shows a scrolling history of gain reduction against the input, with a pause.

- *Seen in the field:* Visual compression feedback is a top learner need.
- *Who it helps:* Learning compression.
- *Pre-screen note:* Display.

### W-404 · Clip gain from fader moves

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Convert a track's volume automation into clip gain (or back again), so the fader is free for mixing.

- *Seen in the field:* A pro-mixing workflow request.
- *Who it helps:* Vocal mixing.
- *Pre-screen note:* Generic.

### W-405 · Upward compression mode

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v5.0.0

A compressor mode that raises quiet passages below the threshold (upward), separately from or together with downward compression.

- *Seen in the field:* Upward compression was added to a stock compressor in 2026.
- *Who it helps:* Detail and density in mixes.
- *Pre-screen note:* Upward compression is long-standing; vendor filings to be searched at the check. Continuous level function (no events). *If a claim turns up:* Parallel compression preset instead.

### W-429 · Mix notes per section

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Attach mix notes to sections (*chorus: lift vocal 1 dB*) that show in the mixer while that section plays.

- *Seen in the field:* Mix-revision workflow request.
- *Who it helps:* Client revisions.
- *Pre-screen note:* UI.

### W-430 · Revision list

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

A checklist of mix revisions requested by a client or collaborator, each linked to a moment and a track, ticked as you fix them.

- *Seen in the field:* Revision tracking is a constant pain for mixers.
- *Who it helps:* Mix engineers.
- *Pre-screen note:* Local.

### W-458 · Shoot-out slot

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Load two different devices or plugins in one slot and switch between them at matched loudness, to pick the better one.

- *Seen in the field:* Plugin shoot-outs are a top YouTube format.
- *Who it helps:* Choosing tools by ear.
- *Pre-screen note:* Loudness matching by BS.1770 (public).

### W-459 · Blind A/B test

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Wavelyne randomly assigns two mixes or two devices to A and B. You pick the one you prefer, then see which it was. Results are kept for you.

- *Seen in the field:* Blind tests are hugely popular with learners.
- *Who it helps:* Honest ear training.
- *Pre-screen note:* Generic.

### W-460 · Loudness readout per track

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Each mixer strip can show its short-term loudness, so you balance by loudness as well as peaks.

- *Seen in the field:* Requested by mixers working to loudness.
- *Who it helps:* Balanced mixes.
- *Pre-screen note:* BS.1770 (public).

### W-461 · Analyser snapshots to compare

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Freeze a moment of any analyser as a snapshot and overlay it later (chorus against verse, before against after).

- *Seen in the field:* A common analyser request.
- *Who it helps:* Mixing decisions.
- *Pre-screen note:* Display only, never an automatic EQ match (D16).

### W-496 · Return effects that mute with the song

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Returns can be set to fade out when the song stops or is soloed elsewhere, so tails don't hang over edits.

- *Seen in the field:* A small mixing annoyance.
- *Who it helps:* Editing with long reverbs.
- *Pre-screen note:* Generic.

### W-497 · Sends that follow the fader option

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Per send, choose whether it follows the fader (post), ignores it (pre) or follows it only partly, with a curve.

- *Seen in the field:* An engineer's request.
- *Who it helps:* Reverb balance while riding vocals.
- *Pre-screen note:* Console practice.

### W-498 · Colour by signal path

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Colour each strip by where it is routed (to the drum bus, to the music bus…), so routing is visible at a glance.

- *Seen in the field:* A routing-clarity request.
- *Who it helps:* Big mixes.
- *Pre-screen note:* UI.

### W-499 · Mixer zoom to a group

**Area:** Mixing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Double-click a group's strip to show only its members in the mixer, then go back.

- *Seen in the field:* Big-session navigation request.
- *Who it helps:* Big mixes.
- *Pre-screen note:* UI.

## Routing

### W-090 · Stream audio between your own computers

**Area:** Routing · **Size:** L · **Legal pre-screen:** Watch · **Status:** picked, round 1, 2026-12-07 → Phase M22

Send any track's audio to another Wavelyne on your local network, such as a laptop to a desktop, with latency shown and kept in sync.

- *Seen in the field:* Audio over the local network arrived in a major DAW in 2026.
- *Who it helps:* Two-computer studios; jams in one room.
- *Pre-screen note:* Our own protocol, local network only, opened by the user (charter rule 3). Never a GPL SDK. Networked-audio patent families to be searched at the check. *If a claim turns up:* Use the existing peer room code over the local network instead of a new protocol.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-090)

### W-091 · Routing grid

**Area:** Routing · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

A grid view of every source against every destination (tracks, buses, sends, sidechains, hardware). Click a cell to connect.

- *Seen in the field:* A patchbay view loved in pro and modular DAWs.
- *Who it helps:* Complex routing made visible.
- *Pre-screen note:* Generic UI.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-091)

### W-092 · Plugin channel map

**Area:** Routing · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

See and route each plugin's inputs and outputs (sidechains, multi-outs) on a small pin map.

- *Seen in the field:* A power-user staple.
- *Who it helps:* Multi-output instruments; creative routing.
- *Pre-screen note:* Generic.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-092)

### W-093 · Feedback routes allowed

**Area:** Routing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

Allow a track to feed back into an earlier one with a one-block delay, for creative feedback loops, with a safety limiter.

- *Seen in the field:* Loved in experimental DAWs.
- *Who it helps:* Sound designers.
- *Pre-screen note:* Generic.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-093)

## Effects

### W-094 · Envelope filter (auto-wah)

**Area:** Effects · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

A filter that opens with how hard you play (or with another track), with an up or down sweep, resonance and range. Funk bass, clavs and synths.

- *Seen in the field:* A pedal classic that producers ask for in the box.
- *Who it helps:* Funk, R&B and synth-bass players.
- *Pre-screen note:* A continuous envelope sets the cutoff and no events are marked (outside the audio-event family). The 1970s pedal patents have long lapsed.
- *Full check, 2026-12-07:* Built into Wavelyne Filter, with the pitch-following and vowel picks. (`docs/legal/decisions-2026-12-07-picks.md` § W-094)

### W-095 · Larynx Synth

**Area:** Effects · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 1, 2026-12-07 → Phase M22

Your synth *speaks* with the vowels and consonants of a voice track. Up to 32 filter bands, with tilt and consonant pass-through.

- *Seen in the field:* Synths shaped by a voice's mouth sounds are back in 2026 R&B and funk.
- *Who it helps:* R&B, funk and electro.
- *Pre-screen note:* Channel-vocoder technique dates from the 1930s; filings on simulating a mouth-tube effect to be searched at the check. *If a claim turns up:* A classic channel vocoder (below) only.
- *Full check, 2026-12-07:* Renamed *Larynx Synth* (the owner's choice): the old word is a live trademark for audio software. (`docs/legal/decisions-2026-12-07-picks.md` § W-095)

### W-096 · Channel vocoder

**Area:** Effects · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

A classic channel vocoder with 8–40 bands, a built-in carrier synth or any track as carrier, unvoiced-sound handling, and band freeze.

- *Seen in the field:* Vocoder revival in 2025–26 pop.
- *Who it helps:* Electronic, pop and robot vocals.
- *Pre-screen note:* 1930s technique.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-096)

### W-097 · Rotary speaker

**Area:** Effects · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

A spinning-horn and drum speaker simulation with slow and fast speeds, the speed-change ramp, drive and mic spread. Organs, guitars and vocals.

- *Seen in the field:* A classic sound producers seek in the box.
- *Who it helps:* Keys players; vintage textures.
- *Pre-screen note:* 1940s technique; no trademarked names used.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-097)

### W-098 · Pitch-following filter

**Area:** Effects · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 1, 2026-12-07 → Phase M22

A filter whose cutoff follows the pitch of the incoming note (from audio or MIDI), keyed to a harmonic you choose. Gives a vowel-like character to bass and leads.

- *Seen in the field:* Sound-design videos feature this often.
- *Who it helps:* Bass music and sound design.
- *Pre-screen note:* Pitch read by YIN (searched clear); filings on pitch-tracking filters to be searched at the check. *If a claim turns up:* Use MIDI pitch only.
- *Full check, 2026-12-07:* Built into Wavelyne Filter. (`docs/legal/decisions-2026-12-07-picks.md` § W-098)

### W-099 · Echo coloured by band

**Area:** Effects · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 1, 2026-12-07 → Phase M22

A delay whose time and feedback are set per frequency band, drawn as a curve, so highs echo fast and lows slow.

- *Seen in the field:* A cult favourite effect type.
- *Who it helps:* Experimental and ambient producers.
- *Pre-screen note:* Old research technique; claims to be searched at the check. *If a claim turns up:* A 24-band filter bank with a delay per band.
- *Full check, 2026-12-07:* Changed: one delay time for every band, because a live patent claims a user control that delays one band against another. Named in our own words. (`docs/legal/decisions-2026-12-07-picks.md` § W-099)

### W-100 · Space blender

**Area:** Effects · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 1, 2026-12-07 → Phase M22

Crossfade between two reverb programs (say, a room and a hall) with one knob or an automation lane, both running together.

- *Seen in the field:* A best-plugins-of-2025 list highlighted a reverb that blends spaces.
- *Who it helps:* Mixing depth and transitions.
- *Pre-screen note:* Programs are chosen, never sized (room-size rule). *If a claim turns up:* Already scoped.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-100)

### W-101 · Phase rotator

**Area:** Effects · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

Rotates a sound's phase (an all-pass network) to make lopsided waveforms symmetric, so voices and kicks get headroom without compression.

- *Seen in the field:* A mastering and broadcast trick popularised in plugin form.
- *Who it helps:* Vocals, kicks and bass headroom.
- *Pre-screen note:* All-pass filters are a 1960s technique.
- *Full check, 2026-12-07:* Wavelyne Utility already rotates phase; the pick adds finding the angle. (`docs/legal/decisions-2026-12-07-picks.md` § W-101)

### W-102 · Chord resonator

**Area:** Effects · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

A bank of tuned resonators that rings at the notes of chords you play in MIDI, so drums or noise become harmonic.

- *Seen in the field:* A beloved creative effect type.
- *Who it helps:* Texture and drum-to-tone tricks.
- *Pre-screen note:* Tuned comb and resonator banks are very old technique.
- *Full check, 2026-12-07:* Cleared; its design line and test are in its phase. (`docs/legal/decisions-2026-12-07-picks.md` § W-102)

### W-103 · Vowel filter

**Area:** Effects · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 1, 2026-12-07 → Phase M22

A formant filter that morphs between vowels (a, e, i, o, u), with modulation and drive.

- *Seen in the field:* A sound-design staple.
- *Who it helps:* Bass music's vowel-like basses.
- *Pre-screen note:* Old technique.
- *Full check, 2026-12-07:* Built into Wavelyne Filter. (`docs/legal/decisions-2026-12-07-picks.md` § W-103)

### W-104 · Scale-snapped echoes

**Area:** Effects · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v2.0.0

A delay whose repeats are repitched along a scale or arpeggio you choose, so echoes walk up or down in key.

- *Seen in the field:* Pitch-shifted delays are a trending 2025–26 effect.
- *Who it helps:* Ambient, pop, leads.
- *Pre-screen note:* Each repeat is moved by fixed scale steps, never tuned to another recording (D16). *If a claim turns up:* Fixed semitone steps only.

### W-105 · Test signal generator

**Area:** Effects · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Sine, sweep, pink and white noise, a polarity pulse and left/right channel ID, at set levels, for checking speakers and routing.

- *Seen in the field:* An engineer's staple missing from many DAWs.
- *Who it helps:* Setting up studios; learning.
- *Pre-screen note:* Generic.

### W-106 · Looper

**Area:** Effects · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

A live looper device: record, overdub, multiply, undo the last layer, reverse and half speed, synced to the tempo, controllable by footswitch.

- *Seen in the field:* Loop-performance artists ask for a proper looper in DAWs.
- *Who it helps:* Performers and beatboxers.
- *Pre-screen note:* Loopers since the 1990s; claims to be searched at the check.

### W-107 · Momentary performance effects

**Area:** Effects · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v2.0.0

A pad of effects that work only while held (filter sweep, echo freeze, beat repeat, brake, noise rise) and snap back on release.

- *Seen in the field:* DJ-style performance effects are popular with live producers.
- *Who it helps:* Live sets and drops.
- *Pre-screen note:* DJ-effect performance filings to be searched at the check. *If a claim turns up:* Effects toggled by automation instead of held pads.

## Instruments

### W-108 · Six-operator FM synth

**Area:** Instruments · **Size:** L · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

A 6-operator FM synth with selectable routings, feedback, per-operator envelopes, ratios and fixed frequencies. Bells, electric pianos and basses.

- *Seen in the field:* FM is having a revival (FM drum and bass presets in 2026 DAW updates).
- *Who it helps:* Sound design, 80s and modern basses.
- *Pre-screen note:* The original FM patent expired in 1995. No maker's names or patch names are used.

### W-109 · Additive synth

**Area:** Instruments · **Size:** L · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Up to 256 partials, drawn or from a formula, with spectral envelopes and morphing between snapshots.

- *Seen in the field:* Additive and spectral synths are trending.
- *Who it helps:* Sound designers.
- *Pre-screen note:* Additive synthesis is a centuries-old idea; claims searched at the check.

### W-110 · Retro game sound chip synth

**Area:** Instruments · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Pulse, triangle and noise voices with the stepped volume, arpeggio and vibrato tables of old game consoles, including channel limits for authenticity.

- *Seen in the field:* Chiptune and lo-fi game sounds are popular with young producers.
- *Who it helps:* Chiptune, lo-fi, game music.
- *Pre-screen note:* Generic waveforms; no console names or trademarks used.

### W-111 · String machine

**Area:** Instruments · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

A 1970s-style divide-down string ensemble: violin, cello and brass registers, a lush chorus ensemble, and phaser.

- *Seen in the field:* Vintage string machines are in demand for synth-pop and lo-fi.
- *Who it helps:* Synth-pop, lo-fi, ambient.
- *Pre-screen note:* Very old techniques; no model names used.

### W-112 · Ribbon instrument

**Area:** Instruments · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

A continuous-pitch instrument you play by dragging across a ribbon (mouse, touch or pen) with snap-to-scale strength, plus vibrato and volume from height.

- *Seen in the field:* Fun, theremin-like instruments for touch screens are popular.
- *Who it helps:* Learners and touch users.
- *Pre-screen note:* Generic.

### W-113 · Riser maker

**Area:** Instruments · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Builds a riser or downlifter over N bars from noise, a sweep tone and a filter, with curve, pitch range and stereo spread, synced to the tempo.

- *Seen in the field:* Risers are among the most-downloaded sample types.
- *Who it helps:* EDM and pop transitions.
- *Pre-screen note:* Sound-effect synthesis, not music generation; the owner decides whether it counts under the generator rule. *If a claim turns up:* A preset set for the existing synths instead.

### W-114 · Build your own device from blocks

**Area:** Instruments · **Size:** L · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v2.0.0

A no-code patching space: connect oscillators, filters, envelopes, delays and logic blocks with cables, then save the result as your own instrument or effect.

- *Seen in the field:* Modular environments are loved, and a 2026 wish thread asked for a strip builder.
- *Who it helps:* Sound designers and learners of synthesis.
- *Pre-screen note:* Modular patching is old practice; UI and graph filings to be searched at the check. *If a claim turns up:* A fixed-slot designer: four blocks in series and parallel.

## Library

### W-115 · Sound map

**Area:** Library · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Every sample or preset placed on a 2-D map by measured traits you choose (bright to dark, short to long). Hover to hear, then drag out. Like a timbre atlas.

- *Seen in the field:* The new map-based preset picker in FL Studio 2026.2 and drum-map plugins are raved about.
- *Who it helps:* Finding sounds by ear, not by name.
- *Pre-screen note:* Axes come from measured traits (no learned model, no AI). Drum-map plugin patents to be searched at the check. *If a claim turns up:* A sorted grid on two chosen traits.

### W-116 · Find loops by tapping a rhythm

**Area:** Library · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Tap a rhythm on a key or pad and the library lists loops whose onsets match it best.

- *Seen in the field:* Query-by-rhythm is a long-requested idea.
- *Who it helps:* Finding drum loops fast.
- *Pre-screen note:* Query-by-rhythm filings to be searched at the check. Onsets only describe the audio. *If a claim turns up:* Filter by onset density and tempo only.

### W-117 · Hear as the pointer passes

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

An optional mode where samples preview as the pointer moves over them, at a level you set.

- *Seen in the field:* Added to a major DAW's browser in 2026.
- *Who it helps:* Very fast auditioning.
- *Pre-screen note:* UI.

### W-118 · Where is this sample used

**Area:** Library · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Right-click a sample to see every project that uses it, then open one or replace the sample across them.

- *Seen in the field:* Asked for in library-management threads.
- *Who it helps:* Cleaning and licensing libraries.
- *Pre-screen note:* A local index.

### W-119 · Pack shelf with licence notes

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Each sample pack you own gets a cover, the source it came from, its licence text or a note, and the date you got it, all kept with the pack.

- *Seen in the field:* Rising worry about sample clearance in 2025–26.
- *Who it helps:* Producers who sell music and need proof.
- *Pre-screen note:* Generic.

### W-120 · Sample clearance report

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

For any project, export a report listing every sample used, the pack it came from, its licence note, and where it plays in the song.

- *Seen in the field:* Sample-clearance stories trend every year; labels ask for this.
- *Who it helps:* Selling beats, label deliveries, legal peace of mind.
- *Pre-screen note:* A report of the user's own data. It is not legal advice and says so.

### W-121 · Favourites everywhere

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

One star marks favourites on samples, presets, devices, plugins and projects, with a Favourites view in every browser.

- *Seen in the field:* A basic people expect everywhere.
- *Who it helps:* Speed.
- *Pre-screen note:* UI.

### W-122 · The browser follows the track

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Select a track and the browser jumps to what fits it: its instrument's presets, or the samples in its sampler's folder.

- *Seen in the field:* Added to a major DAW's browser in 2026.
- *Who it helps:* Speed while sound-designing.
- *Pre-screen note:* UI.

### W-123 · Hear plugin presets without loading them

**Area:** Library · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Wavelyne renders a short demo phrase through each hosted plugin preset once, in the background, so you can audition presets instantly from the browser.

- *Seen in the field:* Preset browsing is slow in most hosts; users complain about it constantly.
- *Who it helps:* Huge preset libraries.
- *Pre-screen note:* Local rendering in the plugin sandbox. *If a claim turns up:* Load on demand with a cached last preview.

### W-124 · Plugin folders and subcategories

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Organise plugins into your own folders and subfolders, hide ones you never use, rename how they show, and see recently used and most used.

- *Seen in the field:* Asked for in a 2026 KVR thread.
- *Who it helps:* Big plugin collections.
- *Pre-screen note:* UI.

### W-125 · Load part of a saved track

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

When loading a saved track or preset, choose only its instrument, only its effects, or both.

- *Seen in the field:* Added to a major DAW in 2026 (patch merging).
- *Who it helps:* Mix and match chains.
- *Pre-screen note:* Generic.

### W-126 · Save any clip to your library

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Drag a clip or a pad to the browser to save it as a loop or one-shot, with its tempo, key and tags written into the file.

- *Seen in the field:* Added to a major DAW in 2026.
- *Who it helps:* Building your own sound library from your songs.
- *Pre-screen note:* Generic.

### W-127 · Batch converter for your samples

**Area:** Library · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Convert, resample, normalise, trim and rename many files at once, into new copies, with a preview of the names.

- *Seen in the field:* A sample-library chore people complain about.
- *Who it helps:* Library maintenance.
- *Pre-screen note:* Generic.

### W-128 · Read free-instrument formats

**Area:** Library · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Load free sampled instruments made in popular open XML-based sampler formats (zones, velocities, round robins), alongside the SFZ already planned.

- *Seen in the field:* Free instrument communities share in these formats.
- *Who it helps:* Free sampled instruments.
- *Pre-screen note:* Open, documented formats only; each format's licence and terms read at the check. *If a claim turns up:* SFZ only.

### W-387 · Preview through the track's effects

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Audition samples through the selected track's devices, in the song's key and tempo, before committing.

- *Seen in the field:* Hearing a sound in context is a top request.
- *Who it helps:* Faster sound choices.
- *Pre-screen note:* Generic.

### W-388 · Preview in context

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Samples preview with the song playing from the playhead, locked to the next bar, so you hear them in the mix.

- *Seen in the field:* A beloved feature in loop browsers.
- *Who it helps:* Faster sound choices.
- *Pre-screen note:* Generic.

### W-389 · Recently used sounds

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A list of the last 100 sounds and presets you used, across projects.

- *Seen in the field:* Small common request.
- *Who it helps:* Speed.
- *Pre-screen note:* Local.

### W-390 · Previews at equal loudness

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

All previews play at matched loudness, so a loud sample doesn't sound better just because it's louder.

- *Seen in the field:* A loudness-bias fix requested by engineers.
- *Who it helps:* Better choices.
- *Pre-screen note:* BS.1770 is public.

### W-431 · Sample folders on external drives

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Remember sample folders on drives that come and go, mark them offline when unplugged, and relink when they return.

- *Seen in the field:* External-drive libraries are common.
- *Who it helps:* Big libraries.
- *Pre-screen note:* Generic.

### W-432 · Pack previews from a demo loop

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Each pack in your shelf can have a demo loop you choose, played with one click to remember what the pack sounds like.

- *Seen in the field:* Pack overload is common.
- *Who it helps:* Producers with many packs.
- *Pre-screen note:* The user's own files.

### W-466 · Read karaoke MIDI files with their lyrics

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Import karaoke-style MIDI files with their embedded lyrics placed into the Lyric Lane on the right notes.

- *Seen in the field:* A popular file type for singers and learners.
- *Who it helps:* Singers and learners.
- *Pre-screen note:* An openly documented MIDI meta-event convention.

### W-481 · Missing plugin stand-in

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

When a project needs a plugin you don't have, map it to one you do (for example any EQ), keeping the original's state stored for later.

- *Seen in the field:* Moving projects between machines is a common pain.
- *Who it helps:* Collaboration and old projects.
- *Pre-screen note:* Generic.

### W-504 · Tag many files at once

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0–v5.0.0 (placed by the coding session)

Select many samples and add or remove tags, colours and ratings in one step.

- *Seen in the field:* Library chore.
- *Who it helps:* Organising libraries.
- *Pre-screen note:* UI.

### W-505 · Browser history

**Area:** Library · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0–v5.0.0 (placed by the coding session)

Back and forward through the folders and searches you visited, like a web browser.

- *Seen in the field:* Small, common request.
- *Who it helps:* Browsing speed.
- *Pre-screen note:* UI.

## Projects

### W-129 · Timed backups you can browse

**Area:** Projects · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Keep the last N backups (every X minutes and on each save), with dates in their names, then browse and restore any one in a list.

- *Seen in the field:* A 2026 KVR thread praised backup history over a single autosave.
- *Who it helps:* Peace of mind.
- *Pre-screen note:* Generic.

### W-130 · Choose what marks the project unsaved

**Area:** Projects · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

In Settings, choose which changes count as unsaved (for example, ignore zooming and scrolling but count a mixer move).

- *Seen in the field:* Asked for in a 2026 KVR thread.
- *Who it helps:* No false save prompts.
- *Pre-screen note:* UI.

### W-131 · Project health report

**Area:** Projects · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

One report covering missing files, missing plugins, sample-rate mismatches, unused tracks and devices, the heaviest tracks, and files kept outside the project folder, each with a one-click fix.

- *Seen in the field:* Mistake-recovery threads in 2026.
- *Who it helps:* Old and imported projects.
- *Pre-screen note:* Generic.

### W-132 · Send-ready copy for a collaborator

**Area:** Projects · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Make a copy for someone who lacks your plugins: tracks with plugins they don't have are printed to audio, everything else stays editable, and all files are collected.

- *Seen in the field:* A constant collaboration headache.
- *Who it helps:* Wavelyne's collaborators (rooms and offline).
- *Pre-screen note:* Rendering and copying.

### W-133 · Time spent on each project

**Area:** Projects · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Wavelyne counts active time per project and per day, kept only on this machine, and shows it on the project card.

- *Seen in the field:* Producers who bill clients ask for this.
- *Who it helps:* Freelancers and self-tracking.
- *Pre-screen note:* Local only; nothing leaves the machine (charter rule 3).

### W-134 · Project board

**Area:** Projects · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

All your projects as cards (cover, tempo, key, status from idea to done, due date) on a board you drag between columns.

- *Seen in the field:* Finishing songs is the number-one producer struggle on YouTube.
- *Who it helps:* Finishing more music.
- *Pre-screen note:* Local only.

### W-135 · Lock a project with a password

**Area:** Projects · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Encrypt a project and its files with a password you choose, for unreleased work on shared machines.

- *Seen in the field:* Leaks are a fear for artists.
- *Who it helps:* Artists with unreleased music.
- *Pre-screen note:* Permissive crypto crates (MIT/Apache) and standard ciphers.

### W-136 · Clean up old temporary files

**Area:** Projects · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Wavelyne removes leftover temporary and preview files from earlier sessions, with a size report.

- *Seen in the field:* Added in FL Studio 2026.1.1.
- *Who it helps:* Disk space.
- *Pre-screen note:* Generic.

### W-137 · Project inventory

**Area:** Projects · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

A list of every sample, plugin, preset and device a song uses, with replace, locate and *used where* for each.

- *Seen in the field:* A pro DAW favourite.
- *Who it helps:* Big projects.
- *Pre-screen note:* Generic.

### W-138 · One-file project

**Area:** Projects · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Save a project as a single portable file with every sample inside, easy to email or back up, and open it anywhere.

- *Seen in the field:* Asked for by collaborators.
- *Who it helps:* Sharing and archiving.
- *Pre-screen note:* Zip-style container (permissive crates).

### W-391 · Idea inbox

**Area:** Projects · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A quick-capture window that saves a voice note, a hummed idea or a MIDI phrase to an inbox without opening a project. Turn any idea into a project later.

- *Seen in the field:* Idea capture is a top songwriter need.
- *Who it helps:* Writers.
- *Pre-screen note:* Local only.

### W-392 · Shrink a project

**Area:** Projects · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Make a project smaller: unused takes to FLAC, renders and caches deleted, unused samples removed. You see a preview and can undo.

- *Seen in the field:* Disk space is always short.
- *Who it helps:* Big projects.
- *Pre-screen note:* Generic.

### W-482 · Save as next version

**Area:** Projects · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Save a new numbered version of the project (Song v2, v3) in one key, with a note of what changed.

- *Seen in the field:* Version saving is a top mistake-recovery habit (2026 forum thread).
- *Who it helps:* Safe experimenting.
- *Pre-screen note:* Generic.

### W-483 · Rename a project everywhere

**Area:** Projects · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Rename a project and its folder, its backups and its rendered files consistently in one step.

- *Seen in the field:* Renaming projects breaks paths in many DAWs.
- *Who it helps:* Tidy libraries.
- *Pre-screen note:* Generic.

### W-484 · Shared-folder collaboration with locks

**Area:** Projects · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Work on a project inside a synced folder you already use. Wavelyne writes a lock file so two people don't edit at once, and shows who has it.

- *Seen in the field:* Many teams share through synced folders.
- *Who it helps:* Offline collaboration without a server.
- *Pre-screen note:* No network from Wavelyne (the folder service is the user's own).

## Export

### W-139 · Tagged preview export

**Area:** Export · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Export a preview with your producer voice tag laid every N bars, ducking the music under it. The untagged master is never touched.

- *Seen in the field:* Every beat seller needs this, and they do it by hand.
- *Who it helps:* Beat sellers (the primary persona).
- *Pre-screen note:* Mixing the user's own audio.

### W-140 · Beat-seller bundle

**Area:** Export · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

One click exports a lease bundle: untagged WAV, tagged preview, stems, MIDI, and a text card with the tempo, key and credits, all named from a pattern.

- *Seen in the field:* Beat-store uploads are a daily chore for producers.
- *Who it helps:* Beat sellers.
- *Pre-screen note:* Exports only. MP3 only through a permissive encoder (patents lapsed); no AAC. *If a claim turns up:* WAV, FLAC and Opus only.

### W-141 · Release checklist

**Area:** Export · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Before export, a checklist covers loudness, true peak, sample rate and bit depth, silence at the ends, the metadata fields, and the explicit flag, with pass or fix for each.

- *Seen in the field:* Release-prep content is popular for independent artists.
- *Who it helps:* Independent releases.
- *Pre-screen note:* Checks of the user's own data against numbers the producer sets.

### W-142 · Social clip export

**Area:** Export · **Size:** M · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Export a 15–60 second vertical or square video of a chosen span, with the cover art, a live waveform or the stage, and the song title.

- *Seen in the field:* Every producer promotes on short-video apps.
- *Who it helps:* Promotion.
- *Pre-screen note:* Video only through royalty-free codecs (AV1 or VP9 in WebM or MP4), never H.264 or HEVC. The timelapse export decision applies. *If a claim turns up:* An image sequence plus audio for an outside editor.

### W-143 · Render matrix

**Area:** Export · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

A grid of sections against tracks: tick which tracks go into which section's file, then render them all.

- *Seen in the field:* A pro DAW favourite for stems and cue delivery.
- *Who it helps:* Stem and alt deliveries.
- *Pre-screen note:* Generic.

### W-144 · Rehearsal pack

**Area:** Export · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Export each part as *song minus my part* plus a click and a guide track, for band members to practise with.

- *Seen in the field:* Band and worship musicians ask for this.
- *Who it helps:* Bands and teachers.
- *Pre-screen note:* Rendering.

### W-145 · Game-ready loops

**Area:** Export · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Export loops with their loop points and markers written into the WAV, plus seamless loop tails, ready for game engines.

- *Seen in the field:* Game-audio producers ask for this.
- *Who it helps:* Game music.
- *Pre-screen note:* Open WAV chunks.

### W-146 · Tempo and key written into exported files

**Area:** Export · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Exports carry the tempo, key and beat length in the file, so other software sees them on import.

- *Seen in the field:* A small, common request.
- *Who it helps:* Sharing loops.
- *Pre-screen note:* Open chunks only.

### W-147 · Leak trace for shared copies

**Area:** Export · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v2.0.0

When you send copies to several people, each file gets the recipient's name in its metadata, and Wavelyne logs each file's fingerprint (hash) for you.

- *Seen in the field:* Leaks are a top fear for artists.
- *Who it helps:* Artists sharing unreleased music.
- *Pre-screen note:* No audio watermarking (watermark patents are active). Metadata and a file hash log only. *If a claim turns up:* Already scoped.

## Live

### W-148 · Live view: clips over faders

**Area:** Live · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

A performance screen with the clip grid on top and faders, mutes and sends below, sized for a stage laptop.

- *Seen in the field:* A new performance mixer view in a 2026 DAW beta.
- *Who it helps:* Live performers.
- *Pre-screen note:* UI.

### W-149 · Pre-listen in headphones

**Area:** Live · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Hear a clip, sample or track in your headphones before it plays to the room, like a DJ's cue.

- *Seen in the field:* Standard in DJ software and requested by live producers.
- *Who it helps:* Live sets and DJs who produce.
- *Pre-screen note:* Generic cueing.

### W-150 · Nudge the tempo like a turntable

**Area:** Live · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Hold keys to push or drag the tempo a little, to stay locked with a live drummer or another device.

- *Seen in the field:* DJ-style nudging is requested for live hybrid sets.
- *Who it helps:* Hybrid live sets.
- *Pre-screen note:* Generic.

### W-151 · Stage rig mode

**Area:** Live · **Size:** L · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Play an instrument or a vocal live through effect presets that change per song from a set list, at the lowest latency, with a big-text display.

- *Seen in the field:* A dedicated live-rig app is a gap on Windows.
- *Who it helps:* Singers, keys players and worship teams.
- *Pre-screen note:* Generic.

### W-152 · Visualiser to a second screen

**Area:** Live · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Send a full-screen visualiser (waveform, spectrum, the stage, or lyric slides) to a second display or projector during a set.

- *Seen in the field:* Visualisers are popular for streams and shows.
- *Who it helps:* Live shows and streams.
- *Pre-screen note:* Generic drawing.

### W-153 · Song-change countdown

**Area:** Live · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

During a set list, show how long until the song ends and what comes next, big enough to read from across the stage.

- *Seen in the field:* Live-performer request.
- *Who it helps:* Performers.
- *Pre-screen note:* UI.

### W-154 · Scene crossfader

**Area:** Live · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Morph the mix between two stored mixer scenes with one crossfader, live or automated.

- *Seen in the field:* A DJ-style transition for live sets.
- *Who it helps:* Live transitions.
- *Pre-screen note:* Interpolation of the user's own states.

### W-359 · Performance lock

**Area:** Live · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Lock the interface during a show so only chosen controls (scenes, faders, effects) respond and nothing can be deleted by accident.

- *Seen in the field:* Live performers fear accidental edits.
- *Who it helps:* Live sets.
- *Pre-screen note:* UI.

### W-360 · Program changes switch songs

**Area:** Live · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A foot controller's program change loads the next song in the set list or jumps to a scene.

- *Seen in the field:* Live-rig request.
- *Who it helps:* Live sets.
- *Pre-screen note:* Generic.

### W-361 · Backing-track mode

**Area:** Live · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Play stems to separate outputs (click and cues to the in-ears, music to the front of house), with song-by-song mutes for the parts played live.

- *Seen in the field:* Bands run backing tracks from DAWs everywhere.
- *Who it helps:* Live bands and worship teams.
- *Pre-screen note:* Generic routing.

### W-401 · One-button looping

**Area:** Live · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

One footswitch or key records into the next empty clip slot on the armed track, then plays it and arms the next one, for live layering.

- *Seen in the field:* Live loopers ask DAWs for this.
- *Who it helps:* Live performers.
- *Pre-screen note:* Generic.

### W-490 · Beat-matched set transitions

**Area:** Live · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Between songs in a set list, glide the tempo and crossfade on the bar, DJ-style, with a length you choose.

- *Seen in the field:* Live sets need smooth transitions.
- *Who it helps:* Live performers.
- *Pre-screen note:* Generic.

## Collaboration

### W-155 · Timeline comments for collaborators

**Area:** Collaboration · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Leave comments at moments in the song that every peer in a room sees, reply to them, and mark them done. They are saved with the project.

- *Seen in the field:* Comment-and-review tools are a big 2026 collaboration trend.
- *Who it helps:* Rooms and offline review.
- *Pre-screen note:* Peer-to-peer only (charter rule 3).

### W-156 · Send only what changed

**Area:** Collaboration · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Share a change file containing only the edits since a shared version. The other person applies it to their copy, with no whole project to send.

- *Seen in the field:* Collaborators complain about sending huge projects back and forth.
- *Who it helps:* Offline collaboration.
- *Pre-screen note:* Built on the operation log; nothing leaves the machine unless the user sends it.

### W-157 · Compare two versions of the song

**Area:** Collaboration · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Load a collaborator's version beside yours and A/B them at matched loudness, with a list of what differs (tracks, devices, sections).

- *Seen in the field:* Version comparison is requested in collaboration threads.
- *Who it helps:* Collaborators and clients.
- *Pre-screen note:* Generic.

### W-158 · Listener notes

**Area:** Collaboration · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

A tiny player page (in Wavelyne or MixSir) where a listener taps a reaction at moments (love it, fix this, too long). Their notes come back as markers.

- *Seen in the field:* Artist and producer feedback loops are a pain point.
- *Who it helps:* Producers working with artists.
- *Pre-screen note:* Local or peer-to-peer only; no server.

### W-159 · Shared clipboard in a room

**Area:** Collaboration · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Copy a clip, pattern or device setting in your Wavelyne and paste it into a peer's project in the same room.

- *Seen in the field:* Natural for live collaboration.
- *Who it helps:* Rooms.
- *Pre-screen note:* Peer-to-peer.

### W-160 · Challenge cards

**Area:** Collaboration · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Draw a challenge card: a tempo, a key, a sample pack limit, a time limit or a banned sound. Pick it on your own or for a whole battle room.

- *Seen in the field:* Rhythm-roulette and flip challenges are huge on YouTube and Discord.
- *Who it helps:* Practice and battle culture.
- *Pre-screen note:* Picks constraints, not music (generator rule): it chooses rules from a list we write. *If a claim turns up:* A fixed weekly card list.

### W-349 · Pass-the-beat relay

**Area:** Collaboration · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Send a project to the next producer in a chain with a turn log (who added what, in which round), then pass it on, offline.

- *Seen in the field:* Online beat relays are popular in Discord communities.
- *Who it helps:* Producer communities.
- *Pre-screen note:* Files only; no server.

### W-350 · Hear the mix on your real phone

**Area:** Collaboration · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Stream the master to your own phone over the local network (through MixSir) to check it on the phone's speaker live.

- *Seen in the field:* Checking a mix on a phone is the most common mix tip.
- *Who it helps:* Every producer.
- *Pre-screen note:* Local network only (charter rule 3). Opus codec (royalty-free).

### W-351 · Phone as a wireless mic

**Area:** Collaboration · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Use your phone's mic (through MixSir) as a recording input over the local network, for quick ideas without an interface.

- *Seen in the field:* Phone-as-mic apps are popular.
- *Who it helps:* Beginners without interfaces.
- *Pre-screen note:* Local network only.

### W-352 · Session notes for each collaborator

**Area:** Collaboration · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Each room peer can keep private notes on the song that only they see, alongside shared comments.

- *Seen in the field:* Collaboration-workflow request.
- *Who it helps:* Rooms.
- *Pre-screen note:* Local only.

### W-353 · Who-did-what timeline

**Area:** Collaboration · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A timeline view of the room session showing who added or changed what and when, colour-coded by person, with jump-to.

- *Seen in the field:* Credit clarity in collaborations.
- *Who it helps:* Rooms and splits.
- *Pre-screen note:* Built on the operation log and the Ledger.

## Learning

### W-161 · Learn a part by ear

**Area:** Learning · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Loop any span, slow it down without changing pitch, solo a frequency band to hear the bass or a line, and transcribe it into the roll beside the audio.

- *Seen in the field:* Content about learning songs by ear is huge.
- *Who it helps:* Learners (Wavelyne's merged lessons audience).
- *Pre-screen note:* Time-stretch and filters (long-standing techniques).

### W-162 · Practice speed

**Area:** Learning · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Play the whole song or a loop at 50–100 % speed without changing pitch, for practising a part, with a count-in each pass.

- *Seen in the field:* Practice tools are top requests from players.
- *Who it helps:* Learners and players.
- *Pre-screen note:* Time-stretch.

### W-163 · Learn your own song

**Area:** Learning · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Turn any MIDI track you wrote into a practice lesson: the stage shows the hands, the sheet scrolls, and it listens and grades like the courses do.

- *Seen in the field:* Players want to learn their own parts.
- *Who it helps:* Producers who want to play their own music live.
- *Pre-screen note:* Reuses the lessons engine (rules, not a model); the reader follows the notes played (Avid rule).

### W-164 · Make your own lesson

**Area:** Learning · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Teachers record a short walkthrough (steps, highlighted controls, a voice note, a target result) and share it as a lesson file other Wavelyne users can open.

- *Seen in the field:* Teachers ask for ways to make course material.
- *Who it helps:* Music teachers and schools.
- *Pre-screen note:* Lessons are data written by the user.

### W-165 · Theory pocket reference

**Area:** Learning · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v2.0.0

An interactive panel with the circle of fifths, scales, chord formulas and intervals. Click to hear, and drag a chord into the roll.

- *Seen in the field:* Theory reference content is evergreen.
- *Who it helps:* Learners.
- *Pre-screen note:* Classic theory, but never a harmony indicator between two parts (Mixed In Key US 12,300,203 B2), and dragging a chord in is the user's choice. *If a claim turns up:* Reference only, without drag.

### W-166 · Shortcut coach

**Area:** Learning · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

After you do something by mouse a few times, a small hint shows the key that does it. You can turn it off.

- *Seen in the field:* Keyboard-shortcut fluency is a top producer tip.
- *Who it helps:* Speed for every user.
- *Pre-screen note:* UI.

### W-167 · Your own notes on any control

**Area:** Learning · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Add your own note to any knob, device or plugin (*I like 30 % here on vocals*). It shows in the help pane under that control.

- *Seen in the field:* Asked for in a 2026 KVR thread (help you can add to).
- *Who it helps:* Learners and pros building their own notes.
- *Pre-screen note:* UI.

### W-168 · Mixdown checklist

**Area:** Learning · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

A step-by-step checklist for finishing a mix (gain staging, mono check, low end, references, loudness, exports), linked to the right tools.

- *Seen in the field:* Checklists are a popular download in producer communities.
- *Who it helps:* Learners finishing songs.
- *Pre-screen note:* Written by us.

### W-169 · Counterpoint checker

**Area:** Learning · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v2.0.0

For learners writing in parts: flags parallel fifths and octaves, voice crossings and range problems between the voices you choose, with explanations.

- *Seen in the field:* Theory students ask for this.
- *Who it helps:* Theory learners.
- *Pre-screen note:* No harmony or tension indicator driven by a chord progression, and no automatic link between parts (Mixed In Key US 12,300,203 B2). It only checks interval rules between two chosen voices when asked. *If a claim turns up:* A written report instead of on-screen marks.

### W-170 · Singer range check

**Area:** Learning · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Pick a voice type or type a singer's range, and notes outside it are shaded on the melody track, with transpose suggestions.

- *Seen in the field:* Songwriters writing for others ask for this.
- *Who it helps:* Topliners and writers.
- *Pre-screen note:* Range arithmetic.

### W-171 · Transpose the whole song

**Area:** Learning · **Size:** M · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Move every note and every audio clip up or down by semitones in one step, with formant-safe audio shifting, to fit a singer.

- *Seen in the field:* Global transpose arrived in a major DAW in 2024–25.
- *Who it helps:* Writers, cover artists, singers.
- *Pre-screen note:* Audio moves by a fixed number of semitones, never tuned to another recording (D16). *If a claim turns up:* MIDI-only transpose plus per-clip audio pitch.

### W-172 · Transposing instrument display

**Area:** Learning · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Sheets and the roll can show written pitch for B-flat, E-flat and F instruments (trumpet, sax, horn) while the sound stays at concert pitch.

- *Seen in the field:* A must for band and orchestra learners.
- *Who it helps:* Horn players and arrangers.
- *Pre-screen note:* Standard notation practice.

### W-173 · Nashville numbers on the chord lane

**Area:** Learning · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Show the chord lane in Nashville numbers or Roman numerals as well as chord names, relative to the key.

- *Seen in the field:* Session musicians and worship teams use number charts.
- *Who it helps:* Players and teams.
- *Pre-screen note:* Display of the chord lane's own chords; no indicator between parts (Mixed In Key US 12,300,203 B2). *If a claim turns up:* Show it on the sheets only.

### W-174 · Genre reference cards

**Area:** Learning · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Short cards written by us for each genre: typical tempo range, common song forms and sound palette. Information only.

- *Seen in the field:* Genre-guide videos are hugely popular.
- *Who it helps:* Learners exploring genres.
- *Pre-screen note:* Information only; a genre name never sets anything (Landr rule). *If a claim turns up:* Already scoped.

### W-315 · Quick quizzes

**Area:** Learning · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Short quizzes at the end of course days (theory, ear, mixing terms) with explanations, saved to your progress.

- *Seen in the field:* Quizzes help retention in learning apps.
- *Who it helps:* Learners.
- *Pre-screen note:* Written by us.

### W-316 · Glossary with sound examples

**Area:** Learning · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Every audio term in the help (compression, saturation, phase…) with a short before-and-after sound example made by us.

- *Seen in the field:* Learners need to hear terms, not just read them.
- *Who it helps:* Learners.
- *Pre-screen note:* Examples made here (charter rule 5).

### W-317 · See inside a device

**Area:** Learning · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

An animated signal-flow view of any stock device, showing where the sound goes and what each knob changes, with the signal moving live.

- *Seen in the field:* Visual explainers of audio are hugely popular.
- *Who it helps:* Learners and the curious.
- *Pre-screen note:* Our own drawings.

### W-318 · Before and after on presets

**Area:** Learning · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Each factory preset can play a short before-and-after so you hear what it does before using it.

- *Seen in the field:* A popular plugin-store feature.
- *Who it helps:* Choosing presets faster.
- *Pre-screen note:* Examples made here.

### W-319 · Practice journal

**Area:** Learning · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A local practice diary: minutes practised, what you worked on, a recording and a note per session, with a weekly view.

- *Seen in the field:* Practice journals are a top tip from teachers.
- *Who it helps:* Learners on any instrument.
- *Pre-screen note:* Local only.

### W-320 · Gap click

**Area:** Learning · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v4.0.0

The metronome drops out for some bars (you choose how many) to test whether you hold the tempo, then shows how far you drifted.

- *Seen in the field:* A classic timing exercise loved by drummers.
- *Who it helps:* Players and producers who record live.
- *Pre-screen note:* MIDI or pad input for the drift readout. No audio stroke or consistency scoring (D25). *If a claim turns up:* Click gaps without a drift readout.

### W-321 · Polyrhythm trainer

**Area:** Learning · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Hear and tap two rhythms at once (3 against 2, 4 against 3, 5 against 4) with visuals, slowed down and sped up.

- *Seen in the field:* Polyrhythm content is hugely popular.
- *Who it helps:* Rhythm learners.
- *Pre-screen note:* Timing check from key or pad input only (D25). *If a claim turns up:* Listening and visuals only.

### W-322 · Note-reading flashcards

**Area:** Learning · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Quick flashcards for notes on the staff and the keyboard, in treble, bass and alto clefs, with spaced review.

- *Seen in the field:* A classic reading drill.
- *Who it helps:* Reading learners.
- *Pre-screen note:* Written by us.

### W-409 · Your own help pages

**Area:** Learning · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Add your own help pages (text, links, a video or screenshot) for plugins you own and for your own workflows, searchable in help.

- *Seen in the field:* A 2026 KVR wish (help files you can add to).
- *Who it helps:* Pros building their own docs.
- *Pre-screen note:* Local only.

### W-464 · Practice video recorder

**Area:** Learning · **Size:** M · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Record yourself practising with the webcam and the stage side by side, to watch your hands later. Saved only on your machine.

- *Seen in the field:* Self-recording is a top teacher tip.
- *Who it helps:* Learners.
- *Pre-screen note:* Royalty-free codecs only (AV1 or VP9); local only. No motion tracking of the player (D24). *If a claim turns up:* Audio-only practice recordings.

### W-506 · Course certificates you print

**Area:** Learning · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0–v5.0.0 (placed by the coding session)

Finish a course and print a certificate of completion with your name and the date, made locally.

- *Seen in the field:* Learners and schools like certificates.
- *Who it helps:* Learners and schools.
- *Pre-screen note:* Local only.

### W-507 · Explain this project

**Area:** Learning · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0–v5.0.0 (placed by the coding session)

Opens a read-only walk-through of any project: its tracks, routing, devices and sections, described in plain words for learning from other people's projects.

- *Seen in the field:* Learners study project files shared online.
- *Who it helps:* Learners.
- *Pre-screen note:* Rule-based description of the project's own data (no AI).

## Accessibility

### W-175 · Large-target mode

**Area:** Accessibility · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Bigger click targets, fewer drags (click-to-set instead), and longer double-click times, for motor impairments and touch screens.

- *Seen in the field:* Accessibility advocates ask DAWs for this.
- *Who it helps:* Producers with motor impairments.
- *Pre-screen note:* UI.

### W-176 · Dyslexia-friendly font option

**Area:** Accessibility · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

An optional dyslexia-friendly typeface for the whole interface and the sheets' text.

- *Seen in the field:* Accessibility request.
- *Who it helps:* Dyslexic users.
- *Pre-screen note:* Open fonts under the SIL OFL (allowed).

### W-177 · Meters you can hear

**Area:** Accessibility · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

For blind and low-vision producers: an optional tone or spoken readout of levels, peaks and gain reduction on request.

- *Seen in the field:* Blind producers' communities ask for audible metering.
- *Who it helps:* Blind and low-vision producers.
- *Pre-screen note:* Generic sonification.

### W-178 · Browse and add sounds by keyboard alone

**Area:** Accessibility · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Arrow keys, type-to-find, Enter to add at the playhead, with screen-reader names for every result.

- *Seen in the field:* Added to a major DAW in 2026; an accessibility must.
- *Who it helps:* Keyboard-only users.
- *Pre-screen note:* UI.

## Wellbeing

### W-179 · Ear safety

**Area:** Wellbeing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Tracks listening time and level against hearing-safety guidance, warns before damage risk, and offers a safe-volume limiter on the monitors.

- *Seen in the field:* Hearing health is a growing topic among young producers.
- *Who it helps:* Everyone, especially headphone users.
- *Pre-screen note:* Public guidance; local only.

### W-180 · Break reminders

**Area:** Wellbeing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Optional gentle reminders to rest your ears and eyes after long sessions, with a fresh-ears check.

- *Seen in the field:* Late-night session culture.
- *Who it helps:* Long sessions.
- *Pre-screen note:* Generic.

### W-181 · Your making stats

**Area:** Wellbeing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Local stats: songs started and finished, hours, streaks, most-used sounds. Kept on your machine only.

- *Seen in the field:* Motivation and streak features are popular in learning apps.
- *Who it helps:* Motivation.
- *Pre-screen note:* Local only (charter rule 3).

### W-491 · Night warmth

**Area:** Wellbeing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

An optional warmer, dimmer interface after a time you set, to rest your eyes in late sessions.

- *Seen in the field:* Late-night producers ask for this.
- *Who it helps:* Night sessions.
- *Pre-screen note:* UI.

### W-492 · Focus session

**Area:** Wellbeing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Start a focus session: notifications quiet, a timer runs, and a summary at the end shows what you did.

- *Seen in the field:* Focus tools are popular with creators.
- *Who it helps:* Getting work done.
- *Pre-screen note:* Local only.

## Interface

### W-182 · Build your own toolbar

**Area:** Interface · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Drag any command, device or macro onto a toolbar of your own, with icons and labels, and keep several toolbars for different tasks.

- *Seen in the field:* A power-user favourite in one DAW; requested elsewhere.
- *Who it helps:* Personal workflows.
- *Pre-screen note:* UI.

### W-183 · Your own mouse actions

**Area:** Interface · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Choose what a drag, an Alt-drag or a Ctrl-click does in each editor (move, copy, slip, stretch, select…).

- *Seen in the field:* A power-user favourite.
- *Who it helps:* Muscle memory from other DAWs.
- *Pre-screen note:* UI.

### W-184 · Plugin windows as tabs

**Area:** Interface · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Open several plugin windows as tabs in one floating window, or tile them, so the screen stays tidy.

- *Seen in the field:* A common hosting request.
- *Who it helps:* Plugin-heavy sessions.
- *Pre-screen note:* UI.

### W-185 · Project colour palette

**Area:** Interface · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

A colour picker with a palette saved in the project, a live preview, and built-in palettes, so a song's colours stay consistent.

- *Seen in the field:* Added in REAPER 7.81 (2026).
- *Who it helps:* Organised sessions.
- *Pre-screen note:* UI.

### W-186 · Sort tracks

**Area:** Interface · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Sort tracks by type, colour, name or creation order, and undo the sort.

- *Seen in the field:* Added in FL Studio 2026.1.
- *Who it helps:* Tidy sessions.
- *Pre-screen note:* UI.

### W-187 · Tab to the next name

**Area:** Interface · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

While renaming a track, Tab moves to the next track's name, so you can name a session quickly.

- *Seen in the field:* A small, loved pro-DAW behaviour.
- *Who it helps:* Speed.
- *Pre-screen note:* UI.

### W-188 · Remember my choice

**Area:** Interface · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Every *are you sure?* dialog gets a *remember my choice* box, and all choices can be reset in Settings.

- *Seen in the field:* Added in FL Studio 2026.1.
- *Who it helps:* Less nagging.
- *Pre-screen note:* UI.

### W-189 · Print your shortcuts

**Area:** Interface · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Export your current keyboard shortcuts as a tidy one-page PDF cheat sheet, in your language.

- *Seen in the field:* A common learner request.
- *Who it helps:* Learners.
- *Pre-screen note:* Generic.

### W-190 · Computer-keyboard letters on the keys

**Area:** Interface · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

When typing-to-play is on, every on-screen key and pad shows the computer key that plays it.

- *Seen in the field:* Added to a major DAW in 2026.
- *Who it helps:* Laptop beat makers.
- *Pre-screen note:* UI.

### W-362 · Detachable panels on a second screen

**Area:** Interface · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Every panel (mixer, browser, stage, sheets, lessons) can live on a second monitor, and the layout is remembered per screen setup.

- *Seen in the field:* Multi-monitor users ask for this.
- *Who it helps:* Studios with two screens.
- *Pre-screen note:* UI.

### W-363 · Quick colours by number keys

**Area:** Interface · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

With clips or tracks selected, number keys apply palette colours instantly.

- *Seen in the field:* Small speed request.
- *Who it helps:* Organisation.
- *Pre-screen note:* UI.

### W-364 · Undo by area

**Area:** Interface · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Undo the last change in the mixer, the arrangement or the open editor only, chosen by where the pointer is.

- *Seen in the field:* A long-standing DAW wish.
- *Who it helps:* Mixing while editing.
- *Pre-screen note:* Built on the operation log.

### W-365 · Zoom memory per view

**Area:** Interface · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Each view remembers its zoom and scroll for each section, and keys jump between saved zooms.

- *Seen in the field:* Pro editors ask for this.
- *Who it helps:* Long songs.
- *Pre-screen note:* UI.

### W-366 · Notification centre

**Area:** Interface · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A quiet panel listing background events (exports finished, scans done, problems found), instead of pop-ups.

- *Seen in the field:* Pop-up fatigue is common.
- *Who it helps:* Everyone.
- *Pre-screen note:* UI.

### W-407 · Mixer track names you can always edit

**Area:** Interface · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Every mixer strip and bus can be renamed, recoloured and given a default colour, with no auto-names locked in place.

- *Seen in the field:* A 2025 forum complaint about a major DAW.
- *Who it helps:* Organisation.
- *Pre-screen note:* UI.

### W-408 · Detached plugin windows stay open

**Area:** Interface · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Plugin windows you detach stay open and in place when you click other clips or tracks, as an option.

- *Seen in the field:* A 2025 forum complaint.
- *Who it helps:* Sound design while arranging.
- *Pre-screen note:* UI.

### W-510 · Panel presets for tasks

**Area:** Interface · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0–v5.0.0 (placed by the coding session)

One click arranges the panels for a task (write, record, mix, learn) and remembers your tweaks to each.

- *Seen in the field:* Task-based layouts are a common request.
- *Who it helps:* Every user.
- *Pre-screen note:* UI.

### W-511 · Hover hints for empty areas

**Area:** Interface · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0–v5.0.0 (placed by the coding session)

Empty tracks, slots and lanes show a short hint of what you can drop or do there (for beginners), and can be turned off.

- *Seen in the field:* Beginner onboarding request.
- *Who it helps:* Beginners.
- *Pre-screen note:* UI.

## Hardware

### W-191 · Velocity curve for your keyboard

**Area:** Hardware · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Draw or pick a velocity curve per input device so a stiff or light keyboard plays right.

- *Seen in the field:* A common keyboard-player need.
- *Who it helps:* Keys players.
- *Pre-screen note:* Generic.

### W-192 · Hardware patch librarian

**Area:** Hardware · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Back up, name and recall a hardware synth's patches by system-exclusive messages, saved with the project.

- *Seen in the field:* Hardware-synth users ask for this.
- *Who it helps:* Hybrid studios.
- *Pre-screen note:* Generic SysEx handling; per-maker formats from public specs only. *If a claim turns up:* Raw dump and restore without naming.

### W-193 · Control voltage out

**Area:** Hardware · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Send pitch, gate, envelopes and LFOs as control voltage through a DC-coupled interface to modular synths, with calibration.

- *Seen in the field:* Hybrid modular users ask for this.
- *Who it helps:* Modular synth owners.
- *Pre-screen note:* Long-standing technique.

### W-194 · XY pad for any two parameters

**Area:** Hardware · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

A big XY surface (mouse, touch, pen or controller) that drives any two parameters, records them as automation, and springs back if you like.

- *Seen in the field:* Performance XY pads are loved on grooveboxes.
- *Who it helps:* Expressive tweaks.
- *Pre-screen note:* Generic.

### W-195 · New controller, set up in one step

**Area:** Hardware · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

When a MIDI controller is plugged in, a card offers to enable it and pick a mapping.

- *Seen in the field:* Added in FL Studio 2026.1.6.
- *Who it helps:* Beginners.
- *Pre-screen note:* Generic.

### W-196 · Open Sound Control in and out

**Area:** Hardware · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Control and read Wavelyne over Open Sound Control from tablets, visual software and custom controllers on your network.

- *Seen in the field:* A standard for creative coding and visuals.
- *Who it helps:* Live visuals and custom setups.
- *Pre-screen note:* An open spec; local network only, opened by the user.

### W-197 · LV2 plugins on Linux

**Area:** Hardware · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Host LV2 plugins on Linux, alongside VST3 and CLAP.

- *Seen in the field:* Linux producers rely on LV2.
- *Who it helps:* Linux users (Wavelyne runs on Linux).
- *Pre-screen note:* The LV2 spec is ISC-licensed (permissive).

### W-331 · System media keys run the transport

**Area:** Hardware · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

The keyboard's play, pause, next and previous keys control Wavelyne's transport and markers when you enable it.

- *Seen in the field:* Small, loved convenience.
- *Who it helps:* Everyone.
- *Pre-screen note:* OS API.

### W-332 · Project thumbnails in your file explorer

**Area:** Hardware · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Wavelyne project files show their cover, tempo, key and length as a thumbnail or preview in the OS file browser.

- *Seen in the field:* Finding projects visually is a common wish.
- *Who it helps:* Producers with many projects.
- *Pre-screen note:* OS thumbnail and preview handlers (Windows) and the equivalents elsewhere.

### W-333 · Open a project's audio preview from the OS

**Area:** Hardware · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Each saved project carries a small rendered preview so you can hear it from the file browser without opening it.

- *Seen in the field:* A common wish.
- *Who it helps:* Finding old ideas.
- *Pre-screen note:* Rendered on save.

### W-334 · Footswitch actions

**Area:** Hardware · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Map footswitch presses (single, double, hold) to record, punch, undo the last take, next marker or loop on and off.

- *Seen in the field:* Guitarists and singers recording alone ask for this.
- *Who it helps:* Solo recording.
- *Pre-screen note:* Generic.

### W-335 · Split and layer the keyboard

**Area:** Hardware · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Split your controller keyboard into zones (bass on the left, piano on the right) or layer sounds, saved per project, without building a rack.

- *Seen in the field:* A live-keys staple.
- *Who it helps:* Keyboard players.
- *Pre-screen note:* Generic.

### W-336 · Clock out with per-device offset

**Area:** Hardware · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Send MIDI clock to each hardware device with its own offset in milliseconds, so slow devices land in time.

- *Seen in the field:* Hardware-sync request.
- *Who it helps:* Hybrid studios.
- *Pre-screen note:* Generic.

### W-337 · Hardware synth editor pages

**Area:** Hardware · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Build a simple on-screen panel of knobs for a hardware synth's controllers, saved and shared as a file.

- *Seen in the field:* Hardware owners love editors.
- *Who it helps:* Hybrid studios.
- *Pre-screen note:* Controller maps from public implementation charts; no maker artwork.

### W-338 · Accessible controls for any plugin

**Area:** Hardware · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Any hosted plugin can be shown as an accessible list of named sliders and switches, for screen readers and keyboard use.

- *Seen in the field:* Blind producers rely on this.
- *Who it helps:* Blind and low-vision producers.
- *Pre-screen note:* Through the plugin's public parameters.

### W-398 · Expression and breath controllers set up

**Area:** Hardware · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Calibrate expression pedals and breath controllers (range, curve, invert), and map them to sensible defaults per instrument.

- *Seen in the field:* Wind and keys players ask for this.
- *Who it helps:* Expressive playing.
- *Pre-screen note:* Generic.

### W-437 · Pads that light by track colour

**Area:** Hardware · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Controller pads and buttons take the colours of their tracks or clips where the controller supports colour feedback.

- *Seen in the field:* Controller users love colour feedback.
- *Who it helps:* Controller users.
- *Pre-screen note:* Generic MIDI feedback.

### W-480 · Button boxes

**Area:** Hardware · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Use programmable button boxes (MIDI or HID) as macro keypads for commands, with labels you print or show on screen.

- *Seen in the field:* Macro keypads are popular with producers.
- *Who it helps:* Speed.
- *Pre-screen note:* Generic input; maker names only as plain facts.

### W-513 · Drum kit e-pad mapping presets

**Area:** Hardware · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0–v5.0.0 (placed by the coding session)

Ready mappings for electronic drum kits' MIDI notes, including hi-hat pedal openness, so e-drums play the drum devices right.

- *Seen in the field:* E-drummers struggle with mappings.
- *Who it helps:* Drummers with e-kits.
- *Pre-screen note:* Mappings from public MIDI implementation charts; maker names only as plain facts.

### W-514 · Hi-hat pedal openness

**Area:** Hardware · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0–v5.0.0 (placed by the coding session)

Drum devices respond to a hi-hat pedal controller with continuous open-to-closed sounds and pedal chicks.

- *Seen in the field:* E-drum realism request.
- *Who it helps:* Drummers.
- *Pre-screen note:* Generic.

## Engine

### W-198 · Draft and final quality

**Area:** Engine · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

One switch runs every device at draft quality while you work and at full quality when you export.

- *Seen in the field:* A long-standing request.
- *Who it helps:* Laptops.
- *Pre-screen note:* Generic.

### W-199 · Battery saver mode

**Area:** Engine · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

On laptops: a larger buffer, the stage paused, idle devices asleep, and a lower meter frame rate, all with one switch.

- *Seen in the field:* Laptop producers ask for this.
- *Who it helps:* Mobile producers.
- *Pre-screen note:* Generic.

### W-200 · Plugin safe-mode per plugin

**Area:** Engine · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Mark a crashing plugin to open bypassed next time, with its state kept and a report of what happened.

- *Seen in the field:* Common crash-recovery request.
- *Who it helps:* Stability.
- *Pre-screen note:* Generic.

### W-438 · Plugin load in the background

**Area:** Engine · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Heavy plugins load in the background while the project opens, and their tracks show as loading instead of freezing the window.

- *Seen in the field:* Slow project opening is a top complaint.
- *Who it helps:* Big projects.
- *Pre-screen note:* Generic.

### W-439 · Undo for plugin parameter changes made in the plugin's window

**Area:** Engine · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Changes made inside a hosted plugin's own window become undo steps in Wavelyne.

- *Seen in the field:* A top hosting complaint.
- *Who it helps:* Safe sound design.
- *Pre-screen note:* Through the plugin's public parameter events.

### W-487 · Why did it open slowly

**Area:** Engine · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

After a slow project load, a small report shows what took the time (plugins, samples, scans) and suggests fixes.

- *Seen in the field:* Slow opens are a top complaint.
- *Who it helps:* Big projects.
- *Pre-screen note:* Local timing.

### W-488 · Dropout log

**Area:** Engine · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

When playback glitches, Wavelyne logs when it happened and which track or plugin spiked, so you can fix the cause.

- *Seen in the field:* Dropouts are the top performance complaint.
- *Who it helps:* Stability.
- *Pre-screen note:* Local only (no telemetry).

### W-512 · Plugin crash report for the maker

**Area:** Engine · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0–v5.0.0 (placed by the coding session)

When a hosted plugin crashes, Wavelyne prepares a local report (plugin, version, what happened) that you can send to its maker yourself.

- *Seen in the field:* Users want to report plugin crashes easily.
- *Who it helps:* Stability.
- *Pre-screen note:* Local file only; the user sends it (charter rule 3).

## Mastering

### W-201 · Album assembly

**Area:** Mastering · **Size:** L · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

Line up several songs on one timeline with gaps and crossfades, match their loudness, add track marks and metadata, and export the album as one file plus each track.

- *Seen in the field:* Album and EP prep tools are requested by independent artists.
- *Who it helps:* Albums and EPs.
- *Pre-screen note:* Generic. Loudness by BS.1770 (public).

### W-202 · List of overs

**Area:** Mastering · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0

A list of every true-peak over in the song, by time. Click one to jump there.

- *Seen in the field:* A mastering-QC request.
- *Who it helps:* Mastering.
- *Pre-screen note:* True peak by BS.1770 (public).

### W-203 · List of phase trouble spots

**Area:** Mastering · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

A list of moments where the stereo correlation drops below a threshold, so you can fix mono-compatibility problems.

- *Seen in the field:* A mastering-QC request.
- *Who it helps:* Mastering and club playback.
- *Pre-screen note:* Correlation measure (public).

### W-204 · More meter scales

**Area:** Mastering · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Meter scales and reference marks for −20, −14 and −12 dB reference systems, and broadcast-style PPM ballistics.

- *Seen in the field:* Engineers ask for classic scales.
- *Who it helps:* Engineers.
- *Pre-screen note:* Public metering conventions; plain names.

### W-205 · Tonal balance tilt line

**Area:** Mastering · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v3.0.0

On the analyser, a reference slope line (pink-noise tilt) you can move, to judge balance by eye. Never a genre target.

- *Seen in the field:* Tonal-balance meters are popular.
- *Who it helps:* Learners mixing on bad rooms.
- *Pre-screen note:* A fixed slope only; no genre or style target curves (Landr rule; tonal-target filings to be searched at the check). *If a claim turns up:* Already scoped.

### W-206 · Your own tonal snapshots

**Area:** Mastering · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Save the averaged spectrum of your own finished masters, then overlay them later as a reference picture. Display only.

- *Seen in the field:* Reference-curve tools are popular.
- *Who it helps:* Consistent sound across releases.
- *Pre-screen note:* Display only, never an automatic EQ match. Tuning or matching one recording to another is avoided (D16; match-EQ filings to be searched at the check). *If a claim turns up:* Already scoped.

### W-207 · Mid/side and per-band loudness view

**Area:** Mastering · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Shows the loudness of the mid and side signals and of the low, mid and high bands over time.

- *Seen in the field:* Mastering-analysis request.
- *Who it helps:* Mastering learners.
- *Pre-screen note:* Public measures.

## Stage

### W-208 · Export the stage as a video

**Area:** Stage · **Size:** M · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Render the 3D stage playing your song (chosen camera shots, the sheet underneath if you like) to a video file for sharing.

- *Seen in the field:* Videos of hands playing a song through are huge on social media.
- *Who it helps:* Producers and learners showing parts; promotion.
- *Pre-screen note:* Royalty-free codecs only (AV1 or VP9), never H.264 or HEVC. Hands are pure functions of the notes (D24). *If a claim turns up:* An image sequence plus audio.

### W-209 · Slow-motion replay

**Area:** Stage · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Replay any bar of the stage at quarter or half speed with the sound slowed (pitch kept), so a learner can see the fingering.

- *Seen in the field:* Slow-motion piano tutorials are a top format.
- *Who it helps:* Learners.
- *Pre-screen note:* Time-stretch plus slowed animation; motion from the notes (D24).

### W-210 · Camera moves you set

**Area:** Stage · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Key camera angles on a timeline (a close-up at the chorus, wide at the drop) that the stage follows during playback and video export.

- *Seen in the field:* Music-video-style play-throughs are popular.
- *Who it helps:* Promotional videos.
- *Pre-screen note:* Generic 3D camera keyframes.

### W-211 · Stage backgrounds

**Area:** Stage · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Choose a stage setting (studio, small club, living room, plain dark), all drawn or rendered by us.

- *Seen in the field:* Visual polish for shared videos.
- *Who it helps:* Promotion; fun for learners.
- *Pre-screen note:* Our own art.

### W-212 · Fingering numbers you can edit

**Area:** Stage · **Size:** M · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Show the planner's finger numbers on the sheet and stage, and change any of them. The hands then follow your choice.

- *Seen in the field:* Piano teachers ask for editable fingering.
- *Who it helps:* Piano learners and teachers.
- *Pre-screen note:* Fixed rules, no difficulty measure (the Apple fretting rule, to 2029); the user overrides. *If a claim turns up:* Show only, without editing.

### W-213 · Mirror view

**Area:** Stage · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Flip the stage left to right so a learner facing a screen can copy it like a mirror.

- *Seen in the field:* A common request from video-lesson learners.
- *Who it helps:* Learners.
- *Pre-screen note:* Display.

### W-214 · Visual click

**Area:** Stage · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

A flashing beat light on the stage and transport, for deaf and hard-of-hearing players or for silent practice.

- *Seen in the field:* An accessibility and practice request.
- *Who it helps:* Deaf and hard-of-hearing users; silent practice.
- *Pre-screen note:* Generic.

### W-424 · Split-screen cameras

**Area:** Stage · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Show two or four stage camera angles at once (hands close-up plus wide) during playback and video export.

- *Seen in the field:* Music-video-style play-throughs are popular.
- *Who it helps:* Promotion and teaching.
- *Pre-screen note:* Generic 3D views.

### W-425 · Young learners mode

**Area:** Stage · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Simpler words, bigger buttons, coloured notes and friendlier feedback for children, chosen per profile.

- *Seen in the field:* Kids' music apps are a big category.
- *Who it helps:* Families and schools.
- *Pre-screen note:* Written by us.

## Sheets

### W-215 · Chord chart export

**Area:** Sheets · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Export a one-page chord chart (chords over lyrics, with section labels) from the chord lane and the Lyric Lane, for singers and guitarists.

- *Seen in the field:* Worship teams and bands live on chord charts.
- *Who it helps:* Bands and songwriters.
- *Pre-screen note:* Generic layout of the user's own data.

### W-216 · Lyric sheet export

**Area:** Sheets · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Export a clean lyric sheet with section headings and credits, in the project's language.

- *Seen in the field:* Songwriters need lyric sheets for sessions and registration.
- *Who it helps:* Songwriters.
- *Pre-screen note:* Generic.

### W-217 · Extract parts

**Area:** Sheets · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Make individual printable parts for each player from the full score, each with its own transposition, cues and page turns at rests.

- *Seen in the field:* A must for arrangers and teachers.
- *Who it helps:* Bands, orchestras, school ensembles.
- *Pre-screen note:* Standard engraving practice. VexFlow (MIT) already used.

### W-218 · Transpose a sheet for any key

**Area:** Sheets · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Print a sheet in any key without changing the song (for a singer's key or a transposing instrument).

- *Seen in the field:* Common teacher and band request.
- *Who it helps:* Teachers and singers.
- *Pre-screen note:* Generic.

### W-219 · Drum notation key

**Area:** Sheets · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Drum sheets get a printed legend of which line or space is which drum, in a common standard layout, with a choice of conventions.

- *Seen in the field:* Drum learners struggle with notation keys.
- *Who it helps:* Drum learners.
- *Pre-screen note:* Standard notation conventions.

### W-220 · Large-print and colour-note sheets

**Area:** Sheets · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Sheets in large print for low vision, or with colour-coded noteheads for young beginners.

- *Seen in the field:* Teachers of young and visually impaired students ask for this.
- *Who it helps:* Inclusive teaching.
- *Pre-screen note:* Generic. Colour coding is plain colours, no branded system.

### W-477 · Write on the sheet

**Area:** Sheets · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Add your own marks on a sheet (fingerings, breath marks, circles, text) on a layer above the read-only engraving. Print them, or hide them.

- *Seen in the field:* Teachers and players mark up music.
- *Who it helps:* Teachers and learners.
- *Pre-screen note:* An annotation layer; the sheet itself stays read-only (owner's decision).

### W-478 · Bookmarks in lessons and sheets

**Area:** Sheets · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Bookmark any lesson day, bar or sheet page and jump back to it from a list.

- *Seen in the field:* A small learner convenience.
- *Who it helps:* Learners.
- *Pre-screen note:* UI.

## Lessons

### W-221 · Sight-reading drills

**Area:** Lessons · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Short sight-reading exercises in the Reading course, drawn from rules written by us at graded levels, played once and checked.

- *Seen in the field:* Sight-reading apps are popular with students.
- *Who it helps:* Reading learners.
- *Pre-screen note:* Drills are written exercises, not generated music. If exercises are assembled from rules, the owner decides whether that counts as generating. *If a claim turns up:* A fixed bank of written drills.

### W-222 · Rhythm tap game

**Area:** Lessons · **Size:** M · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Tap along to a rhythm on a key or pad, see each hit early, late or on time, and level up through rhythm patterns.

- *Seen in the field:* Rhythm games are hugely popular with young learners.
- *Who it helps:* Rhythm learners.
- *Pre-screen note:* It checks timing only. No consistency score or stroke type from audio (D25); key or pad input. *If a claim turns up:* Key and pad input only, no microphone.

### W-223 · Duet mode

**Area:** Lessons · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Play one hand or part while Wavelyne plays the other, in a lesson or on any song, with each part's level set.

- *Seen in the field:* Duet play-along is a favourite in learning apps.
- *Who it helps:* Learners.
- *Pre-screen note:* Reuses existing playback; the reader follows the notes played (Avid rule).

### W-224 · Teacher's class files

**Area:** Lessons · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

A teacher exports an assignment (a song, a passage, a target tempo, notes). Students open it, practise, and send back a local progress file.

- *Seen in the field:* Teachers ask for assignment tools.
- *Who it helps:* Music teachers and schools.
- *Pre-screen note:* Files only; no server or accounts (charter rule 3).

## Rooms

### W-225 · Battle brackets

**Area:** Rooms · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Run a beat-battle tournament: a bracket of rounds between room members, with a winner advancing.

- *Seen in the field:* Beat-battle tournaments are huge on Discord and YouTube.
- *Who it helps:* Battle culture (Kumite).
- *Pre-screen note:* Peer-to-peer only.

### W-226 · Battle judging sheet

**Area:** Rooms · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Judges score each round on criteria you set (drums, melody, mix, flip). Scores are shown at the end and saved with the battle.

- *Seen in the field:* Battle communities use spreadsheets for this.
- *Who it helps:* Battle hosts.
- *Pre-screen note:* Generic.

### W-227 · Beat cypher mode

**Area:** Rooms · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

A circle mode where each producer adds one element (drums, then bass, then melody…) on a timer, and the beat grows around the room.

- *Seen in the field:* Producer cyphers are a popular YouTube format.
- *Who it helps:* Rooms and fun sessions.
- *Pre-screen note:* A state machine over the existing room.

### W-228 · Room recording of the session

**Area:** Rooms · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Record the whole room session (the project's playback, voice and chat) to a file for later review, with everyone's consent shown.

- *Seen in the field:* Producers want to rewatch live sessions.
- *Who it helps:* Collaboration review.
- *Pre-screen note:* Local recording with consent indicators; peer-to-peer only.

### W-229 · Room setlist of ideas

**Area:** Rooms · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

A shared idea list in a room. Each peer adds a sketch link or a clip, and the room votes on which to develop.

- *Seen in the field:* Collaborative sketching is a growing workflow.
- *Who it helps:* Writing camps.
- *Pre-screen note:* Peer-to-peer only.

### W-386 · Personal monitor mix in a room

**Area:** Rooms · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Each peer can set their own listening balance (louder drums for the drummer) without changing the shared mix.

- *Seen in the field:* Natural collaboration need.
- *Who it helps:* Rooms.
- *Pre-screen note:* Local only; peer-to-peer.

### W-426 · Reactions on the timeline

**Area:** Rooms · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Peers in a room can drop quick reactions (fire, fix, love) at moments during playback, shown as small icons on the ruler.

- *Seen in the field:* Social reactions make collaboration fun.
- *Who it helps:* Rooms and battles.
- *Pre-screen note:* Peer-to-peer only.

### W-427 · Battle rules presets

**Area:** Rooms · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Save battle setups (round length, turn bars, allowed sounds, a timer, judging criteria) and load them for the next event.

- *Seen in the field:* Battle hosts repeat setups weekly.
- *Who it helps:* Battle communities.
- *Pre-screen note:* Generic.

### W-428 · Battle highlight reel

**Area:** Rooms · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v5.0.0

After a battle, export every round back to back as one audio file (and a video, if the stage or timelapse is on), with round titles.

- *Seen in the field:* Battle recaps are shared on social media.
- *Who it helps:* Battle communities.
- *Pre-screen note:* Video only through royalty-free codecs (AV1 or VP9). *If a claim turns up:* Audio only.

### W-475 · Room listening queue

**Area:** Rooms · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Peers queue their bounces in a room, and everyone listens to them in order, in sync, with reactions.

- *Seen in the field:* Listening sessions are popular in producer Discords.
- *Who it helps:* Rooms and communities.
- *Pre-screen note:* Peer-to-peer only.

### W-476 · Pointer you can show peers

**Area:** Rooms · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Hold a key to show your pointer as a highlighted dot on every peer's screen, to point at a spot in the song or the mixer.

- *Seen in the field:* Collaboration teaching need.
- *Who it helps:* Teaching and co-production.
- *Pre-screen note:* Peer-to-peer only.

## Identity

### W-230 · Producer share card

**Area:** Identity · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Make a share card image of a finished song (cover, title, tempo, key, credits, a waveform) for socials.

- *Seen in the field:* Producers post these constantly.
- *Who it helps:* Promotion.
- *Pre-screen note:* Our own layout; PNG export.

### W-231 · Credits sheet export

**Area:** Identity · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Export the song's full credits (writers, producers, players, engineers, samples used and their packs) as a tidy PDF.

- *Seen in the field:* Credit disputes are a common industry pain.
- *Who it helps:* Releases and registration.
- *Pre-screen note:* The user's own data; not legal advice.

## MIDI Master link

### W-232 · Send a selection to MIDI Master as a seed

**Area:** MIDI Master link · **Size:** M · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Select notes in the roll and send them to the bundled MIDI Master as the starting idea it should build around; its result comes back as a new clip.

- *Seen in the field:* Seed-based writing is a 2025–26 trend.
- *Who it helps:* Writers using the built-in generator.
- *Pre-screen note:* Generation stays inside MIDI Master (the only generator). MIDI Master's own patent rules apply (fixed-rule pitches).

### W-233 · Generated parts kept as drafts

**Area:** MIDI Master link · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Every result MIDI Master drops into the song lands as a draft (alternate) of the track, so you can compare generations without losing your edits.

- *Seen in the field:* Producers want to compare variations safely.
- *Who it helps:* Writers.
- *Pre-screen note:* Uses the planned drafts feature.

## Editing

### W-234 · Select every clip of the same sample

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Right-click a clip and select every clip on every track that plays the same file.

- *Seen in the field:* A common editing request.
- *Who it helps:* Bulk edits.
- *Pre-screen note:* UI.

### W-235 · Relative grid snap

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Moving a clip keeps its offset from the grid (a clip 10 ms late stays 10 ms late on its new beat).

- *Seen in the field:* A pro-DAW snap mode often requested.
- *Who it helps:* Keeping feel while arranging.
- *Pre-screen note:* UI.

### W-236 · Repeat N times

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Repeat the selection a number of times you type, end to end, optionally as linked copies.

- *Seen in the field:* Common request.
- *Who it helps:* Fast arranging.
- *Pre-screen note:* UI.

### W-237 · Colour clips by source file

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Every clip made from the same recording or sample gets the same colour automatically (optional).

- *Seen in the field:* Helps track chops back to their source.
- *Who it helps:* Chop-heavy sessions.
- *Pre-screen note:* UI.

### W-238 · Jump to the next clip edge

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Keys move the playhead to the previous or next clip start or end on the selected tracks.

- *Seen in the field:* A pro-DAW staple.
- *Who it helps:* Keyboard editing (also accessibility).
- *Pre-screen note:* UI.

### W-239 · Split at every marker

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Split the selected clips at every marker inside them in one step.

- *Seen in the field:* Small common request.
- *Who it helps:* Chopping into sections.
- *Pre-screen note:* UI.

### W-240 · Heal a split

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Rejoin two clips split from the same source back into one, with no crossfade, if they still line up.

- *Seen in the field:* A pro-DAW staple.
- *Who it helps:* Undoing chops cleanly.
- *Pre-screen note:* UI.

### W-241 · Copy automation to another parameter

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Copy one lane's automation onto a different parameter or track, scaled to the new range.

- *Seen in the field:* Common automation request.
- *Who it helps:* Reusing movement.
- *Pre-screen note:* UI.

### W-242 · Preview an automation value before writing

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Move a control to hear a value without writing it, then write it across a span or the whole song.

- *Seen in the field:* A post-production automation staple.
- *Who it helps:* Careful mixing.
- *Pre-screen note:* Console practice.

### W-243 · Write the current value across a range

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Write a control's current value to the selected time range, to the end, or to the next breakpoint.

- *Seen in the field:* A post-production automation staple.
- *Who it helps:* Fast mix moves.
- *Pre-screen note:* Console practice.

### W-244 · Snapshot automation

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Write every changed control's current value as automation at the playhead (or across the selection) in one step.

- *Seen in the field:* A post-production automation staple.
- *Who it helps:* Scene-style mix changes.
- *Pre-screen note:* Console practice.

### W-245 · Clip info on hover

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Hovering a clip shows its source file, format, sample rate, length, tempo and key in a small card.

- *Seen in the field:* Small request.
- *Who it helps:* Troubleshooting.
- *Pre-screen note:* UI.

### W-246 · Use one channel of a clip

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Play only the left or right channel of a stereo clip, swap them, or sum to mono, per clip.

- *Seen in the field:* Common when recording a mono mic into a stereo file.
- *Who it helps:* Fixing recordings.
- *Pre-screen note:* Generic.

### W-247 · Flip polarity on one clip

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Invert one clip's polarity without touching the rest of the track.

- *Seen in the field:* Common multi-mic fix.
- *Who it helps:* Drums and multi-mic.
- *Pre-screen note:* Generic.

### W-248 · Normalise clips to a loudness

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Normalise selected clips to a target loudness (LUFS) rather than to their peak.

- *Seen in the field:* Samples and dialogue need even loudness.
- *Who it helps:* Even levels.
- *Pre-screen note:* BS.1770 is public.

### W-249 · Import stems lined up at bar 1

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Drop many files at once and they land on new tracks, all starting at the same bar, named after their files.

- *Seen in the field:* Daily need when receiving stems.
- *Who it helps:* Mixing other people's stems.
- *Pre-screen note:* Generic.

### W-250 · Copy notes as text

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Copy selected notes as readable text (note names, lengths, positions), and paste such text back as notes, for sharing ideas in chat.

- *Seen in the field:* Sharing MIDI ideas in Discord is common.
- *Who it helps:* Sharing ideas.
- *Pre-screen note:* Generic text format of our own.

### W-251 · Jog and shuttle

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Scrub with the mouse wheel or a jog wheel at variable speed, forwards and back, with audio.

- *Seen in the field:* A post-production staple.
- *Who it helps:* Finding edit points by ear.
- *Pre-screen note:* Generic.

### W-252 · Quick-split tool modes

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

The split tool can split at the pointer, at the nearest hit, or at the nearest beat, chosen by a modifier key.

- *Seen in the field:* Pro chopping workflows.
- *Who it helps:* Fast chopping.
- *Pre-screen note:* Onsets only describe the audio.

### W-253 · Fill the loop with copies

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Copy a clip as many times as fits inside the loop range.

- *Seen in the field:* Small common request.
- *Who it helps:* Looping ideas.
- *Pre-screen note:* UI.

### W-254 · Bar numbers inside long clips

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Long clips show bar numbers along their top edge, so you can find places inside them.

- *Seen in the field:* Small display request.
- *Who it helps:* Long recordings.
- *Pre-screen note:* UI.

### W-255 · Swap two tracks' contents

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Swap the clips (and optionally devices) of two tracks in one step.

- *Seen in the field:* Small request.
- *Who it helps:* Re-routing ideas.
- *Pre-screen note:* UI.

### W-256 · Merge tracks

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Merge the clips of several tracks onto one track, as layers or lanes, keeping their positions.

- *Seen in the field:* Common cleanup request.
- *Who it helps:* Tidying stems.
- *Pre-screen note:* Generic.

### W-257 · Explode a multi-channel file

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Split a multi-channel recording (e.g. 8 channels from an interface) into one track per channel, named by channel.

- *Seen in the field:* Common for live recordings.
- *Who it helps:* Live and multi-mic recordings.
- *Pre-screen note:* Generic.

### W-258 · Explode a MIDI track by note or channel

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Split one MIDI track into several tracks by note number (each drum to its own track) or by MIDI channel.

- *Seen in the field:* Common for imported drum MIDI.
- *Who it helps:* Imported MIDI.
- *Pre-screen note:* Generic.

### W-406 · Loop recording that groups takes per pass

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

When loop-recording several inputs, takes are grouped by pass (all mics of pass 3 together), not by input.

- *Seen in the field:* A 2026 forum complaint about a major DAW.
- *Who it helps:* Band recording.
- *Pre-screen note:* Generic.

### W-433 · Note colour by velocity, pitch or channel

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Colour notes in the roll by velocity, pitch class, MIDI channel or source clip, switched from the toolbar.

- *Seen in the field:* A common roll option.
- *Who it helps:* Reading dense parts.
- *Pre-screen note:* UI.

### W-434 · Draw velocities with a line

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Draw a straight line or curve across the velocity lane to set a ramp in one stroke.

- *Seen in the field:* A common lane gesture.
- *Who it helps:* Crescendos and fades.
- *Pre-screen note:* UI.

### W-435 · Audio to grid in one action

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Slice a loose audio performance at its hits and snap each slice to the grid in one action, with a strength setting and an undo.

- *Seen in the field:* A top request from sample flippers.
- *Who it helps:* Tightening loops.
- *Pre-screen note:* Onsets cut and describe; slices are never classified (Sunhouse rule). *If a claim turns up:* Slice only, then quantize by hand.

### W-436 · Snap to the song's chords

**Area:** Editing · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v5.0.0

In the roll, an optional snap that keeps dragged notes on the current chord's tones from the chord lane.

- *Seen in the field:* A popular chord-aware editing aid.
- *Who it helps:* Writers who know less theory.
- *Pre-screen note:* A chord change is never carried automatically into another sequence, and no harmony indicator is drawn between parts (Mixed In Key US 12,300,203 B2). The snap applies only while dragging by hand, to the user's own chord lane. *If a claim turns up:* Scale snap only (already planned).

### W-455 · See the hidden parts of a trimmed clip

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

While dragging a trimmed clip's edge, the hidden audio or notes beyond it show faintly, so you know what you will reveal.

- *Seen in the field:* A small pro-editor nicety.
- *Who it helps:* Precise trims.
- *Pre-screen note:* UI.

### W-456 · Paste clip settings only

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Copy one clip's settings (gain, fades, pitch, stretch mode, colour) and paste them onto other clips without moving their audio.

- *Seen in the field:* A common bulk-edit wish.
- *Who it helps:* Consistent edits.
- *Pre-screen note:* UI.

### W-457 · Enter notes by scale degree

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Type scale-degree numbers (1–7, with sharp or flat) to enter notes in the song's key, for writers who think in numbers.

- *Seen in the field:* Number-system writers ask for this.
- *Who it helps:* Writers and learners.
- *Pre-screen note:* Generic input.

### W-489 · Alternate on every Nth loop

**Area:** Editing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

A looped clip can play an alternate clip of your own every 2nd, 4th or 8th repeat, for variation without copying.

- *Seen in the field:* Variation without copy-paste is a common wish.
- *Who it helps:* Loop-based beats.
- *Pre-screen note:* The user's own clips; deterministic.

## Transport

### W-259 · Play from the mouse position

**Area:** Transport · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

A key plays from wherever the pointer is on the timeline, without moving the saved play start.

- *Seen in the field:* Small, loved behaviour.
- *Who it helps:* Fast auditioning.
- *Pre-screen note:* UI.

### W-260 · Loop playback count

**Area:** Transport · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Loop a range N times and then stop or carry on, for practice and auditioning.

- *Seen in the field:* Practice request.
- *Who it helps:* Learners and editing.
- *Pre-screen note:* Generic.

### W-261 · Tempo-change audition

**Area:** Transport · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Hear the song at a trial tempo without changing it. Keep it when you like it.

- *Seen in the field:* Writers try tempos often.
- *Who it helps:* Choosing a tempo.
- *Pre-screen note:* Generic stretch or varispeed.

### W-262 · Click that changes to a shaker after the count-in

**Area:** Transport · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

The click can turn into a quieter or softer sound after the count-in, or mute in chosen sections.

- *Seen in the field:* Session players' request.
- *Who it helps:* Recording comfort.
- *Pre-screen note:* Generic.

## Modulation

### W-263 · Macro curves

**Area:** Modulation · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Each macro mapping gets its own response curve (linear, ease, S-curve, steps, drawn), so one knob moves different things differently.

- *Seen in the field:* A 2026 DAW beta headline (macro curves).
- *Who it helps:* Expressive one-knob moves.
- *Pre-screen note:* Generic.

### W-264 · Toggle macros

**Area:** Modulation · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Macros can be on/off buttons or multi-position switches, not only knobs, and can be reordered by dragging.

- *Seen in the field:* A 2026 DAW beta headline (button macros).
- *Who it helps:* Performance-friendly racks.
- *Pre-screen note:* Generic.

### W-265 · State morph

**Area:** Modulation · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Store two (or four) complete states of a device or rack and morph between them with one knob or an XY pad.

- *Seen in the field:* Morphing is a top sound-design request.
- *Who it helps:* Sound designers and live tweaks.
- *Pre-screen note:* Interpolating the user's own settings.

### W-266 · Dice a device's sound

**Area:** Modulation · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Randomise a device's settings within ranges you set, with locks on the controls you want to keep. Seeded, undoable, and sound design only.

- *Seen in the field:* A randomise button arrived on devices in a 2026 DAW beta.
- *Who it helps:* Happy accidents in sound design.
- *Pre-screen note:* Random sound settings, not music. The owner decides whether it falls under the generator rule. *If a claim turns up:* Small *nudge* variations around the current settings only.

### W-267 · Sample-and-hold modulator

**Area:** Modulation · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Picks a new value at each step or note (from noise, an LFO or another track's level) and holds it, with glide.

- *Seen in the field:* A classic modulator that modern DAWs added in 2025.
- *Who it helps:* Classic random-step movement.
- *Pre-screen note:* Classic synth technique.

### W-268 · Random-walk modulator

**Area:** Modulation · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

A slowly drifting value that wanders within limits at a speed you set. Seeded.

- *Seen in the field:* Organic movement is a trending request.
- *Who it helps:* Subtle analogue-like drift.
- *Pre-screen note:* Generic.

### W-269 · Math modulator

**Area:** Modulation · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Combine two modulation sources: add, multiply, min, max, crossfade, or quantise to steps.

- *Seen in the field:* Added to a major DAW's modulators in 2025.
- *Who it helps:* Complex modulation from simple parts.
- *Pre-screen note:* Generic.

### W-270 · Note-triggered envelope on any parameter

**Area:** Modulation · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

An envelope modulator retriggered by the notes on a chosen track, applied to any parameter on any track.

- *Seen in the field:* Popular in modulation-centric DAWs.
- *Who it helps:* Rhythmic movement tied to a part.
- *Pre-screen note:* Generic.

### W-271 · Shared song LFO

**Area:** Modulation · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

One LFO at song level that many parameters on many tracks can follow, so movement stays in phase across the mix.

- *Seen in the field:* Common request for synced movement.
- *Who it helps:* Pumping and breathing effects across a mix.
- *Pre-screen note:* Generic.

### W-272 · Macros that change per section

**Area:** Modulation · **Size:** M · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v3.0.0

A macro can hold a different value in each song section (verse, chorus, drop) and glide between them at the section line.

- *Seen in the field:* An arrangement-aware modulation idea that producers love.
- *Who it helps:* Arrangement energy changes.
- *Pre-screen note:* Section values sit on the section lane itself; no separate list driving the view (Apple segment rule). *If a claim turns up:* Ordinary automation written per section.

### W-273 · Pitch follower modulator

**Area:** Modulation · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Turns the pitch of an audio track into a modulation source for any parameter (a filter follows a singer's notes).

- *Seen in the field:* A sound-design request.
- *Who it helps:* Creative vocal-driven effects.
- *Pre-screen note:* Pitch read by YIN (searched clear). It modulates another parameter and never tunes one recording to another (D16). *If a claim turns up:* MIDI-note pitch only.

### W-274 · Key-tracking curves for any parameter

**Area:** Modulation · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Map the played note to any parameter with a curve you draw (brighter high notes, longer low-note decays).

- *Seen in the field:* Sound-design staple.
- *Who it helps:* Playable presets.
- *Pre-screen note:* Generic.

### W-275 · Sound history for each device

**Area:** Modulation · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Every device keeps a list of its recent sounds. Step back through them or star one as a snapshot, separately from the project's undo.

- *Seen in the field:* Sound designers often lose a good sound while tweaking.
- *Who it helps:* Sound design.
- *Pre-screen note:* Generic.

### W-276 · Blend two presets of any plugin

**Area:** Modulation · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

For any hosted plugin, store two presets and blend between them with one knob (the parameters are interpolated).

- *Seen in the field:* Preset morphing is a popular request.
- *Who it helps:* Sound design with your own plugins.
- *Pre-screen note:* Generic parameter interpolation through the plugin's public parameters.

## Hosting

### W-277 · Run any plugin oversampled

**Area:** Hosting · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Wrap any hosted plugin to run at 2x, 4x or 8x the project rate, to reduce aliasing in older plugins.

- *Seen in the field:* A popular host feature request.
- *Who it helps:* Better sound from older plugins.
- *Pre-screen note:* Generic resampling.

### W-278 · Run any plugin on mid or side only

**Area:** Hosting · **Size:** M · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Wrap any hosted plugin so it processes only the mid, only the side, or left and right separately.

- *Seen in the field:* A mixing-engineer favourite.
- *Who it helps:* Mid/side processing with any plugin.
- *Pre-screen note:* The width rule: never a split that keeps the lows out of a widening between 150 Hz and 6 kHz (Dolby US 8,391,498). Mid/side routing only. *If a claim turns up:* Already scoped.

### W-279 · Hear only what a device changes

**Area:** Hosting · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Listen to the difference a device makes (its output minus its input), at matched delay and level, on any stock device or plugin.

- *Seen in the field:* Hearing only what a plugin changes is a popular feature of mixing plugins.
- *Who it helps:* Learning what processing does.
- *Pre-screen note:* Generic subtraction.

### W-280 · Override a plugin's reported latency

**Area:** Hosting · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Set a plugin's latency by hand when it reports wrongly, with a ping test that measures it for you.

- *Seen in the field:* A common hosting fix.
- *Who it helps:* Keeping tracks in time.
- *Pre-screen note:* Generic.

## Analysis

### W-281 · Note heat view of audio

**Area:** Analysis · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Above an audio clip, a strip shows which pitch classes are strong over time, to help you find the notes by ear.

- *Seen in the field:* Learners often ask which notes are in a sample.
- *Who it helps:* Learners and samplers.
- *Pre-screen note:* A chroma display only; no key detection, no harmony indicator between parts (Mixed In Key rules). Filings to be searched at the check. *If a claim turns up:* A plain spectrogram with note lines.

### W-282 · Timing drift graph

**Area:** Analysis · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v3.0.0

For a recorded performance, a graph of how far each hit sits from the grid over time, to spot rushing and dragging.

- *Seen in the field:* Drummers and producers love timing analysis.
- *Who it helps:* Tightening recordings.
- *Pre-screen note:* Describes only, with no gain change (outside the event-gain family). No consistency score or stroke type for lessons (D25). *If a claim turns up:* Show the markers without a graph.

### W-283 · How tight was that take

**Area:** Analysis · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v3.0.0

For a MIDI performance, a summary of average early or late timing and the spread, per drum or per hand.

- *Seen in the field:* Finger drummers want feedback.
- *Who it helps:* Practice and recording.
- *Pre-screen note:* MIDI input only, never audio-based stroke scoring (D25). *If a claim turns up:* Already scoped.

### W-284 · Overlay two takes

**Area:** Analysis · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Draw two takes' waveforms on top of each other, offset by colour, to compare timing and dynamics by eye.

- *Seen in the field:* Comping help.
- *Who it helps:* Comping vocals and drums.
- *Pre-screen note:* Display.

### W-285 · Low-end mono check

**Area:** Analysis · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

A meter of how much the bass below a frequency you set is in mono, with an alert when it isn't.

- *Seen in the field:* Club-ready low end is a top topic.
- *Who it helps:* Dance and hip-hop mixes.
- *Pre-screen note:* Correlation in a band (public).

### W-286 · Range summary per track

**Area:** Analysis · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

For each MIDI track, the lowest and highest notes and the most-used range, shown in the header.

- *Seen in the field:* Arranging aid.
- *Who it helps:* Avoiding parts that clash in range.
- *Pre-screen note:* Arithmetic.

### W-287 · Project stats

**Area:** Analysis · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Counts of tracks, devices, notes, clips, samples, length and CPU peak, with a printable summary.

- *Seen in the field:* Fun and useful.
- *Who it helps:* Curiosity and troubleshooting.
- *Pre-screen note:* Generic.

### W-288 · Frequency-to-note readout everywhere

**Area:** Analysis · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Every frequency control and analyser can show note names (A4 = 440 Hz) and cents beside Hz, set globally.

- *Seen in the field:* Musicians think in notes.
- *Who it helps:* Tuning EQs and filters musically.
- *Pre-screen note:* Arithmetic.

### W-289 · Instrument range overlay on the EQ

**Area:** Analysis · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Shade where common instruments' fundamentals and harmonics sit on any EQ or analyser, as a guide.

- *Seen in the field:* A classic EQ chart, loved by learners.
- *Who it helps:* Learning EQ.
- *Pre-screen note:* Public knowledge, drawn by us.

### W-290 · Tempo note-length calculator

**Area:** Analysis · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

A small panel: the song's tempo turned into milliseconds and hertz for every note value (dotted and triplet), to set delays and releases.

- *Seen in the field:* A classic producer cheat sheet.
- *Who it helps:* Setting delays and pre-delays.
- *Pre-screen note:* Arithmetic.

### W-410 · Multi-band spectrum and stereo meter on the master

**Area:** Analysis · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

A master meter showing per-band levels, stereo width per band, and phase correlation at once.

- *Seen in the field:* A 2025 forum wishlist (advanced metering).
- *Who it helps:* Mastering learners.
- *Pre-screen note:* Public measures.

## Delivery

### W-291 · Press kit folder

**Area:** Delivery · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Export a press kit folder: cover art, a short bio you write, credits, the track list, the lyrics, a high-quality master, a preview, and a links text file.

- *Seen in the field:* Independent artists need press kits constantly.
- *Who it helps:* Independent artists.
- *Pre-screen note:* The user's own content.

### W-292 · Your catalogue

**Area:** Delivery · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

A catalogue view of every finished song: cover, tempo, key, mood tags you set, release status, versions and stems, each opening its project.

- *Seen in the field:* Beat sellers and artists juggle hundreds of songs.
- *Who it helps:* Producers with big back catalogues.
- *Pre-screen note:* Local only.

### W-293 · Registration data export

**Area:** Delivery · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Export each song's writers, splits, ISRC and length as a spreadsheet you can use to fill in rights registrations. Data only, with a note that it isn't legal advice.

- *Seen in the field:* Registration admin is a common indie headache.
- *Who it helps:* Songwriters.
- *Pre-screen note:* Export of the user's own data; no claims made for them.

### W-294 · Cover art checker

**Area:** Delivery · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Checks cover art against the size, squareness, format and resolution you set for a release, and offers a resized copy.

- *Seen in the field:* Distributors reject wrong-size art.
- *Who it helps:* Independent releases.
- *Pre-screen note:* Image checks.

### W-295 · DJ tool pack

**Area:** Delivery · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Export a DJ pack: an extended mix, an intro-outro edit, an acapella and an instrumental (from your own tracks, not separation), plus drum and bass loops, all named and tempo-tagged.

- *Seen in the field:* DJs ask producers for tool packs.
- *Who it helps:* Dance producers.
- *Pre-screen note:* Renders of the user's own tracks.

### W-296 · Remix pack

**Area:** Delivery · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Export a remix-contest pack: stems from bar 1, MIDI for every part, the tempo map, a readme with the key and tempo, and your own licence note text.

- *Seen in the field:* Remix contests are popular community events.
- *Who it helps:* Artists running remix contests.
- *Pre-screen note:* The user's own content; the licence note is written by the user.

### W-297 · Cue sheet export

**Area:** Delivery · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

For film, TV or game placements, export a cue sheet listing each cue's start, length, title, writers and use, from your markers.

- *Seen in the field:* Sync placements need cue sheets.
- *Who it helps:* Sync composers.
- *Pre-screen note:* The user's own data.

### W-298 · Cutdown versions

**Area:** Delivery · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Make 60-, 30- and 15-second cutdowns of a song by choosing sections. Each is rendered with a clean ending made from your own tail.

- *Seen in the field:* Sync libraries and ads need cutdowns.
- *Who it helps:* Sync and advertising work.
- *Pre-screen note:* Editing and rendering.

### W-299 · Delivery naming presets

**Area:** Delivery · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Naming patterns for exports that match common label, library and distributor conventions, which you can edit and save.

- *Seen in the field:* Small, constant delivery need.
- *Who it helps:* Professional deliveries.
- *Pre-screen note:* Generic.

### W-300 · Sample pack builder

**Area:** Delivery · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Build a full sample pack: pick loops and one-shots from your songs, render them with tails, tag them with tempo and key, add a demo track, and export a tidy folder tree.

- *Seen in the field:* Selling packs is a big producer income stream.
- *Who it helps:* Producers who sell packs (Wavelyne's own sounds are pack-safe by the EULA).
- *Pre-screen note:* The user's own content; the EULA rules for Wavelyne's own sounds.

### W-301 · Seamless loop render

**Area:** Delivery · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Render a loop so its reverb and delay tails wrap back to the start, giving a loop that repeats with no gap or jump.

- *Seen in the field:* Loop-makers' and game-audio request.
- *Who it helps:* Loop packs and games.
- *Pre-screen note:* Generic rendering.

### W-302 · Preset pack export

**Area:** Delivery · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v3.0.0

Bundle your own presets for Wavelyne's devices into a shareable pack file, with names, tags and an optional demo.

- *Seen in the field:* Preset sharing is a big community activity.
- *Who it helps:* Sound designers.
- *Pre-screen note:* The user's own presets.

### W-303 · Upload text template

**Area:** Delivery · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Fill-in text templates for upload descriptions (title, tempo, key, credits, links), filled from the song's data and copied in one click.

- *Seen in the field:* Beat uploaders type this out daily.
- *Who it helps:* Beat sellers.
- *Pre-screen note:* Templating; no AI text.

### W-304 · Beat tape order

**Area:** Delivery · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Order finished beats into a tape with skits between them, tags and transitions, then export as one long file plus a track list with times.

- *Seen in the field:* Beat tapes are a classic producer format.
- *Who it helps:* Hip-hop producers.
- *Pre-screen note:* Rendering.

### W-305 · Loudness-matched client preview

**Area:** Delivery · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Export a preview for a client at a chosen loudness, with your contact details in the metadata, without touching the master.

- *Seen in the field:* Client communication need.
- *Who it helps:* Freelance producers.
- *Pre-screen note:* Generic.

### W-306 · Spoken cue click track

**Area:** Delivery · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Export a click track for live players with section names spoken in the OS's own voice (*Verse*, *Chorus*) a bar before each section.

- *Seen in the field:* Worship and live bands use cue clicks.
- *Who it helps:* Live bands.
- *Pre-screen note:* OS text-to-speech only, as the lessons' Read Aloud already does; no voice model is shipped. *If a claim turns up:* Recorded cue words of the user's own.

### W-307 · Hit-point tempo finder

**Area:** Delivery · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Type the times of important moments (cuts, hits, a logo) and Wavelyne suggests tempos that land them on beats, then writes the tempo map.

- *Seen in the field:* A classic film-composer tool.
- *Who it helps:* Film and game scoring.
- *Pre-screen note:* Arithmetic.

### W-411 · Game-audio markers export

**Area:** Delivery · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Export markers and loop regions as a text or CSV list for game engines and middleware, with names and times.

- *Seen in the field:* A 2025 forum wishlist (a game-audio export bridge).
- *Who it helps:* Game composers.
- *Pre-screen note:* Generic text formats; vendor names only as facts.

### W-465 · Subtitle file from lyrics

**Area:** Delivery · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Export the Lyric Lane's timed lines as a subtitle file (SRT) for video editors and lyric videos.

- *Seen in the field:* Lyric videos are everywhere.
- *Who it helps:* Promotion.
- *Pre-screen note:* An open text format.

### W-485 · Vinyl pre-check

**Area:** Delivery · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Checks a master for vinyl problems: lows in the sides, harsh sibilance, extreme highs and phase issues, with plain advice.

- *Seen in the field:* Vinyl releases are popular with indie artists.
- *Who it helps:* Vinyl releases.
- *Pre-screen note:* Public measures.

### W-486 · Stem loudness report

**Area:** Delivery · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

With a stem export, write a text report of each stem's loudness, peak and length.

- *Seen in the field:* Mix engineers and labels ask for this.
- *Who it helps:* Professional deliveries.
- *Pre-screen note:* BS.1770 is public.

## Courses

### W-308 · New course: Sound design and synthesis

**Area:** Courses · **Size:** L · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A course on making sounds with Wavelyne's synths: oscillators, filters, envelopes, LFOs and FM, with live wave and spectrum views and set targets to match.

- *Seen in the field:* Synthesis tutorials are among the most-watched production content.
- *Who it helps:* Learners (fills a gap among the 15 courses).
- *Pre-screen note:* Written by us; target matching compares settings, not recordings.

### W-309 · New course: Beat making

**Area:** Courses · **Size:** L · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A course from first drum pattern to a finished beat: drums, 808s, chops, arrangement and a mixdown, in Wavelyne's own tools.

- *Seen in the field:* Beat-making tutorials dominate YouTube.
- *Who it helps:* The primary persona and learners.
- *Pre-screen note:* Written by us.

### W-310 · New course: Singing

**Area:** Courses · **Size:** L · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Breath, pitch-matching, range and phrasing exercises that listen through the mic and show the pitch line, with no score from timbre.

- *Seen in the field:* Singing apps are a huge category.
- *Who it helps:* Singers and topliners.
- *Pre-screen note:* Pitch is read by the existing detectors. No stroke or consistency scoring from audio (D25). Pitch-correction rules D12–D14 are untouched (nothing is corrected). *If a claim turns up:* Exercises with a reference tone only and no listening.

### W-311 · New course: Recording at home

**Area:** Courses · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Mic placement, gain staging, rooms and headphones, taught with Wavelyne's meters and the rehearsal check.

- *Seen in the field:* Home-recording basics are a top beginner need.
- *Who it helps:* Beginners.
- *Pre-screen note:* Written by us.

### W-312 · New course: Mastering

**Area:** Courses · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Loudness, tonal balance, dynamics and delivery targets, using Wavelyne Master and the checks.

- *Seen in the field:* Mastering tutorials are popular.
- *Who it helps:* Learners finishing songs.
- *Pre-screen note:* Written by us; no genre-to-settings mapping (Landr rule).

### W-313 · New course: Music business basics

**Area:** Courses · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Splits, credits, registrations, metadata, sample clearance and release steps, explained in plain words, with a note that it is not legal advice.

- *Seen in the field:* Creators ask for business basics constantly.
- *Who it helps:* Independent artists.
- *Pre-screen note:* Education only, with a clear not-legal-advice notice.

### W-314 · New course: Scoring for picture and games

**Area:** Courses · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Hit points, tempo maps, loops, stingers and cue sheets, taught with Wavelyne's tools.

- *Seen in the field:* Media composition is a growing career path.
- *Who it helps:* Aspiring media composers.
- *Pre-screen note:* Written by us.

## Devices

### W-323 · Oscilloscope

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A tempo-synced oscilloscope device that draws a stable waveform per beat or per cycle, for seeing kick shapes, phase and clipping.

- *Seen in the field:* Scope plugins are popular for kick and bass design.
- *Who it helps:* Sound design and learning.
- *Pre-screen note:* Generic display.

### W-324 · LFO to MIDI controller

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A device that sends an LFO or envelope as MIDI controller messages to hardware synths or plugins.

- *Seen in the field:* Hardware users request this.
- *Who it helps:* Hybrid setups.
- *Pre-screen note:* Generic.

### W-325 · MIDI channel router

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Route, filter or merge MIDI by channel, note range or message type between tracks.

- *Seen in the field:* A MIDI-routing staple.
- *Who it helps:* Multi-timbral hardware and plugins.
- *Pre-screen note:* Generic.

### W-326 · Program change sender

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Send program and bank changes at the start of a clip or a section, to recall sounds on hardware.

- *Seen in the field:* Hardware users request this.
- *Who it helps:* Hybrid and live setups.
- *Pre-screen note:* Generic.

### W-327 · Stereo balance fixer

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Measures a lopsided stereo recording and offers a fixed balance offset to centre it, which you can then tweak.

- *Seen in the field:* Common recording fix.
- *Who it helps:* Fixing recordings.
- *Pre-screen note:* A measurement plus one static gain.

### W-328 · Note length limiter

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A MIDI device that clamps note lengths to a minimum and maximum, or forces every note to a fixed length, for one-shots and plucks.

- *Seen in the field:* Small MIDI tool.
- *Who it helps:* Drum and pluck programming.
- *Pre-screen note:* Generic.

### W-329 · Velocity to sample start

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Harder hits start the sample a little earlier (more attack) and softer hits later, set per pad.

- *Seen in the field:* A realism trick for drums.
- *Who it helps:* Natural-sounding programmed drums.
- *Pre-screen note:* Generic sampler control.

### W-330 · Sidechain from MIDI notes

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Any ducker or compressor can be keyed by a MIDI track's notes (with a set envelope) instead of audio, so a muted ghost kick can drive the pump.

- *Seen in the field:* A silent kick feeding a sidechain is a top EDM technique.
- *Who it helps:* EDM and pop producers.
- *Pre-screen note:* Triggered by notes, not audio, so it is outside the event-gain family.

### W-380 · Stereo rotator

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Rotates the stereo image (left–right balance against width) without changing the low end, as a mastering touch-up.

- *Seen in the field:* A mastering-utility request.
- *Who it helps:* Mastering.
- *Pre-screen note:* A matrix rotation; no frequency split, so the width rule is untouched.

### W-381 · Frequency panner

**Area:** Devices · **Size:** M · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Pan different frequency bands to different places (hats right, shakers left) inside one sound, drawn as a curve.

- *Seen in the field:* Spectral panning is a creative-mix favourite.
- *Who it helps:* Creative mixing.
- *Pre-screen note:* Every band can be panned and no low band is ever held back from widening (width rule, Dolby US 8,391,498 B2). Pan only, never decorrelation. *If a claim turns up:* Three fixed bands, each panned.

### W-382 · Capture a reverb tail as a sample

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Freeze any reverb or delay tail and save it as a sample on a pad or clip, for pads and textures.

- *Seen in the field:* Resampling tails is a popular sound-design trick.
- *Who it helps:* Sound designers.
- *Pre-screen note:* Rendering.

### W-383 · Pad maker

**Area:** Devices · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Turn any short sound into an endless, evolving pad by sustaining its spectrum, with motion, blur and tone controls.

- *Seen in the field:* Plugins that turn any sound into a pad are popular.
- *Who it helps:* Ambient and cinematic.
- *Pre-screen note:* Spectral sustain is an old research technique; spectral-freeze filings to be searched at the check. No room size. *If a claim turns up:* A granular hold on Stratum's engine.

### W-384 · Note looper

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Record MIDI loops live with overdub, undo the last layer and clear, synced to the tempo, on any instrument track.

- *Seen in the field:* Live MIDI looping is a performer request.
- *Who it helps:* Live performers and jamming.
- *Pre-screen note:* Generic.

### W-385 · Extreme stretch mode for clips

**Area:** Devices · **Size:** M · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A spectral time-stretch mode for audio clips that stays clean at 10–100x, for ambient textures from any sound.

- *Seen in the field:* Extreme-stretch modes were 2026 additions in two DAWs.
- *Who it helps:* Ambient and sound design.
- *Pre-screen note:* Phase-vocoder stretching (very old technique); claims searched at the check. *If a claim turns up:* Granular extreme stretch only.

### W-412 · Cycle through chains on each note

**Area:** Devices · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v5.0.0

A rack can send each new note to its next chain (A, B, C, A…) for round-robin layers of whole instruments or effects.

- *Seen in the field:* Round-robin chains arrived in a 2026 DAW beta.
- *Who it helps:* Realistic repeats and creative variation.
- *Pre-screen note:* One counter for the rack, stepped once per onset instant (Fable Sounds US 8,404,958 B2 rule, to 2028-01-17), never a position per note. *If a claim turns up:* A seeded choice per onset with nothing stored.

### W-413 · Doppler fly-by

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Makes a sound pass by the listener: the pitch bends, the pan sweeps and the level and tone change, with speed, distance and direction set or automated.

- *Seen in the field:* A popular sound-design effect for transitions.
- *Who it helps:* Transitions and cinematic FX.
- *Pre-screen note:* Old physics.

### W-414 · Distance control

**Area:** Devices · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Moves a sound nearer or farther away: level, high-frequency loss with distance, and the dry-to-early-reflection balance, with no room size.

- *Seen in the field:* Depth-mixing tools are popular.
- *Who it helps:* Mixing depth.
- *Pre-screen note:* No room-size control. Air absorption here is a function of distance on the dry path, never a reverb's decay set from size (US 10,559,295 B1 claim 8). *If a claim turns up:* Level and high-cut only.

### W-415 · Preset change automation

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Automate a device or plugin switching between saved presets at chosen moments, with a short crossfade.

- *Seen in the field:* Live and arrangement request.
- *Who it helps:* Sound changes per section.
- *Pre-screen note:* Generic.

### W-416 · Batch process files through a chain

**Area:** Devices · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Run a folder of audio files through a device chain offline (normalise, EQ, trim, convert), saving new copies.

- *Seen in the field:* Sample-library and podcast chore.
- *Who it helps:* Library prep.
- *Pre-screen note:* Generic.

### W-417 · Merge chosen stems back into one clip

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

After separating a clip, merge any chosen stems back into a single clip (for example everything but the vocal).

- *Seen in the field:* Added in a 2026 DAW update.
- *Who it helps:* Quick instrumentals and acapellas from separated stems.
- *Pre-screen note:* Mixing the in-house model's outputs (M17).

### W-462 · Find a control by name

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Type *cutoff* or *release* to find matching controls across every device and plugin on the track or in the project, then jump to them.

- *Seen in the field:* Deep plugins hide controls.
- *Who it helps:* Speed with big plugins.
- *Pre-screen note:* Through public parameter names.

### W-463 · Pinned controls on the track header

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Pin any device's control to the track header and mixer strip, so you can reach your favourite knobs without opening devices.

- *Seen in the field:* Quick-control requests are common.
- *Who it helps:* Speed.
- *Pre-screen note:* UI.

### W-479 · Proximity control

**Area:** Devices · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Add or remove the bass build-up of a close mic with one knob, to fix a boomy vocal or warm a thin one.

- *Seen in the field:* A common vocal fix.
- *Who it helps:* Vocal recording.
- *Pre-screen note:* A shelving filter with a distance curve (old technique).

## Vocals

### W-339 · Vocal stack starter

**Area:** Vocals · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

One click makes a lead, two doubles, an ad-lib track and a harmony track, with routing to a vocal bus, pans, colours and Takelight on the lead.

- *Seen in the field:* Vocal-stack setup is a daily chore.
- *Who it helps:* Rap, pop and R&B producers.
- *Pre-screen note:* Templating.

### W-340 · Double-tracking guide lines

**Area:** Vocals · **Size:** S · **Legal pre-screen:** Held · **Status:** picked, round 2, 2026-12-07 → v4.0.0

On a double, faint lines show where the lead's syllables start, so you can line the double up by hand quickly.

- *Seen in the field:* Aligning doubles is a top vocal chore.
- *Who it helps:* Vocal producers.
- *Pre-screen note:* Automatic vocal-alignment patents exist (and D16 rules out tuning one recording to another), so guides only; nothing moves automatically. *If a claim turns up:* Already scoped as manual.

### W-341 · Lyric drafts

**Area:** Vocals · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Keep alternative verses or lines in the Lyric Lane as drafts, and switch which one shows and sings.

- *Seen in the field:* Writers keep many versions of lines.
- *Who it helps:* Songwriters and topliners.
- *Pre-screen note:* Generic.

### W-342 · Line timing check

**Area:** Vocals · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Shows how long each lyric line takes at the song's tempo against the bars it has, so you can fit words before recording.

- *Seen in the field:* Topliners ask for this.
- *Who it helps:* Topliners.
- *Pre-screen note:* Arithmetic.

### W-343 · Lyric spellcheck

**Area:** Vocals · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Spellcheck in the Lyric Lane, per language, with slang words you can add to your own list.

- *Seen in the field:* Small, common need.
- *Who it helps:* Writers.
- *Pre-screen note:* Dictionary and engine licences to be checked at the check (permissive or MPL only). *If a claim turns up:* Only a personal word list, without a dictionary.

### W-344 · Ad-lib pad

**Area:** Vocals · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A pad bank of your recorded ad-libs and vocal one-shots for this song, to play or drag in quickly.

- *Seen in the field:* Ad-libs are central to rap production.
- *Who it helps:* Rap producers.
- *Pre-screen note:* Generic sampler.

## Editors

### W-354 · Tracker view for any note clip

**Area:** Editors · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Show any note clip as a vertical tracker list (rows of notes, velocities and effect columns) for fast keyboard-only editing.

- *Seen in the field:* Tracker culture is having a revival.
- *Who it helps:* Keyboard-centric and chiptune producers.
- *Pre-screen note:* Generic UI.

### W-355 · Event list editor

**Area:** Editors · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A table of every MIDI event in a clip (notes, controllers, program changes), sortable and editable by typing.

- *Seen in the field:* A pro MIDI staple.
- *Who it helps:* Precise MIDI edits.
- *Pre-screen note:* Generic.

### W-356 · Drum editor with note-off view

**Area:** Editors · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A drum-grid option that shows hits as diamonds (no length) with velocity as size, as classic drum editors do.

- *Seen in the field:* A classic drum-editing view.
- *Who it helps:* Drum programmers.
- *Pre-screen note:* Generic.

### W-357 · Two editors side by side

**Area:** Editors · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Open the piano roll for two tracks side by side, synced in time, to write a bass against a melody.

- *Seen in the field:* Common request.
- *Who it helps:* Writing parts together.
- *Pre-screen note:* UI.

### W-358 · Audio editor with spectral repair brushes

**Area:** Editors · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A brush in the clip editor to paint out a cough or squeak on the spectrogram, using the planned repair engine.

- *Seen in the field:* Spectral repair is raved about.
- *Who it helps:* Fixing recordings.
- *Pre-screen note:* Uses the planned spectral editor; patent checks follow the M17 records.

## Safety

### W-367 · Safe disk space check

**Area:** Safety · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Before recording or exporting, Wavelyne estimates the space needed and warns early if the drive is too small.

- *Seen in the field:* Lost-take horror stories.
- *Who it helps:* Recording.
- *Pre-screen note:* Generic.

### W-368 · Export check before overwrite

**Area:** Safety · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

When an export would overwrite a file, show its date and size and offer to keep both.

- *Seen in the field:* Small safety request.
- *Who it helps:* Delivery safety.
- *Pre-screen note:* UI.

### W-369 · Sample relink by fingerprint

**Area:** Safety · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Find moved samples by their audio fingerprint (not only their name), even if they were renamed.

- *Seen in the field:* Missing-file pain is universal.
- *Who it helps:* Old projects.
- *Pre-screen note:* Content hashing. The landmark-fingerprint founding patent expired in 2024 (already searched). *If a claim turns up:* Relink by size and length only.

### W-370 · Project restore points before big actions

**Area:** Safety · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Before risky actions (tidy, bulk replace, history rewrite), Wavelyne saves a named restore point automatically.

- *Seen in the field:* Mistake recovery is a 2026 forum topic.
- *Who it helps:* Peace of mind.
- *Pre-screen note:* Generic.

### W-440 · Auto-save of plugin states

**Area:** Safety · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Hosted plugin states are saved with each autosave, so a crash never loses a synth patch you tweaked.

- *Seen in the field:* Crash horror stories.
- *Who it helps:* Peace of mind.
- *Pre-screen note:* Generic.

## Onboarding

### W-393 · Setup assistant

**Area:** Onboarding · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

First run (or any time): choose the audio device, test it with a tone, find MIDI devices, choose your sound folders, and set the theme and language.

- *Seen in the field:* Beginners struggle with audio setup.
- *Who it helps:* Beginners.
- *Pre-screen note:* UI.

### W-394 · Beginner mode

**Area:** Onboarding · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

A simpler first screen showing only the browser, Pattern Rack, arrangement and mixer, with more panels opening as you need them.

- *Seen in the field:* A simplified beat mode was added to a hardware sampler platform in 2026.
- *Who it helps:* Absolute beginners and learners.
- *Pre-screen note:* UI.

### W-395 · Switch access for the whole app

**Area:** Onboarding · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Control Wavelyne with one or two switches that scan through controls, for producers with limited movement.

- *Seen in the field:* Accessibility advocates ask for this.
- *Who it helps:* Producers with motor disabilities.
- *Pre-screen note:* Generic accessibility technique.

### W-396 · Visual alerts for sounds

**Area:** Onboarding · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Every sound the app makes (an alert, the click, an error) can also show as a flash or a caption.

- *Seen in the field:* An accessibility request.
- *Who it helps:* Deaf and hard-of-hearing users.
- *Pre-screen note:* UI.

### W-397 · Shortcut conflict finder

**Area:** Onboarding · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Lists keyboard shortcuts that clash or are missing, and fixes them in one place.

- *Seen in the field:* Small, common request.
- *Who it helps:* Custom keymaps.
- *Pre-screen note:* UI.

## Rights

### W-399 · Title clash check

**Area:** Rights · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

When you name a song, Wavelyne checks your own catalogue for the same or very similar titles and warns you.

- *Seen in the field:* Duplicate titles cause distribution problems.
- *Who it helps:* Prolific producers.
- *Pre-screen note:* Local check of the user's own data only (not a trademark search).

### W-400 · Sound origin on every clip

**Area:** Rights · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v4.0.0

Each clip remembers where its audio came from (recorded here, a pack, made by MIDI Master, a stem split) and shows it on hover and in reports.

- *Seen in the field:* Provenance matters more in the AI era.
- *Who it helps:* Clearance and honesty.
- *Pre-screen note:* Local metadata.

### W-508 · Licence badge on loaded sounds

**Area:** Rights · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0–v5.0.0 (placed by the coding session)

When you load a sample from a pack with a licence note, a small badge on the clip shows its licence status (noted, unknown).

- *Seen in the field:* Clearance awareness.
- *Who it helps:* Selling music safely.
- *Pre-screen note:* Local metadata.

### W-509 · Credits prompt on finish

**Area:** Rights · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v2.0.0–v5.0.0 (placed by the coding session)

When you mark a song as finished, Wavelyne asks for any missing credits (writers, players, samples) before you export.

- *Seen in the field:* Missing credits cause disputes.
- *Who it helps:* Releases.
- *Pre-screen note:* The user's own data.

## Workflow

### W-418 · Start from a song

**Area:** Workflow · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

A start-screen option: load an audio file of your own, separate it into stems, find its tempo and lay its bar grid, ready to remix or study.

- *Seen in the field:* Added in FL Studio 2026.1.
- *Who it helps:* Remixers and learners.
- *Pre-screen note:* It combines planned parts (the in-house separation and tempo detection with D15).

### W-419 · Voice notes on the timeline

**Area:** Workflow · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Record a spoken note pinned to a moment in the song (*double this line*). It plays when you click it and never plays in the mix.

- *Seen in the field:* Collaborators leave voice notes constantly.
- *Who it helps:* Collaboration and self-reminders.
- *Pre-screen note:* Local recording.

### W-420 · Recall sheet for hardware settings

**Area:** Workflow · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Print or save a sheet of your outboard gear's knob settings per track (typed or photographed), kept with the project.

- *Seen in the field:* Hardware users need recall.
- *Who it helps:* Hybrid studios.
- *Pre-screen note:* Generic.

### W-421 · Waveform image export

**Area:** Workflow · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Export a clean picture of the song's waveform (colours of your choice) for artwork and social posts.

- *Seen in the field:* Waveform art is popular with artists.
- *Who it helps:* Promotion.
- *Pre-screen note:* Generic drawing.

### W-422 · Text tab export

**Area:** Workflow · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Export guitar, bass and drum parts as plain-text tab you can paste into forums and messages.

- *Seen in the field:* Text tab is still how many players share parts.
- *Who it helps:* Players sharing parts.
- *Pre-screen note:* Generic text layout.

### W-423 · Preview from any point

**Area:** Workflow · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Click anywhere on a file's preview waveform to hear from that point.

- *Seen in the field:* Added to FL Studio's preset browser in 2026.
- *Who it helps:* Long samples and songs.
- *Pre-screen note:* UI.

### W-467 · Track type quick bar

**Area:** Workflow · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

A small bar of your most-used track types and instruments for one-click new tracks.

- *Seen in the field:* Small speed request.
- *Who it helps:* Speed.
- *Pre-screen note:* UI.

### W-468 · Recent colours row

**Area:** Workflow · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

The colour picker shows your recently used colours first.

- *Seen in the field:* Tiny convenience.
- *Who it helps:* Organisation.
- *Pre-screen note:* UI.

## Writing

### W-445 · Songwriting board

**Area:** Writing · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

A board for a song in progress: title ideas, lyric fragments, chord ideas, reference notes and voice memos, linked to the project.

- *Seen in the field:* Songwriters juggle notes apps.
- *Who it helps:* Songwriters (Songwriting and Lyrics courses).
- *Pre-screen note:* Local only.

### W-446 · Title and hook bank

**Area:** Writing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

A personal bank of title and hook ideas with tags, searchable across projects.

- *Seen in the field:* Writers keep hook lists.
- *Who it helps:* Songwriters.
- *Pre-screen note:* Local only.

### W-447 · Co-write session timer

**Area:** Writing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

A shared timer and agenda for writing sessions (write, listen back, break), visible to every peer in a room.

- *Seen in the field:* Writing camps run on timers.
- *Who it helps:* Co-writers.
- *Pre-screen note:* Peer-to-peer only.

### W-469 · Song mood board

**Area:** Writing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

A board per song for images, colours, reference notes and words that set its mood, kept with the project.

- *Seen in the field:* Writers and artists use mood boards for direction.
- *Who it helps:* Artists and writers.
- *Pre-screen note:* The user's own content, kept locally.

### W-470 · Your progression notebook

**Area:** Writing · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Save chord progressions you wrote (from the chord lane) with names and notes, and drop them into new songs.

- *Seen in the field:* Writers reuse their own favourite progressions.
- *Who it helps:* Songwriters.
- *Pre-screen note:* The user's own progressions, which the owner may judge to be reuse rather than generating. No harmony indicator between parts. *If a claim turns up:* Save as chord-lane clips only.

### W-471 · Hear your lyrics at tempo

**Area:** Writing · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v5.0.0

The OS voice reads a lyric section in rhythm with the click, to test how the words fit before anyone sings.

- *Seen in the field:* Topliners test cadence constantly.
- *Who it helps:* Topliners and rappers.
- *Pre-screen note:* OS text-to-speech only, as Read Aloud already does; no voice model shipped. The Retake singer is separate. *If a claim turns up:* Click plus highlighted syllables only.

### W-472 · Two-language lyric view

**Area:** Writing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Show the lyrics beside your own translation line by line, for bilingual songs and for sharing meaning.

- *Seen in the field:* Bilingual releases are common.
- *Who it helps:* Bilingual artists.
- *Pre-screen note:* The user's own translation; no machine translation.

### W-473 · Compare lyric drafts

**Area:** Writing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Show what changed between two lyric drafts, line by line.

- *Seen in the field:* Writers revise lyrics many times.
- *Who it helps:* Songwriters.
- *Pre-screen note:* Text diff.

### W-474 · Scale finder

**Area:** Writing · **Size:** S · **Legal pre-screen:** Watch · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Pick notes on a keyboard or from a clip and see which scales and modes contain them, then set the song's scale in one click.

- *Seen in the field:* Learners often ask which scale a part is in.
- *Who it helps:* Learners and writers.
- *Pre-screen note:* Rule-based set matching on the user's chosen notes. No key detection from audio and no indicator between parts (Mixed In Key rules). *If a claim turns up:* A reference list only.

## Speed

### W-448 · Quick sketch mode

**Area:** Speed · **Size:** M · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

A mode where new tracks, sounds and patterns are one tap each, with big pads and no menus, for catching an idea in 60 seconds.

- *Seen in the field:* Phone beat apps are loved for speed.
- *Who it helps:* Capturing ideas fast.
- *Pre-screen note:* UI.

### W-449 · Undo-safe experiments

**Area:** Speed · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Mark a point, experiment freely, then keep or throw away everything since the mark in one step.

- *Seen in the field:* A safe way to try something and undo all of it is a common wish.
- *Who it helps:* Fearless experimenting.
- *Pre-screen note:* Built on the operation log and session branch.

## Finishing

### W-450 · Finish line checklist per song

**Area:** Finishing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Per-song stages (idea, arranged, recorded, mixed, mastered, released) with what's left, shown on the project board.

- *Seen in the field:* Finishing songs is the top producer struggle.
- *Who it helps:* Finishing more music.
- *Pre-screen note:* Local.

### W-451 · Fresh-ears playback

**Area:** Finishing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Plays your song after a break at the level you mixed it, with the master chain and meters hidden, as a listening check.

- *Seen in the field:* A popular mixing tip.
- *Who it helps:* Better mix judgements.
- *Pre-screen note:* UI.

### W-452 · Reference playlist

**Area:** Finishing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Keep a playlist of your own past songs and reference files per project, and switch to them at matched loudness from the transport.

- *Seen in the field:* Referencing is a top mix tip.
- *Who it helps:* Mixing.
- *Pre-screen note:* Loudness matching by BS.1770 (public). Reference audio stays where it is on the drive.

### W-453 · Mono, sides and band solo on the master

**Area:** Finishing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

Master-strip buttons to hear mono, only the sides, or only the lows, mids or highs, for checking. Monitoring only.

- *Seen in the field:* Quick checks requested in mixing forums.
- *Who it helps:* Mix checks.
- *Pre-screen note:* Monitoring only; never printed.

### W-454 · Loudness journey

**Area:** Finishing · **Size:** S · **Legal pre-screen:** Low · **Status:** picked, round 2, 2026-12-07 → v5.0.0

A graph of the song's short-term loudness under the waveform, with section names, so you can see the energy shape.

- *Seen in the field:* Energy-shape views are popular.
- *Who it helps:* Arrangement and mastering.
- *Pre-screen note:* Public measures.
