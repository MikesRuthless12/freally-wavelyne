# Security Policy

## Reporting a vulnerability

Email **freallyproducts@gmail.com** with `[SECURITY]` in the subject. Please do not
open a public issue for a vulnerability.

Include what you can: what you did, what happened, the build you were running,
your operating system, and a proof of concept if you have one. You will get an
acknowledgement within 72 hours and an assessment within seven days.

## What is in scope

Freally Wavelyne parses untrusted input in twelve places, and all twelve are in
scope:

| Surface | Why it matters |
|---|---|
| **`.wavelyne` project files** | Arrive by download, by message, from a collaborator. ⚠ **Built and in scope from `v0.2.0`.** The reader never allocates from a length that came out of the file — it parses into slices of the bytes it was given — and every span is checked with `checked_add` against the real file length before anything reads it. ⛔ **And every value is checked once it is parsed, not only every length.** From 2026-09-25 an opened file — and a peer's snapshot, which is the same container — goes through the checks a local edit does: damage that cannot be repaired is refused by name, an out-of-range number is clamped rather than handed to the audio thread, a list out of order is sorted, and you are shown every change that was made. ⚠ Before that, a file carrying an automation value of 1000 played it at +60 dB, and a gain of 1000 dB became infinity on the audio thread. ⛔ **A file's other arrangements and its clip launcher's scenes are held to the same checks** (TASK-437S): at most 128 arrangements, one at most on the timeline, each holding at most 400,000 clips and 16,384 markers, and every clip parked in one checked as a clip on the timeline is — its gain, envelope, pitch moves, DC offset and the sound it plays — before a switch can bring it out; at most 256 scenes, one slot per track each, and a scene's follow action waiting 1 to 64 bars (an opened file's held inside them, and said). A clip a scene names is only ever looked up, never trusted to exist |
| **The crash-recovery journal** | A sidecar on disk beside your projects, so it is untrusted for the same reasons. ⚠ A journal that ends mid-record is *expected* rather than corrupt: that is what a crash looks like |
| **Files DROPPED on the window** | ⚠ **In scope from `v0.4.0`.** The operating system hands Wavelyne the paths; the page is told only the file NAMES and what kind they are, and asks for the import by a track and a tick. ⛔ **No path ever crosses from the webview** — the rule `no_command_opens_a_path_from_the_page.rs` enforces, met by giving the drop command no path parameter at all. A dropped file is then read by the same bounded readers below |
| **Audio files you import** | ⚠ **In scope from `v0.2.0`.** A `.wav` dragged in or picked from a folder was written by somebody else's software, and every length in its header is their number. ⛔ The reader never allocates from one: it walks the file in a fixed buffer, refuses a chunk that claims more bytes than the file holds, and errors rather than panicking on every shape a corrupt file can take. A `data` chunk that runs past the end is **clamped** rather than refused, because that is what an interrupted recording looks like and the audio that is there is still worth having |
| **Plugin state blobs** | Written by third-party plugins, restored by us. ⚠ **In scope from Phase 6.** A state blob is bounded at 64 MiB **before** anything is allocated for it, on the way out of the file and again on the way back from a plugin — and it is handed to the plugin inside a process of its own, so a plugin whose own parser can be exploited by one takes only that process down. ⛔ **And only to the plugin that wrote it** (from `v0.9.0`): a blob is kept, parked and handed back with the plugin it came from, so a project or a peer naming another plugin under the same device never makes one plugin parse another's |
| **Everything a plugin sandbox says** | ⚠ **In scope from Phase 6.** `wavelyne-hostproc` is a process Wavelyne started, running somebody else's code, and its output is exactly as untrusted as a project file. Every frame length, channel count, frame count and event count is checked against a constant **before** a buffer is reserved, and a malformed block is refused on the control channel rather than taking either process down |
| **Recipe strings** | Pasted from Discord by design. ⚠ **In scope from Phase 7.** The line's length is checked **before anything is allocated**; the base64 is decoded into a buffer bounded by that check; an unknown device is refused **by name** rather than guessed at; and every value is checked against its own control's range and **refused rather than clamped**, because a clamp turns a corrupted line into a device that looks right and sounds wrong. ⛔ A `NaN` parses as a number and is refused too — one that reached a filter's state would silence the track for the rest of the session with nothing on the panel to say why. A recipe carries only numbers, so there is structurally nowhere to put a path, a sample or anything else from the sender's machine |
| **Chain preset files** | ⚠ **In scope from Phase 7.** A whole rack, saved to a file and shared — so it arrives the same ways a project does. It is the **same container as `.wavelyne`** and inherits every rule this table's first row describes, plus its own: the device count is checked against the chain limit before anything is reserved for it, a version from a newer Wavelyne is refused by name, and a preset can never set a device's **latency** — that is what a device reports when it loads, and a file that could set it would let a stranger's preset misalign every track in your project |
| **Room codes** | Pasted from anywhere. ⚠ **In scope from Phase 9.** A room code is a **compressed** string from a stranger in a chat window, which makes it the one untrusted input in this product where the decoder itself is the risk. ⛔ It is parsed **in a process of its own** — `wavelyne-room` — so a code that kills that decoder is a reconnect rather than your unsaved session. The length it claims to expand to is refused against a **64 KiB** ceiling **while it is still compressed**, and the decompressor is *also* given that limit, because the first number is one the sender chose. A code from a newer Wavelyne is refused **by name** rather than expanded and misread, and a checksum tells a half-copied code from a damaged one so you are told which |
| **Peer messages** | Sent by another person over the internet, in real time. ⚠ **In scope from Phase 9.** ⛔⛔ **This is the most reachable untrusted parser in the product** — not because it is the most complex, but because a room relays: once three people are connected, a peer can put bytes in front of *your* parser without you ever having agreed to hear from them, because the host forwards on their behalf. ▶ So an envelope is parsed **in `wavelyne-room`**, the same process a room code is, and for the same reason. Its length is refused before it is split, the body before it is copied, and every peer id must be exactly sixteen lowercase hex characters. ⛔ A `hello` cannot be a `bye`, an `offer` cannot be sprayed at the whole room, and an envelope addressed to somebody this machine does not hold is **dropped rather than forwarded** — a relay that guessed would be an amplifier. ⛔ **A relayed `offer` or `answer` in the name of a peer this machine already holds is refused as forged**, in `wavelyne-room` and again in the page: that peer has a link of its own to speak on, so an offer in its name handed over by somebody else would give its seat to whoever relayed it. ⚠ Found by the security review of 2026-09-24 and fixed the next day. ⛔ **Three malformed messages and the peer is disconnected**, and that counts a refusal at either layer: a bad envelope and a bad *operation* land in the same counter |
| **Project operations from a peer** | ⚠ **In scope from Phase 9.** An operation is what actually changes your song, so a peer's is the one untrusted input that reaches the project model. ⛔ It is bounded at 256 KiB **before** the JSON parser is handed it, bounded again at 1,024 edits, and refused outright if it claims to come from **you** — accepting that would put a stranger's edit on your undo stack, so `Ctrl+Z` would take back a change you never made. ⚠ Applying it cannot corrupt the model: it goes through the same all-or-nothing `Project::apply` your own gestures do, and last-writer-wins decides conflicts by a total order both machines compute without talking. ⛔⛔ **And it is stripped on the way in, exactly as every edit is on the way out:** a file path, the embedded and recorded flags, and a plugin's state blob are removed before it is applied. ⚠ Until 2026-09-25 only a whole snapshot was stripped on arrival, so a single live edit could name a file on your machine for Wavelyne to open. ⛔⛔ **And the edits that reach into ONE device — its own data, its sample slots — open on Wavelyne's own devices only** (from `v0.9.0`): one aimed at a hosted plugin is refused, so a peer cannot write a plugin's state on your machine by that route either. ⚠ Found by the review of 2026-10-31: the door was added for drawn envelopes and checked only that the track was there. A stock device's own data — drawn envelopes, a drum machine's shaped pads — does cross a room, bounded at 64 KiB wherever it arrives: it is numbers and shapes this build wrote and reads back whole, with nowhere to put a path. Every sample slot names a sound already in the project, by id, never a file, and a device keeps at most 128 of them. ⛔⛔ **A device a peer sends back as another kind keeps nothing of what it was** (from `v0.9.0`): the state this machine holds is kept for the same device of the same kind only — the same stock device, the same plugin — so a stock block a peer planted never reaches a plugin, and your plugin's blob never becomes a stock device's data, which a room is sent. ⚠ Found by the review's second round, 2026-10-31: a kind swap carried either across. ⛔⛔ **And so does everything this machine keeps of a running plugin**: a capture at Save, a state parked by an Undo, one remembered for a device a peer re-created, an export's or a preset's live state — each is held with the plugin it was taken from and lands on that plugin only, and a device a peer turns into another plugin has its sandbox released and loaded again, handed nothing of the one before. ⚠ Found by the review's third round, 2026-10-31: those were keyed by the device alone, so your plugin's blob could be handed to another plugin — on your machine, never sent anywhere. ⛔⛔ **The same plugin is the same id, name and vendor** (from `v0.9.0`): a peer who sends your plugin back under its id as another — one this machine finds by its name — has that device start at its defaults here. ⚠ Found by the closeout's security review, 2026-10-31: the id alone was asked, and the plugin found by name was handed your plugin's blob. ⚠ The price: a peer's *Locate…* onto a build that names itself differently starts that plugin at its defaults on every other machine; the machine that located it keeps its state. ⚠ And a peer's edit is mended rather than refused where a room's arrival order would otherwise split it: a slot naming a sample this machine does not hold is emptied, a peer's removal of a sample a pad still plays empties the pad — the repair an opened file gets — and sample slots on a hosted plugin, which no edit of yours can make, are emptied when they arrive inside a whole track or chain (an edit aimed at one plugin's slots is refused outright, as above); so every machine ends with the same song. ⛔ **What a mend adds is held to the rules what arrived was**: one write per device, and the hand-over — a peer who holds nothing cannot, through a mend, empty a pad on a track you handed to somebody else; your machine refuses their whole edit, as it refuses any write of theirs to that track. ⚠ Found by the same round: the mend's own writes were never asked. ⛔⛔ **But a mend is never refused for its size** (from `v0.9.0`): the 1,024-edit bound is asked of what the peer SENT, and what a mend adds — at most one write per drum machine on your machine — depends on what your machine holds. ⚠ Found by the closeout's fifth review round, 2026-10-31: asked again of the mended edit, the bound refused a removal where the drum machines playing it had already arrived and let it land where they had not, so the room held two songs for good. ⛔ **And a mend's own writes decide nothing** (from `v0.9.0`): which of two edits to one place stands is decided by what their senders wrote, so an assignment to a pad, newer than a removal it crossed on the network, lands on every machine. ⚠ Found by the same round: the mend's write took the removal's stamp, and the newer assignment was dropped on some machines only. ⛔ **And a mend costs your machine one walk of the song**: who plays a removed sample is found by one walk of your project rather than one per sample — each drum machine where it stands, and emptied once however many of its samples go — and a removal of samples you never had walks nothing. ⚠ Found by the closeout's security review, 2026-10-31, and its fifth round: a 16 KiB removal over thousands of drum machines held your session for seconds, every time it was sent, and a 13 KB one still cost 650 ms over long chains. ⚠ Nor does a peer's edit copy what it sits in on its way through — a note its part, a knob its track and your plugin's blob — and a whole track's devices are checked against yours by lookup rather than one walk each: found by the same round, 1,024 knob turns cost 6 s beside a 32 MiB plugin, and one message of whole tracks 367 ms over 100,000 devices. ⛔ **A removal that would only be refused is refused before the walk** (from `v0.9.0`): one the project refuses for another reason, or one whose mend would write a track handed to somebody else, costs a check, not a walk; and a removal followed in the same edit by a rewrite of a device it empties — a shape no build of Wavelyne sends — counts against its sender. ⚠ Found by the closeout's sixth and seventh review rounds, 2026-10-31: refused only after the walk, and never counted, it could be sent again and again. ⛔ **And an edit the room would refuse is never sent** (from `v0.9.0`): in a room, your own step of more than 1,024 edits is refused with a sentence — do it in smaller parts — rather than sent to machines that refuse it and count it against you, and Undo and Redo are held to the same limit; a step that changes nothing is simply nothing. |
| **The command line** | ⚠ **In scope from `v0.2.0`.** Double-clicking a `.wavelyne` hands Wavelyne a path, and so does anything else that can launch a process. ⛔ It is accepted the same way a picker's result is — the operating system launching Wavelyne with a path *is* somebody choosing that file — and the path is then recorded, so the rule below about paths from the interface still holds. Anything that is not an existing file with the right extension is ignored rather than guessed at |

Also in scope: the shared File Explorer's path handling, the plugin sandbox
boundary, the auto-updater's signature verification, anything that causes
Wavelyne to make a network request the user did not initiate, and anything
that lets a device reach MixSir's port without the pairing's key, or at all
while nobody is sending to a phone.

⛔ **The plugin sandbox, said exactly.** From Phase 6 every hosted plugin runs in
a `wavelyne-hostproc` process of its own, with a working directory of its own and
no elevation requested. ⛔ **The application binary cannot load a plugin at all**
— the loaders sit behind a Cargo feature that only the sandbox binary turns on,
so the process you run does not link `dlopen` for a `.vst3` or a `.clap` and
could not open one if it were asked to.

⚠ **What that is and is not.** It is a separate address space, so a plugin that
corrupts its heap corrupts its own, and a plugin that crashes greys out one
device while the transport keeps rolling. It is **not** a privilege boundary: the
child inherits your token, exactly as every plugin host on every desktop platform
does — your plugins run as you. Saying so plainly is better than implying a
sandbox that is not there. An escape from a *real* one is what we would have to
build first for the phrase to mean anything more, and this section will say so
when it does.

⚠ **The installer carries three more executables, and you should know their
names.** From Phase 7 `wavelyne-hostproc.exe` is packaged beside the application as
a Tauri sidecar, from Phase 9 `wavelyne-room.exe` is too, and with MixSir
(TASK-437) `wavelyne-mixsir.exe` — so an installed copy contains **four**
Wavelyne binaries rather than one. ⛔ Before Phase 7 it was in no installer at all — which meant no
plugin could load in a released build, and is why the packaging is now asserted
by a test rather than assumed. If your endpoint protection flags a child process
spawning from Wavelyne's install directory, that child is this binary, and it is the
thing the paragraphs above describe.

⚠ **It starts in two situations, not one.** Loading a plugin starts one that
lives as long as the device does. **Scanning starts one per candidate file** — a
short-lived process per `.vst3` and `.clap` on your machine, which for a real
library is dozens of them in quick succession, and is how Wavelyne asks a plugin
what it is without loading it into itself. ⚠ **Since 2026-09-04 those scan
processes run with no console window** (`CREATE_NO_WINDOW`), because a first scan
otherwise flashed one terminal per plugin across the screen. Endpoint protection
sometimes reads *"many short-lived hidden children"* as suspicious; that is what
it is looking at, it happens only while a scan is running, and the count matches
the number of plugin files in your folders. ⚠ It is signed and shipped by us on the same terms as the
application — anything of that name found **outside** Wavelyne's install directory
did not come from us, and is worth reporting.

⚠ **The second sidecar, `wavelyne-room`, and when it runs.** From Phase 9 the
collaboration work — room codes now, media capture and encode later — happens in
a process of its own for the same reason the plugin work does: it is where
untrusted input is parsed and where a network stack will eventually live, and
neither belongs in the process holding your unsaved project. ⛔ **It is started
on demand and never at launch**: no room, no process, and no firewall prompt on a
machine where nobody has ever opened one. ⚠ **It talks to Wavelyne over a pipe, not
a port** — nothing else on your machine can connect to it, because there is
nothing to connect to — and it exits the moment Wavelyne does, because the pipe
closing is its signal to go.

⛔⛔ **The third sidecar, `wavelyne-mixsir` — MixSir, the mix on your phone
(TASK-437).** It is the one Wavelyne process that listens on
your network, and these are the limits it keeps:

- ⛔ **It runs only while you are sending to your phone.** *Send to my phone*
  starts it; *Stop*, pairing again, closing the main window or quitting ends
  it. No pairing, no process, no open port. Windows Firewall asks about it the
  first time it listens; that question is about this process and port **7434**.
- ⚠ **Whoever can reach this computer on port 7434.** It serves plain HTTP on
  every IPv4 address this computer has, and does not look at where a request
  comes from: in practice your Wi-Fi or your cable network, and also a VPN or
  any other network the computer is on, as far as your firewall lets it.
  Nothing is relayed, uploaded or sent beyond the device that asked, and a
  phone that leaves the network can no longer reach it.
- ⚠ **It is not encrypted.** There is no TLS: the key and every byte of audio
  cross the network in the clear, so anyone who can watch its traffic can hear
  the song and copy the key. Send to your phone on a network you trust.
- ⛔ **The QR carries a one-session token**: 32 random bytes from the operating
  system, handed to the sidecar on its `stdin` (never on its command line) and
  carried in the address the QR encodes. Everything but the page and its 19
  built-in files (its stylesheet and pictures) — the list of parts, every file
  and the stream — is refused without it, with one answer that does not say
  whether the token was missing or wrong, compared in constant time. ⚠ Anyone
  who scans or copies the code can hear the song until the pairing ends, so
  treat it like the room code.
- ⛔ **Five requests with a wrong token or none end the pairing**, counted
  together for every device: the sidecar exits, the code is dead, and the panel
  says *Stopped*. A request for a route that does not exist is refused the same
  way and costs nothing. ⚠ So any device on the network can also end a pairing
  with five requests; pairing again makes a new token and kills the old one.
- ⛔ **It only answers fetches.** Every request but `GET` is refused, and the
  phone uploads nothing: what it keeps it keeps by saving a part to itself.
  ⚠ **One route has an effect at the desk** (v0.17.0): `/generate`, the phone's
  *Generate*, offered only while the bundled MIDI Master you host has its
  command door. With the token it asks MIDI Master for a new take — its window
  opens and the take lands in its own history, undone there — and nothing else:
  no file, no setting, nothing of the phone's crosses with it. It needs the
  token like everything but the page, and while the door is shut it is refused
  like a route that does not exist.
- ⛔ **Nothing is persisted.** The token and the audio live in memory for the
  pairing alone — never written to disk, never logged — and the phone's browser
  is told not to cache any of it. ⚠ The address, token included, is shown in the
  panel and goes to the clipboard if you press *Copy the address*, and a phone's
  browser may keep it in its history; it is dead once the pairing ends.
- ⛔ **No path crosses the pipe.** Wavelyne renders the song and hands the
  sidecar samples and part names on its `stdin`; it reads no file, and a
  request names a part by number, never by a name that could reach a disk.
- ⛔ **What the phone is given, and nothing else**: the mix and one part for
  each track that has clips, rendered at the press (16-bit WAV, 192 kbps MP3,
  and the mix as Opus for *Listen at the desk*), the project's name on the mix
  and each track's name on its part. No project file, no MIDI, no path and no
  plugin's state ever reach it. Each part is at most ten minutes, at most 128
  of them, and a name at most 1,024 bytes — held by the app and checked again by
  the sidecar before it reads the samples (`wavelyne-mixsir.rs`).
- ⚠ **One request at a time.** The sidecar reads a request line of at most 8 KiB,
  gives a reader 5 s and a write 30 s, and answers one connection before the
  next; a slow or stuck phone cannot hold it open for ever.

⛔⛔ **Wavelyne Retro Record — the last minutes of your input, kept in memory
(TASK-481–483).** While it is on, it keeps your audio input and your MIDI
keyboard, so a take you played before pressing record can still be saved. It
is the one Wavelyne feature that listens all the time, so these are its
limits:

- ⛔ **Nothing listens until you say so.** Retro Record asks once, before it
  ever keeps anything, and starts only when you press *Capture* — never by
  itself, never at launch.
- ⛔ **Memory only, until you save.** What it holds is in this computer's RAM
  and nowhere else: no sound is written until you press *Save*, and nothing is
  ever sent anywhere — Retro Record has no network code at all. A save as a
  clip on a track writes its audio at once as a WAV into Wavelyne's *Takes*
  folder, as any recorded take is; a save as a WAV file writes it (with a
  broadcast-wave timestamp, and a `.mid` beside it when notes were played) into
  a *Retro Record* folder beside it. The only other file is its settings,
  `retro.json` — your yes, the length, the format, the input, the foot-switch
  and the two switches, never sound. The memory it holds is shown as a figure,
  and the cost of a length is shown before you choose it. Turning *Capture* off
  keeps what is held until you wipe it.
- ⛔ **A save writes new files only, all of them or none.** Each name is
  claimed new (`O_EXCL`) before anything is written, so two saves in the same
  second never share one, a folder or a link already at a name counts as taken,
  and the file is written beside it under a temporary name made new the same way
  and renamed onto its claim: a link planted there is never written through. A
  save that fails half way removes what it wrote — a wave is never left without
  the `.mid` it was saved with — and a save with nothing in it is refused, never
  counted as saved. ⚠ Found by the M7–M10 closeout review (2026-11-08): a name
  was chosen by asking whether it existed, and the temporary was opened whatever
  it was.
- ⛔ **The panic wipe** (*Wipe everything*) zeroes the buffer of every sample
  held, and with it the hand-over rings between the audio thread and that
  buffer (the last seconds of input and the last MIDI messages) and the
  worker's own scratch; it lets the MIDI go and gives the memory back, at once.
  Taking back your yes, or changing the length, the format or the input, does
  the same, and the panel says so before you change one. Quitting Wavelyne
  gives it all back to the operating system; nothing of it outlives the
  process. ⚠ Until the M7–M10 closeout review (2026-11-08) the rings were let
  go by their cursors alone, so up to 2.7 seconds of a stereo input and the last
  4,096 MIDI messages stayed in memory after a wipe.
- ⛔ **An indicator that cannot be hidden.** While it captures or holds, a light
  with a word, the time held and the memory it takes is drawn above everything
  in every Wavelyne window — no setting turns it off.
- ⛔ **A bounce never feeds it.** It is fed by the live audio callback alone;
  an export renders offline and cannot reach it
  (`retro_record_is_never_printed.rs`, `a_bounce_never_feeds_retro_record.rs`).
- ⚠ **The global hotkey and the tray icon are off by default.** Turned on in
  *Settings ▸ Recording*, the hotkey registers one key combination with your
  operating system so a save can be pressed from any program; nothing else is
  hooked, and no key you type is read. With the switch off, no key is
  registered with the system: the plugin that registers it is not even loaded
  until the switch is first turned on, and once loaded it stays until Wavelyne
  restarts, holding no key. The tray icon only saves or brings the window back.
- ⚠ **The MIDI foot-switch is off until you choose one.** Once chosen (the
  sustain pedal, or a controller it learned), it saves whenever Wavelyne has
  your keyboard's port open — with Wavelyne in the background too — and two
  presses within 300 ms are one save.

⚠ **The webview is a boundary too, and it is treated as one.** Wavelyne's interface
runs in a WebView with a strict CSP and no remote content, but a command it can
call is a command that must not be persuaded to do something the person at the
keyboard did not ask for. ⛔ **So a file path that arrives from the interface is
only ever accepted if Wavelyne already has a record of it** — the open project, a
row in the recent list, or the one just chosen in a native dialog. Anything else
has to come through the file picker, because a page can pass any string and
cannot pick a file for somebody.

⚠ **Browsing your samples is a fourth kind of record, and it is the narrowest
one.** From Phase 7 the File Explorer can walk a folder of samples, which means
commands that accept a path *from the page* — that is what browsing is. ⛔ The
record is a folder **you picked in a native dialog**, and nothing outside one is
reachable: paths are canonicalised before they are compared, so `../` out of the
tree, a symbolic link pointing out of it, and a sibling folder that merely
shares a name prefix are all refused. Until you choose a folder, every path is
refused. ⚠ A source-level gate holds it — a command that takes a path and
reaches the disk must consult that record, and it is enforced by the call being
there rather than by a list saying it should be.

⛔⛔ **A path is read only if it names a file on this machine, and that is
checked before anything touches the disk.** A project file, a peer and the page
can all carry a path. Every reader of one checks first that it is an absolute
path on a local drive, **before** any `canonicalize`, `metadata`, `exists` or
open: the waveform cache, playback, the editors, clip conversion, the preview's
roots, the code that sends and receives takes in a room, and Wavelyne Grain
Layers asking whether a layer's file is still there (⚠ from the M7–M10 closeout
review, 2026-11-08: a project with a layer at `\\server\share\x.wav` made that
request as its face opened). ▶ On Windows each
of those calls, given `\\server\share\x.wav`, is a network request that the
operating system authenticates on its own — handing the server your login's
NetNTLMv2 exchange — so a check made afterwards is made too late. UNC paths,
the device namespace (`\\.\`, `\\?\`) and verbatim UNC paths are refused, and
so is a relative path. ⚠ **Found by the security review of 2026-09-24:** a
project file or a peer's edit could make hosting a room, or reading a take, do
exactly that. The one exception is a folder you picked yourself in the native
dialog: a sample library on a network share that you chose still browses, and
nothing outside it is even resolved.

⚠ **What that does not cover, said plainly:** on macOS and Linux the rule is
*absolute*, so a network filesystem mounted into the tree (an automounted
`/net/<host>/` path, for instance) looks like any other folder. And a local
symbolic link or junction that points at a share is followed like any other
link.

⚠ **A save writes beside your project, never through something already there.**
The temporary file carries a random name and is created with `O_EXCL`, so a
symbolic link planted where it would go is refused rather than followed — which
matters when projects live on a shared drive, a synced folder, or any directory
somebody else can write to. ⚠ **Wavelyne Storm's *Render the three layers***
(from `v0.16.0`) writes its three WAVs into the folder Settings ▸ Export names
(or one you pick), named for the track and the layer by the companion export's
rule, the same way: each through a temporary made new beside it and renamed into
place, so a link planted at one of those names is replaced, never followed, and
a failed write leaves nothing behind. ⚠ Found by the M7–M10 closeout review
(2026-11-08): the layers were written by opening the name, so a link there had
a layer written into the file it named. ⚠ A file of yours that already has one
of those names is replaced.

⚠ **The instrument browser's PACK export takes no path** (from `v0.9.0`,
TASK-382). Its one-shots go into a folder you pick in the native dialog, and
**never over a file that is already there**: each file is created new
(`O_EXCL`), which the operating system refuses when anything — a file, a
folder, or a link planted where one would go — already has the name, so the
check and the write are one step and nothing can take the name in between. A
name held by a folder or a link is taken like any other, never followed. A taken name
becomes `name (2)`, `name (3)` and so on up to `name (1000)`; past that the
export stops and says so. ⚠ Found by the M3 closeout review (2026-10-31): the
thousandth taken name used to be written over, and so could a name taken
between the check and the write. ⚠ Not renamed into place, because the rename
every platform has writes over whatever holds the name: a crash mid-export can
leave that one new file short, never one of yours changed. The file names are
the library's own preset names, put through the same rule the companion
export's names are, so none can leave the folder. ⚠ Your stars and saved
sounds are a document in Wavelyne's own data folder, read back as untrusted
like any other: bounded at 1 MiB **before it is read**, every star resolved
against the library, and every saved sound read by the recipe reader in the
table above — so a sound carries numbers and a name, and has nowhere to put a
path. ⛔ A copy this build cannot read — damaged, not text, too large, or from
a newer Wavelyne — is **never written over**: the browser says so and leaves
it as it is (until the same review, the next star replaced it with an empty
one).

## What is not a vulnerability

- **A room code reveals the host's public IP address.** This is inherent — the
  code *is* the connection offer, and that is what makes the feature serverless.
  It is why the UI labels a code as a secret at every copy point.
- **Roughly one peer pair in ten cannot connect.** No TURN relay is shipped. This
  is a documented limitation, not a defect.
- **Binaries may be unsigned**, so Windows SmartScreen and macOS Gatekeeper will
  warn. ⚠ Open question — a certificate costs money and Wavelyne has a $0 running
  cost by design. Every rung's release notes carry the exact click-through
  steps, and the decision is recorded rather than deferred silently.
- **A third-party plugin misbehaving inside its sandbox.** Report it to us anyway
  if it escapes the sandbox — that part *is* in scope.

## Our commitments

- **No telemetry, no analytics, no automatic crash reporting.** A crash report is
  written locally, shown to you in full, and leaves your machine only if you
  choose to send it. ⚠ Implemented since the shell, not merely promised: reports
  live in your own application-data folder, the newest twenty are kept, and
  **every absolute path and every IP address is removed before the file is
  written** — so a report never carries your user name, a project name or a
  peer's address. *Email it* copies the report and hands a pre-filled e-mail to
  **your own mail program**, addressed to freallyproducts@gmail.com and to nobody
  else — the application refuses any other recipient, and Wavelyne itself sends
  nothing. `docs/runbooks/crash.md` says exactly what a report contains.
- **No part of Wavelyne can reach an HTTP client except the collaboration crate**,
  and a build gate enforces it by walking the dependency graph rather than by
  searching for names. ⚠ Said precisely, because it is checkable: the Tauri
  application framework links an HTTP library into every application built with
  it, for its own internal asset handling. Nothing in Wavelyne can reach it and it
  is not used to contact anything — and `scripts/check-denylist.mjs` cuts
  exactly that one edge and then fails if **any other** client is reachable, so
  the exemption cannot quietly widen.
- **No AI or ML runtime, model file or inference crate is in the dependency
  graph**, and a build gate enforces that too.
- ⛔⛔ **A peer cannot speak as somebody else** — new in Phase 9.5.

  ▶ Until this phase, an operation's author was **a field the sender chose**.
  The old check refused only an operation claiming to be *you*; it did **not**
  stop a peer stamping a **third party's** identity on one. ⚠ That would have
  made a handed-over track, a battle turn and a credit line forgeable in one
  line each.

  ⛔ **A room has no accounts, and nothing could ever sign a message** — there is
  no server and no registration. So the identity Wavelyne uses is the one thing it
  can actually know: **the connection the bytes physically arrived on**. The
  first message down a connection introduces who is speaking, and after that
  **neither half of that pair may change** — a connection cannot rename itself,
  and a fresh connection cannot claim somebody Wavelyne is already hearing from.

  ▶ **Each peer also introduces its author directly, over its own connection,
  when a link opens** — which is what lets a battle seat somebody before they
  have made an edit. That introduction gets exactly the trust of a first
  operation and no more: it binds the connection once, never renames it, and
  cannot claim an identity another connection already holds. ⚠ Its message kind
  is never relayed, so the room process refuses one that arrives from anybody
  but the peer it names.

  ⚠ **Corrected 2026-09-25: *"a fresh connection cannot claim somebody
  Wavelyne is already hearing from"* was not fully true until then.** A relayed connection offer in the name of a
  member this machine already held was answered, and the new connection
  replaced the member's real one — so whoever relayed it *became* that member,
  split-sheet credits, handed-over tracks and battle bars included. Such an
  offer is now refused as forged, in the page and in `wavelyne-room`, and the
  page will not replace a link it already holds.

  ⛔ **An operation's id is its author's, and nobody else's** (2026-09-25). A
  peer who reuses the id of an operation somebody else already made is refused
  and takes a strike. ⚠ Until then an id was believed whoever sent it, so a peer
  could reuse the id of *your* last edit, and your next `Ctrl+Z` would take back
  *their* change while yours became impossible to undo.

  ▶ **Rejoining is not an attack.** A producer whose old connection has not been
  released yet, and who reconnects on a new one, is held rather than struck, and
  is bound to their identity the moment the old connection goes.

  ⚠ **What that does not cover, said plainly rather than discovered later:** an
  identity Wavelyne has **never seen** is believed the first time it speaks. With no
  accounts there is nothing better available, and pretending otherwise would be
  worse than the limit.

- ⛔⛔ **Handing a track over is enforced where edits are checked, not in the
  interface** — new in Phase 9.5.

  ▶ While somebody holds a track they are the only writer for it — **including
  you**, whose own edits to that track are refused until you take it back. ⚠ And
  the hold is **confining** as well as exclusive: they may write that track and
  nothing else. Handing over a bassline is not handing over the session.

  ⛔ **A hold binds only the machine that gave it.** Somebody else granting *your*
  track away changes nothing on your computer — nothing decodes a grant off the
  wire at all — which is what stops a stranger locking you out of your own
  project in a room with no accounts.

  ⚠ **Taking it back is a stamp, not a switch.** An edit they made before they
  could have known is still theirs and still lands; one made after does not.
  Refusing everything in flight would punish somebody for the speed of light, and
  three refusals disconnects a peer.

  ⚠ **A hold lasts exactly as long as the connection.** Somebody who disconnects
  holds nothing — otherwise leaving the room would lock you out of your own track
  for the rest of the session.

- ⚠ **A battle claims a stretch of the timeline, and a clock never decides
  anything** — new in Phase 9.5.

  ▶ Each turn owns its own bars, fixed when the battle starts, so *whose turn it
  is* and *inside their range* are the same question. ⛔ **The countdown on screen
  gates nothing.** That is deliberate: a check that consulted a wall clock would
  let two computers reach opposite answers about the same edit and let the two
  projects drift apart **silently**, which is the one failure this design exists
  to prevent. ⚠ So stalling the clock buys nothing, and there is no turn to
  claim or refuse to yield.

  ⛔ **Anybody in the room may end a battle, and a battle is never saved into
  the project file** (2026-09-25). Ending one only lifts restrictions, so there
  is nothing to protect by refusing it. ⚠ Until then only the host could end
  it, and it was saved, so a host who simply closed the window left every copy
  of that project fencing every other producer's bars in every later room.

- ⛔⛔ **Your camera and microphone are off until you press something, and
  Wavelyne refuses them by default** — new in Phase 9.5.

  ▶ Wavelyne installs its **own** permission handler on the webview, and that
  handler is gated on a consent this application holds — not on the operating
  system's dialog. It starts at *no*. Pressing **Talk** or **Camera** in the room
  panel is what changes it, and closing the room or turning the control off sets
  it back and **stops the track**, which is what turns the hardware light out.

  ⚠ **Why the handler exists at all, stated plainly.** An embedded webview is not
  a browser: without a handler, `getUserMedia` in the shipped application hung
  with **no dialog and no error** — measured against
  `target/release/freally-wavelyne.exe` on 2026-09-10. A request that never resolves
  is not a refusal, and a product should not be ambiguous about whether it is
  listening to you.

  ⛔ **Nothing about a camera or a microphone is recorded, buffered to disk, or
  sent anywhere but to the peers in your room**, directly, over the same
  peer-to-peer connection everything else uses. There is no server in the path,
  and there is no *"improve the product"* copy.

  ⚠ **A shared screen never carries system audio.** Wavelyne asks for video only.
  Whatever is playing on your desktop — including music you did not write — stays
  on your machine.

  ⚠ **Silencing somebody is local and silent.** It disables the track your
  machine received. Nothing is sent, and they are not told.

  ⛔ **What we cannot promise.** The echo canceller, the noise suppressor and the
  codecs are the webview's, not ours — so Wavelyne can report **what the engine
  granted** (and does, under the microphone button) but cannot prove what it then
  did with the audio. That is a smaller claim than *"echo is cancelled"*, and it
  is the largest true one available.

- ⛔⛔ **A room never sends a sample, and it never sends a path.** — new in
  Phase 9. Wavelyne is a way to write music together; it is **not** a way to move
  sample packs between machines, and that is enforced rather than promised.
  What crosses the wire when you collaborate is the project's *reference* to a
  sound — its name, its content hash, and the pack and file name you would need
  to go and buy it. The audio itself never leaves your disk, and neither does
  the path it sits at, which would otherwise carry your user name and the shape
  of your library. ⚠ **This holds on both routes out**: the project a joiner
  receives, and every edit broadcast live while a room is open. Gated by
  `crates/wavelyne-app/tests/a_room_never_sends_a_sample.rs`, which also runs its
  own assertions against the unshared project and requires them to *fail*, so
  the gate cannot go quietly blind.
- ▶ **If you own the same pack, it just plays.** The other half of the rule:
  Wavelyne matches your collaborator's sound against your own library by content
  hash, so the same pack filed anywhere on your disk resolves to *your* copy
  with no work. If you do not own it, the clip is **named** — you are told the
  pack and the file — and stays silent until you obtain it the way you would
  have anyway. ⚠ A sample with the right name and different bytes is reported
  as different, never substituted.
- ⛔ **A pack match is a badge, never a transfer.** Wavelyne can tell two
  collaborators that they hold byte-identical copies of a pack. It will not send
  files on the strength of that, and the reasoning is written into
  `crates/wavelyne-explorer/src/pack.rs`: byte-identical is what copying *produces*,
  so a match can never say how either person came by the bytes; where it matches
  there is nothing to send; and matching most of a pack does not licence the
  rest.
- ⛔ **Find Similar's index holds what a sound is, never the sound** (from
  `v0.16.0`, TASK-484/485). The explorer's *Find Similar* reads every `.wav`,
  `.wave`, `.mid` and `.midi` under the folders you added to the explorer (and
  the bundled drum packs) — nothing outside them, never a network path, and no
  link or junction followed — on background threads of its own. For each file it
  keeps the path, its modified time and size; BLAKE3 hashes of its bytes and of
  its decoded audio (a loop: of its notes); its length, channels, rate and bit
  depth; a loudness envelope, an average spectrum, a coarse spectrogram (102
  semitone bands every 23 ms, its first 1.5 s, levels only) and hashed pairs and
  triplets of spectral peaks; a loop's rhythm grid, its first tempo and the lowest
  key of each onset, in order. ⚠ **No audio is stored**, so no sound in the index can
  be played back; a loop's lowest keys over its rhythm are an outline of its lowest
  line, so the index deserves the care of the folders it reads. It is one local
  file, `find-similar.index` in Wavelyne's data folder, sent nowhere; deleting
  it costs one re-scan. ⛔ It is read back as untrusted input: versioned, every
  length bounded and checked against the bytes left before anything is
  allocated, and refused whole on any mismatch — and so is a loop whose onsets
  run past the steps its print holds (⚠ found by the M7–M10 closeout review,
  2026-11-08: one such print, damaged or planted, stopped Find Similar for the
  session, and again at every launch). A search's reference and an A/B audition's pair are only ever files under
  folders you picked (`Roots::knows`), and both commands are on the path gate's
  list (`src-tauri/tests/no_command_opens_a_path_from_the_page.rs`). ⚠ The path
  it keeps is each file's full path, so the index is a list of your library's
  file names; a scan you stop keeps what it had read. **Kick and Bass Match**,
  beside it, keeps nothing: it reads the WAV files of the folder the explorer is
  showing, each let in through the same record (the path gate's list, below),
  and its ranking lives only on screen.
- ⛔⛔ **Wavelyne makes exactly one kind of network request, you have to ask for it,
  and it is shown to you** — new in Phase 9, and it is the one commitment on this
  list that collaboration could have quietly broken. Opening a room contacts a
  **STUN server**, which is how a computer behind a router learns its own public
  address; nothing else on this list is contacted, ever. MixSir makes no
  request at all: it only answers the phone's, on your own network, while you
  are sending. ⚠ **Which servers will
  be tried is on the room panel before you press anything**, which ones actually
  *answered* is in Settings ▸ Collaboration afterwards — read off the candidates
  that came back rather than echoed from your settings — the list is yours to
  replace, and **Contact no servers** turns it off entirely. ▶ A room then works
  only between machines on one network, which is a real limitation and the price
  of being able to prove the promise rather than believe it.
- ⛔ **A room code contains your computer's public IP address**, because that is
  what the address a STUN server hands back *is*, and there is no way to have a
  serverless room without it. ⚠ *"Treat this like a password"* is on screen
  beside **every** button that copies one — the host's code and the joiner's
  answer alike, because an answer carries the joiner's address exactly as an
  offer carries the host's.
- ⚠ **If you configure your own TURN relay, its password is stored in your
  preferences file in plain text.** Wavelyne has no keychain, and inventing one for
  a single field would be a security mechanism nobody reviewed. ▶ It is your
  credential for your own server, kept per machine beside every other preference;
  it is never sent anywhere but to that server, never written to a crash report,
  and never shown in a diagnostic line. The field's own description in Settings
  says so, so the choice is made with the fact in view. ⚠ **In a development or
  test build there is no preferences file** and the whole document — credential
  included — is kept in the browser's `localStorage` instead; that path does not
  exist in a release, and it is named here because "the preferences file" would
  otherwise be an incomplete answer to *where is it?*
- **No GPL or LGPL dependency** — `cargo deny` fails the build rather than
  warning.
- **Every length prefix is bounds-checked before it reaches an allocator.** A
  hostile file must error; it must never abort the process. ⚠ From Phase 6 that
  applies to the plugin sandbox's own output too — the thing on the other end of
  a pipe is not always the thing we shipped.
- **A path that came from the interface never becomes a plugin we load.** Every
  plugin Wavelyne opens comes out of the scan — whose folders you chose through the
  operating system's own picker — out of a *Locate…* you performed yourself, or,
  from `v0.8.0`, from the three bundled plugins' fixed places in the system's
  VST3 and CLAP folders.
  ⛔ A source-level gate proves it: a command that takes a `path` and reaches the
  disk or the shell with it fails the build unless it is on a list
  (`src-tauri/tests/no_command_opens_a_path_from_the_page.rs`), and each command
  on that list must be seen checking the path against a record of what you
  chose yourself (a project you opened, or a folder you picked in the system's
  own dialog) before it acts. The list is nine commands long at `v0.8.0`; the
  intake's *Import as parts* from an explorer row is the one M2 added, and the
  drum machine's one-shots panel putting a drum pack's file on a pad
  (`device_sample_load`, TASK-380D) is the one M3 added — read only from the
  folders the browser's preview already keeps. ⚠ *Add samples…* on a sampler's
  face takes no path at all: the files are picked in the system's own dialog.
  Wavelyne Grain Layers' *put the explorer's previewed file on this layer*
  (`grain_layers_take`, TASK-466, from `v0.16.0`) is held to the same record, and
  its *choose a file* takes no path either; so are Kick and Bass Match's kick and
  basses (`kick_bass_match`, `kick_bass_audition`, TASK-444), explorer rows let in
  only through the same record before either is decoded.
- **Wavelyne Grain Layers keeps a layer's audio inside the project when you ask
  it to** (TASK-466, from `v0.16.0`). ⚠ What changes on disk: a layer you mark
  *inside the project* is written, at every save, into the `.wavelyne` file
  itself as one `Audio` chunk — the decoded audio of the file you put on it (two
  lanes of 32-bit floats) and that file's content hash — so the file grows by
  about 8 bytes a frame of every marked layer, and a project you send somebody
  carries those sounds. Nothing is embedded unless you mark it, and unmarking
  takes it out at the next save. ⚠ What is read: opening a project reads such a
  chunk from the project file you opened and from nowhere else — no other path
  on your disk is named by it. ⛔ The chunk is untrusted like the rest of the
  file: it is refused unless it begins with Grain Layers' own mark and version,
  claims a rate of at most 768 kHz, and holds exactly the bytes its frame count
  says — nothing is allocated from that count before it is checked against the
  bytes really there. ⚠ *Find this file again* walks only the folders you gave
  the explorer, within relink's bounds (200,000 entries, twelve deep, 64 files
  hashed), and points the layer at a file only when its bytes hash the same as
  the one that moved.
- **Freally's shared crates come in at one tag, never a branch.** The audio
  engine's instruments and their library, the extractor and the note engine
  (`synth`, `freally-library`, `freally-extract`, `engine`) are Freally MIDI
  Master's, taken as a git dependency on one annotated tag (`shared-v25` from
  `v0.7.0`), and `Cargo.lock` records the commit that tag named. A tag moved
  upstream changes nothing here until the lock is updated, and `cargo tree -d`
  shows no second copy of any of them.
- **The three bundled plugins are pinned by hash and installed per machine**
  (from `v0.8.0`). Freally MIDI Master, Flipcopy and Takelight ship inside
  Wavelyne's installer, each at one tag of its own repository, built by that
  repository's own release build. `bundled-plugins.lock` holds every file's
  SHA-256, and `release:local` refuses to build an installer whose staged files
  do not match it. The installer runs once elevated (one UAC prompt) and puts
  them in `C:\Program Files\Common Files\VST3` and `…\CLAP`, where every DAW
  looks. It records what it put there under `HKLM\SOFTWARE\Freally\Bundled
  Plugins`, never replaces a copy it did not put there or that changed since,
  never downgrades a newer one, and touches nothing a DAW holds open.
  Uninstalling Wavelyne leaves them for the other DAWs. Each plugin's notices
  install beside Wavelyne's, in `licenses\<plugin>\`.
  ⛔ **It never follows a junction or a symbolic link in those folders.** Where
  `Common Files\VST3` or `\CLAP` is writable by ordinary users (some other
  installers leave it so), a link planted there could otherwise steer the
  elevated installer into writing or deleting somewhere else. A plugin with a
  link anywhere in it is left alone, and an upgrade deletes only the files the
  lock names, never a folder's contents by wildcard. ⚠ What remains: a link
  swapped in between the check and the write, which can reach only those fixed
  names. `release:local` checks the staged files' hashes again after the build,
  and deletes the installers if anything changed meanwhile. The MSI records
  what it puts down too (each binary's size and its Windows Installer hash), so
  a later update recognises its own copy, and an MSI repair never writes over a
  copy that is already there.
- **Every downloaded executable in CI is pinned to a release *and* checked
  against a SHA256.** A tag can be moved and a release asset can be replaced in
  place; a checksum cannot.
- ⛔ **A pull request from a fork never runs on the self-hosted build
  machine.** The Windows gates run on the owner's own computer, which also
  holds the updater's signing key, and a fork's `package.json`, `build.rs` or
  scripts would otherwise execute there. From 2026-09-25 that job is skipped for
  any pull request whose branch does not live in this repository; pushes, tags
  and manual runs are the owner's own.
- ⚠ **Every `unsafe` in the workspace is on a list, and a test checks the list
  against the tree.** The list is the comment beside `unsafe_code` in
  `Cargo.toml`, and `the_unsafe_registry_is_complete` fails when a site is
  missing from it. Each site crosses a boundary Rust cannot see across — the
  audio thread, a C ABI or the operating system — and a new one is the owner's
  decision, not an edit. ▶ The newest, approved on 2026-09-24:
  `crates/wavelyne-audio/src/denormal.rs`, which turns on flush-to-zero and
  denormals-are-zero on the threads that render audio. It is one read and one
  write of a floating-point control register (MXCSR on x86, FPCR on ARM), which
  Rust has no safe way to reach.
- ⚠ **One thing that claim does *not* cover, said here rather than left to be
  discovered:** the Windows installer uses Tauri's `downloadBootstrapper` mode,
  so on a machine without the Edge WebView2 runtime it downloads Microsoft's
  bootstrapper over HTTPS from `go.microsoft.com` at install time. That is
  Microsoft's own installer, on Microsoft's own transport, and it is Tauri's
  default — but it is not pinned by us, and "every downloaded executable" would
  be an overstatement if this paragraph were not here. The alternatives are a
  ~150 MB offline installer or an embedded bootstrapper, and neither is worth it
  before `v1.0.0`.

## Supported versions

Until `v1.0.0`, only the tip of `main` is supported. After `v1.0.0`, the latest
release is supported.
