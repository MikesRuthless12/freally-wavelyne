# Bug fixes: Freally Wavelyne

Every bug fixed in Freally Wavelyne, newest first: what broke, why, and how it was fixed, in the
words of the commit that fixed it, with its hash and date. Part of the changelog.

Gathered from the history by Freally Bugs' `fixes/harvest.py` (the owner, 2026-12-03:
*"i need all my repos/apps bug fixes to be somewhere and how i fixed them, like the
cause and everything as a part of my changelogs"*). It is run again after each fix;
a fix's commit says what broke, why, and how it was fixed.

67 fixes, the newest on 2026-12-04.

## 2026-12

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
