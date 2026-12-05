# Bug fixes: Freally Wavelyne

Every bug fixed in Freally Wavelyne, newest first: what broke, why, and how it was fixed, in the
words of the commit that fixed it, with its hash and date. Part of the changelog.

Gathered from the history by Freally Bugs' `fixes/harvest.py` (the owner, 2026-12-03:
*"i need all my repos/apps bug fixes to be somewhere and how i fixed them, like the
cause and everything as a part of my changelogs"*). It is run again after each fix;
a fix's commit says what broke, why, and how it was fixed.

123 fixes, the newest on 2026-12-04.

## 2026-12

### Settings > Speed's hint says what Quick speeds now, not a title that no longer turns, in all 18 languages

`5b5809b3`, 2026-12-04

time." Cause: the hint was written for the titlebar's turning wordmark (TASK-F01); since
TASK-679O (2026-11-22) the title stands still, and the owner's word of 2026-12-04 took the last
of its turn out (5f36d0b9). What Quick halves now is the stage's camera between views
(stage/camera/transition.ts, VIEW_MS) and a score's page turn (sheets/pace.ts).

Fix: "How fast the stage's camera moves between views and a score's pages turn. Quick takes
half the time.", translated into the 17 other catalogues; the component's comment with it.
appearance.speed.test.tsx pins the English (watched red first).

Verified: the new test and src/i18n (305 of 305), Prettier, ESLint.

### The updater asks this repository's own releases, MikesRuthless12/freally-wavelyne (owner, 2026-12-04)

`8389c014`, 2026-12-04

The owner, 2026-12-04: the updaters, like freallyproducts.com's download links, point to GitHub,
his AGPL-3.0 side's own releases. The app asked FreallyProducts/freally-wavelyne, a GitHub
organisation made 2026-09-02 that his account does not show as his, where nothing was ever
published (the legal register's flag on shell.updater).

Cause: build-updater-manifest.mjs wrote each installer's address under REPO =
FreallyProducts/freally-wavelyne, while release-upload.mjs uploads with `gh release` to this
checkout's own repository; nothing held the two together. Fix: both name
MikesRuthless12/freally-wavelyne, and a new test reads the script's REPO and tauri.conf.json's
endpoint and holds them to one repository.

(the rest: `git show 8389c014`)

### Two source tests read their file without expect (clippy red: expect_used)

`e6bcfb70`, 2026-12-04

expect() on an Option value (and the grain-layer test the same way).

Cause: the B-9 and B-16 tests (4d9b0051, 840c5da9) used .expect(), which the workspace's clippy
lints deny in tests; every_web_view_is_quiet reads its files with unwrap_or_else and a panic! that
names the file.

Fix: the same shape. clippy -D warnings green by itself (41 s).

### Five heavy checks get 30 s of their own: the two axe sweeps and the Grade sentences per language (recovery; they timed out beside a CI run)

`3891d6d9`, 2026-12-04

axe sweeps in both themes timed out at 5 s (and a timed-out axe left 'Axe is already running' for
the next), and the Grade panel's sentences in pl.

Cause: each sweeps a whole face, or every key of a language from its file, which on a machine busy
with a CI run beside it takes longer than vitest's default. b5eecd4a (2026-11-23) gave the M13
faces' second axe check its own limit; the change was lost in the 2026-11-26 recovery.

Fix: 30 s each, the reason beside it; nothing they check changes. 167 of 167 pass.

### Shared crates at shared-v35, the tag whose MIDI Master plugin names its own library; the starts re-baked, the register and the credits with it (the last full run's cargo test and licences gates red)

`69bd67ac`, 2026-12-04

another library than this build's": shared-v31 against shared-v34; FMM Chords played its
instrument's signature sound, not its preset), and the licences gate found the credits and the
third-party notices out of date.

Cause: at shared-v34 MIDI Master's plugin still writes `shared-v33` in a part carrier (its
SHARED_TAG lags one tag, as at v28), so a song it drags names a library this build calls another's
and every part falls back to its signature sound; and the dependency moves of the evening
(npm's cross-spawn and ws, the shared tag) were never written into the credits.

Fix: every shared crate, the baker's pins and TAG, and smf_import's LIBRARY_TAG at shared-v35
(618447ce), whose plugin names shared-v35; the drag test's copy read again there (dated note); the
starts baked again (271 files, --check reproducible); `npm run check:licences`; the legal
register's five mentions. v34 to v35 is 40 lines in freally-window-picture only, and what the
shared crates compile in is the same three files. Proof: the drag tests 2 of 2, lesson_starts 5 of
5, the import's tag test, shared-crates and release-linux tests pass, licences clean.

### Journal: the test-only sync count's comment is a plain comment (clippy red: unused doc comment on a macro call)

`4218e9ed`, 2026-12-04

Cause: cf704133 (B-13) put a /// doc comment on the #[cfg(test)] thread_local! that counts syncs,
and a doc comment on a macro call documents nothing (rustc's unused_doc_comments).

Fix: a plain // comment. clippy on the crate clean.

### Renditions: a second asker waits for the rendition being made and takes it, never deleting it (Gemini's review, B-24)

`59b7ab7e`, 2026-12-04

export), the second could delete the file the first had just published, while playback might
already have it open, and make it again.

Cause: ensure() waited out only a sweep deleting the name. A second asker found no current file
(current() false while the first was still writing), then took any file there out of the way
(remove_file) and made its own: the first's, landing a moment later, went. (The .part names carry a
nanosecond stamp, so the collision Gemini also named does not happen.)

Fix: ensure() waits while the target is being made too (State::making), on the condvar the sweep
already uses; the maker wakes it at either end (found current, or made). The waiter then takes the
ready rendition. Test: a_second_asker_waits_for_the_rendition_being_made_and_takes_it (watched
failing first: the second asker made it while the first was making it); the renditions' 19 tests
pass.

### Audio editor: a waveform window and a clip's transients are read with the session's lock given back (Gemini's review, B-9)

`4d9b0051`, 2026-12-04

as long as the disk took: the playback worker (every 20 ms while the transport rolls) and every
other command waited behind a file being decoded.

Cause: audio_editor_window and audio_editor_transients called editor::wave_window and
editor::transients inside with_session, and both open and read the recording there.

Fix: each is split in two, the project's half under the lock (wave_window_plan, transient_scan:
the path, where the clip starts in it, how much plays) and the file's half after it
(wave_window_read, transients_in); the old names stay, the two halves in one, for callers that
hold no lock. The chop already worked this way (R9-1). Test: a_waveform_window_and_a_clips_
transients_are_read_after_the_lock_is_given_back, which reads the two commands' source (watched
failing first); the editor's tests pass.

### Grain layers: a layer found again is heard at once (Gemini's review, B-16)

`840c5da9`, 2026-12-04

layer was found and playback stayed silent until some other edit rebuilt the engine's plan.

Cause: grain_layers_find committed the new path with apply_relink and returned, without
seam_state, which every other grain-layer command that changes the session ends in (put_on) or
reaches through commit_planned.

Fix: seam_state after the relink. Test: every_grain_layer_command_that_changes_the_session_
refreshes_the_engine, which reads the command's source as every_web_view_is_quiet does (watched
failing first: no seam_state after apply_relink).

### Masters: a mix whose loudness is not a number is nothing to master, never NaN gains (Gemini's review, B-23)

`206bc99a`, 2026-12-04

measure) went on to be mastered, and every master took a gain that is not a number from it.

Cause: the silence guard was `mix.integrated <= FLOOR_DB`, and a comparison with NaN is false, so
NaN was taken as not silent.

Fix: audible() asks for a finite loudness above the floor; the guard refuses anything else as
Silent. Test: a_loudness_that_is_not_a_number_is_nothing_to_master (watched failing first: NaN
audible); the masters' tests pass.

### Retro take test: the bext description compared at the name's own length, not the old name's (red since the rename)

`95d9c580`, 2026-12-04

chunk's first 22 bytes were "Wavelyne Retro Record\0" against "Wavelyne Retro Record".

Cause: the test sliced 22 bytes, the length of "Oscillate Retro Record"; the rename made the name
one letter shorter, so the slice took the padding byte after it. The writer is right.

Fix: the slice is retro::NAME's own length, and the byte after it is pinned to 0. 3 of 3 pass.

### Lesson starts re-baked at shared-v34, and the import's library tag with them (three tests red after the shared crates moved)

`4124c2e6`, 2026-12-04

shared crate moved to shared-v34 (8a053612): "the starts were baked at another tag than the
workspace's: re-bake them".

Cause: the lessons' making-step starts carry the tag the engine baked them at (a preset id at two
tags may be two sounds), and the baker's pins, its TAG and the import's LIBRARY_TAG each name it.

Fix: the three moved to shared-v34, and the starts baked again with the documented command
(cargo run --release --manifest-path tools/bake-starts/Cargo.toml --target-dir
target/bake-starts): 271 files. `-- --check` says every file and index.json is byte for byte the
bake's. lesson_starts 5 of 5; the import's tag test passes.

### Stutter library written whole by its own generator: the recovered copy was damaged throughout (the preset gate red, 180 findings); the two tag words come back with it

`854b683e`, 2026-12-04

duplicated presets (DuplicateName, NearCopy) and a preset whose data the device refused; the
clean-room test failed before it on a state that is not base64.

Cause: stutter.toml came back in the 2026-11-30 recovery "from the snapshot alone, unconfirmed",
and a reused block put other text, and other presets' text, inside it. 1e6bdde3 replaced the one
preset that would not parse and kept the rest as recovered, reading the rest as later work the
scripts had lost; the gate shows that rest is the damage. And 5a090b5c, which took "colourful" and
"tonal" out of the tag catalogues because the recovered library no longer wrote them, read the same
damage as a revision: 5b0b635b reverts it.

