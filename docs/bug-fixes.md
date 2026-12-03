# Bug fixes: Freally Wavelyne

Every bug fixed in Freally Wavelyne, newest first: what broke, why, and how it was fixed, in the
words of the commit that fixed it, with its hash and date. Part of the changelog.

Gathered from the history by Freally Bugs' `fixes/harvest.py` (the owner, 2026-12-03:
*"i need all my repos/apps bug fixes to be somewhere and how i fixed them, like the
cause and everything as a part of my changelogs"*). It is run again after each fix;
a fix's commit says what broke, why, and how it was fixed.

49 fixes, the newest on 2026-12-03.

## 2026-12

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