Fix: the library as its generator writes it (scripts/presets/m13b-libraries.mjs --only=stutter,
the table and its stored levels, at GitHub's version): 400 presets, no duplicate, every state a
real block. Proof: the_preset_gate passes (507 s), the_clean_room 3 of 3, the tags test 21 of 21.

### Stutter library: the one preset the recovery cut short, made again by its own generator (the clean-room test red: "its state is not base64")

`1e6bdde3`, 2026-12-04

refused the stutter library, preset "Tuned High Octaves Sparkle": "its state is not base64".

Cause: stutter.toml came back in the 2026-11-30 recovery "from the snapshot alone, unconfirmed"
(RECOVERED-INTEGRATION.md: a reused block can hold another file's text). That preset's state is
1,709 characters where every other is 3,088 or 4,156: cut short. The recovery drive's copy is
cut the same way, and GitHub's older library does not have the preset.

Fix: that one [[preset]] block replaced by what its own generator writes for it
(scripts/presets/m13b-libraries.mjs --only=stutter, the table's row and its stored level); the
other 399 presets stay exactly as recovered (the generator, at GitHub's 11-19 version, differs
from the 11-26 library in 90 of them, which are the lost work's and are kept). 400 presets parse;
the_clean_room passes (3 of 3): no name in any library.

### Shared crates: every one at shared-v34, the one tag a single checkout serves (three tests red after the merge); the register follows

`8a053612`, 2026-12-04

shared-v34 beside the other five at shared-v31, where one checkout of Freally MIDI Master serves
them all (sharedPin: "the shared crates disagree").

Cause: the merge took the integration line's shared-v31 for engine, synth, freally-library,
freally-extract and freally-drag, while freally-window-picture (2026-12-03) exists only from
shared-v34.

Fix: all six at shared-v34 (v31 is its ancestor). v31 to v34 also brings MIDI Master's real names
turned into descriptive style names (2026-12-01), the rename, and two of Gemini's fixes (sampler
NaN, symphonia's floor). What they compile in was checked again at v34: the same three include_str
files, unchanged, no data file, no name. clippy -D warnings green against it in the re-run.

The legal register: every shared crate at shared-v34, the re-check recorded; the icon's row says
the reverse-image and trademark image search could not run from the session (Chrome's extension
not connected) and stays the owner's.

### Low end: DecayMeter works its three decibel ratios out once, not three powf per sample (Gemini's review, O-10, in part)

`325af2ac`, 2026-12-04

Speed: DecayMeter::tick computed db_down(FROM_DB), db_down(TO_DB) and db_down(DECAY_SPAN_DB),
three powf of constants, on every sample of every tick.

Fix: the three ratios are fields worked out in new(). The results are bit-identical (the same
expressions, evaluated once), so no test could fail first; the studio crate's tests pass. The
warp half of O-10 (bend_slope per sample on an amount that may move) is left for a measured pass.

### MixSir: the Mix strip's download is what the phone was playing, the stems through their knobs (Gemini's review, B-12)

`ebd7dca6`, 2026-12-04

a pan, a mute or a solo) gave the mix as it came, every change on the phone left out of it.

Cause: save() rendered parts[index] alone through its own knob. Once a stem is touched the stems
are what play (heard(): the mix and its stems are never heard together), so the Mix strip's sound
was the stems, and its download was not.

Fix: rendered(index) names what a strip's download renders: a stem, itself; the Mix, the mix as it
came or, once the stems play, the audible stems; save() sums them in one OfflineAudioContext, each
through its own gain and pan. Tests: a download is what the phone was playing (watched failing
first: rendered is not defined); the page's 9 vitest and 23 Rust tests pass.

### Retro's pill in a detached panel window shows the state and is no button (Gemini's review, B-17)

`9516a7b8`, 2026-12-04

that window polled retro_status five times a second until it closed.

Cause: PanelWindow draws the indicator (TASK-482: a panel window must never cover it) but not the
Retro panel. The pill's click set `open` in that window's own store, which drew nothing there,
and `open` is one of the two things that keep the poll at 200 ms.

Fix: RetroIndicator takes `opens` (true by default); PanelWindow passes false, and there the pill is
a status, not a button. Opening the panel from a detached window (the main window's, through Rust)
is left for later. Test: in a detached window it shows the state and offers no click that opens
nothing (watched failing first: one button); 66 tests pass, tsc and ESLint clean.

### Rooms: a room left while its code was being made stays left, its connection closed (Gemini's review, B-18)

`ddf54e1e`, 2026-12-04

afterwards: the left room came back as ready with a code, and its RTCPeerConnection stayed open,
reachable by nothing.

Cause: makeRoomCode, joinWithCode and takeAnswer await the network and the sidecar (offerTo,
answerFor, codeFor, readCode) and then wrote the session and the phase, with nothing to tell them
the producer had left meanwhile.

Fix: leaveRoom counts each leave; each setup notes the count when it starts and, after every await,
gives up if it moved, closing the connection it made (leftSince). Test: a room left while its code
was being made stays left, its connection closed (watched failing first: 'ready'); the room's 176
tests pass; tsc and ESLint clean.

### WASAPI exclusive: the whole buffer at every wake-up and one silent buffer before Start; a lost render thread and a refused handle are no longer silent (Gemini's review, B-5, B-6)

`45820db0`, 2026-12-04

Bug-fix (B-5): an exclusive, event-driven stream could fail at its first wake-up and fall back.

Cause: the render loop was the shared one for both modes: it asked GetCurrentPadding and then
GetBuffer(buffer - padding). An exclusive event-driven stream must be given the whole buffer every
time (anything else is AUDCLNT_E_BUFFER_SIZE_ERROR), and its buffer filled once before Start.

Fix: Owned knows whether it was opened exclusively; frames_to_fill() answers the whole buffer for an
exclusive stream and buffer - padding for a shared one, and an exclusive stream asks no padding; its
buffer is filled with silence and released before Start. Test: an_exclusive_stream_fills_its_whole_
buffer_and_a_shared_one_what_is_free (watched failing first: 240 against 480).

Bug-fix (B-6): a render thread that could not be started left the engine reporting a stream that
played silence for good, and an open the client refused leaked its event handle.

Cause: start() discarded the spawn error (.ok()) with `lost` moved into the unstarted closure; and
SetEventHandle or GetBufferSize failing after CreateEventW returned with `?`, the handle unowned.

(the rest: `git show 45820db0`)

### Hosted plugins: the plan rebuild reads a plugin's latency without the lock the audio thread takes (Gemini's review, B-8)

`e54e3092`, 2026-12-04

Cause: HostedVoices::take, on the 50 Hz plan rebuild, asked VoiceCell::latency_samples, which held
the voice's own mutex to read atomics in its SandboxState: the mutex the audio thread try_locks for
every block, so a rebuild preempted while holding it silenced the block that came round.

Fix: the cell keeps the voice's Arc<SandboxState> in a second lock of its own, set on install and
cleared on remove, and the latency is read through that; the audio thread never takes it. Test:
a_plugin_latency_is_read_without_the_lock_the_audio_thread_takes (watched failing first: waited
5.01 s for the audio thread's lock); the host's 220 library tests pass, clippy clean.

### Sandbox: a child that stopped reading never holds a control call past the watchdog, pinned (Gemini's review, B-7: not reproduced)

`82f48225`, 2026-12-04

Gemini's B-7: with a plugin stuck in process, the writer waits on a full pipe, the two-slot queue
behind it fills, and a control call waits on the queue for ever. Judged on 2026-12-04 against the
merged line: every path stops after one more send (the voice keeps one request in flight; a timed-
out control call leaves one more and makes the sandbox hopeless; an offline block faults on its own
timeout), so the queue never fills past what the writer holds. No change to the sandbox; a test
pins it, with a writer that never returns and the voice's request queued first: six calls return
in 0.2 s.

### CLAP editors: one GUI at a time, none left behind, and no editor is an answer, not a crash (Gemini's review, B-25)

`98fc1ce3`, 2026-12-04

set_parent left a created GUI with no window; a device dropped with its editor open never destroyed
it; and a plugin that draws no window was reported to the producer as crashed.

Cause: ClapDevice::open_editor never closed an open GUI first (the VST 3 side does), returned on a
set_parent failure without destroy, and ClapDevice had no Drop. hostproc sent DeviceError::NoEditor
as ControlResponse::Failed, which Sandbox::open_editor turns into DeviceError::Crashed.

Fix: open_editor closes first; a failed set_parent destroys the GUI it created; Drop for ClapDevice
closes the editor before the plugin goes; a ControlResponse::NoEditor answer that the sandbox turns
back into DeviceError::NoEditor. Test: a_plugin_with_no_editor_says_so_rather_than_failing (watched
failing first: Failed { "a stand-in has no window" }); hostproc's and the host's tests pass. The
GUI half has no plugin to open in a unit test: proved on the app leg with a CLAP's editor.

### Plugin state past 64 MiB is "too large", never a crash, and a cut-off VST 3 state is never kept as whole (Gemini's review, B-26)

`c7d98d0a`, 2026-12-04

or kept the state cut off at the bound as if it were whole (VST 3).

Cause: CLAP's bounded writer refused the write past the bound, the plugin's save then failed, and
save_state read that failure first (Crashed) before the writer could say StateTooLarge. VST 3's
stream refused the write with kResultFalse, but nothing remembered it: a plugin that ignored the
refusal and answered kResultOk had its cut-off bytes returned as its state.

Fix: both ask the bound first. clap.rs: kept() reads the writer's sticky `over` before the save's
result. vst3.rs: the stream's `over` is sticky (every later write refused too), and saved_state()
answers StateTooLarge when it is set, whatever getState said. Tests: a_state_past_the_bound_is_
too_large_never_a_crash and a_state_cut_off_at_the_limit_is_too_large_even_when_the_plugin_says_ok
(watched failing first: Crashed; Ok(67108864)); the host's 218 library tests pass.

### Two heavy render tests get 30 s of their own again (recovery; they timed out at 5 s beside a CI run)

`d9fe2072`, 2026-12-04

(look.test.tsx) and the rack's Save and Recall icons (racklayout.test.tsx), each past 5,000 ms.

Cause: both render a whole device face or rack, which on a machine busy with a CI run (here the
side lane's cargo fmt and Prettier, and a second build) takes longer than vitest's default.
321bb541 (2026-11-23) gave two heavy tests a time limit of their own; its change was lost in the
2026-11-26 recovery, only its title surviving.

Fix: 30 s each, with the reason beside it. Nothing they check changes. 83 of 83 pass.

### cargo fmt: the afternoon's fixes as rustfmt writes them (the fmt gate red in the re-run)

`39a45823`, 2026-12-04

code (crates/wavelyne-{explorer,project,studio,wavetable}).

Cause: those fixes were written and tested by hand and never formatted; the commits after them
(B-11, B-13, B-14, O-5) had the same gap.

Fix: cargo fmt -p for each package touched; rustfmt's output only.

### MixSir: each Opus packet holds its own bytes, not its 7 KB encoding buffer (Gemini's review, O-5)

`3b891c3b`, 2026-12-04

Bug-fix (memory): a mix's stream held roughly twenty times the memory its packets need.

Cause: Stream::encode made a fresh MAX_PACKET_BYTES buffer for every 20 ms packet and truncated it,
which keeps the capacity: a 635-byte packet held 7,662 bytes, and a ten-minute mix has 30,000.

Fix: one scratch buffer the encoder writes into, and each packet a copy of just its bytes. Test:
a_packet_holds_its_own_bytes_and_no_more (watched failing first: capacity 7662 against 635); the
stream's 11 tests pass.

### Rooms: an addressed kind that may not be relayed is for its recipient alone (Gemini's review, B-11)

`1ca61af4`, 2026-12-04

another, was acted on by the other as its own.

Cause: Envelope::route checked a non-relayable kind's sender (via == from) and then answered Mine
whatever its `to` said.

Fix: one addressed to anybody but this machine is Forged: a strike against the peer that handed it
over, which is its sender. Honest peers send an addressed kind over its recipient's own channel,
so none is ever refused. Test: an_addressed_kind_that_may_not_be_relayed_is_for_its_recipient_
alone (watched failing first: "Roster to C, at B: Mine"); wavelyne-link's tests pass.

### Journal: an interval or idle flush puts what is unsynced on the platter before it counts it synced (Gemini's review, B-13)

`cf704133`, 2026-12-04

operations sat in the system's cache: a power cut could still take work up to the next named
boundary (a stop, a save, a dialog closed), and the UI's unsynced count read zero.

Cause: Journal::flush synced only for the named boundaries (FlushReason::is_immediate) but zeroed
`unsynced` ("how many operations are not yet on the platter") for every reason.

Fix: a flush syncs whenever anything is unsynced, whatever its reason, and zeroes the count only
after the sync; a flush with nothing new touches nothing. Test: an_interval_flush_puts_what_is_
unsynced_on_the_platter_and_only_then_counts_it_synced (a test-only count of syncs; watched failing
first: 0 against 1); the journal's 22 tests pass.

### Rooms: a newer arrangement rename survives an older whole-arrangement write on every machine (Gemini's review, B-14)

`7a14df39`, 2026-12-04

time, could end with different names for it, for good.

Cause: Target::ArrangementName's parent is Target::Arrangement, and a room rebases an older whole
write onto every newer child it covers through patch_value. patch_value had no arm for the name,
so on the machine where the older whole write landed second the old name came back.

Fix: the (Arrangement, ArrangementName) arm, which writes the newer name into the whole one.
Test: a_newer_name_is_kept_when_an_older_whole_arrangement_lands (watched failing first: "Verse"
against "Chorus"); all of wavelyne-project's tests pass.

### npm: cross-spawn 7.1.2 and ws 8.23.1, inside their ranges (the npm audit gate red on four new advisories)

`d9734f2e`, 2026-12-04

GHSA-w3gc-668g-rf8f (cross-spawn 7.0.6: command and argument injection on Windows) and
GHSA-37g9-w4hg-h9qr (ws 8.21.3: memory exhaustion through automatic pongs).

Cause: advisories published since the last full run against two development packages: cross-spawn
under ESLint, ws under jsdom (the test DOM). Neither ships in the app.

Fix: `npm update cross-spawn ws`: the lockfile only, inside the ranges their parents ask for.
check-npm-audit: nothing high or critical.

### Session Rewind takes every operation stamped at or before its point, in the order applied (Gemini's review, B-15)

`5d886928`, 2026-12-04

before it, or take one after it.

Cause: OperationLog::up_to binary-searched the stamps (partition_point), but the log is in arrival
order, and a peer's operation made at the same time as one here can carry a lower stamp than the
last one here: the stamps are not sorted, and the search cut in the wrong place.

Fix: up_to filters the log by stamp and keeps its order (the one caller copied the slice anyway).
Test: scrubbing_takes_a_peer_operation_that_arrived_after_a_later_stamp (watched failing first:
[1, 2] against [1, 2, 3]); the log's 12 tests pass.

### MIDI export: a slow tempo, a fine division, a long gap and a long name are written as the format allows (Gemini's review, B-22)

`dfc47019`, 2026-12-04

Cause, four ways: a tempo under about 3.58 BPM is more microseconds than FF 51 03's three bytes
hold, and its top byte was dropped (it read back faster); a division of 32,768 or more set the
header's top bit, which means SMPTE time; a gap past 0x0FFFFFFF ticks was written as a five-byte
number where the format allows four; a track name over 127 bytes was cut inside a character.

Fix: the tempo clamped to 1..=0xFFFFFF µs; a finer song written at its division divided by the
smallest whole factor that fits, every tick with it (within_division), so its timing holds; a
number held at four bytes; the name cut on a character boundary. Tests: a_slow_tempo_a_fine_
division_and_a_long_name_are_written_as_the_format_allows and a_gap_longer_than_four_varlen_bytes_
hold_is_never_written_as_five (watched failing first: 13,222,784 µs; [81, 80, 80, 80, 00]);
smf's 40 tests pass.

### Explorer: a waveform just looked at is the most recently used (Gemini's review, B-21)

`3256506a`, 2026-12-04

nobody had touched since.

Cause: a hit added one to its own count, while an insert took the highest count plus one, so a
hit's count could stay below every later insert's: neither least-recently nor least-often used.

Fix: a hit takes the highest count plus one, as an insert does. Test: a_waveform_just_looked_at_
is_the_most_recently_used (watched failing first: "a 2, b 2, c 3"); the cache's 12 tests pass.

### Wavetable: a step past one cycle still wraps into the cycle (Gemini's review, B-19)

`d98fa3d2`, 2026-12-04

climbing (or falling), for every phase and amplitude warp after it to read.

Cause: wrap() added or took one cycle, which is the whole wrap only while a step is under a cycle.

Fix: the one-cycle fast path stays for an ordinary step; anything further goes to inside() (its
fraction; 0 for what is not a number), as the four-copy read already did. Test: a_step_past_one_
cycle_still_wraps_into_the_cycle (watched failing first: "2.5 wrapped to 1.5"); all 319 of the
crate's tests pass.

### Clock-pinned gates return when their command ends, not when something it started ends (recovery; clock-cores test red)

`e98c9a31`, 2026-12-04

bound: a pinned command that leaves a process running held its gate until that process ended.

Cause: clockLaunch ran the command under PowerShell's Start-Process -Wait, which waits for every
process in the tree (676's check of 2026-11-22: the MSVC linker's vctip.exe held the busiest-studio
bench's green gate ten minutes more). The fix was made on the integration line and lost in the
2026-11-30 recovery, which brought clock-cores.mjs back at GitHub's version and its test whole.

Fix: Start-Process -PassThru without -Wait, the handle read (or PowerShell drops the exit code),
then WaitForExit() on that one process and its exit code passed on. 6 of 6 pass.

### ci:local's side lane rebuilt, and --only=cargo-test / --only=bindings stage what they need (recovery; five ci-plan tests red)

`a004498a`, 2026-12-04

asideFor and quietFor were not functions, no gate was marked side: true, and --only=cargo-test
selected cargo-test alone.

Cause: the side lane (the owner, 2026-11-22: CI to the fullest) and the two --only fixes of
2026-11-22/23 (8a4db6ae, a7074b2f) lived in ci-plan.mjs and ci-local.mjs, which the 2026-11-30
recovery brought back at GitHub's older version (ci-plan.mjs lost whole; ci-local.mjs's partial
copy kept only its imports and the first gates' side markers). Their tests and spawn.mjs's
launchAsync came back confirmed.

(the rest: `git show a004498a`)

### The wordmark stands still, facing front: TASK-679O's stylesheet half rebuilt after the recovery (four tests red)

`1bb4cfd6`, 2026-12-04

merged line: an infinite animation in shell.css, @keyframes wavelyne-wordmark-turn,
--duration-wordmark and Quick's data-speed rule in tokens.css.

Cause: TASK-679O (2026-11-22, the fleet's rule: nothing moves while idle) stood the titlebar's
wordmark still. Its tests came back in the 2026-11-30 recovery; shell.css and tokens.css did not
(only partly recovered, left at GitHub's version, which still turned the mark for ever).

Fix, from the tests and the roadmap's Done block: .wavelyne-wordmark__spin holds rotateY(0) with
no animation, its keyframes and the stepped-turn rule go, --duration-wordmark leaves the tokens
(and their two reduced-motion floors), and the Quick block, whose one motion it was, gives way to
a note: Quick changes no stylesheet move. wordmarkTurn.ts is now imported by nothing; its
stylesheet test says so and pins that no turn is left, and the module is kept until the owner says
it may be removed. 410 of 410 style and titlebar tests pass.

### Preset tags: "colourful" and "tonal" leave the 18 catalogues; no library writes them since the stutter library's revision (recovery, tags test red)

`5a090b5c`, 2026-12-04

Cause: the catalogues (TASK-679C note 5, 2026-11-18) were built from the libraries as GitHub held
them; the stutter library was revised on the integration line between 11-19 and 11-26 and came
back in the 2026-11-30 recovery without the two tags, while the catalogues' regeneration after it
was lost.

Fix: the two words removed from each catalogue, line by line (nothing else moves). 21 of 21 pass.

### Tauri tests: the two from the integration line name freally-window-picture too (clippy red after the merge)

`3b71903f`, 2026-12-04

`every_web_view_is_quiet`.

Cause: the workspace denies unused_crate_dependencies, so every test binary of the app crate
names each dependency (`use … as _;`). freally-window-picture joined the crate on 2026-12-03 on
this line, and the integration line's two newer test files (every_web_view_is_quiet,
the_workers_sleep_until_rung) were written before it.

Fix: both name it, beside freally_drag. The other 16 test files already did.

### Biquad: a rate of nothing never panics, and a cutoff that is no number designs no filter (Gemini's review, B-20)

`375664d5`, 2026-12-04

silent for good.

Cause: the cutoff was clamped to (1.0, rate * 0.49), and with no rate yet (a device not prepared,
1.0 after the floor) the ceiling 0.49 fell under the floor: Rust's clamp panics on min > max. A
NaN cutoff passed the clamp as NaN and made NaN coefficients, which latch the filter state at NaN.

Fix: the ceiling never under the floor ((rate * 0.49).max(1.0)); a cutoff that is not finite
designs IDENTITY. Test: a_rate_of_nothing_or_a_cutoff_that_is_no_number_designs_a_filter_that_
still_plays (watched failing first: "min > max, or either was NaN. min = 1.0, max = 0.49").

### Docs site test: the price is free, forever, never "free today" or "may be sold" (the owner's rule of 2026-11-30; the test still pinned the old line)

`a0e9a30a`, 2026-12-04

Cause: they pinned the kit's old price line ("free today, but it might not be free forever:
future versions may be sold") and a licence footer that said so too, which the owner's rule
Free, always (2026-11-30) replaced and the kit no longer writes.

Fix: the test holds the rule instead: the price is free, forever; no page says free today, may
be sold or might not be free; the footer names the GNU AGPL. 15 of 15 pass.

### Drumsynth: each() over no work answers nothing, never a clamp(1, 0) panic (Gemini's review, B-27)

`28129cfc`, 2026-12-04

Cause: the worker count was `jobs.clamp(1, work.len())`, and with no work that is clamp(1, 0):
a minimum over its maximum, which Rust's clamp refuses with a panic.

Fix: no work returns an empty Vec before any thread is counted. Test: each_over_no_work_answers_
nothing (watched failing first: "min > max. min = 1, max = 0").

### Prettier: 42 files written as Prettier writes them (the Prettier gate red after the merge)

`0d2fea54`, 2026-12-04

Cause: the integration line's rename (Oscillate to Wavelyne, one letter shorter per name) left
lines Prettier now joins, and it was not formatted afterwards; the merge brought them here.

Fix: `prettier --write .` with the repository's own config and version; Prettier's output only.
`prettier --check .` clean after.

### ESLint: .claude/ ignored (two git worktrees there took the lint gate past its 5 GB heap)

`c99fab40`, 2026-12-04

Cause: ESLint's flat config reads no .gitignore, and nothing excluded .claude/. Two git worktrees
live there since 2026-12-01 and 2026-12-04 (.claude/worktrees/integration, site-free-forever),
each a whole copy of the repository, so the gate linted the code three times over.

Fix: '.claude/**' in the config's ignores, as .prettierignore already has; nothing tracked under
it is code (CLAUDE.md, commands and skills' Markdown). vitest collects only src/ and scripts/.
The gate re-run by itself proves it.

### cargo fmt: the rename's imports and lines put where rustfmt puts them (the fmt gate red after the merge)

`81f00da9`, 2026-12-04

Cause: the integration line renamed every crate from oscillate_* to wavelyne_* and was never
formatted afterwards: an import that sorted before `tauri` as oscillate_* sorts after it as
wavelyne_*, and a line one character shorter per name fits where it was wrapped. The merge
brought those files into this line.

Fix: `cargo fmt -p <package>` for every workspace member (the gate's own one-package-at-a-time
way, past Windows' command-line limit); rustfmt's output only. `node scripts/cargo-fmt-check.mjs`
exits 0 after.

### Docs site: free, forever, never "free today" (the owner's rule of 2026-11-30); the description says nothing generative and no ads, in 18 languages

`4fb0d936`, 2026-12-04

version, still said "free today", which the owner's rule *Free, always* (2026-11-30) replaced
with free, forever; the description also still said "no AI".

Cause: written before the rule, and missed when the kit's own "future versions may be sold"
line was corrected (1f2a9a0c), since these three are the site's own words, not the kit's.

Fix: "free, forever" in all three, each language written anew (17 translations of 2 strings);
the description reads "Free, forever: no subscription, no account, no server, no ads and nothing
generative". The features sentence re-keyed (features.9893f0cf4a3e), the site rebuilt;
check-docs-site clean, product names clean, no private document. Found by the Havoc session's
check of the live site.

### Product names: the gate skips docs/bug-fixes.md, which quotes the history word for word

`718df71c`, 2026-12-04

Cause: the harvested file quotes 7d98857c's message, which names the lower-case share path it
fixed. The file is written from the history (fixes/harvest.py, the owner's rule of 2026-12-03),
so the only way to change those lines would be to rewrite the history.

Fix: the gate leaves the harvested file out (the global rule: a gate that refuses a tracked doc
is changed, never the doc). Watched red first (2 problems), green after (--only=names, 1.3 min).

### Docs site: nothing generative and no model but its own, never "No model, no inference"; the connections listed as they are; in 18 languages (legal register: The docs site, changed)

`119fae4e`, 2026-12-04

Cause: the features page said "No model, no inference" and the home page "No model, no
inference, no 'smart' anything" and "No AI.", written before TASK-723A planned Wavelyne's own
stem-separation model for 1.0 (which the same page's comparison already shows). The home page's
"The one connection the application makes" named only the update check, while the features page
names four (a room, its address lookup, MixSir, the update check).

Fix: "Nothing generative, and no model but its own": the build gate fails on any model file or
runtime it was not told to admit (today none); the one model planned for 1.0 is trained here only
on Wavelyne's own material. The headline's third word is "No ads." The connections card lists all
four, each only when asked for. Every language written anew (17 translations of 9 strings), the two
hashed keys re-keyed, the site rebuilt; check-docs-site clean.

The legal register: The docs site moves from flagged to changed (republished on the owner's word,
2026-12-04: "do these for me if you can"); the shared crates are at shared-v31 since the merge, and
what they compile in was checked again there (the same three files, unchanged; no name added).

### Intro: the icon stays for the old intro's length (the kit's HOLD_MS.wavelyne, 8,409 ms), then fades; the cursor and intro kits synced (ae6e8fc4d6f8, ef1fd710ddb1)

`b96cc9df`, 2026-12-04

still waited 8,829 ms and the owner had asked for the old intro's length.

Cause: when the scene and its beat were taken out (2026-11-30, made from purchased packs), the
page held the icon for STILL_MS (900 ms, reduced motion's still) and left PLAY_MS (8,409) unused
behind a `void`. The owner's word the next day (*"stay there … as long as the intro was before …
and then go to the app"*) went into the intro-kit as HOLD_MS, which no app had taken yet.

Fix: Splash.tsx holds the kit's HOLD_MS.wavelyne (PLAY_MS is that value, never a number of its
own), and the kit's STILL_MS only under Reduce. splash.window.test.ts reads the kit's hold, so the
stylesheet's --play-duration and Rust's SPLASH_MS stay pinned to it. Tests: the hand-over comes at
the hold plus the fade under fake time, the still under Reduce, and the hold is the kit's (watched
failing first: 1,320 ms against 8,829).

Also: the comment beside SPLASH_MS named a real artist (the rule: no real person's name, not even
"in the style of"); it now says what the hold is. The cursor kit (Gemini's kit findings) and the
intro kit (HOLD_MS) re-synced from Freally Bugs, byte for byte.

### Rooms: "Contact no servers" makes no ICE entry, so same-network rooms start (Gemini's review, B-4)

`8807c8f0`, 2026-12-04

What broke: with Settings > Collaboration's "Contact no servers" on, the
STUN list is empty, and iceServers still made [{ urls: [] }]. A browser
refuses an ICE server with no URLs (a SyntaxError from the
RTCPeerConnection constructor), so no room could start, including the
same-network rooms the switch exists for.

How: no address servers is no entry; a TURN server, when there is one,
is still added.

Test: answer.test.ts "leaves the list empty when there is nobody to
ask" (red first). Room tests green; eslint; prettier.

### Sandbox: a plugin's open window is pumped while no frame arrives; the pipe is read on its own thread (Gemini's review, B-2, critical, in part)

`a1ddbd46`, 2026-12-04

quiet.

What broke: the sandbox's loop pumped the plugin window's messages once
and then blocked reading the next frame from the pipe. With nothing
arriving (transport stopped, the track muted or bypassed, idle between
requests) the window got no WM_PAINT, no input and no WM_CLOSE, and
showed as "Not Responding".

How: frames are read on a thread of their own (read_frames) into buffers
the loop hands back, so nothing allocates per frame; the loop waits for
them with a 16 ms timeout while a plugin window is open, pumping each
turn, and blocks outright when there is none, so an idle sandbox with no
window still sleeps. Each frame is answered by answer(), which every path
leaves with its buffer returned. The process reads standard input on a
detached reader (run_stdio), so it ends when the loop does; the test
seams read on a scoped one that ends with the loop's channels.

⏳ Held, the finding's other half: a modal loop inside the plugin's own
window (dragging it, a menu, a file dialog) still runs inside
DispatchMessageW on the thread that processes audio, so blocks wait for
it. The cure is processing on a thread of its own, a larger change.

(the rest: `git show a1ddbd46`)

### Playback ring: a seek is taken whole or not at all (a sequence lock), and a read cursor past the write cursor plays nothing (Gemini's review, B-3, critical)

`a249f251`, 2026-12-04

What broke: seek_from wrote the stamp and the cursor (Relaxed) and then
bumped the generation (Release); pop read the generation, then the
cursor and the stamp, with nothing proving they belonged to the
generation it had seen. A seek written while it read could pair one
seek's cursor with another's stamp, and on a weakly ordered CPU (an
ARM64 Mac) the cursor could run ahead of the write index it loaded
next; write - read then wrapped, and .min(slots.len()) played 65,536
samples of stale ring audio into the live output.

How: a sequence lock. seek_from makes the sequence odd (a release fence
after it), writes the stamp and the cursor, and makes it even again
(Release); pop takes a seek only when the sequence it read is even and
unchanged after reading both (an acquire fence between), else plays on
and takes it at the next block. And a read cursor past the write
cursor gives zero samples, not the whole ring. generation() still counts
seeks, one each (the sequence moves twice).

(the rest: `git show a249f251`)

### Rooms: an answer goes back before its channel opens; both halves make the same negotiated channel (Gemini's review, B-1, critical)

`aff500c0`, 2026-12-04

What broke: answerFor awaited the datachannel event before returning the
answer SDP. A browser raises that event only when the SCTP association
is up, which needs the offerer to have received the answer first, so the
joiner never handed its answer back, the offerer never connected, and
the relayed-offer queue behind it stalled. The room tests' fake fired
the event on its own, which is how it hid.

How: the room's one data channel is negotiated on stream 0
(ROOM_CHANNEL); offerTo and answerFor each create it, so the answerer
has its channel at once and the answer goes back as soon as it is
gathered. The channel opens when the link does; everything that sends
already waits for open (room.ts).

Test: src/lib/room/answer.test.ts, with a fake that, like a browser,
never raises datachannel before the answer has travelled (red first:
the answer waited, and the old fake hid it); both halves make the same
negotiated channel. Room tests 170 green; tsc; eslint; prettier.
⚠ Not yet driven between two real webviews: the app leg's room spec is
where that is proved.

### Project files: every list counted and the manifest's size bounded before anything is parsed (Gemini's review, S-22)

`1a558bc5`, 2026-12-04

counted, and its manifest was parsed whatever its size.

What broke: Project::validate checked every marker, track, clip and
source, but counted none of them, so a crafted .wavelyne could carry
millions of each into memory and every view that lists them. And the
manifest chunk was handed to serde_json whatever its size, up to the
whole file's 2 GiB, where a Value is many times its text in memory.

How (the limits are this session's product choice, set so nothing this
app can make is refused):
- tracks at most MAX_TRACK_ORDER (65,536), the bound the order's own
  write keeps; clips at most an arrangement's MAX_ARRANGEMENT_CLIPS
  (400,000); MIDI sources and sets of samples one per clip; markers at
  most an arrangement's MAX_ARRANGEMENT_MARKERS (16,384). Counted first
  in validate, each refused by name.
- a manifest past 512 MiB, twice a project at every bound, is refused as
  Invalid before a byte of it is parsed (parse_within).
Chain presets already held their devices, samples and paths
(chain_preset.rs), and non-finite values are clamped by repaired.

(the rest: `git show 1a558bc5`)

### MixSir: a reply must keep the least rate past a grace, or it is given up, so no slow reader holds the one connection (Gemini's review, S-17)

`cfc63183`, 2026-12-04

What broke: MixSir serves one connection at a time, and WRITE_TIMEOUT
(30 s) is per write call. A client on the network that took a long reply
(a stem, the page) a byte at a time kept the only connection for as long
as it liked, and no phone could pair or download meanwhile. f05fcce8 gave
the request an overall deadline; the reply had none.

How: every reply goes through Paced, which hands the socket at most
16 KiB a write and, before each, requires that the reply has moved 32
KiB a second since a 10-second grace after it began, or ends it with
TimedOut. A phone on slow Wi-Fi moves megabytes a second; one that roams
between access points has the grace and the write's own timeout.

Test: serve::tests::a_reply_taken_a_byte_at_a_time_is_given_up (red
first with a pass-through stub: a byte a second was waited on for ever),
with a fake clock: a byte a second is given up within 64 bytes, and a
slow real phone (about 1.3 MB/s) takes all 4 MiB. wavelyne-link 173 + 18
green (the real-socket timeout tests included); clippy -D warnings; fmt.

### Relay: a roster only from its sender, an addressed greeting in a held member's name is forged, nothing handed back; the page says the same (Gemini's review, S-16)

`6432c991`, 2026-12-04

answers).

What broke:
- Kind::Roster was relayable, so any member could hand over a roster in
  another member's name and steer whom this machine reached out to.
- An ADDRESSED hello in a held member's name, handed over by somebody
  else, was routed as Mine (only offers and answers were judged).
- An envelope addressed to the very peer that handed it over was
  forwarded straight back to it: this machine used as a mirror.
- relay.ts trusted the sidecar's verdict for all three.

How: Kind::Roster is direct-only (it goes out only over its sender's own
channel, sayTo the peer just held); an addressed hello joins offer and
answer in SEC-R2's held-member rule (a broadcast hello relayed one hop
stays an honest second copy in a full mesh, and the page still refuses
it a rename); a forward to via is Forged. The page refuses a roster
whose via is not its sender and any onward list holding via, striking
via, as it does for author.

(the rest: `git show 6432c991`)

### Sandbox: a plugin's DLLs are never looked for in the working directory, %TEMP% (Gemini's review, S-13)

`4b7a2a96`, 2026-12-04

What broke: the sandbox and the scanner start wavelyne-hostproc with
%TEMP% as its working directory, and Windows' default DLL search order
looks in the working directory for a loaded plugin's dependent DLLs.
Anything able to write a DLL into the user's %TEMP% could have it loaded
into a plugin's process under a name the plugin asks for.

How: wavelyne_host::vst3::no_dll_from_the_working_directory, the first
thing wavelyne-hostproc's main does (before --describe opens a plugin,
before run serves one), calls SetDllDirectoryW(""): the working
directory leaves the search and nothing else changes, so a plugin that
leans on PATH or the system folders still finds what it found (the
review's worry about breaking plugins on the old search). A process
that cannot narrow it exits rather than load anything.

(the rest: `git show 4b7a2a96`)

### Fix: the product-names gate red on two test shares spelled "freally" (from S-8 and S-21, 2026-12-03)

`7d98857c`, 2026-12-04

What broke: the two network-share paths the S-8 and S-21 tests refuse
(\127.0.0.1\no-such-share-freally) wrote the family word in lower case,
which the gate refuses anywhere ("Freally" or "FREALLY" only).

How: the shares are named no-such-share-here; what the tests prove is
unchanged (a share is refused before anything opens it).

Test: the gate red with 2 problems, now clean.

### Credit the CC BY corpora behind the 271 lesson starts: E-GMD, WaivOps and PDMX (TASK-LEGAL1, 2026-12-04)

`d37c54e9`, 2026-12-04

What broke: the 271 starting songs and loops (data/lesson-starts) were
generated once by MIDI Master's engine at shared-v28 from its genre style
models. Those models' drum and chord distributions were measured from the
Expanded Groove MIDI Dataset (Magenta), WaivOps (Patchbanks) and PDMX
(Long et al.), each CC BY 4.0. MIDI Master credits them; Wavelyne, which
ships the outputs, did not.

Checked today: MIDI Master's session (2026-12-04) confirms the style
models used no pack-derived profile and that the pack loops were never
read by the loader; the bake tool (tools/bake-starts) loads models only;
the 271 files' text events (36 distinct) and index.json hold no name of
the former roster (MIDI Master's private mapping).

How: one credit row with the three corpora, their makers, the licence and
what was changed.

Test: check-licences.test.mjs "names the corpora behind the lesson starts
while the starts ship", red, then green after regenerating.

### Fix: the notices are current again, and credit the Groove MIDI Dataset whose statistics MIDI Master's linked engine carries (TASK-LEGAL1, 2026-12-04)

`08a9e016`, 2026-12-04

What broke:
- THIRD-PARTY-NOTICES.md and credits.generated.json were out of date
  since eb3a3694 (2026-12-03), which linked freally-window-picture
  without regenerating them; check-licences --check failed.
- Wavelyne links MIDI Master's engine crate (shared-v28), which compiles
  in engine/data/humanize/groove.json: medians and percentiles measured
  from Google Magenta's Groove MIDI Dataset, licensed CC BY 4.0. CC BY
  asks for the credit, the licence and what was changed wherever the
  work goes; MIDI Master credits it, Wavelyne's notices did not.

How: the notices regenerated (1,044 components, freally-window-picture's
row in); a data row for the dataset with its makers, its licence and
what was changed, as MIDI Master's README states it.

Test: check-licences.test.mjs "a dataset the linked engine carries is
credited", red on the previous notices, green now; the licences gate
clean and up to date.

### Docs site: free forever on this branch too, and the gate holds the owner's current rule; site kit 26c6a5b444bc (owner, 2026-12-04)

`00207e7e`, 2026-12-04

What broke: this branch's site still said "free today, but it might not be
free forever: future versions may be sold" (the price notice, the footer's
licence line, "Free today" in the comparison), against the owner's rule
Free, always (2026-11-30). The published site already said free forever:
1f2a9a0c made that change on recovered/integrate-m12-14 on 2026-12-01 and
never reached this branch. And check-docs-site's rule 8 still required the
old notice and refused "free forever", so a correct page failed the gate.

How: the three strings and the notice from 1f2a9a0c, in all 18 languages
(features.56f9c1ca9d9a, features.def92566354d, footer.licence; kit.price
from the kit); rule 8 now requires the kit's "free, forever" notice on
every page, refuses any page, catalogue string or licence line saying a
version may be sold, and checks the footer says free to use, forever.
The site kit synced to 26c6a5b444bc (Freally Bugs 5cf7a7f: kit.noDownloads
no longer says the source is private) at the Havoc session's request.

Test: the gate red on the new wording (4 problems), green after; its
regex matches both old sentences and none of the new.

### VST 3 host: the state stream, the block's parameter changes and its event lists are shared safely across a plugin's threads (Gemini's review, S-11)

`4ee07953`, 2026-12-04

host's block objects.

What broke: MemoryStream (a plugin's state, both ways), ParameterQueue /
ParameterChanges (the block's automation, in and out) and EventList (its
notes) held their data in RefCells and Cells inside extern "system" COM
methods. A plugin may write its output changes and events from its own
worker threads inside one process call, and read or write its state from
any thread: two at once were a data race, or a borrow panic unwinding
across the FFI boundary. Two threads adding parameters at once could also
claim the same pooled queue.

How: one Mutex over a stream's bytes and cursor (a read never sees a
cursor half-moved); each queue's points behind a Mutex and its id an
AtomicU32; the pool's claimed count behind a Mutex held for the whole
claim, always taken before a queue's points, never after; the event list
behind a Mutex (Events is Send by hand: plain values whose pointers the
list never reads). Every lock recovers from poison, so nothing panics
across COM. Uncontended, each is one atomic exchange and never allocates;
only a plugin's own threads ever wait on one. The ComponentHandler half
was 1c93fb1a.

(the rest: `git show 4ee07953`)

### Export folder: set only in the system's own picker; a page may only clear it to ask each time (Gemini's review, S-8)

`7a69f0fa`, 2026-12-04

What broke: export.folder was a text field in Settings > Export, written
through preferences_write like any page setting. Any script in a page
could point every export (the companion folder, the stems, the masters)
at a folder nobody chose, or at \host\share, whose asking hands over the
producer's NetNTLMv2 hash on Windows. 6fe91ee0 made the three readers use
only a local directory; who could write it was left.

(the rest: `git show 7a69f0fa`)

### Fix: the unsafe registry's walk skips another checkout inside this one, so a worktree's copy is not read as this workspace's site

`fe9fd121`, 2026-12-04

What broke: the test named
.claude/worktrees/integration/crates/wavelyne-audio/src/priority.rs as an
unregistered unsafe site.

Why: the walk covers every folder under the workspace root, and the
integration worktree (recovered/integrate-m12-14) sits inside it under
.claude/worktrees/, with its own copy of every source file on another
branch. Its sites belong to its own manifest's registry.

How: a folder holding its own .git (a worktree or a nested repository) is
skipped, as target/, node_modules/ and web/ already were.

Test: watched red (the worktree's priority.rs), now green; cargo fmt clean.

### Fix: the docs site builds again: 79 blocks re-keyed after the rename, the changelog's four untranslated blocks filled, a recovery partial kept out of the site

`cc92e622`, 2026-12-04

What broke, and why:
- 79 page blocks (docs.*, features.*) carried keys that were no longer the
  hash of their English: the 2026-12-01 rename changed the English of each
  (the old name to Wavelyne) without re-keying, so the check asked for new
  translations of sentences already translated.
- 4 changelog blocks had no translation in any of the 17 languages:
  "[Unreleased]" and the three M12 renaming bullets, which came to this
  branch in fc33b875 without the catalogue lines made for them on the
  integration branch.
- docs/kit/art/particles.svg.recovered-partial, a copy only partly
  recovered after 2026-11-26, would have been served by the site.

How: each stale key renamed to its English's hash in docs/src/*.html and
in all 18 page catalogues, values untouched (scratchpad rekey script,
before site:build, so the build pruned nothing); the three bullets'
translations taken from recovered/integrate-m12-14, where the same English
has them, and "[Unreleased]" kept as it is, as every version heading is
and as it was before (050ae4be); /docs/**/*.recovered-partial ignored, the
partial kept beside its file. Then site:build.

(the rest: `git show cc92e622`)

### Fix: the updater's signature fixture signed again, since the rename's history rewrite changed the payload it covered

`9fdd4df2`, 2026-12-04

the_shipped_key_is_a_real_key_and_not_a_placeholder were red.

What broke: the fixture's good signature no longer verified, so the two
tests that start from "a known-good artifact verifies" failed (the
refusal tests still passed, which is why it looked like a lost key).

Why: payload.bin is text that named the product. The rename of
2026-12-01 rewrote every blob of the history, this one too, so its bytes
changed under a signature made on 2026-09-12 (the .sig's trusted
timestamp). No key was lost; the payload moved.

How: a fresh key pair from `tauri signer generate`, held only in a shell
variable for one `tauri signer sign` (no file ever held its private half,
as the test's header requires); test-signing.pub and payload.bin.sig
replaced, payload.bin unchanged. The header says when and why.

Test: the two were watched red (13 of 15), now 15 of 15.

### VST3 host: the component handler is shared safely across a plugin's threads; the render path never waits for it (Gemini's review, S-11, in part)

`1c93fb1a`, 2026-12-03

A plugin calls performEdit and restartComponent from whatever thread it likes, and ComponentHandler held its edits and restart flags in RefCells: two threads at once were a data race, or a borrow panic unwinding across COM. Edits are a Mutex now (the plugin's threads wait their turn, a poisoned lock is recovered, never a panic), restart flags an AtomicI32. The render path (drain_into, drain_while) only TRIES the lock and never waits: an edit made mid-block is taken at the next one, so the audio thread cannot be held by a plugin's UI. Left for Wavelyne's session: MemoryStream, ParameterQueue/ParameterChanges and EventList, which live inside one process call, where a lock is an audio-thread question.

Test first: the_component_handler_takes_edits_from_any_thread did not compile (RefCell is not Sync); it passes, eight threads editing at once losing nothing. wavelyne-host --features hosting 214 passed; clippy -D warnings clean; wavelyne-audio's audio_thread tests 51 passed (the unsafe registry's, red before today for an untracked worktree, skipped).

### macOS splash: the window is not released on close, so closing it is not a double release (Gemini's review, S-9)

`260ffe05`, 2026-12-03

An NSWindow made in code releases itself when closed (isReleasedWhenClosed is YES), and Splash::close drops the Retained<NSWindow> after close(): a second release of a freed window, EXC_BAD_ACCESS on a macOS start that plays the splash. setReleasedWhenClosed(false) right after it is made. Test first: the_splash_window_does_not_release_itself_on_close (read from the source; nothing here runs AppKit) failed, passes now. The binding matches objc2-app-kit 0.3.2's (pub unsafe fn setReleasedWhenClosed(&self, bool)). NOT compiled for macOS here: the aarch64-apple-darwin check stops at objc2-exception-helper's build script, which needs Apple's C compiler; the hosted macOS run is its proof.

### MixSir: a whole request has ten seconds to arrive, so no slow client holds the one connection (Gemini's review, S-17, in part)

`f05fcce8`, 2026-12-03

Watched failing first: a request sent a byte at a time was read to its
end. READ_TIMEOUT is per read, so a client sending a byte every four
seconds kept the single-threaded server's one connection for hours (8
KB at a time). serve_one now reads through read_request_within with
REQUEST_DEADLINE (10 s): a reader that refuses to read once the moment
has passed (one read in flight is still bounded by READ_TIMEOUT).
Left: a slow reader of a long reply (WRITE_TIMEOUT is per write, and a
phone on slow Wi-Fi taking a stem is legitimately slow; that wants a
least-throughput rule). 189 wavelyne-link tests and clippy green.

### Relay: an offer or answer in a held member's name, handed over by somebody else, is forged wherever it is going (Gemini's review, S-16, in part)

`fa5302b8`, 2026-12-03

Watched failing first: A holding B, C and D forwarded to D an offer
"from C" that B handed it. SEC-R2 judged only an offer addressed to the
relay itself and left forwarded ones to their recipient, who may not
hold C yet and so cannot tell; the relay can: C has a channel of its
own. An offer or answer from a peer to itself is refused too.
the_kinds_that_introduce_peers_are_still_relayed used exactly the
forged shape to show offers stay relayable; a real relayed one comes
from a peer the relay does not hold (a relay forwards an addressed
envelope only to its recipient, so C's offer for D never reaches A
through B honestly), and the test now says so.
Not done here: Roster made non-relayable, an addressed Hello's sender
check, and refusing to hand an envelope back to `via`; and the page's
mirror of SEC-R2 (relay.ts) still judges only what is addressed to it.
188 wavelyne-link tests and clippy green.

### Export folder: the stored one is used only when it is a local directory, asked before anything touches it (Gemini's review, S-8, in part)

`6fe91ee0`, 2026-12-03

Watched failing first: \.\C:\Windows, a device path, was taken as the
export folder. storm_render_layers, export_companion and
finalcheck_masters each used Settings > Export's folder as soon as it
was a directory, wherever it was; on Windows the asking is an SMB
session that hands a network share's host the producer's NetNTLMv2
hash. ExportSettings::stored_folder is now the one rule: set, local
(wavelyne_explorer::peaks::is_local_file, asked first), a directory;
otherwise the folder picker asks, as it did for an empty setting.
Not done here: making export.folder settable only through the picker
(RUST_OWNED), which changes the Settings page's own flow; for
Wavelyne's session. 1,301 wavelyne-app and 88 app tests, clippy green.

### Preview: only a stock id is ever a preview, so no page can name a file outside the one-shot folder (Gemini's review, S-7)

`849693d5`, 2026-12-03

Watched failing first: "../../../Users/someone/secret" passed as an id.
preview_device built assets/oneshots/{type_id}.wav from whatever the
page sent, so `..` walked out of the folder and an absolute path
replaced it: any .wav on the machine was read whole and kept in the
preview cache under the caller's key.
is_stock_id: dot-separated parts of lowercase letters, digits, `-` and
`_`, at most 64 bytes; every one of the 1,648 baked clips' ids was
checked against it (factory.accordion and the like). preview_device
refuses anything else before the cache or the disk is asked, so the
cache holds only clips that exist.
88 app tests and clippy green. (To build the app's tests here, the
sidecars were built with `npm run hostproc -- --debug` and the clips
baked with bake-oneshots; both folders are ignored by git.)

### History: only one's own step is undone or redone; a peer's `undoes` naming somebody else's is an ordinary step (Gemini's review, S-18)

`7b82224f`, 2026-12-03

Watched failing first: a peer's forged "redo" of my undo put my step
on the peer's own stack, so their Ctrl+Z would have reversed my work.
History::observe took an operation's `undoes` at its word whoever's
step it named. Now an operation naming a known step by another author
is recorded as an ordinary step of its own author (its edits are held
to the same checks as any edit's); one naming a step this history has
not seen is handled as before. 891 wavelyne-project tests, 1,359 of
wavelyne-app's (lib and six undo-touching integration suites) and
clippy green.

### Final check: only a regular file on this machine is measured, asked before anything opens it (Gemini's review, S-21)

`d737b647`, 2026-12-03

Watched failing first: measure_file on \127.0.0.1\...\mix.mp3 went to
the network ("The network name cannot be found"). The WAV reader asked
is_local_file; every other format was read with no question of where
the file is, and on Windows that open hands the producer's NetNTLMv2
hash to the host named; on Unix a FIFO waits for ever. measure_file now
asks wavelyne_explorer::peaks::is_local_file (the one guard, asked
before any open) and measures only a regular file. The test's path is
this machine's own address, so the run before the fix sent nothing
away. 1,300 wavelyne-app tests and clippy green.

### MIDI reader: a crafted file is read in time that grows with its size, not its square (Gemini's review, S-20)

`671ea488`, 2026-12-03

Watched failing first: 50,000 notes stacked on one key over 50,000
tempo changes took 4.45 s (debug); they take 0.01 s now.
- pair: each key's open notes are a VecDeque, so a note-off takes the
  oldest with pop_front instead of moving every other with remove(0).
- pair_notes: each tempo change's seconds are counted once
  (tempo_seconds) and a note's time is a binary search
  (seconds_at_counted), summed in seconds_at's own order: a test checks
  the two answers are the same to the bit.
191 explorer tests and clippy green.

### Scanner: a describe process is read no further than 4 MiB (Gemini's review, S-14)

`24fe43b3`, 2026-12-03

Watched failing first: read_description returned everything a reader
gave past the cap. The scanner read its describe process's standard
output to the end, so a plugin printing without end grew the host's
memory without end. It now reads at most MAX_DESCRIPTION_BYTES; past
that the description does not parse and the plugin is reported as not
loadable, as a hung one is. Left from S-14: a plugin's own prints
mixing with the description (the hostproc's framing). 222 host tests
and clippy green.

### VST 3: an event's offset is held inside the block before it reaches the plugin (Gemini's review, S-15)

`d70ee237`, 2026-12-03

Watched failing first: a note at offset 1,000 in a 64-frame block
reached the plugin at 1,000, an index past its buffers. The CLAP host
already held offsets to frames - 1; process now does the same for every
event (notes, chokes, expressions) and the parameter points made from
them. 221 host tests and clippy green.

### VST 3: only the main bus at index 0 is switched on, so no plugin is told of a bus process never hands it (Gemini's review, S-10)

`adba9c02`, 2026-12-03

Watched failing first: a stand-in whose every bus is called main had
three input and two output buses switched on. process describes one
AudioBusBuffers per direction (and the side chain only when a key is
routed), so a second main bus, or a main one after an auxiliary, was
indexed past the buffer on the stack. read_layout now switches on a main
bus only at index 0; the others are still described, as off. A plugin
whose only main bus is not first renders nothing rather than writing
past the stack. 220 host tests and clippy green.

### VST 3: a plugin whose component is its controller is terminated once and never connected to itself; connections are undone before teardown (Gemini's review, S-6, critical)

`1c5e4fc6`, 2026-12-03

Watched failing first, each half on its own: the test's stand-in, now
one object for component and controller with a connection point (as
nih-plug and iPlug2 build them), was connected to itself twice, and
terminated twice when its device dropped.
- one_object asks COM's identity rule (both interfaces answer the same
  FUnknown) whether controller and component are one object.
- connect_component_and_controller connects nothing for one object.
- Drop disconnects what was connected (both directions) before either
  is terminated, and terminates the controller only when it is a
  separate object; the component is still terminated last.
219 host tests green; clippy -D warnings clean for Windows and,
cross-checked, for Linux and macOS. All six of Gemini's critical
findings for Wavelyne are now fixed.

### VST 3: each platform's entry point called as the SDK's own host calls it, and every later failure leaves through the exit point (Gemini's review, S-5, critical)

`c7cd50de`, 2026-12-03

Watched failing first: a Windows DLL with no InitDll was refused at the
entry point, before its factory was asked for. One signature,
fn(*mut c_void) -> bool called with null, served all three platforms
and fit none of them:
- Windows: InitDll takes nothing and is optional; it is called as
  `bool InitDll ()` only when present.
- Linux: ModuleEntry is handed the library's own dlopen handle.
- macOS: bundleEntry is handed a CFBundleRef made from the bundle
  (CoreFoundation, linked as a framework), kept until the exit point has
  run and released in Drop just after it.
- A module whose entry ran and whose GetPluginFactory was then missing,
  or returned no factory, now runs its exit point before it is unloaded.
The factory error names GetPluginFactory. 209 host tests green on
Windows; clippy -D warnings clean for Windows and, cross-checked from
this PC, for x86_64 Linux, aarch64 and x86_64 macOS. Nothing was run on
Linux or macOS here: the hosted runs and the RC's WebKit leg will.

### WASAPI: a device is activated on a thread of the multithreaded apartment, so `Owned`'s Send is true whatever thread asks (Gemini's review, S-4, critical)

`2c3763a5`, 2026-12-03

Watched failing first: called from a single-threaded apartment,
activation ran there (APTTYPE_MAINSTA, not APTTYPE_MTA). acquire and
acquire_exclusive activated the endpoint on the caller's thread after a
CoInitializeEx(COINIT_MULTITHREADED) whose RPC_E_CHANGED_MODE was
ignored, so from a UI or WebView2 thread the IAudioClient3 and
IAudioRenderClient belonged to that thread's apartment, and Owned sent
them unmarshalled to the render thread.
in_the_mta runs the activation on a scoped thread of its own, the
first COM call on which joins the multithreaded apartment (it cannot be
refused there), and the render thread joins the same one. The Send
note now says why it holds. 730 wavelyne-audio tests and clippy green,
the_prediction_is_not_the_same_thing_as_the_stream included: it opens
this machine's real outputs through the new path. (The one red,
the_unsafe_registry_is_complete, is the untracked .claude/worktrees
checkout inside the folder.)

### Audio: publishers take turns for the whole publish, so no plan is freed unhanded or without an Acquire edge (Gemini's review, S-3, critical)

`fa36450f`, 2026-12-03

Watched failing first: two threads publishing at once, the first plan
was never handed to the second's before_publish. Scheduler is Sync and
the lock covered only before_publish, so each publisher took `incoming`
before the other had stored, and the second freed the first's plan as
`previous`: its devices were reset rather than inherited, and it was
freed through a Release-only swap with no edge to the thread that wrote
it. The memory lock is now held from the first swap to the store, and
the store swaps AcqRel. Nothing on the audio thread is changed. 729
wavelyne-audio tests and clippy green (the one red,
the_unsafe_registry_is_complete, is an untracked .claude/worktrees
checkout inside the folder, not code on this branch).

### Kumite: where a clip this machine knows actually is counts, whatever an edit's `before` says (Gemini's review, S-1, critical)

`029ed2d4`, 2026-12-03

Watched failing first: a real delete, minted by the product, turned
into `before: Absent` with the victim's clip, moved into the sender's
own bar, as `after`, was admitted, and the host moved ada's clip out
of her turn into kai's. spans_of asked this machine for a clip's window
only when `before` named a clip, so the edit named only the sender's
window; Project::apply writes `after` whatever `before` says.
Now the window of every clip this machine knows is asked, always; a
clip it has never seen is an add, and one `before` names that it does
not know stays unplaceable (fails closed, as before).
(A plain delete with `before: Absent` is already refused as an empty
edit, Sync(Empty); the test checks the steal, Gemini's own message.)
All 11 window tests in kumite_windows, 890 wavelyne-project tests and
clippy on both crates green.

### Project file: two chunks may not share a byte, so no file can make the reader copy more than itself (Gemini's review, S-2, critical)

`d783f966`, 2026-12-03

Watched failing first: a directory whose second entry named the
first's bytes parsed. Each chunk was proven inside the file on its own,
so 100,000 entries could all name the same 20 MB and kept_chunks copied
every one: about 2 TB asked for by a 25 MB file. Directory::parse now
sorts the entries by offset and refuses any that starts inside
another (ChunkError::ChunksOverlap, with its own sentence); empty
chunks share no bytes and are left alone. Nothing Wavelyne writes
overlaps. 890 wavelyne-project tests and clippy green.

### TASK-1212: FL Studio 20's fixes read; FL 20–26 whole in the register (known_bugs_fl.py); Logic and Pro Tools left

`a204b03f`, 2026-12-01

### TASK-1212: FL Studio 21–26's fixes read (known_bugs_fl.py); FL now counted among the DAWs read (9); FL 20 next

`1d05b324`, 2026-12-01

### TASK-1212: Live 12 and the 12–13 betas' fixes read; Live is read whole (8.2–13.0b28) in the register

`03d29e37`, 2026-12-01

### TASK-1212: Live 11's fixes read (Live 10–11 now in known_bugs_live1013.py); Live 12 and the betas next

`ba0fd2cf`, 2026-12-01

### TASK-1212: Live 10's fixes read: 27 register entries gain Live 10 versions (known_bugs_live1013.py); Live 11–13 next

`82ac9b9d`, 2026-12-01

### TASK-1212: REAPER 7.0–7.85's fixes read; the REAPER module covers 0.20–7.86 whole (120 register entries carry its versions)

`aad258f8`, 2026-12-01

### TASK-1209: REAPER 5.0–6.83 read (7.86 before): 98 register entries gain REAPER's versions, KB-330–KB-343 new; the register re-rendered (215 bugs under 53 tasks, counts over 8 DAWs); 4.x and older left

`ac9105d7`, 2026-12-01

### Wavelyne: the shared kits re-synced from Freally Bugs' renamed, re-sealed sources; the docs site's translations re-keyed to the renamed English (every key reproduced from the old text, nothing re-translated)

`e454aab2`, 2026-12-01

### Wavelyne: the shared kits re-synced from Freally Bugs' renamed, re-sealed sources; the docs site's translations re-keyed to the renamed English (every key reproduced from the old text, nothing re-translated)

`6a0adace`, 2026-12-01

## 2026-11

### known-bugs renderer: a DAW read in several slices adds its versions instead of replacing them

`a03ea632`, 2026-11-30

### M14.7: Ableton Live 8.2-9.7.7 read - TASK-1310; 24 new known bugs and Live's counts on 35 more, rendered under their features

`5703b5b2`, 2026-11-30

### M14.7: Digital Performer 12 read from MOTU's own page - TASK-1300 (its fixes ship only inside the installer)

`8affd12a`, 2026-11-30

### M14.7: known bugs from the field - 177 fixes from six DAWs filed under 50 Wavelyne feature tasks, counted, with the fix in Wavelyne's own stack (owner's rule of 2026-11-30)

`52ecf6a3`, 2026-11-30

### M14.7: eight items already planned in M14.5 marked so and pointed at their tasks (808h, 821, 818, 824, 826, 877, 879, 882, 886); a wrong pointer (801) fixed

`83151fd9`, 2026-11-30

### The gates of M12-M14, run 2's reds fixed: 0.20.0, shared-v31, the changelog in 18 languages

`b2c2c7de`, 2026-11-15

Run 2 of ci:local --slow (26 of 37 green) left eight reds. Each one is fixed here:

(the rest: `git show b2c2c7de`)

### The oversampler's half-band stages read fixed windows: the same bits, a round trip in under half the time

`6771dfd7`, 2026-11-15

interpolate and decimate summed each group of four outputs by indexing the
line per tap; they now take the group's two 19-sample windows and the 16 taps
once, as arrays of known length (split_first_chunk), so nothing in the inner
loop is bounds-checked. Each output's sum is the same products added tap by
tap in the same order: the same bits for every device that oversamples
(the_interleaved_stages_are_the_ring_stages_to_the_bit).

Measured on the P-cores under bench.lock, base and this back to back:
- the Saturator's 48 round trips a tick alone, per 128-frame block:
  8x 808-811 -> 360-385 us, 16x 1737-1774 -> 764-768, 4x 364-374 -> 163,
  2x 121-124 -> 64;
- Wavelyne Saturator at its heaviest (the M13 bench's held setting):
  2899.7 -> 2465.8 us and 2914.6 -> 2531.7 us (x0.85-0.87); six more
  alternations 2863-2912 -> 2450-2477. Still over its line (92-95 %):
  the owner's options are in the budget-saturator report.

(the rest: `git show 6771dfd7`)

### TASK-655: the M13 devices' budget bench, the heavy paths made cheaper, and three safety fixes

`0b2ae1fa`, 2026-11-15

The bench (tests/the_m13_devices_within_their_budgets.rs, run alone by
cargo-test-parallel): every other M13 device at its heaviest, a mean per
128-frame block against a quarter of it, its best quality printed; and an
ignored explore_the_heaviest search that times the held setting beside each
trial (before and after) so a busy machine does not read as a heavier
control. Guitar Amp's held model is Modern High Gain (15) and the Reverb's
input echoes Rising (6), the heavier of each by that search.

(the rest: `git show 0b2ae1fa`)

### TASK-653: the Shaper, Lo-Fi and Stutter presets composed as the fixed devices deserve

`4e2ca098`, 2026-11-15

The library pass had composed around four device faults; with them fixed, the
values the workarounds took away are back, then re-levelled and re-cut by the
gate's own measure.

(the rest: `git show 4e2ca098`)

### coverage.json: M12–M14's features, and the night's found fixes, look and speed

`7d49ce04`, 2026-11-14

The three phases' 84 new entries and 34 joined (TASK-679's scan), plus
TASK-679A's shell.no-outbound, TASK-648's devices.doubler.voices, and
tonight's: shell.device-choices, project.widened-lanes,
devices.effects-hear-notes, shell.no-overlap, shell.box-spacing,
devices.grid-named (TASK-679E); devices.faces.look and
devices.cards.look (TASK-679C); perf.idle, perf.ram, perf.ram-growth,
perf.ui-frames and perf.startup (TASK-679D). 650 features,
check-app-coverage green; the leg itself is built in Phase MR.

### C7: the amp line's red tests fixed, and one antiderivative mean in the amp crate

`afe5faeb`, 2026-11-14

- Wavelyne Cabinet: the twenty-six told apart (every pair over 1.5 dB apart
  somewhere from 60 Hz to 8 kHz); a bass driver resonates at 0.6 of a guitar
  driver's size (heavier cone, looser suspension), so the bass cabinets reach
  lower; the unused Ported constant gone, the original comparison kept.
- Wavelyne Amp Head: the models' makeup measured against the Classic
  (-2.8 dB, from 12); Wavelyne Guitar Amp: the heads' makeup measured against
  the Crunch (-11.5 dB, from 6). Each level test now names every model's level.
- Tests made to test what they say: Input Channel compared bit for bit (the amp
  compresses, so twice the input is not twice the output); the Rectifier tried
  both ways (a model's own rectifier is As Designed); Sag tried with the power
  section working; the cabinet in the path by its shape, not its level; more
  gain is more distortion at a level each head plays clean at a tenth.
- wavelyne-amp: every bend but the Shaper (the pedals' clips, the dead zone,
  the power valves, the pentode knee, the triode stages) averaged by one
  `dsp::Mean`, never five copies; the octave pedal's divider a per-sample step,
  so a host can take the octave below alone (the same …

(the rest: `git show afe5faeb`)

## 2026-10

### A bent busy kit no longer drops out, and tracks across cores verified

`f70cc996`, 2026-10-31

TASK-384C, the owner's choice (a): while the pitch wheel bends, the sampler
pool keeps at most 32 voices at full level and fades the quietest past it
over the steal fade; at rest nothing changes. A unit test, and the drum
machine's optimised budget test bent 2 st at 48 and 44.1 kHz (red with the
ceiling off: 2,119 us mean against 2,667, 136 of 1,125 blocks over).
TASK-384A verified alone: the busiest project at 45.9 % of the block (p95)
with the pool of 7, 3.25x one thread. probe-m3 reports a disabled Save key
instead of aborting. The changelog in 18 languages.

### The crash runbook: no build-spec line on the public page

`1affcacc`, 2026-10-13

Its first line named a task id and the private build guide. The page is
the one a user is sent to, so it carries neither (owner, 2026-10-12:
never publish private docs to the docs sites).

### 1.0.0, gated: the motion pair, the review fixes, and the owner's first look

`00943eb9`, 2026-10-10

- Version 1.0.0 everywhere, CHANGELOG [1.0.0] in eighteen languages, and the
  bug reporter emails freallyproducts@gmail.com instead of a page that never
  existed.
- Speed and Reduced motion, the Freally family's pair from Freally Flipcopy
  (TASK-F01/F02): Quick turns the title in 3.5 s, Reduce lays it flat, and the
  splash honours the producer's Reduce as well as the system's.
- The fixes from the /simplify, /code-review and /security-review pass of
  2026-10-09 and its two fix-review rounds: the strip's Echo and Room ring out
  and a strip turned up during play glides in, a device can no longer take a
  strip's key, MixSir's sockets have deadlines, external links go through one
  vetted door, and a release-candidate install is offered the stable release.
  factory/ re-imported from Freally MIDI Master 4af8c49b.
- From the owner's first look at the build: Settings > General carries Skip
  the splash screen, Interface sounds and the crash reports instead of being
  empty; the mixer's knob grids fold away behind a Knobs key; the piano roll's
  Room, Echo, Heat and Pitch Mod are the strip's own (one value, two views);
  and the knob is the same brushed silver in both themes, from …

(the rest: `git show 00943eb9`)

### No footer bug link: reports come only from the app

`f38e5afb`, 2026-10-01

The owner, 2026-10-01: a bug report is filed only when Freally
Wavelyne shows an error message box or crashes, through the docs
site's report page with the app's signed code. A visitor cannot file
one by hand, so the footer's Report a bug link is gone from every page
and all eighteen catalogues, and the manual's line about the Google
Form is gone with its seventeen translations (the build pruned them).

## 2026-09

### Each crash-point test keeps its own directories

`8e3f68eb`, 2026-09-30

killing_the_process_at_ten_points_recovers_every_time and
nothing_is_offered_when_nothing_was_done both use the journal-opened-
nothing-done and just-after-saving directories, and the test harness runs
them at the same time: one's remove_dir_all took the other's directory away
while its child was saving into it (GitHub's macOS runner, rc/1.0.0, run
36794543174: "a session saves to a temporary directory ... No such file
or directory"). a_directory now takes the test's own name, so no two
tests share a directory however they are scheduled. 11 passed, five runs.

### macOS: code that only other platforms use, and a crash test that says why

`8d68ac76`, 2026-09-30

rc/1.0.0's first macOS run (GitHub's runner, 2026-09-30; macOS had been
deferred) found:

- clippy -D warnings: SPLASH_GRACE_MS, Consent::Allowed/Denied and
  MediaConsent::wanted are only used where a splash page opens and where the
  WebView2 and WebKitGTK permission handlers exist. The constant now exists
  only off macOS (as open_splash does); Consent (the page's type too) and
  wanted() carry a macOS-only allowance with the reason.
- killing_the_process_at_ten_points: the next launch found no saved project.
  The parent accepted any non-zero exit as the crash, so a child that
  panicked in its setup (its first save) passed that check and left only
  "no such file" to go on. Every case now requires death by abort at the
  point, and a child that died otherwise fails with its own stderr
  (checked: a panicking child fails with its message). The next macOS run
  names the cause.

### The release-candidate review: the whole tree reviewed, fixed, gated, built and driven

`7083778d`, 2026-09-25

⛔ Owner instruction: a full /simplify, /code-review and /security-review of
the entire tree with every issue fixed, then Playwright, ci:local and ci:linux
green, the docs brought up to date, and an end-to-end release build to test
from the Live-To-Do before v1.0.0.

⛔⛔ THE WORST OF IT, FOUND AND FIXED

(the rest: `git show 7083778d`)

### Phase 12: the soak, the profile, ten crashes, and the device cards

`57da3024`, 2026-09-15

⛔⛔ TASK-146 — the long-session soak found THREE defects in itself, which was
the point. A counting allocator counts the WHOLE PROCESS and `cargo test` runs
on parallel threads, so the room soak reported "early 27 572 B, late 65 604 B"
and named a per-room leak that was the test next door — run alone it reports 0 B
at 200, 400, 800 and 1 600 cycles. The long-session half committed NOTHING for
200 cycles: it placed clips 833 minutes into a project that runs to 120, every
call answered `OutOfRange`, `let _ =` swallowed all 200, and the gate compared
1 048 B/cycle against 0 and passed. ⚠ And the first bound let a sabotage
through at every size; deciles instead of halves, and `CLIMB` chosen from
measurement rather than caution.

✅ TASK-147 — profiled BEFORE touching anything, and there was no top five to
fix: the audio callback is at 0.66 % of budget, the launch path 1.3 %, the
200-track view 0.3 %, a 400 000-clip screenful 17 %. So the pass went after what
had no gate at all. ⛔ One finding: saving is linear (≈0.33 µs/operation) and
UNBOUNDED — 200 001 operations is a 58 MB file taking 67 ms. The log is in the
file on purpose, so it is raised rather than changed.

(the rest: `git show 57da3024`)

### Fifteen review findings, and two rules the product wrote down and broke

`2ed88542`, 2026-09-15

⛔⛔ TASK-140 — ten findings, five of them in code written the same day. The two
that mattered: `watchLink`'s unsubscribe was thrown away and its guard was a
dedupe wearing a lifetime check's comment, so a pulled cable put the peer back
in the roster; and `timelapse::span_of` read only the first and last stamps,
while the log is ordered by lamport and peers' clocks differ — one late stamp in
the middle silently truncated the export mid-session.

⚠ The gate for the second one needed two attempts. The first asserted on a value
that is `.clamp(0.0, 1.0)`, and a clamp absorbs exactly the error the test was
written to find.

⛔⛔ TASK-141 — five parser findings. `Device::state`'s doc promised a bound that
did not exist anywhere, and nothing required the state-chunk indices to be
distinct: 64 devices naming one chunk made 64 copies of it, out of a file whose
own cap is 2 GiB. `.oscillaterack` read the whole file before consulting the cap
— word for word the defect `io::read_bounded`'s own header records having fixed
for projects. And `parse`'s doc named a fuzz target that did not exist; it does
now, and its negative control caught its own first fixture.

(the rest: `git show 2ed88542`)

### The cleanup pass, and it found four real bugs — Phase 9.5

`7f8216a0`, 2026-09-10

Four review agents over the phase's diff. Most of what they found was the shape
of the code rather than a slip, and four were defects that would have shipped.

A PEER WHO JOINED AFTER THE CAMERA WAS ON NEVER GOT THE TRACK. Every capture
function took a halves array captured at button-press time, and hold() — the
only writer of halves, whose own header calls itself "the single place that can
promise every link is heard" — wired the receive direction and not the send
one. With no renegotiation path in this product, that sender stays empty for the
life of the connection. hold() now calls placeLocal(half) beside listen(peer,
half): what arrives, and what leaves, promised in the same place.

(the rest: `git show 7f8216a0`)

### The WASAPI test was red on Linux and no Windows run could see it

`4bc7c36b`, 2026-09-09

⛔⛔ **`ci:linux` FOUND IT ON ITS FIRST RUN OF THE NIGHT**, against a tree whose
Windows gates had just gone 20/20 twice. Two clippy errors in
`crates/ronin-audio/tests/the_low_latency_stream_opens.rs`, both from the same
cause: **the test is about Windows, and half of it only exists on Windows.**

    error: unused import: `AtomicI32`
    error: call to `std::mem::drop` with a value that does not implement `Drop`
    could not compile `ronin-audio` (test "the_low_latency_stream_opens")

## ⚠ Why Windows is structurally blind to this

1. `AtomicI32` carries the thread priority that
   `the_render_thread_is_scheduled_as_pro_audio` reads back — and that test is
   `#[cfg(target_os = "windows")]`. On Windows the import is used; everywhere
   else it is an unused one, and `-D warnings` makes that an error.
2. `wasapi::LowLatencyStream` implements `Drop` **only on Windows**, where it
   holds the device. Off Windows it is the uninhabited stub whose `open` never
   answers `Ok` — so `acquire` has already taken the `continue` and
   `drop(stream)` is unreachable. ⚠ **Clippy type-checks it anyway.**

(the rest: `git show 4bc7c36b`)

### Nothing ever indexed a folder — TASK-092, unticked and fixed the same day

`12e16a16`, 2026-09-05

⛔⛔ **`indexFolder` was exported from `src/state/preview.ts` and imported by
NOTHING — not a component, not a test.** So `preview_index` was a registered
Tauri command no page code ever called, `absorbIndexing` had no caller, and
`ExplorerPanel`'s determinate bar could never appear. **Nothing in the product
indexed a folder**, so every waveform was read the first time a producer happened
to click that file — the moment they are least willing to wait, and the exact
thing the peak cache exists to prevent.

▶ **The task was ticked on 2026-09-04 and this was found on 2026-09-05**, one day
later, while building TASK-099A. Instance seventeen.

## ⛔ And the progress could not have arrived even if a pass had started

The command published each file with `app.emit("preview://indexing")`, which
needs `core:event:allow-listen` — a capability this product grants nowhere.
▶ Exactly the trap `src/lib/backend.ts` closes with, exactly the one TASK-099A
caught in its own first draft the same morning, and the second time in one day
that a mechanism was found publishing into a channel with no receiver.

## ✅ The fix

(the rest: `git show 12e16a16`)

### Close the Definition of Done: /code-review found eight, and two were in the fix

`0e93989a`, 2026-09-04

⛔⛔ **THE PREVIOUS COMMIT SKIPPED STEP 2.** `/simplify` and `/security-review`
ran; `/code-review` did not. It found eight defects, **two of them in the code
written to fix that exact class**, and one that corrects the record.

## The two in the transport fix itself

⛔⛔ **`position_seconds` WAS SET PER BLOCK WHILE `playhead_ticks` IS PER SPAN.**
`set_seconds` was called before `advance`, from the position at block start;
`set_span` runs inside the span loop. On a block that **wraps a loop**, span 1
therefore carried the loop start in ticks beside the block start in seconds — so
a plugin got `projectTimeMusic` at bar 5 next to `projectTimeSamples` at bar 9,
**once per loop repetition**. That is the "sample clock disagrees with the music
clock by the distance jumped" defect the whole thread exists to remove,
reintroduced by setting the value at the wrong granularity. Both are per span now.

(the rest: `git show 0e93989a`)

### /code-review found a panic in the audio callback, and six more

`119a49f0`, 2026-09-03

Thirteen findings. Eight were real and are fixed; two were false
positives and are recorded as such rather than "fixed" into noise.

The worst is a panic inside the cpal callback, and it PREDATES this
phase. `timed_scratch` was sized by graph.rs's own MAX_BLOCK_NOTES (64,
how many events a block drains from the ring) while `NoteStream` bounds
emission by note_pair's half — ronin_dsp's MAX_BLOCK_NOTES (256, how
many a device can produce). A note chain that emits more than it was
given is what an arpeggiator IS, so a stock arpeggiator doubling a full
block ran `timed_scratch[..256]` against a 64-element Vec: "range end
index 256 out of range", on the audio thread, with no plugin involved at
all. Two constants share a name and the wrong one was picked; note_pair
three fields up already used the right one, which is what made it
invisible. Sized correctly now, clamped at the copy anyway, and a const
assert states the relationship.

Then, in this phase's own code:

(the rest: `git show 119a49f0`)

### The research volumes were unignored again, on a branch that never had the fix

`fd1fb8a0`, 2026-09-02

⛔⛔ **TRAP 4, TWICE IN ONE DAY.** Ten `docs/style-research-extended*.md` volumes
— 5.2 MB, private — were sitting **untracked and unignored** in this working
tree, one `git add -A` from the repository.

▶ **How it came back.** The pattern was committed this morning on the branch
that carried the `engine/` import, because `admission.rs` reads those volumes and
they had to be on disk. That work was then rebased onto a branch based on
`phase-7`, whose `.gitignore` predates the fix — and **the pattern travelled with
the branch while the files stayed on the disk.** `git status` showed all ten as
untracked the moment the cherry-pick landed.

⚠ **That is the general shape and it is worth keeping**: a `.gitignore` rule is
branch state, and the files it protects are working-tree state. Rebasing,
switching branches or making a worktree moves one and not the other. The rule
protects a file only from the moment the pattern exists **on the branch you are
committing from**.

⛔ Committed alone and first, before anything else on this branch is staged.

Claude-Session: https://claude.ai/code/session_01DMd3B84D19RytBVt6ZCaGn

## 2026-08

### The sidecar declaration broke every cargo build, and ci:local was green

`632f7bdf`, 2026-08-30

An externalBin declaration is a BUILD input, not only a bundle input.
Tauri's build script refuses to build src-tauri at all unless the sidecar
exists for the host triple — a plain cargo clippy or cargo test, not only
tauri build. So the fix for "no installer carried the sandbox" broke all
three quality jobs at once:

    resource path `binaries/ronin-hostproc-aarch64-apple-darwin` doesn't exist

And `npm run ci:local -- --slow` was 18/18 while that was true. The machine
that added the declaration had a sidecar staged by an earlier manual run of
the build script, so every local run since had been depending on a file some
other command left behind. A runner that does that is not running CI's
environment, which is the only thing it is for.

The workflow now stages the sidecar BEFORE the Rust gates rather than after
them; ci-local.mjs stages one itself as its first gate; and
ci_stages_the_sandbox_before_anything_that_builds_this_crate asserts the
ordering, because a staging step that ran after the gates is exactly what was
already there and exactly what failed. Watched red on that shape first.

(the rest: `git show 632f7bdf`)

### Round two: what a review of the fixes found, including one the fixes caused

`ac4cfd88`, 2026-08-25

The /code-review of commit cfe0d6f read the fixes rather than the bugs, which
is the pass that had been missing. Six real findings.

Two are severe, and one of them I introduced.

  - transport.rs: making span_end and first saturating was not enough. The
    loop's own step, `at += beat`, was still a plain add, and `first` can
    legitimately land one beat short of u64::MAX. Debug: a panic inside the
    audio callback, which is what the fix claimed to remove. Release: `at`
    wraps to something small, the condition is true again, and the callback
    spins through ~10^11 iterations. An infinite loop on the audio thread is
    worse than the panic it replaced. Now checked_add with a break.

(the rest: `git show ac4cfd88`)

### Fix the audio-thread gate: the counters were shared, so it was intermittent

`88a5eb88`, 2026-08-25

`a_hundred_blocks_allocate_nothing` reported "allocated 0 and freed 1"
on a run where nothing had changed in the code under test. The gate was
wrong, not the engine.

The arm flag was thread-local and the two counters were global. This
file's own module comment claimed that pairing was "what makes this work
under cargo test's thread pool". It is not, and the comment was simply
wrong: the flag decides WHETHER to count, the counter is WHERE the count
goes. With a shared destination, two tests in armed windows at the same
moment write into the same numbers -- and `armed()` zeroes them on entry,
so one test's reset lands in the middle of another's window.

All three are thread-local now, so there is no shared state to
synchronise rather than a synchronised one to get right.

Two details that matter inside a global allocator hook:
- All three are const-initialised. A lazily-initialised thread-local
  would recurse into the allocator on first use, on the thread that is
  measuring the allocator.
- `try_with`, not `with`. A thread-local is unavailable during thread
  teardown and `with` PANICS there -- inside the allocator, during
  unwinding, which aborts the process.

(the rest: `git show 88a5eb88`)
