> ⛔⛔ **2026-10-28 — the merge (PART M of the roadmap).** Wavelyne's `v1.0.0` is **shelved** (its `v1.0.0RC` tag kept, never published). The rows of its RC testing (`Live-To-Do-Now.md`) are **carried to Phase MR**, the merged `v1.0.0-rc`. There the release app is tested over every feature from `e2e/app/coverage.json`, in the CDP app leg and in WebKit (the owner, 2026-10-28), and each row is ticked from the spec that proves it (TASK-533). Rows for the merged DAW are written at the beta (TASK-508). Test them then, not now.

## ▶▶▶▶▶ TEST THESE FIRST — `v0.17.0` (Phase M11: the flagship standard and the low-end pair, 2026-11-12)

**Phase M11 closed 2026-11-12.** Committed (`e67a7e84`) and tagged `v0.17.0` on `merge/m11-flagship-pair`, both pushed. The docs site is published, your answer to TASK-600 (h). No downloads.

✅ **Installed 2026-11-12 (13:39–13:42), with you at the keyboard.** The installer `C:\Users\miken\Desktop\Havoc Software\Freally Wavelyne\target\release\bundle\nsis\Freally Wavelyne_0.17.0_x64-setup.exe` (SHA-256 `181EF9FD9B8127586CA09B51385F5FF3DDE9FBCF01DDE558B894B87899C4241F`) went in over the per-machine 0.16.0 with exit code 0. Apps lists one Wavelyne, `0.17.0`, and the desktop icon points at it. Every row below is about that build. ⚠ If the error you saw on your earlier try comes back, screenshot it: this run showed none.

**What it brought:** Wavelyne Sub and Wavelyne Width, the low-end pair, with fifty factory presets each and twelve for the pair. Three gates every later flagship phase uses: the flagship register (private), the clean-room gate and the preset gate. The phone's *Generate*, Wavelyne's side of MIDI Master's door. Each note's own expression now reaches hosted plugins. The device labels in nl, ar, uk and ru were read again, and the getting-started screenshot shows the new layout. The site's ladder now runs from `v0.17.0` (done) to `v0.24.0`, your answer to TASK-600 (b).

⛔ **Your word, when you have time:**
1. **Count the factory presets in their own browsers** (TASK-600 (f), your answer: the best public figure, flagged). The register holds **Bassmaker 50** and **Bandwidth 50**, provisional, and Wavelyne Sub and Wavelyne Width ship 50 each. If either reference ships more, the next phase that touches them adds the difference (the register's `--closeout` holds it).
2. **Wavelyne Sub by ear, on a real bass:**
   - Sub 1 under a gliding 808, with Align on and off (the two must never thin each other out);
   - Sub 2 at Best, Balanced and Light, an octave and two down;
   - each Tone character on a phone speaker;
   - Steady on a bassline that jumps in level;
   - Low Mute with Sub 1 alone.
3. **Tone's Amount, turned slowly and fast.** It moves once a block, with no glide. By the click measure, a jump from 0 to 100 % does not click (`tones_amount_glides_from_nothing_to_full_without_a_click`). A zipper on a slow turn is for your ear: say if you hear one, and it gets a glide.
4. **Wavelyne Width by ear:**
   - 200 % on a mono synth, then the track switched to mono: it must sound exactly as it went in;
   - Strength 1 to 10;
   - Monitor's Side (only what was added) and Mid.
5. **The pair:**
   - *Insert the pair* from the File Explorer;
   - a Width linked to a Sub on another track, from its *Linked Sub* list;
   - the crossover moved on either face, which moves both;
   - a pair preset;
   - the track cloned (its Width now links to the clone's own Sub).
6. **The two faces, by eye** (photographed in both themes on the release build by `probe-m11`). Each face leaves a lot of empty height between its rows (the analyser, the readings, the presets). Keep, or tighten?
7. **Per-note expression in a plugin that reads it:** a CLAP that takes note expressions (Surge XT does) and a VST 3 with note expression. Try the piano roll's per-note Mod X and Mod Y, a note's own bend, and a step's fine pitch and pan. A plugin that reads neither should sound exactly as before.

✅ **The release window, driven over CDP** (`scripts/probe-m11.mjs`, all PASS):
- both faces open on the Editor's rack, every control named in words;
- a preset and one Undo;
- the link and the shared crossover across two tracks;
- a pair preset;
- *Insert the pair* from the File Explorer;
- the phone's door shut;
- no error and no crash.

It found two bugs before you could: *Insert the pair* was on rows that never show, and it asked for a place ahead of the track's instrument. Both are fixed, each with a test that failed first.

⛔ **Waiting on MIDI Master's session, and on your word to it: the phone's *Generate*.** Wavelyne's side is built and tested against a stand-in. The key shows on the phone once a MIDI Master build with the door (*Generate* in *Freally Door v1*) is in `bundled-plugins.lock`. MIDI Master's roadmap has it as option 1 (the press acts while its window is open, and Wavelyne opens the window for it); it waits for you to say go. Then: pair a phone, press *Generate*, and the take lands in MIDI Master, undone in its own history.

⚠ **Known, for later:** device automation lanes are not played to stock devices yet. When they are, an automated crossover on a linked Sub must carry to its Width the way a knob does (`pair::follow`), or the two run apart while it plays.

⛔ **Still open from `v0.16.0`:** your judgment of the layout pass (TASK-437L) and the release window's probe; the busiest studio's budget (TASK-424, in the `v0.12.0` block).

## ▶▶▶▶ Then — `v0.16.0` (Phases M7 to M10: MixSir, the layout pass and three device waves, 2026-11-10)

**Phases M7, M8, M9 and M10 closed together 2026-11-10** (one closeout, your call: *"do all of these waves together"*). Committed (`c8db7456`) and tagged `v0.16.0` on `merge/m7-mixsir`, both pushed. There is no `v0.13.0`, `v0.14.0` or `v0.15.0` tag, as `v0.11.0` had none. The docs site is published, on your word (2026-11-10). No downloads.

✅ **Installed 2026-11-10, 22:56, on your word:** 0.16.0 per-machine over 0.12.0. Apps lists one Wavelyne, and the desktop shortcut points at it. The installer is `C:\Users\miken\Desktop\Havoc Software\Freally Wavelyne\target\release\bundle\nsis\Freally Wavelyne_0.16.0_x64-setup.exe`, SHA-256 `A0EFABCBA86D61CF2E3CA211882CAB340D469C0C5F2BFCAD6DECA52E01A9D87F`. Every row below is about that build.

Before it, you looked the build over. Three things were fixed and rebuilt, each with a test that failed first:
- **Lessons › History's clocks strip:** its figures no longer run over each other when the panel is narrow.
- **The zoom bar:** the wheel over it zooms.
- **The zoom bar's left end:** the wheel holds it in place, so from bar 1 it stays on bar 1.

You called the Settings modal and the Final check window good.

⚠ **Windows Defender, 2026-11-10:** that morning's definitions (1.463.229.0) quarantined the CI's scratch installer as `Program:Win32/Contebrew.A!ml`, a machine-learning false positive. You excluded the repo and `%TEMP%\wavelyne-*`. If Defender ever flags the real installer, it is the same false positive: send it to microsoft.com/wdsi/filesubmission as wrongly detected.

⛔ **When you have time — your judgment of the layout pass, on the installed build (TASK-437L).** You put it off on 2026-11-09 (*"i will do them some other time"*), so it no longer holds anything up.

Look at every panel in direction C (Hardware Modern). Each panel has one rendered key; the rest are small icons whose tooltips give the name and the shortcut. While you look, four things only the window can show:
1. The piano roll's toolbar has eight more icons (TASK-437R). In your 1360 px editor window it may wrap to a second row: keep, or trim?
2. In the explorer, walking a list with ↑/↓ now shows each row's tooltip as focus moves (paths and what-it-is lines became kit tooltips): keep, or show them only under the pointer?
3. The arrangement's tool keys are FL Studio's letters (P B D T S C, Y to audition, V to select), and they answer only while the arrangement has focus. V and C no longer act from elsewhere.
4. Settings' thirteen sections run down the side as the kit's rail.

Say what to change; it is changed and judged again. After that, TASK-437M (the pass offered to the fleet) waits for your OK. The release window's own drive over CDP (`probe-m7`) waits for the same time, because it takes over the screen.

⛔ **Still open from `v0.12.0`: the busiest studio's budget (TASK-424).** The choices are in the `v0.12.0` block below; nothing in this release changed them.

What only you can judge:

☐ **MixSir with a real phone (TASK-437) — never yet done by a person.** In the Room panel, *Send to my phone* on a song with three or more tracks (one through a plugin of yours). Then, in order: ① the QR appears only after *Ready on your network*; ② scan it with your phone on the same Wi-Fi — the page opens with every part listed and says *Ready — this works with the network off* once all are loaded; ③ save the mix and two parts to the phone as WAV, then **turn the phone's Wi-Fi off**: the page keeps playing and mixing, and the saved files play from the phone's own files; ④ press Play: the mix plays. Touch a part (gain, pan, mute or solo) and the parts play instead, as you balance them; mute the mix strip to hear the parts at unity, solo it to hear the mix alone — the two never play together (the review found Play starting both, the song twice over itself 6 dB hot, and fixed it: R7-8). ⚠ Is that the rule you want, or should the mix strip be a master fader over the parts? Then save one part as WAV after moving its gain and pan: the file has them (it is that part alone, not your balance of all of them); its MP3 is the computer's own, at unity, and needs the Wi-Fi; ⑤ *Listen at the desk* plays the mix as Opus (⚠ an older iPhone's Safari may not play Opus — the WAV saves are unaffected; say which phone); ⑥ type the address with a wrong `t=` five times — the pairing ends and the panel says *Stopped* within 3 s; ⑦ *Stop* — the page stops answering; ⑧ pair again and **quit Wavelyne** — no `wavelyne-mixsir` process left in Task Manager and the phone can no longer load anything. ⚠ Windows may ask once to let `wavelyne-mixsir` through the firewall (private networks only is right): say whether it did. ⚠ On a VPN the address may be one the phone cannot reach: say if so.

☐ **Wavelyne Retro Record with a real input (TASK-481–483).** Open it (*Transport ▸ Wavelyne Retro Record…*), *Allow and start*, choose your interface's input or pair in *Input*, and *Capture*. Without pressing record, play a riff on a guitar or a mic and a few bars on your MIDI keyboard with the song playing from bar 3. Then: ① *Save* (*Clip on a track*): the audio lands on the armed audio track and the notes on the armed MIDI track, at bar 3, in time with what you played; ② *Save as* ▸ *WAV file*: a WAV named *Wavelyne Retro Record* with today's date and time in `%APPDATA%\Freally Wavelyne\Retro Record\`, a `.mid` beside it; ③ drag a stretch on the waveform and *Save the choice*: only that stretch; ④ *Measure the room* in silence, then a take with pauses and *Skip silence* on: the gaps shortened, no click at a join; ⑤ the *Memory* figure against Task Manager's for Wavelyne, at 5 minutes and at 30; ⑥ *Keep* changed while something is held: it starts again, empty. Does what you hear back sound exactly like what you played?

☐ **Wavelyne Retro Record's global hotkey — the real press, from another program (TASK-483).** No test can press a system-wide key, so this one is yours. In *Settings ▸ Recording* turn on *Retro Record's global hotkey* (it is off until you do); open Retro Record (*Transport ▸ Wavelyne Retro Record…*), allow it, press *Capture*, and play something into your interface. Then: ① click into another program (a browser, Notepad) so Wavelyne is in the background; ② press `Ctrl`+`Shift`+`R` — Wavelyne's indicator says *Saved Wavelyne Retro Record … (m:ss)* and a new clip is on a track at the playhead (or where the song was, if it was playing); ③ minimise Wavelyne and press it again: a second clip, nothing typed into the other program; ④ turn the switch off and press it in the other program — nothing happens in Wavelyne and the other program gets its own `Ctrl`+`Shift`+`R` back (a browser's hard reload); ⑤ while it is on, Settings shows no *Another program already uses that key* — if it does, say which program holds it. ⚠ macOS may ask for Accessibility or Input Monitoring the first time; say whether it did.

☐ **Retro Record's tray icon and a real foot-switch (TASK-483).** Turn on *Retro Record in the tray*: an Wavelyne icon appears in the system tray, its menu saying *Save Retro Record* and *Show Wavelyne*, in your language. *Save Retro Record* from the menu saves (the indicator says so); *Show Wavelyne* brings the window back from minimised; the switch off removes the icon at once. Then plug in a sustain pedal or a foot-switch, choose it in Retro Record's *Foot-switch* (or *Learn* and press it): one press saves once — never twice for a bouncy pedal, never again while you hold it down — and the instrument still hears the pedal.

☐ **Retro Record's indicator and the wipe, by eye (TASK-482).** With capture on, open Settings, the session card and a detached Mixer window over the main one: the red-edged *Capturing* pill with the time held and the memory stays on top of every one of them. *Wipe everything*: the pill goes, the memory figure is gone, and the *Save* key is disabled with *Nothing is held yet*. In Windows' *Settings ▸ Privacy & security ▸ Microphone*, turn off desktop apps' microphone access and capture: after a second and a half the panel says Windows may be blocking the microphone.

☐ **A question only you can answer — Retro Record's foot-switch starts Off (TASK-483).** Your answer was that inside the window the key and a MIDI foot-switch always work. The foot-switch is there, but it starts **Off**, not on the sustain pedal (CC 64): with CC 64 by default, every sustain-pedal press in a piano part would save a clip. The sustain pedal is one pick in its *Foot-switch* dropdown, and *Learn* takes any other. Keep it Off until chosen, or start it on CC 64?

☐ **The arrangement's and the piano roll's tools, by feel (TASK-437O–437T).** In the arrangement: pick a pattern in the picker and paint it along a lane (**B**), a right-drag to take copies off; erase (**D**), mute (**T**), slip (**S**, and on a clip's edge, which moves only that clip), the blade (**C**, the *Cut* tool), audition (**Y**, held); the arrange menu's choosing and zooming are not undo steps, its edits are; the zoom bar — drag it, drag an end, double-click to fit; `Alt` on an audio clip's edge to stretch it; the arrange menu's chop at transients on a drum loop, merge, group, clone a track, insert and delete the loop's time; a marker set to *loop back here*. In the piano roll: *Paint*, *Mute* and *Slice*; a chord *Stamp*; a note's `[` `]` edges; double-click a note for its properties; `Alt`+drag in the roll's ruler and *Insert space*, *Delete*, *Trim*; slide and glide-in notes on an 808 or a synth; the release lane on the One-Shot Sampler. Do they do what your hands expect from FL Studio, at the speed you work? Say which feel off, and how.

☐ **Several arrangements and the clip launcher, with a room open (TASK-437S).** On two machines in one room: switch arrangements on one — the other follows, never a half-switched timeline; on an arrangement of more than about 500 clips the switch is refused in the room with a sentence saying why (alone, it switches). Then the launcher: launch clips and a scene with *Record the performance* on, stop — the take lands on the arrangement where it played, one Undo takes it out; a scene set to *Next after 2 bars* moves on by itself.

☐ **The stage plays several parts at once (TASK-437J).** Open the Stage on a project with a melody, chords, a bassline and a counter-line (MIDI Master's drag names them): *Follow* shows *All*; on a piano the bass and chords play in the left hand, the melody and counter in the right, and the hands never cross where they could avoid it (TASK-437K). Untick parts one by one: the stage plays what is ticked. Pick a guitar: it plays its one *Plays* part (your answer).

☐ **The new devices, by ear (TASK-441–470).** ① **Wavelyne Kick Carve** on a bass, *Sidechain from* the kick: *Spectrum* and *Bell*, Depth from 0 (the bass untouched) to 24 dB — does the kick come through with the bass's top left alone? ② **Wavelyne Bass Unison** on a saw and an 808: wide above the Crossover, and the sub still whole in mono (Mono on the master). ③ **Kick and Bass Match** on your own kick and bass folder: do its top three sound right with the kick, and does *Hear* with the retune help? ④ **Wavelyne Chord Trigger**: the pads, the number row, and switch scanning with one switch and with two (a key, or a MIDI note). ⑤ **Wavelyne Glide** on an 808 line: each rule, a curve, a lane drawn on its face. ⑥ **Wavelyne Siren**: twenty of its sixty-two presets, the rotor's spin-down. ⑦ **Wavelyne Dispersion Delay** on a snare: the zap, and the tape echo after it. ⑧ **Wavelyne Grain Layers** with your own samples: a layer *inside the project*, the project reopened from another folder; *Find this file again* after moving one. ⑨ **Wavelyne Storm**: the map, the bolts you draw, the wheels, and *Render the three layers* (three WAVs that sum to the track). Say which sounds wrong, and how.

☐ **Find Similar on your own library (TASK-484–486).** Open *Find Similar* in the explorer over your sample folders: the first read runs in the background — how long for your library, and does Wavelyne stay smooth while it reads? Pick a kick and *Find similar*: are the top look-alikes really alike, and are the reasons right? *Hear* A, B and A+B. Add a file, *Read the folders again*: only it is read. Then a MIDI loop: its look-alikes in your MIDI folders.

☐ **The forty feels, by ear (TASK-445: drafted for you, your answer of 2026-11-04).** Put Wavelyne Groove first on a drum track with a plain drum clip (or Wavelyne Groove Kit with *Pattern* on). Flip Feel A between *Grid Tight* and each of the other thirty-nine and listen: is each one audibly different from the grid, and musically what its name says (*Laid-Back Backbeat*'s snare behind the beat, *Pushed Backbeat*'s ahead, the swings swung, *Machine Wobble* a drum machine's jitter)? Say which to keep, which to change and how — each is a `.feel.toml` in `crates/wavelyne-dsp/src/devices/groove/feels/`, every number written by hand, `reviewed = false` until you pass it. Then try a Blend between two and the Depth past 100 %.

☐ **Two questions only you can answer — the devices' CPU (TASK-465, TASK-470).** ① **Wavelyne Grain Layers' grain cap is 16–64 (default 48)**, not the plan's 128–2,048 (default 512): at 128 grains its High tier went over the CPU line on a busy run. ② **Why it is that low:** this build targets baseline x86-64, so a fused multiply-add (`mul_add`) is a slow software call; Grain Layers and the Dispersion Delay each ran several times faster once written as plain multiply-adds. Building for CPUs with FMA (every Intel since 2013, every AMD since 2012) would let the cap rise again — but a PC without FMA could then not run Wavelyne at all, unless the hot loops pick their path at run time. Keep the baseline and the cap of 64; build for FMA; or have the heavy devices choose at run time (more work, nobody locked out)? Also: Wavelyne Siren's oscillators run at 4× by default (at 1× their aliasing is −39 dB, at 4× under −89 dB).

☐ **MixSir on a Mac (macOS 15).** Can the phone reach MixSir's sidecar without a *Local Network* prompt? If macOS asks something, say what.

☐ **Questions the review raised (488.2) — only you can answer.** Each item is today's behaviour, then the choice. Nothing changes until you say.

**The piano roll:**
- **The roll's ground colour.** `--roll-ground` is read but never painted. Paint it (a change of look), or drop it?
- **Insert space and Delete space** move only the notes, as the plan said. A pattern's CC curves stay put, so they no longer line up with their notes. Move the CC points with them?
- **Mute, then unmute** brings a note back at 100 % chance, even if it had 40 %. Keep its old chance instead?
- **Two changes from the roll's fixes, to confirm:**
  - a note that sat off the grid now lands its start on the grid when dragged, as arrangement clips do;
  - the bar snap's Quantize now follows each bar's own metre, where before it was always a 4/4 bar.

**The stage:**
- With *All* ticked and nothing ticked selected, the stage follows the first ticked track. If that is a drum track, it shows the kit alone and the melodic band doesn't play. Follow the first melodic track instead?
- More than 1,024 MIDI tracks under *All* is still refused. Lifting it needs a protocol change.

**MixSir:**
- **Saving the phone's mix.** The phone can't save the mix you balanced on it: the mix strip's WAV is always the desk's mix. Should a key save your balance?
- **Choosing the sidecars.** `WAVELYNE_MIXSIR`, `WAVELYNE_ROOM` and `WAVELYNE_HOSTPROC` choose the sidecar programs in release builds too. That isn't a security hole, since it needs control of your environment. Make all three test-only?

**Wavelyne Storm:**
- *Render the layers* writes `<track> - Rain.wav`, `- Thunder.wav` and `- Wind.wav` into the export folder, replacing any file of that name, including an unrelated one of yours. Keep replacing, name new ones `name (2)` like the pack export, or use a subfolder like the companion export?

**Retro Record and the engine:**
- **A release velocity of 0** means "nobody said" (neutral), while 1 is the slowest release, so the release lane jumps at its bottom. Mapping 0 to 1 would make every take recorded before the review play the slowest release. Migrate those takes, or keep 0 as neutral?
- **Skip silence with Save as clip.** The clip lands on the window's first tick, so the first sound lands early by the silence cut, and the MIDI with it. Where should a shortened take land?

**The arrangement:**
- **Insert or delete the loop's time** moves clips and markers, but not automation points or comp regions. After an insert, a comped vocal plays the wrong takes and the automation is off by the inserted length. Should they move too?
- **Clip groups** are one list for the whole project, so Ctrl+Z in one arrangement can undo a group made in another. Make groups per arrangement? That is a model change.
- **A rack row whose clip is in another arrangement** still draws and plays it, and its *Edit* key says to switch to that arrangement. Should *Edit* open that clip in the roll from here instead?

**Carried to M11 (not a question):** a pass over the device labels' translations. Four of these were fixed in 488.3.
- **nl:** the low/high labels read *laag Attack*.
- **ar:** two labels have agreement errors.
- **uk:** «Налаштування» means Settings, not Tune.
- **ru:** two different labels are both «Настройка».

## ▶▶▶▶ Then — `v0.12.0` (Phases M5 and M6, lessons and the studio's own, 2026-11-04)

**Phases M5 and M6 closed together 2026-11-04** (one closeout, your call): committed (`fc71ba35`) and tagged `v0.12.0` on `merge/m5-lessons` (no `v0.11.0` tag, your answer); the docs site published, no downloads. ✅ **Installed 2026-11-04, 15:29, on your word**: 0.12.0 per-machine over 0.10.0, one Wavelyne in Apps, the desktop shortcut on the Program Files exe. ⚠ The plugins already in `Common Files` were kept (the installer can't tell your own builds from older ones): Takelight's is the bundled build, MIDI Master's (13 Oct) and Flipcopy's (24 Oct) are your own — delete one and run the installer again to get the bundled build. (The installer: `C:\Users\miken\Desktop\Havoc Software\Freally Wavelyne\target\release\bundle\nsis\Freally Wavelyne_0.12.0_x64-setup.exe` (SHA-256 `2D4F847A8BE353F1A817EDA4C48DF08344DCB12356A807E1F27D7C0AD681E784`; interactive; it installs over 0.10.0, per-machine, the desktop shortcut on it). Every row below is about that build.

⛔ **First, a decision only you can make — the busiest studio's budget (TASK-424, left open).** PRD § 7 asks the busiest studio project (every effect on every strip, both returns, the master chain) to keep the audio thread at 25 % of each 128-frame block. Measured on the E-cores it is at about 101–112 % (the closeout's run: quietest round 101.2 %). What is left is a chain of effects that must run one after another, and every way to shorten it changes the sound, which your TASK-410 answer (*sound first, then CPU*) leaves to you. Pick one or more:
- **(1) the studio's reverb inside Hall Reverb** — 6.5× cheaper, flatter and wider; Hall Reverb is denser sooner;
- **(2) the saturators at 4× oversampling by default** instead of 8× — about half their cost, a little more aliasing at the top;
- **(3) a slimmer strip Room and Pitch Mod** (MIDI Master's shared code — asked of its session);
- **(4) a lighter test project** (no master saturator, no knobs on the returns) — the line stays, the project measured gets lighter;
- or keep the sound and **move the line** for this project.
Until you choose, the line's own test is run by hand and CI holds the rest (no allocation, the cards within the frame). ✅ The masters' 4× line holds: 4.77× real time a master in the closeout's `ci:local` (the master chain now played, three destinations made side by side).

What only you can judge:

☐ **Lessons (View ▸ Lessons, `Ctrl+8`).** Open the panel: the fifteen courses, *Continue*, the clocks and the map. Start a Day in a played course (piano, then guitar) and play it on your MIDI keyboard: Wait waits for the right note, In time judges your timing, the feedback names the bar, the beat and the fix. While a lesson is open the band says your project is set aside, safe: press *Back to my project* and check that it is exactly as you left it, undo history and unsaved changes included. In a shared room, a lesson is refused.

☐ **Listening through your own input (a real microphone and interface).** In a lesson's bar: *Listen*, pick your interface's input, play an acoustic or electric guitar into it and sing into a mic — the tuner, the chord readout and a sung exercise should hear you. **Calibrate** with a real cable loopback (output into input) and compare the latency it measures with your interface's own round-trip figure. **Monitor** (off by default, remembered per course): guitar and bass come through the stock amp. The listening light is on only while it listens; nothing is recorded (check `%APPDATA%\Freally Wavelyne\lessons\` holds no audio, only `listen.json`).

☐ **Read Aloud and Show me.** In a Day, *Read Aloud* speaks the step in Windows' own voice (try two voices and a speed); *Show me* plays the step on the stage at 0.5, 0.75 and 1×, grading nothing.

☐ **The making courses.** A making step opens Wavelyne's own tools in the lesson's project: the arrangement with the step's start and its sections as markers, the Lyric Lane and its flow grid, the mixer; *Check* a mixing step (it renders the mix, about 5 s). *Rap it* in Rap & Flow: are the early and late marks believable?

☐ **History, the portfolio and Handscore's stores.** If Freally Handscore was ever used on this PC, its lesson progress and portfolio came over on first run (said once). History lists the days; a named version brought back is one Undo; every notebook page is listed.

☐ **The Classics.** Search one with an accent typed plainly; open it as lesson material and as a project. Drag one of its tracks out of the app: it is refused, saying so; the chords track drags out. (MIDI and audio export, copy/paste, bounce and convert are not locked: is that enough, or should export be locked too, as Handscore did?)

☐ **Windows reopen as you left them (your answer).** Open the Mixer and the Room, quit, launch: both come back where they were. Close one with ✕, quit, launch: it stays closed. Close the main window: no Wavelyne process is left in Task Manager. ⚠ Known, for M7 (TASK-430A): once in two probe runs on this build, the Mixer came back at the right place but 100 px taller. If you see a window come back at another size, say which and after what.

☐ **A lyric line keeps its draft.** Type into a lyric line without sending; move the line elsewhere (or have an Undo remove and restore it): your unsent words follow it.

☐ **Pitch and stretch on an audio clip.** In the audio editor, move a sung note up two semitones: the voice should keep its own colour (formants), not chipmunk. Stretch a clip by 25 % without moving its pitch. Listen for artefacts on a voice, a guitar and a drum loop. (Known: the waveform draws a moved or stretched clip as its source.)

☐ **Every device face, live.** Open eight effect cards while a song plays: each face moves with what it hears (meters, curves, gain reduction).

☐ **Your ear on the new sounds.** The Doubler (its four presets) on a vocal; the Ducker (Kick Pump) on a bass keyed by the kick; on a strip, Granular and the strip compressor (the C switch, the reduction light at 0.5 dB); Bright Reed (re-blessed after MIDI Master's change, slightly brighter); an EQ knob turned while a tone plays (it glides now, no zipper); a True-Peak Limiter at −1 dBTP on a hot mix.

☐ **The Final check window (View ▸ Final check, `Ctrl+9`).** Tick Spotify, CD and club; *Export the masters*; open each file: loud as its row says, under its ceiling, at its rate and depth. The Speakers tab: *hear it as* Phone, Car, Laptop, Small speaker and Earbuds, and Flat — switching should be click-free. The Loudness Staircase on a song with verse and chorus markers; the Spec Gate on a master, and its report as PDF. (The default rows for Apple, YouTube, Amazon Music, Tidal, Deezer and SoundCloud, and the CD and club levels, are Wavelyne's defaults where the service publishes no number — labelled so.)

☐ **Suggest and *Mix it for me*.** On a vocal's EQ, compressor and de-esser cards, *Suggest* then *Apply*: does each suggestion sound right? In Final check, *Mix it for me* on a rough mix: one Undo puts it all back. Does the result sound like a fair start?

☐ **Three more questions only you can answer** (decided for now as said; tell me if you want otherwise):
- **A classic's melody as audio.** Only its chords may leave as MIDI now — dragged, exported in the companion folder, or after any move, copy, route or conversion. As **audio** (the mix, stems, the masters, *Mix it for me*), a classic's melody still leaves. Lock audio too?
- **The export folder** (Settings ▸ Export) accepts a network path (`\\nas\share`): the masters and the companion export write there. Keep (a NAS is a fair place to export), or allow only local folders?
- **Granular listening on every placed strip** keeps its last 4 s (≈1.5 MB a strip at 48 kHz) so turning it up never starts from silence. A strip whose knobs were never touched isn't placed, so its very first turn still starts empty. Keep, or place every strip (more memory)?

☐ **Lesson doors.** In a lesson: File ▸ Open… then Cancel — the lesson stays. File ▸ New — the band goes and your new project shows. Quit within a second of launch while windows are reopening — nothing is left running.

☐ **Precision EQ's Auto Gain** with a high or low cut: the make-up now stops at 24 dB (it could reach +37 dB, loud enough to hurt). Turn a cut with Auto Gain on: does it still sound balanced?

☐ **A long export.** Export a song of 20 minutes or more (WAV and FLAC): the whole length, nothing cut.

## ▶▶▶▶ Then — `v0.10.0` (Phase M4, the sheets, 2026-11-02)

**Phase M4 closed 2026-11-03**: committed (`c74d0f13`), tagged `v0.10.0`, the docs site published (no downloads). ✅ **Installed 2026-11-03** over 0.9.0 (per-machine, `C:\Program Files\Freally Wavelyne`, the desktop shortcut on it). Every row below is about that build.

What only you can judge:

☐ **The new layout (your ask, 2026-10-31: *"too packed in and atrocious"*).** Install 0.10.0 over 0.9.0 and launch it:
- your own layout moves to the new one **once**, keeping your panel sizes: the transport, the Pattern Rack docked above the arrangement, and nothing else;
- the Mixer, the File Explorer, the Editor and the Room open as their own windows from their titlebar keys (or View, or `Ctrl+number`), beside the main window and cascaded; their ✕ hides them, ⇲ docks one back in, ⇱ pops it out again;
- move one, hide it, open it again: it comes back where you left it, after a restart too;
- the Editor's window opens tall enough for the toolbar, two octaves, the automation lane and two take lanes (1360 × 1014). On your screen it covers the bottom of the main window's titlebar when it first opens;
- Help ▸ *Tutorial*: while it runs, the Explorer and the Editor come into the main window so it can point at them, and go back to their windows when you close it.

Is it clean enough now? Should open windows reopen at launch (today every launch opens with them hidden)?

☐ **The Pattern Rack, polished (your ask, 2026-10-31, with FL Studio's Channel Rack as the reference for how it works, not how it looks).** Open the rack and press *New pattern*:
- each row is one line: its light (the track's mute), its pan and volume knobs (the track's own mixer pan and fader), where it plays into, its name and S;
- steps in groups of four, shaded in turn, each lit step as bright as its velocity;
- the steps past the end are dimmed: press or drag them, or drag the grip on the last step, to make the pattern longer; or use − / + beside *Steps*;
- write a melody in a row's piano roll off the step grid: the row shows it as a small piano roll; double-click it to open it;
- click a row's name: the graph under it draws velocity, pan, fine pitch, chance and velocity range;
- the "+" at the bottom left: pick an instrument and a new track with its row appears.

**Listen:** on a Drum Machine row, pan a few steps hard left and right and tune one up 100 cents: you should hear each step move and the tuned one a semitone up, playing and in an export. Flint, Armory and Hammer rows the same. Crucible, Muster and Quiver rows don't play per-step pan or tuning yet (MIDI Master's shared synth has no way in), and a plugin hears every step centred and in tune.

☐ **The lyrics, one feature in the Lyric Lane (your answer, 2026-11-02).** Open a Lyric Lane on a MIDI melody track and type a line:
- Tab completes a word; a misspelled word is corrected as it ends (Backspace right after puts it back); Shift+Tab or ✓ keeps a word as yours (`words.json` in `%APPDATA%\Freally Wavelyne`);
- the **Spelling** switch is on in English, off once you switch the app to German, and your choice survives a restart;
- type `Hel-lo dark_` and press *Split*: the syllables land on the notes, and the prompter lights each with its note;
- Stress marks the stressed syllables (bold in the prompter); Rhymes colours the line ends, with a scheme letter on each line and the section's scheme; Flow opens the flow grid;
- *Rap it* on a recorded vocal take: are its early and late marks believable?

☐ **The Sheets panel (your answers, 2026-11-02).** Open it with `Ctrl+7` (or View ▸ Sheets) on a song with several MIDI tracks, both themes, and once in Arabic:
- the tray: the full score first, then a chip per MIDI track in the arrangement's order, scrolling sideways when full; under it a desk of every sheet's first page (drawn once the song is stopped);
- press 1–9 to open a sheet full width (1 is the full score), the same key or Esc to go back; play the song: the pages follow and the lit notes are the ones you hear; solo or mute a track and the light follows;
- the section navigator jumps to each section;
- a chip's M and S are the track's own; its Lock locks the track (the header and the mixer show the same lock, and no edit lands until you unlock it);
- drag a chip's grip, and *Drag all*, into another DAW or onto the desktop (Ctrl for one type-1 file);
- move the Audio ↔ MIDI slider while a song with audio and MIDI tracks plays: left only the audio, right only the MIDI;
- the Lyric Lane's *Lead sheet* key: the melody, its words and the chords in the reader, with a `_` hold drawn as a line.

☐ **The sheets as a PDF, and printed.** File ▸ *Export sheets as PDF…* (or the tray's PDF key):
- the save dialog suggests the project's name; cancelling says nothing;
- open the saved file in a PDF reader: the cover (key, tempo, time signature with each change and its bar, the bars, the notes per track), the credits, every track's sheet and the full score, on A4;
- the credits name the writers (whose notes still stand) and the producers (whose clips or devices still stand), under the name in Settings ▸ Collaboration ▸ *Your name in a room*; with it empty, the page says nobody is named and where to set it. Vocalists, samples and label are left out: the project's history can't know them. Is that the right rule?
- File ▸ *Print sheets…*: the print preview shows only the sheets, one A4 page each, white paper in both themes;
- in Arabic the cover and credits read right to left.

☐ **From the code review (fixed, worth a look):** lock a track with the app in German or Japanese and try a note edit: the refusal reads in that language with the track's name; in a room, lock a track while your peer edits it: both of you end with the same notes, and from then on each of you is refused; lock an armed track mid-take: the take still lands at Stop; type in a lyric line while your peer (or an Undo) changes it: your words stay, a note shows what it became, and *Use the new words* swaps them in; on macOS and Linux, print the sheets and close the dialog (print and cancel): nothing is left behind in the window.

☐ **Small things to glance at:** the first time the Sheets panel opens, no flash or jump (it loads then); a multi-track PDF has every page in order and its busy line counts to the total; drag a sheet grip with an audio track also picked: the drag picture counts only the MIDI files.

☐ **The stage's music desk shows the sheets.** Follow a piano track, a guitar (TAB under the staff) and a drum kit (R / L / RF / LF under each hit) on the stage, both themes: the pages turn by themselves while the song plays and the lit note is the one the hands play. Make a project in 4/4 → 7/8 → 3/4: the time signatures should change where the bars do. Words in the Lyric Lane appear under the notes.

## ▶▶▶▶ Then — `v0.9.0` (Phase M3, the stage, 2026-10-31)

What only you can judge:

☐ **The Pattern Rack, FL Studio style (your ask, 2026-10-31).** Open the Pattern Rack and press *New Pattern*:
- the key's icon should sit beside its name;
- add a row for the Guitar track: *Edit* now opens its piano roll straight away and *Place* puts it at the playhead, with no clip needed in the arrangement first;
- click steps in a melodic row and hear each one; a drag paints a run, a right-drag erases one, and each is one undo;
- add a drum track: it opens out into a step row per sound (kick, snare, hats; the Drum Machine's pads by name);
- set the length (bars), the grid and Swing;
- **Place pattern**: every row lands on its own track at the playhead in one undo. Then edit the pattern: every placement should change with it.
- **Pattern / Song** (beside the transport): choose *Pattern* and press Play. The open pattern should loop on its tracks' own sounds and mixer. Switch steps on and off while it plays: each change should be heard on the next pass, with the playing step lit in every row. Choose *Song*: the playhead should go back to where it was. Listen for a note left hanging after you switch its step off mid-note.

Does it feel like FL's Channel Rack? Tell me what's missing.

☐ **The new knobs (your ask, 2026-10-31).** Every knob is now a dark graphite knob with a soft rim light and a thin green pointer, the same in both themes, with a thinner arc. Look at them where they're small and where they're big:
- the mixer's pan knobs and a device's face (Crucible, the Drum Machine's pads) in the dark theme, then in the light;
- on the darkest panels the smallest knobs are quiet on purpose, like your reference: is that right, or should they stand out more?
- the arc went from 3 to 2 units thick: thin enough, or too faint?

Are they as good as the ones you showed me?

☐ **A MIDI keyboard's wheels** (only real hardware can prove it). Plug in a keyboard, choose it under Settings ▸ MIDI, arm a track with Crucible on it and hold a note:
- the pitch wheel bends the note ±2 semitones, and a key struck while the wheel is held starts bent;
- the mod wheel and pressure (aftertouch) bring in vibrato;
- set *Bend range* to 12: the wheel bends an octave;
- *Transpose* and the *Velocity curve* (soft, hard) change what you play, and the on-screen keyboard stays as drawn;
- turn on *Chords*: each key plays a chord in the project's scale, and two chords sharing a note hold it until both keys are up.

Then do the same on a hosted VST3 and a CLAP synth (Vital, Surge XT): bend, the mod wheel and pressure should reach it as they do in another DAW. ⚠ The wheels aren't recorded into a take yet: a clip has no lane for them.

☐ **The stage's pianos.** Open View ▸ Stage (Ctrl+6) on a song:
- a track on the factory Upright Piano should stand the upright, and a Honky-Tonk Piano track the honky-tonk; anything else stands the grand;
- try *Piano model*, the key labels (white keys, all keys, off) and the finger numbers;
- play, loop and scrub: the hands stay on the beat through a tempo change;
- hover over the ruler: a small stage preview shows that moment.

Do the hands look natural to you? Look at fast passages where the hand moves on while a finger still holds a note: it should no longer be wrenched sideways (TASK-373A). The thumb should pass under low. Over a key, a string or a pad you can play, the cursor's ring should grow, and nowhere else on the stage.

☐ **The stage's guitars and basses.** Follow a track on each of the factory Guitar, Nylon, Electric, Muted, Pluck Bass, Slap Bass and Upright Bass: each should stand as itself, with hands that look right. Then put a Guitar Amp after an Electric Guitar: Crunch should stand the overdriven guitar and High Gain the distortion guitar. Check these too:
- **Plays** (Chords, Melody, Counter), and a bass on 4 and 5 strings;
- **Left-handed**: is the mirror right?
- **Fret wire**;
- clicking a string to pluck it on the armed track.

⚠ **Backing, which needs your call:** here *Backing off* solos the followed track (one undo), and *on* lets the others play. Handscore's silenced the parts the guitar didn't play. Is the solo what you want? A bass line can also show an octave from what you hear, where the neck can't reach it (Handscore did the same).

☐ **The stage's drums.**
- Follow a Drum Machine track: the 16-pad controller should stand, with fingers drumming and pads lighting as they're hit.
- Follow any other drum track: the studio kit, with sticks and feet. Turn on *Left-handed*: the kit and the drummer should mirror.
- On the armed Drum Machine track, click pads to play them.

☐ **The stage's cameras.** Click the stage, then press V and Shift+V: it should glide through Front, Top, Side and each hand shot (on a guitar, the fretting and picking hands; on the kit, the hands and feet). Try:
- *Quality* Auto on a heavy song: a notice says when it lowers the quality;
- each *Skin tone*;
- with Windows' animation effects turned off, the views should cut instead of gliding.

Check too that V still picks the arrangement's pointer while the arrangement has focus.

⚠ **A decision for you: the stage on macOS and Linux.** Following the fleet's WebKit rule ("3D only in Chromium, WebKit never"), on macOS and Linux the stage doesn't animate while a song plays. It updates once per change (a stop, a seek, a scrub, a new view), and a note on the stage says why. The rule exists because WebKit on Linux can draw WebGL in software while calling itself a GPU, which held pages at 11–14 frames a second and starved the machine. **macOS's WebKit always has a real GPU**, so the stage could play there and stand still only on Linux. ✅ **Your answer, 2026-11-02: it plays on macOS and stands still on Linux** (Phase M4, TASK-398F).

☐ **A pitch bend on a busy kit (TASK-384C, your choice: (a), 2026-10-31).** Play a busy Drum Machine groove (or a big Multisampler chord) and bend the wheel up 2 semitones: the sound should never break up. Past 32 voices the quietest fade while you bend, as a hardware sampler steals them. Listen for whether anything you miss fades.

⚠ **A decision for you: which graphics card draws the stage.** Wavelyne's window draws the stage on your laptop's **Intel graphics, not the RTX 4070**, because Windows gives a WebView the power-saving GPU. At *High* quality, eight instruments on stage: the median frame is fine (80 fps), but the slowest frames dip to 40–48 fps against the 50 asked for. At *Medium* it holds 50. The hands' own cost was cut by four-fifths at this closeout, so what's left is the GPU. Three ways:
- **(a)** run Wavelyne on the RTX: smooth at High, but the RTX wakes up whenever Wavelyne is open, costing battery and fan noise even when the stage is shut;
- **(b)** a lighter *High* (softer shadows or less edge smoothing): it changes the picture a little;
- **(c)** leave it: pick *Medium* on battery and *High* when plugged in, or let Wavelyne choose the starting quality from the graphics it finds.

✅ **Your answer, 2026-11-02: Auto judges each preset by its slowest frames** (the 5th percentile against 50 fps) instead of its median, so it drops to Medium only where your machine really stutters. ⚠ The numbers above are old: after the hands got cheaper, M3's last measurement held High at 80 fps at the 5th percentile on your laptop. Phase M4, TASK-398E.

⚠ **A decision for you: the editor's height.** At the default editor height (260 px), the piano roll's toolbar, an octave of notes, its automation lane and its take lanes don't all fit, so the editor now scrolls to them rather than squeezing the notes to nothing. A taller default editor, or a slimmer piano roll toolbar, would show it all at once. ✅ **Your answer, 2026-11-02: the editor, now its own window by default, first opens tall enough for it all**; docked it keeps 260 px and scrolls (Phase M4, TASK-398B).

☐ **The arrangement's scrolling (fixed at this closeout).** With more tracks than fit: the wheel over the tracks or over their names scrolls only the tracks, the ruler and the toolbar stay put, and a thin scrollbar appears beside the tracks. Shift+wheel moves along the song, Ctrl+wheel zooms. Tab to a track name off screen: it scrolls into view. Does it feel right?

☐ **The stage for everyone.** With a screen reader (Narrator), Tab into the stage panel: each control in its header should be named, and the stage itself read as *"Stage: Grand Piano, following Keys"* (or whatever stands). Tab through it with the keyboard alone, and check the focus ring shows where you are, in both themes.

☐ **Playing the stage.** Arm the track the stage follows:
- click its 3D keys;
- type on the computer keyboard;
- play your MIDI keyboard, with Chords on and off.

The keys should go down as you play. Move the pitch wheel: a small readout shows the bend.

☐ **The instrument browser.**
- Select a MIDI track with a melody, then rest the pointer on instrument rows: each should play your track's own notes, and stop when you move off.
- Star a few, and find them under **Starred**.
- Open a shelf's family folder, then go Back.
- Under **My Sounds**, save the track's instrument with a name, then put it on another track.
- Fill **PACK** with a few one-shots, swap one, and export them to a folder: the WAVs should open in another DAW. Export again into the same folder and nothing should be overwritten.

☐ **The Drum Machine** (it replaces the Pad Grid). Put it on a drum track and play its four kits, Sub, Floor, Neon and Wire:
- a soft hit should be darker and quieter than a hard one, and a roll shouldn't sound like the same sample repeated;
- the closed hat should cut the open hat;
- on a pad, try tune, the pitch sweep, the envelope, pan, the filter, *In turn*, and Reverse and Normalise on a layer;
- put a kit sound from the one-shots list onto a pad;
- open a song saved with the Pad Grid: it should play on the Drum Machine with its levels and chokes kept.

Put one of the 11 drum packs' one-shots on a pad with ⤓, and one of your own files with *Add samples…*: the pad should play it.

☐ **The samplers play files at last.** Until now Flint, Armory, Hammer and Filings never sounded in the app, because nothing could give them a file. On each one, *Add samples…* picks a WAV (or several for Armory). Play it, then undo: the file should go. Save, reopen: it's still there. Their envelopes now keep their times (a 10 ms attack used to take 18 ms), so they may sound tighter than the samplers you know from elsewhere.

☐ **The drum grid as a step sequencer.** Open a drum pattern:
- drag a row's velocities in its lane;
- set Swing to about 60 % and listen to the off-beats;
- right-drag to erase a box;
- solo the snare with S (mute still wins).

On a Drum Machine track, the rows should carry the pads' names, and a row's choke should be the pad's.

☐ **The Drum Map.** Import a drum MIDI file made for Toontrack, Addictive Drums or another kit. On the drum grid's toolbar, open *Drum Map*, pick its preset, and check that each row plays the right piece: the hats, the toms, the ride. Point one row at another piece and listen. Then turn the map off: the part should play exactly as it came. Drag the track out as MIDI: the file should carry the mapped notes.

☐ **Learn your pad controller** (only real hardware can prove it). Under Settings ▸ MIDI ▸ *Pad controller*, press **Learn** and hit each pad when asked. Hit the same pad twice: it should ask again, and Esc should keep nothing. On an armed Drum Machine track, your pads should then play the machine's pads in the layout you chose. With the stage open on the pads, the stage's pads should light as you hit them.

☐ **Granular Wash** (from Handscore): put it after a piano, a guitar and a one-shot, at 25, 50 and 100 % (Haze, Wash, Drown). The note should stay with octaves above and below, smeared for seconds at 100 %. Compare it with **Pitch Delay** and the mixer strip's **Pitch Mod**, which stay because they do other jobs (Pitch Delay moves the whole cloud one way; Pitch Mod is a short lift up). If one of the three is simply worse to you, say which. ⚠ Handscore's per-note *Granular* envelope did not come: automate the Wash's Amount instead.

☐ **Crucible's envelopes.** On a Crucible track, open the panel and switch on the Volume, Filter, Pitch and Pan envelopes in turn:
- try the starting shapes (Pluck, Pad, Swell, Gate, Bounce);
- draw a shape of your own;
- loop one while you hold a key;
- lock one to the tempo;
- morph between A and B.

A piano or a guitar with every envelope off must sound exactly as before. Undo takes back each drawing. Paste the device's settings line into another Crucible: the shapes come with it, but a drawn one doesn't, and the box says so.

☐ **The rock guitars** (browser ▸ **Chains**). Load *Overdriven Guitar* onto a MIDI track and play a riff, soft and hard: it should be about as loud as the clean Electric Guitar, and still answer to how hard you play. Then try *Distortion Guitar*. Does the echo and room after the amp sound right? Undo should take the whole chain back.

☐ **Guitar Amp against Amp Head → Speaker Cabinet: your ear decides whether both stay.** Put an electric guitar (Crucible's Electric Guitar, or a recorded DI) on two tracks:
- on the first, **Guitar Amp** with *Model* set to Crunch, then High Gain;
- on the second, **Amp Head** into **Speaker Cabinet**, with the head's Gain at 36 dB for crunch and 47 dB for high gain.

⚠ Amp Head was cleaned up while this was measured: its class AB crossover no longer adds an inharmonic fizz (TASK-379A). Push a guitar into it hard with Gain at 18–30 and Bias low: the crossover's grit should still be there, only the fizz gone.

The measurement says they're different tools. Guitar Amp is the finished rock rig: warmer (a stronger second harmonic), cleaner at the top, dark and tight, and it cleans up as a chord dies. The head and cabinet pair is brighter and works on any sound. If one of them is simply worse to you, say which, and it goes.

## ▶▶▶▶▶ TEST THESE FIRST — `v0.8.0` (Phase M2, 2026-10-30)

The `0.8.0` installer is **per machine**: one UAC prompt, Wavelyne into Program Files, and Freally MIDI Master, Flipcopy and Takelight into `C:\Program Files\Common Files\VST3` and `…\CLAP`. ⚠ The per-user `0.7.0` is removed first. The release window was driven over CDP on 2026-10-30 in both themes, and passed **29 of 29** (`scripts/probe-m2.mjs`):
- the three plugins listed as stock, with their names showing;
- MIDI Master and Takelight loaded in their real sandboxes, and Takelight's *Sidechain from* shown;
- Import as parts landing its tracks, and a track's MIDI prepared for a drag;
- the walkthrough's seven steps, each ringing a real control, with the card off the rows it points at;
- the grade opened from View and closed with Esc;
- no console error, no failed IPC call, and your own profile untouched.

What only you can judge:

☐ **The install: one UAC prompt, and all three plugins in your other DAWs.** Open FL Studio or Ableton after installing and rescan: MIDI Master, Flipcopy and Takelight should each be listed once, not twice. Then uninstall Wavelyne (Settings ▸ Apps): Wavelyne goes and the three stay, still working in the other DAWs. Reinstall afterwards.
☐ **Wavelyne's browser ▸ Plugins lists all three as stock**, with no scan run first. Add MIDI Master to a MIDI track: its window opens docked to Wavelyne's like any plugin's, it follows Wavelyne's tempo and metre (change the BPM, try 7/8), and a part it generates, routed to a second MIDI track and recorded, lands on the beat, not late.
☐ **Drag a whole song from MIDI Master's Song Mode onto empty ground in Wavelyne.** You should get a track per part, the song's tempo changes and a marker per section, and one Ctrl+Z takes it all away. ⚠ Each part's own sound comes once MIDI Master writes it into the drag (carried to M3). Until then each part plays its instrument's main sound, and a note under the timeline names what changed.
☐ **Flipcopy on an audio track:** *Scan from track* captures 1–16 bars while Wavelyne plays, and a printed page's MIDI and a stem dragged back from its window land on tracks as clips.
☐ **Takelight on a recorded vocal:** pick a beat track under *Sidechain from* on its card, and Auto Key should follow the beat's key. Switch its chain between Mix and Tracking: the vocal must stay in time with the beat (Wavelyne follows its delay), in the CLAP and the VST3. Save, reopen: the chain is still there.
☐ **Help ▸ Tutorial: MIDI Master, Flipcopy and Takelight.** Seven steps, each ringing a real control. Read it in your language and one other, in both themes. Esc closes it, and Help shows a ✓ once you've finished it.
☐ **View ▸ Hit-readiness grade** on a song with markers. Name sections in another language (*Estribillo*, *Refrain*, *サビ*): each should still read as a chorus. ⚠ For a native speaker: ar *مذهب*, es *subida*, ru *билдап*, uk *дроп* and *брейкдаун*.
☐ **Import as parts**: an explorer row's right-click, the *Import as parts…* key (WAV, AIFF, FLAC, MP3, M4A, OGG or `.mid`), and an audio clip's own menu. The melody, chords and bass should land as MIDI tracks from the playhead (the drums are left out), with one undo.
☐ **Drag a track out of Wavelyne**, by the handle on its header, into Explorer and into another DAW: MIDI (a `.mid` per part, or Ctrl for one file) and audio (a stem with its plugins, or Ctrl for the mix).
☐ **Export with a hosted plugin on a track**: the plugin's sound is in the bounce and the stems, and the export bar says *starting plugins* while they start.
☐ **Wavetable presets with their own vibrato now have it**, as in MIDI Master: try *Analog Cry*, *Neuro Wasp* and *Sub Drift* against MIDI Master's. They should sound alike, the Pitch macro at zero.
☐ **Convert to MIDI on a clip that starts with a lead-in** (silence or a pickup before beat one): the notes should land on the beat. They landed early before.

## ▶▶▶▶▶ TEST THESE FIRST — `v0.7.0` (Phase M1, 2026-10-28)

The installed `0.7.0`: NSIS, per user, in `AppData\Local\Freally Wavelyne`, installed 2026-10-28. No older copy was installed; the shelved `1.0.0` was already gone. The release window was driven over CDP on 2026-10-28, 32 of 32 PASS (`scripts/probe-m1.mjs`): Convert to MIDI and back by mouse, the toggles' four colours, the ring's ×1.45 and ×0.78, About's line and `0.7.0`, with no console error and no failed IPC call. What a script cannot judge is still yours: how the ring feels, the splash, the looks, the sound. What changed that a person sees, and only a person can judge:

☐ **The cursor is the Freally ring with a dot at its heart.** The dot is where you click and the ring trails it; the ring grows over anything you can press and shrinks while you press. ⛔ The Windows arrow and hand never show, not for a frame, not even at launch. The cursors that mean something are still Windows': a clip's trim edges, the splitters, text, the BPM field's up/down.
☐ **The splash, at a cold start: hold the pointer over it.** No Windows arrow should show there either; the splash now mounts the Freally cursor too. The ring should follow the pointer over the splash. Say which you see: the ring, the arrow, or nothing.
☐ **Undo moves clips back at once.** Drag a clip, press Ctrl+Z: it should jump back at once, not stay where you dropped it until you scroll. The same for Redo, and for opening a project (its clips drawn straight away). Fast commands used to rely on a timing accident to redraw.
☐ **Toggles: gray when off, white when off and under the pointer, Freally green when on**, with or without the pointer. Look at the metronome, loop, the mixer's chips and folds. Changed looks: **Play lights Freally green** (it was a different green), **drum-grid hits are lime** (they were cyan), the **preview row is gray at rest**, **chip edges are gray under the pointer** (not green), and the rack's **Collapse** button now has a look. Record stays red (your 2026-08-26 rule), and the rendered M/S/R/I keys keep their own lit colours.
☐ **Right-click an audio clip, then click Convert to MIDI with the mouse.** This did nothing before: only Enter worked, because the press went to the timeline under the menu. The new MIDI clip should appear and be drawn at once (it wasn't drawn until something refetched). Then convert it back to audio.
☐ **Settings ▸ About** says *"In development. There are no downloads yet."* and the version `0.7.0`. Switch the language and check it in a couple of others.
☐ **Nothing else should look or sound different.** If anything does, it's a bug: this rung changed engines, not features.

## ⛔⛔ PRE-9.5-PROBE — WHAT THE INSTALLED WEBVIEW OFFERS

⚠ Written by `scripts/probe-webview.mjs` on 2026-09-10T16:33:11.959Z.

▶ **Phase 9.5's media rides the webview's own WebRTC stack**, so these three
expressions decide whether the phase is possible at all on a platform. ⛔ A
`tauri dev` build cannot answer them: it serves over `http://127.0.0.1:1420`,
which is a secure origin everywhere, while the installed build loads from the
scheme `main.rs`'s `allowed_origin` names.

### ✅ Windows — measured, not assumed

| Fact | Answer |
|---|---|
| origin | `http://tauri.localhost` |
| `window.isSecureContext` | ✅ `true` |
| `typeof navigator.mediaDevices` | ✅ `object` |
| `getUserMedia` | ✅ `true` |
| `getDisplayMedia` | ✅ `true` |
| `typeof RTCPeerConnection` | ✅ `function` |
| `getUserMedia({ audio: true })` | ✅ **refused** — NotAllowedError: Permission denied |

⛔⛔ **THE LAST ROW IS THE ONE THAT MATTERS, AND IT IS THE REASON
`src-tauri/src/webview.rs` EXISTS.** ▶ Before TASK-109A installed a permission
handler, this row read **`prompted — no answer in 6000 ms`**: the call never
resolved, never rejected, and a screenshot taken 2.5 s in showed **no dialog of
any kind**. ⚠ An embedded webview leaves the request hanging unless the host
answers it, and every catch arm in `src/lib/room/` would have folded that into
a generic problem — a camera button that does nothing, with nothing in any log.

✅ **`refused` is a PASS here.** Wavelyne's own consent starts at *no*, so the
handler denying is the handler **working**. `granted` appears once the producer
has pressed the microphone button; `noDevice` means the permission layer let the
call through and the machine has no microphone. ⛔ **`prompted` is the failure**,
and it is what a regression in `webview.rs` would look like.

**✅ CAMERA AND MICROPHONE ARE REACHABLE IN THE INSTALLED BUILD**

### ☐ macOS — NOT ANSWERED, and it gates TASK-109, 110 and 111 there

⛔⛔ **This needs Apple hardware that does not exist on this machine**, and an
**installed** build rather than `tauri dev`. ▶ `wry`'s WKWebView path uses
`setURLSchemeHandler` with **no** call registering `tauri://` as a secure
scheme, so `navigator.mediaDevices` may be `undefined` in the shipped app.

- ☐ Install the macOS build. Open **Settings → Collaboration**.
- ☐ Read the **What this machine can do** block. Write the three answers here.
- ☐ ⛔ If *secure context* is ❌: the fix is (1) patch `wry` to register the
      scheme as secure, or (2) force `http://tauri.localhost` on non-Windows —
      ⛔⛔ **and if (2), `allowed_origin()` in `main.rs` MUST change with it or
      every meter in the product goes dead on that platform.**

### ☐ Linux — NOT ANSWERED, and one row is a PHASE 9 BUG REPORT

✅ The secure-context half is expected to pass: `wry` calls
`register_uri_scheme_as_secure` on the WebKitGTK path. ⛔ **The WebRTC row is
the one that matters and nobody has ever run it.**

▶ `WebKitSettings:enable-webrtc` and `:enable-media-stream` default to
**false** in many distribution builds, and `wry`'s `set_webview_settings`
touches neither. ⚠ If WebRTC is off in the WebKitGTK a user has, **Phase 9's
already-shipped data channel is dead on that machine** — and no gate here can
see it: Playwright is Chromium-only and `ci:linux` drives no webview.

- ☐ Install the AppImage or deb on a real desktop — ideally one GNOME and one KDE.
- ☐ **Settings → Collaboration**, read the three answers, write them here.
- ☐ ⛔ If `RTCPeerConnection` is ❌, **stop and file it against Phase 9**, not 9.5.

## ▶▶▶▶▶ TEST THESE FIRST — 2026-09-06, THE ROOM (Phase 9)

⛔⛔ **NOTHING IN CI CAN ANSWER ANY OF THIS.** A room needs two machines, two
networks and two people; Playwright drives one headless browser with no Tauri
backend behind it. ▶ Every claim below is gated as far as a gate can reach and
then stops — this is where it is actually decided.

⚠ **You need a second machine on a DIFFERENT network** for most of it. A second
window on the same computer proves the wiring and nothing about NAT, which is
where this feature actually fails.

### ⛔⛔ R1. TWO PEOPLE, TWO NETWORKS, ONE SESSION — the rung itself

⚠ **Both machines must open the SAME `.ronin` file first.** A joiner does not
receive your project yet (TASK-109), so start from one song saved to both.

- ☐ Machine A: open the project, press **Create a room code** in the room panel.
- ☐ It says *"Preparing your code…"* and **why**, for one to three seconds, and
      the code appears only after. ⛔ A code that appears instantly is a bug —
      it means gathering did not finish and the code cannot connect.
- ☐ ⛔ **"Treat this like a password" is on screen beside the copy button.**
- ☐ Send the code to machine B by any means. Paste it into B's **Join a room**
      box and press **Join**.
- ☐ B produces an **answer code**, with the same password warning beside it.
- ☐ Paste B's answer into A's **Their answer** box, press **Let them in**.
- ☐ ✅ **Both rosters show two people**, each with a colour.
- ☐ A's panel immediately offers a **fresh code** for the next person.

### ⛔ R2. What must actually work once they are connected

- ☐ Rename a track on A. It renames on B, within a second.
- ☐ Rename it on B. It renames on A.
- ☐ ⛔⛔ **Press `Ctrl+Z` on A.** It takes back **A's** change. Press it again
      with nothing of A's left: it must do **nothing at all** rather than
      undoing B's work.
- ☐ ⛔ Move a fader on both machines **at the same time**. Both end at the same
      value. (Whichever value — what matters is that they agree.)
- ☐ Move the pointer over A's arrangement. ⛔ **B sees A's cursor move**, in A's
      roster colour, and it does not eat B's clicks.
- ☐ Stop moving for five seconds. A's cursor **disappears** from B's screen.
- ☐ Send a chat message each way.
- ☐ Close the room on A. B's roster empties and says so.

### ⛔⛔ R2b. PRESS PLAY, *THEN* JOIN — TASK-116A, and the number is unmeasured

▶ **A shipped Phase 9 bug, fixed on 2026-09-10, whose SIZE nobody has ever
measured.** `adopt_snapshot` walked the joiner's whole sample library — up to
200,000 directory entries and 64 whole-file SHA-256 hashes per missing sample —
**inside the mutex the playback worker takes every 20 ms.** Each ring holds about
680 ms of audio, so any adopt running longer than that starved every ring and the
audio callback rendered **silence**. The length of the walk is chosen by whoever
sent the snapshot.

⚠ **The fix is gated** (`adopting_a_snapshot_reads_no_files`, with
`the_search_really_does_find_it_when_it_runs` as its negative control), and the
gate proves the search no longer happens under the lock. ⛔ **It cannot prove
what the stall sounded like**, because that needs two machines and a pair of ears
— and a declared number is not a measurement.

- ☐ On machine B, point the sample library at something **large** — a real
      pack collection, tens of thousands of files, the bigger the better.
- ☐ ⛔ **Start playback on B first**, with something audible on the master.
- ☐ *While it is playing*, join A's room and let A's project arrive.
- ☐ ✅ **The audio does not drop, stutter or go silent.** Not once, not briefly.
- ☐ ⛔ Do it again with a project that is missing **many** samples — forty is the
      number the old bound permitted 2,560 whole-file hashes for.
- ☐ Note roughly how long the join took to resolve the samples. ▶ That number has
      never been recorded and it is worth having.

⚠ **If nobody plays while joining, this defect is latent** — the fix is correct
either way, and this row is how it stops being a claim.

### ⛔⛔ R2c. VOICE — and echo cancellation has NO automated gate at all

⛔⛔ **This is the row that replaces a test that cannot exist.** The echo
canceller is inside the webview, where no Rust test and no Playwright assertion
can reach it. ▶ The 34.5 / 7.5 / 27.0 dB table in the roadmap is **Freally MIDI
Master's recorded finding, not Wavelyne's acceptance criterion**, and the `aec3`
allocator requirement is **abandoned rather than met** — owner's decision 13,
2026-09-09. ⚠ What IS gated is that the constraints were *requested and granted*.
Everything below is what only ears can answer.

- ☐ Press **Talk**. ⛔ The first press must produce a **result within a second** —
      a working microphone, or a named sentence. It must never just sit there.
- ☐ ✅ The other machine hears you, and the delay is conversational.
- ☐ ⛔⛔ **THE ECHO TEST. Put BOTH machines on SPEAKERS, not headphones.** Talk
      on A. ▶ B's microphone will pick up A's voice out of B's speakers and send
      it back. **A must not hear themselves.** A little is tolerable; a howl or a
      clear repeat of your own words is a failure.
- ☐ Now turn the **noise gate** on and repeat. ⚠ **This is the unproven bit:**
      the gate inserts a WebAudio graph between the microphone and the sender,
      and whether that defeats the engine's own AEC **is not known**. If the echo
      comes back with the gate on, that is the answer, and the gate should stay
      off by default with a sentence saying why.
- ☐ With the gate on, stop talking. ⛔ Your channel should go **quiet**, not
      quieter — and it must not chatter open and shut while you breathe.
- ☐ Sit near a fan or an air conditioner and talk normally. ⚠ Words must not be
      clipped at the start; that is the attack being too slow.
- ☐ Turn on **Hold a key to talk**. ⛔ Nobody hears you until you hold `` ` ``.
- ☐ ⛔⛔ **Hold the key and ALT-TAB AWAY.** The microphone must close. ▶ A
      `keydown` with no `keyup` is the one failure this feature must never have,
      and `blur` is what catches it.
- ☐ Press **Silence** on somebody's roster row. They go quiet **for you only** —
      confirm with a third person that they can still hear them.
- ☐ ⛔ **Leave the room while talking.** The microphone light must go **out**.

### ⛔⛔ R2d. CAMERA AND SCREEN — the caps, and the two that are opposite

- ☐ Press **Camera**. ✅ A tile appears on the other machine within a second or two.
- ☐ ⛔ **Check the size.** Open the webview's dev tools on the receiving side and
      read the track settings: it must be **320 × 180 at 15 fps or less**. ▶ A
      camera with no 320 × 180 mode is the ordinary case — the engine should pick
      a mode it has and scale down, **not** report "no camera".
- ☐ ⛔⛔ **The codec must be VP8.** `chrome://webrtc-internals` on Windows, or the
      inbound-rtp stats. ▶ H.264 is forbidden on patent grounds and
      `setCodecPreferences` is the only enforceable form of that rule. ⚠ If it
      negotiated H.264, `pinVp8` did not take and that is a real finding.
- ☐ ⚠ **Watch the CPU** with three peers on camera. VP8 with no hardware encoder
      is a software encode three times over, **on the machine already running the
      audio thread**. ⛔ If the audio glitches, that is decision 5's accepted cost
      arriving, and the reversal is a product decision — cap the mesh or shrink
      the tiles — **not** a quiet unpinning of the codec.
- ☐ Press **Share your screen** and pick a window with a **piano roll** in it.
- ☐ ⛔⛔ **Read the grid lines and the note names on the other machine.** ▶ § 2.5:
      *"sharing a DAW is sharing text and grid lines. Legibility matters; motion
      does not."* Mush means `maintain-resolution` did not take.
- ☐ Drag a window around while sharing. ⚠ It should go **choppy, not blurry** —
      that is the whole point of the setting.
- ☐ ⛔ **Press the OPERATING SYSTEM's own "Stop sharing" button**, not Wavelyne's.
      Wavelyne must notice and turn its own control off. ▶ Without that, the tile
      goes black and this application still believes it is presenting.
- ☐ ⚠ **macOS:** there must be a **sentence** where the screen-share button is,
      not a button that fails. Screen share is out on macOS by decision.
- ☐ ⛔ Leave the room with the camera on. The camera light must go **out**.

### ⛔ R3. A third and a fourth person — one exchange each

- ☐ With A and B connected, A makes a **new** code and C joins with it.
- ☐ ⛔⛔ **B and C become connected to each other with nobody pasting anything
      between them.** Check C's roster shows three people and B's does too.
- ☐ Add D the same way. ⛔ **Four people, three exchanges, six connections.**
- ☐ A chat message from C reaches both A and B.
- ☐ ⛔ **Close A** — the one everybody's first link was with. B, C and D must
      stay connected to each other. (A mesh has no host once it is formed.)

### ⛔⛔ R4. THE DIAGNOSIS — FR-C09, and it is a MEASUREMENT

▶ Roughly one pair in ten cannot connect directly. This is the row that decides
whether they are told why or left staring.

- ☐ **Deliberately fail it.** Tether one machine to a **mobile phone's** data
      connection — carrier-grade NAT is the common real cause.
- ☐ ⛔ **A named cause appears within about fifteen seconds**, not a spinner.
- ☐ ⛔⛔ If the cause is *symmetric NAT*, that is the **measured** one: two STUN
      servers reported two different public ports for one local port. It must
      also say a relay would help.
- ☐ Turn Wi-Fi off entirely and press Create. The cause is *no network*, and it
      must **not** offer a relay — a relay cannot help with no network.
- ☐ Block UDP at the firewall. The cause names a blocked port or a firewall.

### ⛔ R5. THE DISCLOSURE — "it does not phone home" has to survive this

- ☐ Before pressing anything: the room panel **lists the servers it will try**.
- ☐ After making a code: Settings ▸ Collaboration says **which answered**.
- ☐ Replace the STUN list with one of your own. ⛔ **The room panel's line
      changes to yours** — it must not still show the shipped list.
- ☐ ⛔⛔ Tick **Contact no servers**, then press Create with a packet capture
      running (Wireshark, or your router's log). **Nothing leaves the machine.**
- ☐ With it ticked, two machines **on the same network** still connect.

### ⚠ R6. Your own TURN relay, if you run one

- ☐ Enter a `turn:` URL, user name and password in Settings ▸ Collaboration.
- ☐ Retry the mobile-tether case from R4. It connects.
- ☐ Settings says **the relay answered**.
- ☐ ⚠ Confirm the password is in `preferences.json` in plain text — this is
      documented in `SECURITY.md` and the field says so, and the row exists so
      the claim is checked rather than assumed.
- ☐ ⛔ Force a crash and read the report: the credential must **not** be in it.

### ⚠ R7. The shipped build, not the dev build

- ☐ ⛔ Install a built package and do **R1** from the installed copy. The room
      sidecar is a **second executable** — `wavelyne-room.exe` — and Phase 6's
      lesson was that a sidecar missing from the installer fails only there.
- ☐ ⛔ The firewall prompt on first use names **Freally Ronin**, not an
      unrecognised binary.
- ☐ Launch the installed copy and **do not** open a room. ⛔ No `wavelyne-room`
      process exists, and no firewall prompt appears.

### ⚠ R8. The undo fix — it needs a RESTART, which is why no test caught it

- ☐ Open a saved project, rename a track, press `Ctrl+Z`. It undoes.
- ☐ ⛔⛔ **Quit Wavelyne entirely. Reopen it. Open the same project.** Press
      `Ctrl+Z`. It must undo the change from the previous session — the log is
      designed to carry that and until 2026-09-06 it could not.

---

## ✅ RESOLVED 2026-09-06 — the red gate is green again

`signature::tests::kinds_stay_distinct_across_the_parameter_space` **passes.**
The Grand Piano retune had walked `Pale Hymnal` onto `Parallax` (0.280 against a
floor of 0.30); Mike retuned **Parallax** upstream and it is imported.

⚠ **Two changes, both measured rather than guessed** — and the measuring is the
part worth keeping:

- **The depth split overlapped.** A high-pass at the fundamental and a low-pass
  an octave above leave both ghosts sharing nearly their whole spectrum, so the
  comment claiming they *"separate in depth"* described an intention the numbers
  did not carry out. Now `f×1.8` / `f×1.1` → **0.311**.
- **The split floor was a chorus width** (±40 cents) — which is exactly what Pale
  Hymnal's sympathetic cloud already is. ±90 is a semitone: two notes. Together
  → **0.322**, where the pair sat before the piano fix, and it is no longer the
  closest in the family (*Nave Inhale / Bowed Iron*, 0.318).

⛔ **The metric is NOT monotonic in pitch spread**, which is why it had to be
measured: ±40 → 0.280, ±90 → 0.305, **±150 → 0.282**. Pushing two wide detuned
blooms further apart just makes both wide detuned blooms. An unmeasured fix would
have reached for ±150 and been *worse* while looking bolder.

☐ **Listen to `Parallax`.** It opens a semitone apart now rather than a chorus
  width, so the split should read as *two notes* from the first moment.
☐ **Listen to `Pale Hymnal`** beside it — it is the one that moved, and it moved
  because the Grand Piano got better.

---

## ▶▶▶▶ TEST THESE FIRST — 2026-09-06, the freeze and the four after it

### ⛔⛔ F. THE KNOB FREEZE — the one that was losing work

▶ *"playing with the knobs for an instrument did nothing and it froze my app."*

☐ Open a device panel and **drag a knob back and forth for five seconds**. The
  application stays responsive and the readout follows the pointer.
☐ ⛔ **Then press `Ctrl+Z` ONCE.** The whole drag comes back in one step — not
  three hundred.
☐ Turn the cutoff, then the resonance, then press `Ctrl+Z` twice: each comes back
  on its own. ⛔ If one press undoes both, the target got coarser again.
☐ ⚠ **Watch the disk.** Every operation is written to the crash journal as it
  happens; a drag used to serialise a whole track per frame. Task Manager's disk
  column should barely move during a drag now.
☐ Turn a knob on an **instrument** specifically, and confirm you can hear the
  change. *"Did nothing"* and *"froze"* may have been one symptom; if the sound
  still does not follow the knob, that is a second defect and it needs its own
  report.

### ⚠ G. THE OTHER THREE

☐ **The mixer** hides and shows noticeably faster (110 ms rather than 260 ms).
  ⚠ The splash, the Settings modal and the theme swap must be **unchanged** —
  they keep the 260 ms signature deliberately.
☐ **Put a MIDI instrument on a track and DO NOT open a clip.** The virtual
  keyboard is there, and playing it makes a sound.
☐ With the same instrument selected and **nothing record-armed**, the pitch-mod
  knobs are above the keyboard. ⛔ Then pick an instrument that cannot be
  pitch-modulated (157 of the factory 248) — the knobs must be **absent**, not
  greyed.
☐ Detach the editor to its own window: the keyboard goes with it, and no note is
  left sounding.

### ⚠ H. THE PIANOS AND THE DC FIX — the library changed under you

☐ **Upright, Grand, Electric and Honky Tonk** now have the key strike you asked
  for. Judge them. ⚠ They were imported from `Freally MIDI Master` byte for byte;
  anything still wrong is an upstream fix, not a Wavelyne one.
☐ ⚠ **Every other sound changed very slightly too** — a DC blocker now sits on
  the voice output. It is a sub-20 Hz high-pass: A0 loses 0.5 dB, a bass low E a
  quarter of one. Listen to a low pad and a kick and say if you hear it.
☐ `Current Pad` (Factory Expansion 3) no longer sits at −0.26 DC.
☐ **2026-10-25 — the pianos ring a released note out** (Freally MIDI Master's
  2026-10-12 pianos, imported byte for byte; TASK-150D). On the Grand, the
  Acoustic and the Upright: one key, let go, plays its whole decay; the next
  strike damps what was let go, a key still held keeps sounding. ⛔ **Hold the
  sustain pedal on a MIDI keyboard, play a chord, let the keys go, lift the
  pedal: the chord stops.** No gate hears a damper fall. Also: an exported
  song that ends on a piano ends on silence, not a cut; a Staccato or Mute
  piano still damps at once; the Ivory Hall keys darken as they die.

---

## ▶▶▶ TEST THESE FIRST — 2026-09-05, the owner's eleven and TASK-101

⚠ **Written at the end of the session that built them.** Every one is gated; the
rows below are the parts a gate physically cannot reach.

### ⛔⛔ A. THE FOUR FACTORY EXPANSION SHELVES — 1,400 instruments

▶ *"you need to get the factory expansions from 'Freally MIDI Master' so i can
test them in my DAW"*, of *"those are Factory Expansions that I made last night"*.

☐ Browser home shows **Factory Expansion**, **Factory Expansion 2**, **3** and
  **4** as their own shelves, each counting **350**.
☐ **Instruments still counts 248.** ⛔ If it counts 1,648 the packs were poured
  into the folder a producer already knows, which is the one thing the shelving
  exists to prevent.
☐ Open a pack and press ▶ on a row — **it makes a sound.** All 1,648 one-shots
  were baked (231 MB); a silent row means one did not.
☐ Drag a pack instrument onto a MIDI lane and play it. ⛔ It must be the same
  sound the preview made.
☐ Save the project, reopen it: the pack instrument is still there.
☐ ⚠ **Judge the sounds.** They are the upstream's, imported byte for byte, and
  nobody in this repository has heard them. If a pack is disappointing that is a
  conversation with the upstream, not a Wavelyne defect.

### ⛔ B. THE 61 RENAMED EFFECTS

▶ *"you were supposed to rename the audio/midi effects to regular names, just not
the same as Ableton/FL Studio."*

☐ Every audio and MIDI effect now says what it is — `Plate Reverb`, `De-Esser`,
  `Step Arpeggiator`. Read the whole list and say which names are wrong; they are
  a judgement call and easy to change (`name:` only, never `type_id:`).
☐ ⛔⛔ **Open a project saved BEFORE today.** The devices must still be there with
  their settings and automation. `type_id` did not change, so they should be —
  but this is the one thing a rename can break and no test can prove it for a
  file on your disk.
### ⛔ B2. THE 14 RENAMED INSTRUMENTS — 2026-09-16

▶ **You answered the question this line used to ask.** *"change all the names for
my audio/midi effects plugins to regular names, just not the same as Ableton/FL
Studio, the same with anything else across my app that has to do with 'Kiln' or
anything like that."*

| was | is now |
|---|---|
| `Crucible` | `Modelled Synth` |
| `Flint` | `One-Shot Sampler` |
| `Armory` | `Multisampler` |
| `Bench` | `Pad Grid` |
| `Hammer` | `Percussion Sampler` |
| `Skin` | `Modelled Drums` |
| `Bronze` | `Modelled Cymbals` |
| `Sideband` | `FM Percussion` |
| `Quiver` | `Layer Rack` |
| `Outpost` | `Hardware Instrument` |
| `Ember` | `Track Replay` |
| `Filings` | `Granular Player` |
| `Muster` | `Section Player` |
| `Salvage` | `Folder Kit` |
| `Strum` *(an effect, not an instrument)* | `Chord Strummer` |

☐ Read the fifteen and say which are wrong. They are a judgement call and cheap
  to change — `name:` only, never `type_id:`.
☐ ⛔⛔ **Open a project saved BEFORE today, again.** Same reason as section B: no
  `type_id` moved, so every instrument must still be there with its settings and
  its automation.
☐ ⚠ **`Strum` was the only EFFECT that had to move**, because Live 12 ships a
  MIDI transformation called exactly that. The other 60 were already clear of
  both products.
☐ ⛔ **"Kiln" was NOT renamed, and that was a decision rather than a miss.** It
  exists only as *"Kiln Gong"*, one preset among the 1,648 in `factory/` — which
  is compared **byte for byte** against Freally MIDI Master's copy, so renaming
  there forks an imported library and breaks the promise that one `PresetId`
  renders the same sound in both products. Say if you want that fork anyway.

### ⛔⛔ C. A STEM DRAGGED OUT OF FREALLY MIDI MASTER — and it MUST be re-tested

▶ *"it did not play the audio clips at all."*

☐ Drag a stem from FMM onto empty ground in the arrangement. A track appears,
  named after the file, and **it plays**.
☐ ⛔⛔ **Then close Wavelyne, empty `%TEMP%`, and reopen the project.** The clip must
  still play. That is the actual fix — the file is now copied into
  `%APPDATA%\…\Wavelyne\Imports\` instead of being referenced where FMM left it.
☐ Drag several stems at once: they land end to end, not stacked.
☐ ⚠ Drag a file from your own sample library. It must **not** be copied — check
  `Imports\` stays empty for that one.

### ⛔ D. THE ROOM PANEL — TASK-101, and nothing has ever run it

☐ Open the Room panel. Press **Create a room code**.
☐ It says *"Preparing your code…"* for one to three seconds **and says why**.
☐ A code appears, beginning `WAVELYNE1`. ⛔ **"Treat this like a password" is on
  screen beside the copy button** — it contains your public IP.
☐ It says which STUN server answered. ⛔ If it says none was contacted while you
  are online, the gathering did not reach one.
☐ **Pull your network cable / turn off Wi-Fi and press it again.** It must end in
  a sentence within ~8 seconds and offer *Try again* — never spin.
☐ ⚠ **Nothing can be joined yet.** The answer half and the peer-3/4 relay are
  TASK-102; a code that nobody can paste in is expected today.

### ⚠ E. THE ARRANGEMENT AND THE DEVICE CARD

☐ Scroll right with the horizontal scrollbar over a long audio clip — the
  waveform must **move under the viewport**, not restart from the file's
  beginning.
☐ Zoom out to see a whole 3–5 minute song, and use the fit-to-song control.
☐ Toggle follow-playhead on and off and play: on, the view follows; off, it
  stays exactly where you left it.
☐ **Space** during playback stops and returns the playhead to where playback
  started; Space again plays from there. ⛔ Space during a RECORDING must still
  do nothing.
☐ A device card has **no Bypass button** — the dot at the top left is the only
  control, filled = on, hollow = bypassed.
☐ **Open** appears only on devices that genuinely have a bigger view.
☐ Add a plugin: the editor region switches to the **device rack**, not the clip.

---

## ▶▶ TEST THESE FIRST — seven things built 2026-09-04/05 that no gate can reach

⚠ **Written at the end of the session that built them.** Every one is gated in
CI; not one has been done by a person, and three of them are gestures a test
harness physically cannot perform.

### ⛔⛔ 0A. RIGHT-CLICK A CLIP AND CONVERT IT — TASK-099A

⚠ **Gated hard on both sides, and never once done by a person.** The analysis is
real DSP on real samples; what no gate can tell you is whether the *result is
musically usable*, which is the only question that matters here.

| | Do this | Expect |
|---|---|---|
| ☐ | Record or drop a **monophonic** part — a sung line, a bass, a single-note synth | An audio clip on an audio track |
| ☐ | **Right-click it** | One menu entry: *Convert to MIDI* |
| ☐ | Choose it | A bar that **moves and shows a percentage**, then a pattern on a **new MIDI track** beside it |
| ☐ | Listen to the pattern | The notes are the notes. ⚠ Expect it to be imperfect; expect it not to be nonsense |
| ☐ | Press **Ctrl+Z once** | ⛔ The pattern **and the new track** both go away. One press |
| ☐ | Right-click a **drum loop** and convert it | ⛔ A refusal saying nothing in it could be read as notes — **never an empty pattern** |
| ☐ | Put an instrument on a MIDI track, add a **reverb** after it, right-click a pattern → *Render to audio* | An audio clip beside it that **has the reverb on it**, and a line naming the instrument and the effect |
| ☐ | Take the instrument off the track and render again | ⛔ It says the track had no instrument and names the one it used instead |
| ☐ | Put **Flint** (a sampler) on the track and render | ⛔ A refusal naming Flint — **never two seconds of silence** |
| ☐ | Switch the reverb off with its purple dot and render again | The new clip is dry |

### ⚠ 0B. THE ROOM SIDECAR IS ALIVE IN THE SHIPPED BUILD — TASK-099

⚠ **There is no room UI yet** (TASK-101), so this is checked from the built
application's own console or by watching the process list — and it matters
because a sidecar missing from the installer is exactly how the plugin host
shipped broken for a whole phase.

| | Do this | Expect |
|---|---|---|
| ☐ | Install a **release build** and look beside the executable | `wavelyne-room.exe` is there, next to `wavelyne-hostproc.exe` |
| ☐ | Launch Wavelyne and open Task Manager | ⛔ **No `wavelyne-room` process**, because nobody has opened a room |
| ☐ | ⚠ Watch for a **Windows Firewall prompt** at launch | ⛔ There must not be one. That is the whole reason this is a pipe |
| ☐ | Close Wavelyne with a room open (once TASK-101 lands) | No `wavelyne-room` process is left behind |

### ⛔⛔ 1. DRAG A FILE OUT OF EXPLORER AND ONTO THE ARRANGEMENT — TASK-049

▶ **This is the one that matters most.** The feature has been ticked and
unchecked **twice** over code that could not fire in a real window, and jsdom
cannot drag a file out of Explorer.

| | Do this | Expect |
|---|---|---|
| ① | Drag a `.wav` from Explorer over the arrangement, **without letting go** | A band lights across the lane under the pointer, with a line where it would land |
| ② | Move it over a **MIDI** lane, still holding | ⛔ The band goes **dashed and red**, and the line disappears — it will not land there |
| ③ | Let go over the MIDI lane | ⛔ **Nothing happens.** No clip, and **no new track** |
| ④ | Let go over an **audio** lane | The clip lands where the line was, with its waveform |
| ⑤ | `Ctrl+Z` | It goes away in ONE press |
| ⑥ | Drag **three** `.wav` files at once onto an audio lane | Three clips, end to end — and **one** press of `Ctrl+Z` removes all three |
| ⑦ | Drag a `.mid` onto empty ground **below the last track** | A **MIDI track appears, named after the file**, with the notes in it |
| ⑧ | Open that clip in the piano roll | ⛔ The notes are at the **project's** tempo, not the file's |
| ⑨ | Drag a `.pdf` anywhere on the arrangement | ⛔ Refused, drawn as a refusal, nothing lands |
| ⑩ | Detach the arrangement to its own window (panel button) and drop into **that** | It lands there. ⚠ And a drop over the **mixer's** window lands nothing |

### ⛔ 2. THE DEVICE FACES — TASK-101

| | Do this | Expect |
|---|---|---|
| ① | Open `Whetstone`'s panel, then `Ceiling`'s | ⛔ **They do not look the same.** The EQ draws a curve; the limiter draws a bar with `0.0 dB` beside it |
| ② | Play something loud through `Ceiling` | The bar moves and the number counts — it is the reduction the DSP applied |
| ③ | Open `Runner` (a note effect) | ⛔ No picture at all, and the panel is **narrower** |
| ④ | Open `Whetstone` again | ⛔ It is **wider** than `Ceiling`'s |
| ⑤ | Open `Triode` | ⚠ **No picture yet, and that is correct** — its transfer curve is declared and the measurement is not built. It must not draw an invented shape |

### ⛔⛔ 3. GROUPS, AND THE ONE DOT — TASK-102

| | Do this | Expect |
|---|---|---|
| ① | Put four audio effects on a track | Four cards |
| ② | Tick the **first and third** cards | A **Group** button appears in the rack header |
| ③ | Press it | ⛔ The two you ticked **move together** under one header — the second effect is now below them |
| ④ | Press the group's **dot** | ⛔ It goes hollow, the name is struck through, and **you can hear both of those devices stop** |
| ⑤ | Press it again | Both come back |
| ⑥ | Bypass ONE device inside the group with its own dot, then switch the group off and on | ⛔⛔ **The one you bypassed is still bypassed.** This is the whole reason the group's switch is its own thing |
| ⑦ | Press the fold arrow | The cards vanish; **the header stays** |
| ⑧ | Press **Ungroup** | The header goes and all four devices are still there, in order |
| ⑨ | Save the project, close Wavelyne, open it again | ⛔ The group is still there, still named, still folded if you left it folded |

### ⛔ 4. DRAG A DEVICE FROM THE BROWSER INTO THE RACK — TASK-103D

⚠ `pickUpPlugin` had **zero callers** until now; this gesture has never worked in
the shipped app.

| | Do this | Expect |
|---|---|---|
| ① | Select a MIDI track. Drag `Chamber` from Browser ▸ Audio Effects toward the rack | The gaps between cards light as you cross them |
| ② | Hover a gap **before** the instrument | ⛔ It says why it will not take it, **before** you release |
| ③ | Release on a gap **after** the instrument | It lands **in that gap**, not at the end |
| ④ | Press and release without moving | ⛔ It selects the row — it does **not** add anything |

### ⛔ 5. WINDOWS EXCLUSIVE AUDIO — TASK-097B

| | Do this | Expect |
|---|---|---|
| ① | Settings ▸ Audio → choose **Exclusive**, play something | ⛔ Sound, and the panel says *"the stream opened exclusively"* |
| ② | With it playing, play a YouTube video | ⛔⛔ **The browser is silent.** That is what exclusive means — if you can hear both, the panel is lying |
| ③ | Switch back to **Low latency, shared**, play both | ⛔ Both make sound |
| ④ | Choose Exclusive while another application already holds the device | ⛔ It falls back to a **working** stream and says the machine refused — never silence |
| ⑤ | Measure the round trip in all three modes (§ the loopback row below) | Exclusive should land in the 3–10 ms envelope |

---

## ▶ FIRST THING NEXT SESSION — one gate did not finish

⚠ **Written 2026-09-04 at the end of the Phase 8 closeout, because it exists
nowhere else.** Everything is committed and pushed (`d47fa36`, `[skip ci]`,
verified to have started no CI run), but the final composite `ci:local` run over
that commit was **stopped before it completed** — the owner asked to commit at
that moment, and the runner mutates the working tree, so leaving it going through
a commit risks capturing a half-regenerated `src/bindings/`.

⛔ **What that does and does not mean.** Every gate it wraps was run directly and
was green over this exact code: 2601 cargo tests across 79 targets, `cargo clippy
--workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, typecheck,
ESLint, Prettier, the full vitest suite, the 18-locale gate, and a complete green
`ci:local` (19/19 plus both slow gates) over the commit *before* the review
fixes. What was **not** re-run as one sequence is the composite, over the review
fixes themselves.

▶ **So: run `npm run ci:local` first thing.** It is about seven minutes and it
is step 7 of the Definition of Done. If it is green, Phase 8's local evidence is
complete and only step 11 (real GitHub CI, `disabled_manually`) is outstanding.

---

## ⛔⛔ TOP OF THE LIST — MixSir has never been run by a person

▶ **Superseded 2026-11-04 by TASK-437** (MixSir paired and shipped): the run to do is the *MixSir with a real phone* row at the top of this file (`v0.16.0`). This section is the September record, kept as it was.

⚠ **Added 2026-09-02 at the owner's request.** This sits above everything below
it because it is the largest thing in the build that **no gate can reach** and
**nobody has ever done once**.

▶ **What is proven, and it is only this:** `the_sidecar_actually_serves` spawns
the shipped `wavelyne-mixsir` binary, feeds it a real framed payload on `stdin`, and
makes real HTTP requests against the port it opens — the page is served without a
token, everything else is refused with 403 without one, a real `RIFF` WAV comes
back, and a real MP3 that is smaller than it. ⛔ **All of that happens on
loopback, on the build machine.** The product is *a phone, on the same network,
playing the song*, and nothing has ever tested that.

⛔ **It is also not finished.** Before any of the rows below can be run, the
application half has to exist: nothing in `src-tauri` spawns the sidecar,
`wavelyne_app::bounce` has **no caller**, and there is no QR under Settings ▸
Collaboration. See `HANDOFF.md` — including **why you must not wire it by adding
`wavelyne-link` to `src-tauri`** (it trips a firewall prompt at DAW launch).

### The run, in order — every row is `☐`

| | Step | Result |
|---|---|---|
| ① | Arrange something with **more than one track** and bounce it | ☐ |
| ② | Open Settings ▸ Collaboration — **is there a QR at all?** | ☐ |
| ③ | **Scan it with a real phone** on the same Wi-Fi | ☐ |
| ④ | **Does the mix play?** And does it sound like the DAW does? | ☐ |
| ⑤ | Move a **fader on the phone** — does the desktop's mix follow? | ☐ |
| ⑥ | **Reassign an instrument** from the phone (one of the 248) | ☐ |
| ⑦ | ⛔ **Is that reassignment UNDOABLE at the desk?** § F-08's whole rule — a phone that damages a session is not a feature | ☐ |
| ⑧ | **Download the `.mp3`**, then the `.wav`, to the phone | ☐ |
| ⑨ | **Share one** with somebody — the point of the feature (§ 0: the download IS the product) | ☐ |
| ⑩ | ⛔ **Close the DAW.** Does the phone stop being served? | ☐ |
| ⑪ | Present a **wrong token** five times — does the session close? | ☐ |

⚠ **Row ⑩ is the security story, not a nicety.** The sidecar exits when its
`stdin` reaches end-of-file, so there must be **no orphaned process holding a
port open** after the application is gone. A phone that can still pull a song off
a closed laptop is a defect, and only this row can find it.

⚠ **Row ④ is the one a test can never approximate.** Encoding correctness is
gated; *sounding right* is not. Listen for the mix balance matching the desk, and
for MP3 artefacts at 192 kbps CBR on cymbals and reverb tails.

⚠⚠ **The web app cannot do any of this yet, and may never do it this way.** A
browser tab cannot bind a listening socket, so MixSir does not port — it needs
either the TASK-197 bridge to serve it or a relay, and the relay is a charter
question before it is an engineering one. `HANDOFF.md` has the table. **Do not
tick these rows against a web build.**

---

## ⛔⛔ PHASE 8 — FOUR THINGS ONLY YOU CAN TEST, AND ONE OF THEM IS HUGE

⚠ **Overnight of 2026-09-02 → 03.** ⛔ **Row ① is the most valuable hour you can
spend on this product.** Everything else here is a feature; that one is a claim
that was false for two whole phases.

| # | What to do | Why it matters |
|---|---|---|
| ① | ⛔⛔ **Put a real VST 3 or CLAP on a track and listen.** Load one from § C, drag it onto a track's chain, and play something through it. | **No hosted plugin had ever processed a block of audio in this product.** It loaded, activated, reported its latency and opened its window — and the signal went straight past it. You were hearing the track *without* your plugin on it. This is the fix, and nothing but your ears can confirm it. |
| ② | ⛔ **Put the plugin BEFORE a stock device, then after it, and hear the difference.** | The chain is one ordered list now. If the two orders sound the same, the order is being lost. |
| ③ | ⛔ **Unload the plugin mid-playback**, and **unplug your interface and plug it back in** while a plugin is loaded. | Two paths that rebuild the render plan out of sight of the UI. A plugin that goes silent after either is the defect coming back through a door with no gate on it. |
| ④ | ⛔⛔ **"MIDI From", end to end.** Put an arpeggiator or a chord device (Freally MIDI Master, or any note-emitting plugin) on track 1. Put an instrument on track 2. In track 2's mixer strip, set **MIDI From → track 1**. Play. | You should hear track 2's instrument playing track 1's arpeggio. ⚠ **Listen for timing**: the notes should be dead on, not a hair late. A block behind is 2.7 ms and it is felt rather than heard. |
| ⑤ | ⛔⛔ **Arm track 2 and press record.** Stop. | The arpeggio should land as a **clip you can open and edit**, and **one press of undo** should remove both the clip and the pattern behind it. Two presses means the take is landing as two operations. |
| ⑥ | ⛔ **Settings ▸ Audio.** It exists now. Choose your interface. Change the mode. Read the line under the pickers. | That tab drew an empty body for eight phases. ⚠ **The line under the pickers is the point** — it says which mode you *got* and *why*, which is not always what you asked for. ⛔ **UPDATED 2026-09-04: low latency IS built now** (TASK-097C, `IAudioClient3::InitializeSharedAudioStream`), and on this machine both endpoints answer **480 frames at 48 kHz**. So the honest reading has flipped: the panel saying *"low latency is not built"* is now the stale answer, and what you should check is that the mode it names matches the period it names. |
| ⑦ | ⚠ **Record a take with a note still held down when you press Stop.** | That last note should be in the clip, running to the end. A take that loses its final chord is the commonest way this goes wrong. |

### ▶ ADDED 2026-09-04 — the plugin editors, the transport, and the lane rules

⚠ **The step-by-step version of these, with the exact buttons, is
`Live-To-Do-Now.md` § 0A.** This table is the durable record; that file is the
one to read with the app open. ⛔ **They are the same ten checks, and they are
listed in a different order** — § 0A groups by where you stand in the app, this
groups by what broke. If you change one, change the other, or this file starts
lying the way row ⑥ just did.

| # | What to do | Why it matters |
|---|---|---|
| ⑧ | ⛔⛔ **Put a tempo-synced delay on a track, set a loop, play — then JUMP the playhead to a much later bar** and let it loop a few times. | **This is the one I most want run and can least verify.** VST 3's sample-accurate clock was a free-running counter rather than the playhead, so it agreed until the first relocate and then disagreed **permanently, by exactly the distance jumped**. It looked perfect until you looped. |
| ⑨ | ⛔ **Set the project to 7/8** and use anything that syncs to **bars**. | The meter handed to plugins was hardcoded four-four, and the bar always claimed to start at the top of the song. |
| ⑩ | ⚠ **Start a count-in and watch a plugin that shows loop state.** | A count-in never loops, but the code that told plugins re-spelled the rule without that arm, so they were told the loop was active during it. |
| ⑪ | ⛔ **Rescan your plugins and WATCH THE SCREEN.** | No console windows should flash — it used to open one per plugin. And the list should **fill as they are found**, not all at the end. |
| ⑫ᵃ | ⚠ Look at any **track header** in the arrangement. | It must say **MIDI** or **AUDIO** in a word beside the name. The badge was a 12 px glyph behind `aria-hidden`, which told a screen reader nothing and a new producer very little — and the question it answers is *which effects can I put here*. |
| ⑫ | ⛔ Select an **audio** track, then a **MIDI** track, with Browser ▸ Plugins open. | The audio lane must not list instrument or note-effect plugins, and it must re-read **the moment you click the other track**. |
| ⑬ | ⚠ Browser ▸ **MIDI Effects** with an **audio** track selected. | A notice should appear — and **the list must still be there**. Emptying it was explicitly ruled out. |
| ⑭ | ⛔ With one instrument on a MIDI track, **drag** a second one onto the rack. | It must **replace**, in place, effects undisturbed, one press of undo restoring the old one **with its settings**. ⚠ Try double-click too: both paths must agree, and the drag used to refuse outright. |
| ⑮ | ⚠ Open a plugin whose name doubles (e.g. `‹vendor› 8BIT/1 - ‹vendor› 8BIT`). | The **browser row and the window caption must match**. Only the caption was collapsed before, so you could not tell which row a window came from. |

⛔⛔ **NOT BUILT — do not go looking.** Per-device faces (TASK-101: a Limiter
that looks unlike an EQ) and producer-defined device groups (the grouping half of
TASK-102). Saving a whole chain as a preset **does** work. The rack's current
"groups" are three fixed domain headings, which is a different idea.

⛔ **What I could NOT test, and it needs your browser.** The web go/no-go
(TASK-098A) is measured except for one step: running the DSP inside a real
`AudioWorklet`. The page is written and ready —

```
cd "C:/Users/miken/Desktop/Havoc Software/ronin-phase-8"
cargo build --release --target wasm32-unknown-unknown --manifest-path web/spike/Cargo.toml
node web/spike/serve.mjs
```

— then open `http://127.0.0.1:8177` and click the page. It should report a peak
above zero and say the DSP renders audible sound in an `AudioWorklet`. ▶ Read
`web/spike/README.md` first; the two numbers that decide the web app are in it,
and one of them is a warning.

---

## ▶▶▶ START HERE — what changed while you were asleep

⚠ **Overnight of 2026-08-29 → 30.** In rough order of what is worth your time:

| ① | **The plugin bug you reported is fixed** — and it was much worse than a rescan failing. `wavelyne-hostproc.exe` **was in no installer at all**, so no plugin could ever load in a released build. → § C |
|---|---|
| ② | **The metre label you spotted is fixed** — the label and its status-bar hint were transposed in all eighteen languages. → walkthrough step 10 |
| ③ | **Modals now blur the session behind them**, as you asked. → walkthrough step 15 |
| ④ | **Fifteen more devices** — the roster is **69 of 75** built, from 54. → § B, and all fifteen are listed |
| ⑤ | **A ⚄ button on the arrangement toolbar.** Six devices draw their randomness from the project seed and **nothing could change it** until now. → § B, `Revoice` |
| ⑥ | **Two things this list wrongly said were missing are actually there**: the virtual keyboard, and sounding a note by clicking it. → § F |
| ⑦ | **A preview player under the File Explorer.** Click one of Wavelyne's own devices and hear it; point it at a folder and hear your samples. → § G |

⛔ **The single most valuable thing you can do** is § C — load a real plugin
from a real installer. That path has never once been driven by a person, and it
is the one this build claims to have fixed.


---

## ▶▶▶ HOW TO TEST `v0.4.0` BY HAND — driven, boxed and captioned

⚠ Written by `scripts/live-to-do.mjs` on 2026-09-03T19:01:18.189Z, by
launching `target/release/freally-ronin.exe` and driving it. Every figure is a
real screenshot of that binary, and **every red box is drawn from the**
**element's own bounding box** — so a box cannot point at the wrong thing.

⛔ **Do these in order.** Each step names exactly what to look at.

### 1. The window opens

![The window opens](private/live-to-do/01-window.png)

⛔ **Look for:** The title bar reads **Freally Wavelyne v0.4.0**. If it says any other version, the build is stale.

### 2. The transport is stopped

![The transport is stopped](private/live-to-do/02-transport.png)

⛔ **Look for:** The status region reads **Stopped** and **No track is armed**.

### 3. Press play

![Press play](private/live-to-do/03-playing.png)

⛔ **Look for:** It reads **Playing**, and the position counter is moving. The playhead crosses the ruler.

### 4. Press stop twice

![Press stop twice](private/live-to-do/04-stopped.png)

⛔ **Look for:** The first stop halts it where it is; the second returns to **1.1 • 0:00.0**.

### 5. The status bar

![The status bar](private/live-to-do/05-status-bar.png)

⛔ **Look for:** The right end names your output device, the sample rate and **0 dropouts**. A rising dropout count is the number to report.

### 6. The File Explorer finds Wavelyne’s own devices

![The File Explorer finds Wavelyne’s own devices](private/live-to-do/06-explorer.png)

⛔ **Look for:** ⛔ The list under the boxed filter must show **Vise · Wavelyne · Add**. If it is empty, the sixty-nine stock devices are unreachable again — that is the defect this build fixed, and it has shipped six times. ⚠ **You will also see a `Set aside` list of old `os error 2` failures.** Those are remembered from the scan cache written before this build; they clear the first time you press **Rescan** (the next step). They are history, not a live failure.

### 7. The whole roster is there

![The whole roster is there](private/live-to-do/06b-roster.png)

⛔ **Look for:** Scroll the list. **Sixty-nine** devices say `Wavelyne`, and six more appear greyed with no controls — `Quarry`, `Herald`, `Bevel`, `Hardware Instrument`, `Track Replay` and `Folder Kit`. Each has a written reason in the changelog.

### 8. Rescan for plugins

![Rescan for plugins](private/live-to-do/06c-rescan.png)

⛔ **Look for:** ⛔⛔ **THE ONE TO WATCH.** Before this build the scan stopped with *"plugin not found: …wavelyne-hostproc.exe: The system cannot find the file specified. (os error 2)"* for every plugin you own, because the sandbox binary was never built into the release and never packaged into an installer. It should now find your VST3 and CLAP plugins. **If any red error text appears, copy it.**

### 9. The mixer

![The mixer](private/live-to-do/07-mixer.png)

⛔ **Look for:** One strip a track and a master. Drag a fader: the number under it moves with your hand.

### 10. The arrangement toolbar

![The arrangement toolbar](private/live-to-do/08-toolbar.png)

⛔ **Look for:** ⛔ **The boxed control is the time signature.** Its label must read **Metre** — one word. If a whole sentence is drawn there, the label and its hint are transposed again.

### 11. Hover the time signature

![Hover the time signature](private/live-to-do/09-metre-hint.png)

⛔ **Look for:** The **status bar** now explains it: *the project’s time signature — how many beats a bar has, and what a beat is worth.* That sentence belongs down there and nowhere else.

### 12. Add a device to a track

![Add a device to a track](private/live-to-do/09b-device-added.png)

⛔ **Look for:** Open **Editor → Device rack**. The device you added is there with its own controls, and every knob shows a readout in the device’s own units. ⛔ Move one: the number under it must move with your hand, not jump.

### 13. The File Explorer, and what is in it

![The File Explorer, and what is in it](private/live-to-do/13-browser-home.png)

⛔ **Look for:** ⛔ **The boxed list is the home screen** — Instruments, Audio Effects, MIDI Effects, Plugins, each with a ›. Under it, **Add folder**, and under that the folders you have added **by name**. ⚠ The ← and → above go back to these categories and forward into the folder you were last in.

### 14. Inside a category

![Inside a category](private/live-to-do/14-browser-place.png)

⛔ **Look for:** Every instrument Wavelyne has, alphabetically, each with **Add**. ⛔ A ▶ appears **only** where there is something to hear — an effect has no voice at all. Six of these sound as they are; the rest are samplers, and their ▶ tells you so. ⚠ Press ← to come back to the categories.

### 15. The preview player, below the File Explorer

![The preview player, below the File Explorer](private/live-to-do/15-preview-player.png)

⛔ **Look for:** ⛔ **A waveform of what you are hearing**, the played part on a different ground, a playhead crossing it, and **seconds / total seconds**. ⚠ **Click anywhere on the waveform** and it plays from there; drag along it to rub through the sound.

### 16. The transport under the waveform

![The transport under the waveform](private/live-to-do/16-preview-transport.png)

⛔ **Look for:** ▶ / ❚❚ then ■ (stop rewinds; pause holds), ◀ and ▶ for backwards and forwards, ⟳ for loop. ⛔ **Press ⟳ twice** — it must turn *off* again.

### 17. A track header

![A track header](private/live-to-do/12-track.png)

⛔ **Look for:** Click **R** to arm. The status region changes to **Records into …** and names the track.

### 18. Settings

![Settings](private/live-to-do/17-settings-button.png)

⛔ **Look for:** Open it — the boxed button. ⛔ **The DAW behind the dialog must be blurred**, not merely darkened. If you can read the arrangement through it, the backdrop filter is not applied.

### 19. The settings dialog, over a blurred session

![The settings dialog, over a blurred session](private/live-to-do/18-settings-open.png)

⛔ **Look for:** Every section in the left column opens. **Audio** is the one to check first — it should let you choose a device and a buffer size.

## ▶▶▶ WHAT THE DRIVEN WALKTHROUGH CANNOT REACH — do these by hand

⛔ **Everything above was driven by a script and is therefore proven.** These
are the ones a script cannot do: they need a real sound card, real plugins, a
real camera and a real installer. ⚠ **This is the list that has found every
defect worth finding in this project** — six of them, each with a green suite
behind it.

### A · Sound actually comes out

1. **Arm a track** — click **R** on `Vocal`. The status region must change to
   **Records into Vocal**.
2. **Add `Modelled Synth`** to the `Keys` track from the File Explorer, open the piano
   roll, draw four notes and press play.
   ⛔ **You should hear them.** If you see the playhead move and hear nothing,
   that is the report.
3. **Move a knob while it is sounding.** The sound changes *and* the readout
   under the knob changes with your hand. A readout that jumps in steps while
   the sound glides smoothly is two different numbers, which is the defect
   `every_control_round_trips` exists to prevent.
4. **Watch the dropout counter** in the bottom right for a whole minute of
   playback. ⛔ **It must stay at 0.** A rising count is the single most
   important number in this build.

### B · The devices built since you last tested

⚠ **All fifteen of them**, new on 2026-08-30, each with a specific thing to
listen for. Add it to a track, play something through it, and check the one
line. ⚠ The last six are the ones from the `d44ed4d` commit — they have never
been in a build you ran either.

| Device | Put it on | ⛔ Listen for |
|---|---|---|
| `Granular Player` | any audio clip | A grain cloud. **Turn `Density` from 40 to 200 — it must not get louder.** That was a 14 dB bug. |
| `Armory` | a MIDI track | Load different samples into `Zone 1 RR 1`–`RR 8`. Play the same key eight times: **eight different samples**, not one. |
| `Sift` | a noisy recording | Arm `Learn`, play two seconds of the noise alone, disarm, play the take. **The noise drops and the voice does not.** |
| `Yield` | a MIDI track, before the instrument | Set `Watch 1` to the bass's channel. Play a part in the bass's register: **notes jump by an octave, never by a semitone.** |
| `Press` | a MIDI track | Needs an MPE controller to be interesting. Without one, check it passes notes through unchanged. |
| `Ply` | a vocal | Set `Source Track` to a chord track. **The harmony follows the chord**, and the voice does not turn into a chipmunk an octave up. |
| `Rein` | any track | Set `Source Track` to a busy MIDI part, `Target A` to `Cutoff`. **The filter is performed by the part**, and it moves *on* the note rather than after it. |
| `Section Player` | a MIDI track | `Players` 2 → 12. **It gets wider and more human, not just louder.** |
| `Layer Rack` | a MIDI track | Set `Chain 1 Key High` to 60 and `Chain 2 Key Low` to 60, give them different engines. **Two instruments split at middle C**, with no doubled note at the seam. |
| `Flint` | a MIDI track | Load one sample. Set `Loop Mode` to a looping setting and hold a key: **it sustains instead of stopping.** Move `Transpose` ±12: an octave, not a stutter. |
| `Hammer` | a MIDI track | Load a kick. `Pitch Env` up, `Pitch Env Time` short: **a classic 808 drop.** `Drive` up must add grit without a click at the attack. |
| `Bench` | a MIDI track | Load different samples into `Pad 1` and `Pad 2`. Play from `Root Note` upward: **each pad is its own sound.** Set `Pad 2 Choke` to pad 1's group: **pad 2 cuts pad 1 off**, which is how a hi-hat works. |
| `Revoice` | a MIDI track, before the instrument | Hold a three-note chord. **It comps a pattern instead of a pad.** Move `Seed`: a different pattern. ⛔ Press the ⚄ button on the arrangement toolbar: **also a different pattern** — that button had no effect at all before this build. |
| `Tread` | a MIDI track, before the instrument | Arm `Capture` over a take you played by hand, disarm, then put it before a stiff quantised part. **The stiff part starts breathing like the one you played.** `Timing Amount` at 0 must be identical to bypassed. |
| `Weave` | a MIDI track, before the instrument | Play block chords that jump around. **The top line moves by step, not by leap.** With `Parallel Check` at `Both`, no two voices should move in parallel fifths or octaves. |

### C · Your plugins ⛔ THE BIG ONE

▶ **This is the defect that made Phase 6 dead in every installer.**
`wavelyne-hostproc.exe` was never built into the release and never packaged, so
every VST3 and CLAP failed with `os error 2`. It is fixed, and this is how you
confirm it.

1. **Settings → Plugins → Rescan.** ⛔ **No red error text.** Before this build
   every plugin you own produced *"plugin not found: …wavelyne-hostproc.exe: The
   system cannot find the file specified. (os error 2)"*.
2. **Load one of the ‹vendor› plugins.** It should appear in the browser and
   open its own editor window.
3. **Load `Freally MIDI Master` (.vst3 and .clap)** and **`Freally Secretarium`.**
   ⛔ These are the ones that matter most — they are yours.
4. **Kill the plugin's process** from Task Manager while it is loaded. The
   device should grey out and the session should keep playing. That is the
   whole reason hosting is out of process.

### D · The installers ⛔ THE PART THAT WAS NEVER TESTED

▶ Both installers now carry the sandbox binary. **Neither has ever been
installed on a clean machine**, which is step 3 of the end-to-end release build
and the one that has never been done.

1. `target/release/bundle/msi/Freally Ronin_0.3.0_x64_en-US.msi`
2. `target/release/bundle/nsis/Freally Ronin_0.3.0_x64-setup.exe`

For each: **install it, launch it cold, and do section C again from the
installed copy** — not from `target/release`. ⛔ Running the dev build is not
this step, and that is exactly how the missing sandbox survived a whole phase.

Then **upgrade over it** with the same installer and confirm your settings
survive, and **uninstall** and confirm nothing is left but your own projects.

### E · The camera, with everything else running

▶ **Your instruction, 2026-08-29:** *"i need to ensure that my DAW does not have
the ability to use my camera at the same time as my 'Freally MIDI Master' or
another app."*

⛔ **This is not built yet and it is on the list.** Wavelyne does not touch the
camera at all today, so there is nothing to fight over — but the moment the Room
does, this is the test: **OBS Studio, Freally MIDI Master and Freally Wavelyne all
open at once**, and no two of them holding the camera.

### G · The preview player ⛔ NEW, AND THE PART WITH A KNOWN DEFECT IN IT

▶ *"A preview player of the stock instrument in its best note … of the samples
from folders as well … below the File Explorer."* It is there now. **Open the
File Explorer and look underneath the plugin list.**

1. **Click the ▶ beside one of Wavelyne's own devices** — `Crucible` is the one to
   start with. ⛔ **You should hear a held note of about two and a half
   seconds**, and a waveform should draw. The ground behind it turns purple as
   it plays, a playhead crosses it, and the readout counts **seconds / total
   seconds**.
2. **Press ■ then ▶ again.** Stop rewinds — pressing play starts it from the
   beginning, not from where it stopped.
3. **Press ⟳, then play.** It loops. ⛔ **Press ⟳ again: it must stop looping.**
   A loop you cannot get out of is the failure this one is watched for.
4. **Press ◀.** It plays backwards. **Press ▶ (the second one):** forwards
   again. ⚠ The playhead still runs left to right either way — that is
   deliberate, it means "how far through".
5. **Click `Muster`.** ⛔ **This is the ensemble case you asked about**: about
   three and a half seconds, and you should hear the *spread* between the
   players rather than one wide player. If it sounds like one instrument, the
   timing and tuning spread is not reaching the section.
6. **Click `Skin`, then `Bronze`, then `Sideband`.** Short, short, and a bell
   left to ring. All three should sit at **roughly the same loudness** as
   `Crucible` — see the defect note below for why that is worth checking.
7. **Click `Flint` or `Armory`.** ⛔ **It must say it needs a sample**, in a
   sentence, and the transport must be greyed out. It must **not** play
   silence.
8. **Press *Choose folder*, pick a folder of `.wav` samples.** Folders come
   first, then audio files; other file types are not listed because they cannot
   be decoded. **Click a sample: it plays, with its own waveform.** Everything
   in steps 2–4 works on it too.
9. **Try to leave the folder you chose.** You cannot — *Up* stops at the root
   you picked. That is the security boundary, not a bug.

#### ⛔⛔ The defect this feature found, which is NOT fixed

**Nothing in Wavelyne had ever measured an instrument's output level**, and three
devices are badly out. At their defaults, at 48 kHz:

| device | raw peak | dBFS | |
|---|---|---|---|
| `Skin` | 52.85 | **+34** | clips hard on any track |
| `Bronze` | 12.04 | **+21** | clips |
| `Crucible`, `Quiver`, `Muster` | ~0.31 | −10 | healthy |
| `Sideband` | 0.05 | **−26** | 36 dB quieter than `Skin` |

⚠ **The `Level` trims are working** — `Skin` defaults to −6 dB. The modelled
voices underneath are simply not calibrated. **The previews are level-matched**
so you can compare them, which hides it in the browser — but **put `Skin` on a
track and play it and you will hear it clip.**

⛔ **This is your call, which is why it was not fixed.** Retuning three shipped
devices changes every project that already uses them. If you want it done, say
so and it is a contained piece of DSP work; a test currently asserts the *broken*
state so nobody can quietly change it without updating the record.

### F · What is NOT in this build — and two things that now ARE

⚠ So you do not spend time looking for it:

1. **The File Explorer is still the plugin browser**, not the folder-navigating
   explorer with Audio Effects / Instruments / MIDI Effects / Plug-Ins in
   alphabetical order. That is Phase 8.

⛔ **Two items that stood here are now wrong, and they are worth a test each**
— this list said them before the seams landed, and a stale "not built" note is
how a finished feature goes unlooked-at:

2. ✅ **The virtual keyboard and the macro row ARE mounted.** `Keyboard` renders
   at the foot of the editor and draws `MacroRow` inside it. **Open an editor and
   look at the bottom of the panel.** Move the octave with a key held down: the
   held note must stop — that is a deliberate all-notes-off, ported from Freally
   MIDI Master, and a stuck note there is a bug.
3. ✅ **A gesture DOES sound a note now.** Clicking a key calls `note_play` and
   releasing calls `note_release`, straight through to the audio engine.
   **Put an instrument on a track, select it, and click the keyboard: you should
   hear it with the transport stopped.** Drag across the board — each key
   re-triggers, and no note is left hanging when the pointer leaves the window.
   ⚠ A hardware MIDI controller still has nothing wired to this path; that half
   is genuinely not built.

---

## ▶▶▶ ⛔ IF `cargo test` FAILS WITH `LNK1104`, IT IS NOT YOUR CODE

▶ **Stopping a `cargo test` leaves the test binary running**, and a running test
binary holds its own `.exe` open. The next build cannot overwrite it and the
linker says:

```text
LINK : fatal error LNK1104: cannot open file
  …	arget\debug\deps	he_gate_suite-<hash>.exe
```

⚠ It then cascades: every later gate reports `exit 3221225794` (a DLL that could
not initialise) or ``npx` is not on PATH`, which look like a broken machine and
are not. **Three `ci:local` runs were lost to this before the cause was found.**

⛔ **The fix, before re-running:**

```powershell
Get-Process | Where-Object { $_.Path -like "*Freally Wavelyne	arget*" } | Stop-Process -Force
```

⚠ The long tests are the ones this bites — `the_gate_suite` and `audio_thread`
both run for a minute or more, so they are the ones still alive when a run is
interrupted.

## ▶▶▶ THE RELEASE BUILD — what was produced, and what still needs a clean machine

⚠ **Rebuilt at `v0.4.0` on 2026-09-05, tagged `v0.4.0` at `feb88db`.** Steps 1,
2 and 7 of `THE END-TO-END RELEASE BUILD` are done here. Steps 3–6 — install,
launch, upgrade, uninstall — need a machine that is not this one, and they are in
§ D of the hand-test list above.

### Step 1 · every bundle built

`npm run tauri:build`, which runs `scripts/build-hostproc.mjs` first so **both**
sidecars are staged before the bundler looks for them. ⚠ `CARGO_BUILD_JOBS=2`,
because another product was building on this machine at the same time — see
HANDOFF § C3.

### Step 2 · each artifact exists, is non-trivial, and carries the version

| Format | File | Size | SHA256 |
|---|---|---|---|
| **MSI (WiX)** | `Freally Ronin_0.4.0_x64_en-US.msi` | 58,319,552 bytes | `38C009A5A985F382CEFAC55CFBEDD0D468C4D10D80C4BA9CAEB6A423044BE772` |
| | ✅ **both** sidecars present **by name**: `wavelyne-hostproc`, `wavelyne-room` | | |
| **NSIS** | `Freally Ronin_0.4.0_x64-setup.exe` | 49,121,448 bytes | `52E3962277E284A09E1A9656A76879F170654756477BBFEC7E5BA26A586D0EF7` |
| | ⚠ **no name search is possible** — see below | | |

⛔⛔ **THE OLD SIZE-DELTA ARGUMENT FOR NSIS NO LONGER WORKS, AND SOMETHING BETTER
REPLACES IT.** At `v0.3.0` this table said the NSIS payload's sidecar was shown
by the bundle growing ~140 KB. ⚠ That reasoning is dead: the bundles are now
**eight times larger**, and it is the audio rather than the code — **248 instrument
one-shots and 418 drum-kit files, 66.6 MB on disk** — so a 0.7 MB sidecar is
invisible in the delta.

▶ **The honest test instead: search for the MAIN executable too.** `freally-ronin`
is not findable by name in the NSIS installer either, in ASCII **or** UTF-16.
That is the control case — it proves the payload is compressed, not that anything
is missing. **A name search on an NSIS bundle is evidence of nothing in either
direction**, and this row now says so rather than implying a check happened.

⚠ **What the MSI proves and the NSIS inherits**: both bundles come from one
`externalBin` declaration, produced by one bundler in one run, and
`the_bundle_carries_the_sandbox` asserts that declaration names both. ⛔ Positive
proof for the NSIS payload needs it **installed**, which is step 3.

⛔ **The version inside matches the tag.** `Cargo.toml` and `package.json` both
read `0.4.0`, and both file names carry it.

### Step 7 · SHA256 recorded

Above. ⚠ **Step 8 is "retain, do not publish"** — charter rule 5 means nothing is
attached to a GitHub Release, linked from the docs site or shared before
`v1.0.0`. These files are local artifacts and that is where they stay.

### ✅ The tag, and what it did not start

`v0.4.0` is an **annotated** tag at `feb88db`, pushed. ⛔ **No CI ran.** `ci.yml`
is `disabled_manually`, and `tags: ['v*']` is otherwise the **full-sweep**
trigger — the one that includes the macOS job at roughly 250 billed minutes.
⚠ Confirmed after pushing: the newest run in the repository is still from
2026-09-02.

⚠ **The tag is not on `main`**, and no previous tag has been in that position.
The branch cannot merge: the ruleset requires three checks a disabled workflow
can never report, and `bypass_actors` is empty. ▶ If `main` later gets this work
through a merge, decide then whether to move the tag or leave it.

⚠ **`v0.2.0`, `v0.2.5` and `v0.3.0` are still untagged.**

### ▶ IN FLIGHT 2026-09-05 — the 0.4.0 MSI was launched over the 0.3.0 install

⚠ **The owner was installing when the session ended.** `0.3.0` was present, put
there by the **MSI**, at `C:\Program Files\Freally Wavelyne\`; the `0.4.0` MSI was
launched over it, which is runbook **step 5** — a real upgrade rather than the
install-over-itself the earlier note settled for.

⛔⛔ **THE ONE CHECK NOBODY HAS RUN: does the installed copy carry BOTH sidecars?**
Nothing on the build side can answer it — see the NSIS note above. Run this
against the install directory:

```powershell
Get-ChildItem 'C:\Program Files\Freally Wavelyne' -Recurse -Filter 'ronin-*.exe' |
  Select-Object Name, @{n='KB';e={[int]($_.Length/1KB)}}
```

✅ **Expected: `wavelyne-hostproc.exe` and `wavelyne-room.exe`, beside the application.**
⛔ If `wavelyne-room.exe` is missing, the room commands fail in the shipped build
exactly the way every plugin failed for a whole phase — and the fix is the same
one: `externalBin`, `scripts/build-hostproc.mjs`, and the gate in
`the_bundle_carries_the_sandbox.rs`.

⚠ **Then check the version in the title bar reads `v0.4.0`**, that the 0.3.0
settings and projects survived, and — the two things no gate can reach at this
rung — right-click an audio clip and a pattern and convert each one.

### ⛔ What is NOT done, and needs you

| Step | Why it needs a person |
|---|---|
| **3 · Install from the installer** | On a clean machine or VM. ⛔ Running `target/release/freally-ronin.exe` is **not** this step — that is exactly how the missing sandbox binary survived a whole phase. ⚠ **And this is the only thing that can prove the NSIS payload carries both sidecars.** |
| **4 · Launch the installed copy cold** | Splash, arrangement, audio device open, and one sound out of it. ⚠ **New at this rung**: right-click a clip and convert it, both directions. |
| **5 · Upgrade over the previous rung** | `v0.3.0` is not tagged and was never installed from an installer here, so the honest version is: install `0.4.0` over `0.4.0` and confirm settings and projects survive. |
| **6 · Uninstall** | Nothing left behind but your own projects. ⚠ **Check for a stray `wavelyne-room.exe`** — it is new, and a sidecar that outlives its uninstall is exactly what its own header promises cannot happen. |
| **macOS and Linux** | Only Windows exists on this machine. The DMG, AppImage and `.deb` have never been built. |

## ▶▶▶ THE REPOSITORY MATRIX — from `v0.0.1`

⛔ Things about the repository itself that no test in the tree can assert,
because they live in GitHub's settings rather than in the code.

| | test | what would be a finding |
|---|---|---|
| ✅ | ⛔ **`main` is protected: required CI check, no force-push, no deletion.** **Done 2026-08-24** — ruleset `21363356`, `enforcement: active`, all seven CI contexts required, `current_user_can_bypass: never`. ⚠ That last part means **the owner cannot push straight to `main` either**: everything goes through a branch and a PR, which is what *Session hygiene* in `HANDOFF.md` already asked for. Add a bypass actor if that ever gets in the way | Reaching Phase 11 and discovering `main` was never protected |
| ✅ | **`git log --all --name-only` contains no private document** — every pattern in § *The private-documents rule*. **Checked 2026-08-24 at Phase Gate 0**: 124 paths have ever existed in the history; `git check-ignore` over all of them matches **no planning document**, and a pattern grep for every private filename finds nothing. ⚠ It does match four `src-tauri/gen/schemas/*.json` — Tauri build output, committed once at TASK-002 and removed at TASK-007 before the pattern existed. Generated JSON schemas, not private, and harmless in a public history | ⛔ Any planning document in the history. It is public forever the moment the repo is, and the only fix is a rewrite |
| ☐ | **Clone the repo fresh into an empty directory and build it** from the README's steps alone | A build that only works on the machine it was written on |
| ✅ | ⛔ **The repository is PUBLIC** as of 2026-08-24 (TASK-134, brought forward from Phase 11). ⚠ Re-run the history check below **before every push from now on is not necessary** — the pattern gate does that — but ⛔ **any new mission-critical document needs its `.gitignore` pattern on the day it is created**, because the history is no longer recoverable | A planning document reaching a public history |
| ☐ | **Repository presentation**: description, topics, and whether Issues / Discussions / Wiki / Projects should be on or off now that anyone can see them | An abandoned-looking public repo, or an issue tracker nobody is watching |
| ☐ | **Fork-PR workflow**: confirm `Require approval for all outside collaborators` is on for Actions, so a fork PR cannot run the workflow unreviewed | A fork PR running arbitrary code on your runners |

## ▶▶▶ THE PACKAGING MATRIX — every rung, from `v0.0.1`

⛔ CI cannot answer this and is not trying to. Building an installer proves it
built; it does not prove it installs.

⚠ **Only Windows is available on this machine.** The macOS and Linux columns
below need CI artifacts, a VM, or somebody else — and a row that has never been
run is `☐`, not blank. ⛔ **Do not read an untested row as a passing one.**

**`v0.0.1` — 2026-08-24.** ⚠ Only the Windows column has been worked. The other
two are `☐` and stay `☐` until somebody runs them.

| | Windows MSI | Windows NSIS | macOS DMG | Linux AppImage | Linux deb |
|---|---|---|---|---|---|
| Built at all | ✅ | ✅ | ☐ | ☐ | ☐ |
| Installs on a clean machine | ☐ ¹ | ✅ | ☐ | ☐ | ☐ |
| Launches after install | ☐ ¹ | ✅ ² | ☐ | ☐ | ☐ |
| Version inside matches the tag | ✅ | ✅ | ☐ | ☐ | ☐ |
| Upgrades over the previous rung | ⊘ ³ | ⊘ ³ | ⊘ ³ | ⊘ ³ | ⊘ ³ |
| Settings and projects survive the upgrade | ⊘ ³ | ⊘ ³ | ⊘ ³ | ⊘ ³ | ⊘ ³ |
| Uninstalls cleanly, leaves projects | ☐ ¹ | ✅ | ☐ | ☐ | ☐ |
| SmartScreen / Gatekeeper steps match the docs | ☐ | ☐ | ☐ | ⊘ | ⊘ |
| **From `v1.0.0b`: the updater actually moves it** | ☐ | ☐ | ☐ | ☐ | ☐ |

¹ ⚠ **The MSI was built and its embedded version verified, but it was not
installed.** Tauri's WiX package is per-machine and needs elevation, which a
non-interactive session cannot supply without a UAC prompt nobody is there to
answer. ⛔ **This is the row most likely to be read as passing because the NSIS
column beside it is green. It is not.** It needs a human at the machine, or a VM
in CI, before `v1.0.0`.

² Launched from the **installed** location, not the dev build. Confirmed by
screenshot: the window renders centred at 150 % display scaling, the light theme
resolves from the OS preference (which exercises
`:root:not([data-theme])` in a real WebView2, not in Chromium), and the
`build_info` line shows `Version 0.0.1 · x86_64-pc-windows-msvc` — ⛔ **which is
the first proof the Rust↔React command seam works end to end**, because that
line never renders in a browser.

³ **Not applicable at `v0.0.1`**: it is the first rung, so there is nothing to
upgrade over. ⚠ This becomes the most important row in the table at
`REL-0.1.0`, and it is the one nobody thinks to run.

## ▶▶▶ THE SHELL MATRIX — from Phase 1

⛔ Everything the automated suites cannot reach about the window itself.
Playwright drives **Chromium**, and Wavelyne ships in WebView2, WKWebView and
WebKitGTK — so a green e2e run is not a claim that the window behaves on any of
them. ⚠ It is also not a claim about a **real window**: Playwright has no
titlebar, no monitors and no window manager.

| | test | what would be a finding |
|---|---|---|
| ☐ | ⛔ **The borderless window's controls, in the real app**: minimise, maximise, restore, close. Then **double-click the titlebar**, and **drag it to a screen edge for aero-snap** | A button that does nothing — the classic custom-titlebar bug, where the OS move loop takes the pointer on `mousedown` and the click never completes |
| ☐ | ⛔ **Move the window to a second monitor, quit, unplug that monitor, relaunch** | ⛔ A window that opens off-screen. It is running, responding and invisible, and there is no titlebar to drag it back by. `wavelyne_app::window` guards this; only a real second display proves it |
| ☐ | **Quit while maximised, relaunch, then un-maximise** | A window that un-maximises to the middle of the screen rather than to where it was |
| ☐ | **macOS: confirm the native traffic lights are gone** and Wavelyne's own controls do not collide with where they would have been; full-screen still works | Two sets of window controls, or a full-screen gesture that does nothing |
| ☐ | ⚠ **The 18-language × 2-theme sweep, downloaded and eyeballed** — a green sweep nobody looked at is the same as no sweep | A clipped string, tofu, or a locale that silently rendered in English |
| ☐ | **German, Russian and Vietnamese at 150 % OS scaling**, in the real app | Clipped labels — they live here first |
| ☐ | **Japanese, Korean and Chinese on a machine with default fonts only** | Any tofu. § F-24 uses the OS font stack precisely to prevent this, and only a clean machine tests it |
| ☐ | **Arabic RTL in the real app**: the panels, the splitters, the Settings list and the window controls | Anything that did not mirror — and the window controls **should** mirror, which is what the OS does in RTL |
| ☐ | ⛔ **Resize the window through eight sizes by hand** (§ F-35) | ⛔ Any dead gutter at the trailing end of any row |
| ☐ | **The panel glyph row at 16 px**, on a real display | Two glyphs you cannot tell apart at a glance. The silhouette gate measures this; a human decides it |
| ☐ | ⛔ **The splash, cold, on a slow disk**, then skipped at 100 ms, then with reduced motion on | A splash that extends cold start, or an animation that plays under the setting |
| ☐ | ⛔ **First run: nothing works before *Agree*.** Try every button, every shortcut, and closing and reopening the app | Any feature reachable before acceptance |
| ☐ | ⛔ **Edit `EULA.md`, rebuild, relaunch** | It must ask again |
| ☐ | ⛔ **Force a Rust panic, then force a render throw** | Two report files. ⛔ Playback must survive the second one — which cannot be tested until Phase 2 makes a sound |
| ☐ | ⛔ **Read a crash report end to end** | ⛔ Any file path, user name, project name, room code or peer address in it |
| ☐ | **Settings → General names the most recent crash**, the folder button opens it on each OS, and a dismissed notice does not return for the same crash but does for a new one | A notice that never comes back — it would hide every future crash too |
| ☐ | ⛔ **Quit maximised, relaunch, un-maximise — then move the window, quit maximised again, and un-maximise** | ⛔ A window that un-maximises to the size it already was. The stored rectangle used to be the *maximised* one; `window::to_store` guards it, and only a real window manager proves it |
| ☐ | ⛔ **Change the theme and close the window in the same breath**, then relaunch | ⛔ Either the theme or the window position missing. Two processes write that file at close and each used to be able to erase the other's half |
| ☐ | ⚠ **Rebind a shortcut to `Ctrl` and the `+` key**, then press it | A chord the list shows and the handler ignores |
| ☐ | ⛔ **The splash window is genuinely transparent** on Windows, macOS and Linux — look at it over a bright window, a photo, and a video | ⛔ Any rectangle of colour around the cut-out. Playwright can check the *page* paints nothing; only a real compositor shows whether the *window* does |
| ☐ | ⛔ **macOS transparency specifically** — it needs `macOSPrivateApi`, which nothing on Windows exercises | A black or white box behind the Wavelyne |
| ☐ | **The splash is on top, takes no focus, and has no taskbar entry** — start it while typing in another application | Focus stolen mid-sentence, or a second Wavelyne button on the taskbar |
| ☐ | ⛔ **Launch with the laptop lid shut on a second monitor**, and on a 4K display beside a 1080p one | ⛔ A splash sized to the wrong screen, or half off the side of one |
| ☐ | ⛔ **Kill the splash's webview mid-jump** (Task Manager → the WebView2 child) | ⛔ The application's window must still appear — `SPLASH_GRACE_MS` is the only thing standing between a broken page and a process with no window |
| ☐ | **Turn on Settings → Appearance → Skip the splash, relaunch twice** | It must still play the launch you turned it on, and never again after |
| ☐ | **Delete `preferences.json` and relaunch** | The splash must be mandatory again — the setting alone must not skip a title card this machine has never shown |
| ☐ | ⚠ **The app icon on a real taskbar, dock, alt-tab and file listing**, at 100 % and 150 % scaling | A katana that reads as a smudge, or a ring that reads as a prohibition sign |
| ☐ | ⚠ **Packet-capture the whole of a first run**, including pressing *Open a pre-filled issue* | ⛔ Any outbound packet from Wavelyne itself. The browser making the GitHub request is correct; Wavelyne making it is not |

## ▶▶▶ HOW TO RUN THE AUDIO MATRIX — step by step

⛔ **Run these against the INSTALLED build, not `tauri dev`.** Three of the ten
defects Phase Gate 2 found were invisible in a dev build — one of them, the
missing CORS header on the meter scheme, **cannot** appear in `tauri dev` at
all, because the dev server and the page share an origin. A dev build is the one
configuration that hides the bug class this phase produced.

### 0 · Build and install

```
npm run tauri:build
```

Then install `target/release/bundle/msi/Freally Ronin_<version>_x64_en-US.msi`
(or the NSIS `-setup.exe`) and launch it from the Start menu. ⚠ Delete any older
version's bundles first — two installers side by side is how the wrong one gets
tested.

### 1 · The device opens

1. Open Wavelyne. Press **`Ctrl+4`** to show the **Mixer** region.
2. Look at the status strip along the bottom.

✅ It names your interface, shows the sample rate, and shows a dropout count —
**at zero**. ❌ A blank device name, or a *Resume* banner with nothing plugged
out, is a finding.

### 2 · Make a sound reach the meters

⛔ **Signal needs BOTH an input patched AND monitoring on.** Neither alone does
anything, and that is deliberate — see `mixer.rs`, `to_graph`.

1. Press **Add track**.
2. On the new strip, set **Input** to the channel your microphone or instrument
   is plugged into.
3. ⚠ **Turn your monitors down or put headphones on before the next step.**
4. Press **I** (monitor) on that strip.
5. Play or sing.

✅ The strip's own meter moves, **and** the master meter moves. ❌ A master that
moves while the track's meter sits at −∞ is the dead-meter defect returning — it
was broken twice at this gate and is the row most worth watching.

### 3 · Record a take

1. Press **R** (arm) on the strip. It lights **red**.
2. Press **●** in the transport.
3. Play something for a few seconds.
4. Press **■**.

✅ The transport reports *Recording* while it rolls, and afterwards names the
take's file. Open that file in any audio editor — it plays, and it is what you
performed. ❌ Silence, a missing file, or a file that will not open is a finding.

⚠ **Arm a second track and watch the first disarm.** One tap in the engine at
Phase 2; the rack must show that rather than lighting both.

### 4 · Take the device away

⚠ **"Unplug" means making the audio device DISAPPEAR while Wavelyne is running** —
not switching the default output in Windows Sound settings, which is a device
*change* and a different scenario. Use whichever you have:

| what you have | how to take it away |
|---|---|
| **A USB interface** (Scarlett, Focusrite, etc.) | Pull the USB cable. This is the real test. |
| **A USB headset or microphone** | Same — pull it. |
| **Bluetooth headphones** | Power them off, or disconnect them in Windows Bluetooth settings. |
| **3.5 mm headphones in a laptop jack** | ⚠ **Depends — see below.** It may or may not be device loss. |
| **Built-in audio only** | **Device Manager** → *Sound, video and game controllers* → right-click the output → **Disable device** |

⚠ The Device Manager row is **not a lesser substitute**. It drives the same code
path: cpal's error callback fires, `device_stop` is set, the transport stops and
the banner appears. It is how this row is run on a machine with nothing external.

#### ⚠ The analogue headphone jack: one endpoint or two?

Pulling 3.5 mm headphones out of a laptop is **sometimes** device loss and
sometimes not, and which one decides whether this row was actually tested.

**Check first:** `Win+R` → `mmsys.cpl` → **Playback** tab.

| what is listed | what pulling the jack does |
|---|---|
| **Speakers** and **Headphones** as **separate** entries | ⛔ **Real device loss.** The Headphones endpoint disappears. If Wavelyne had it open, the error callback fires and this **is** the test. |
| **One entry only** (typically *Speakers (Realtek…)*) | ⚠ **Not device loss.** The codec re-routes internally on jack sense and Windows never removes the endpoint, so Wavelyne does not notice. |

⛔ **Wavelyne opens the DEFAULT device at startup and then holds that handle.** It
does not follow Windows when the default changes. So in the two-endpoint case
the device really is pulled out from under it, which is what TASK-035 is for.

⛔ **THE ORDER DECIDES WHETHER THIS TESTED ANYTHING, and it is easy to get
backwards:**

- ✅ **Headphones IN → launch Wavelyne → unplug.** Wavelyne is holding the *Headphone*
  endpoint, that endpoint goes away, the stream dies. This is the test.
- ❌ **Headphones OUT → launch Wavelyne → plug in.** Wavelyne is holding *Speaker*,
  which never goes anywhere. Nothing happens — **and it looks like a pass when
  nothing was tested at all.**

⚠ **Confirm it grabbed the right one before pulling anything:** the status strip
must name **Headphone**, not Speaker. If it names Speaker, the default was not
what you thought and the unplug will prove nothing.

⛔ **The banner must name the device that went.** "The audio device stopped"
tells somebody with three interfaces nothing, and naming it is the whole point
of TASK-035 — a generic banner here is a finding even if everything else passes.

⚠ **Realtek drivers vary**: some remove the endpoint on unplug, others mark it
not-present. Either should kill an open stream — but if yours does **not**, write
that down and use **Device Manager → Disable device** for this row instead. A
row that could not be run is `☐`, not `✅`.

⚠ **The single-endpoint case is still worth running**, as a different test:
audio must keep playing **cleanly** through the routing switch. A dropout, a
glitch, or the dropout counter climbing when the jack is pulled is a finding —
just not this row's finding. ⛔ It cannot exercise *Resume*, because nothing was
lost, so a machine with only that needs the Device Manager route as well.

1. With the device open and something playing, take it away by one of the above.

✅ The transport stops, the status strip names the device that went, and the
project is untouched. ❌ Anything that closes, crashes, or goes silent with no
banner is a finding.

2. Put it back — re-plug it, reconnect it, or re-enable it in Device Manager —
   and press **Resume**.

✅ It reopens on **one** press, and audio returns. ❌ Needing two presses is a
finding: both the hold loop and the wait loop used to consume the same reopen
flag, so a *Resume* pressed while the device was opening tore down the device
that had just opened and then parked for ever.

3. ⛔ **While it is reconnecting, move the master fader**, then listen.

✅ What you hear matches what the strip shows. ❌ A device that comes back
playing at the old gain is the other bug that lived here — `republish` did
nothing while the scheduler slot was empty, so an edit made during the open
never reached the audio path until something else happened to refresh it.

### 5 · The things that need patience

- **Record for thirty minutes**, then check the take against a click. Drift is a
  finding.
- **Fill the disk while recording.** ✅ The take up to that point is kept and
  named, and the transport says why it was cut short.
- **Kill the process mid-take** (Task Manager → End task), relaunch, open the
  take. ✅ It opens. The header is written before the first sample precisely so
  that it can.

⚠ **A row you have not run is `☐`, not blank.** A blank row reads as a pass to
the next person, and there is no way to tell them apart later.

## ▶▶▶ THE AUDIO MATRIX — from Phase 2

| | test | what would be a finding |
|---|---|---|
| ☐ | **A real interface on each OS**, WASAPI shared and exclusive, CoreAudio, ALSA/PipeWire | Reported latency more than 1 ms from measured |
| ☐ | **128 frames at 48 kHz, ten tracks, ten plugins** | Any xrun with the counter at zero — a silent underrun is worse than a loud one |
| ☐ | **Unplug the interface mid-playback** | Anything other than: transport stops, banner names the device, project untouched, *Resume* on reconnect |
| ☐ | **Record 30 minutes continuously** | Drift between the recorded take and the grid |
| ☐ | **Fill the disk while recording** | The take up to that point must be kept and named |
| ☐ | **A hardware MIDI keyboard** — channel filter, transpose, octave stacking, bend range | A key that lights differently from the note that sounds (§ F-36) |
| ☐ | **Sustain pedal held across a stop** | A stuck note |

⚠ **Added at Phase Gate 2, 2026-08-25.** Every row below exists because the
engine now has something that can answer it, and none of them can be reached by
any test in the tree.

| | test | what would be a finding |
|---|---|---|
| ☐ | ⛔ **A physical loopback cable** — output patched back to input — and confirm the reported latency says **measured** rather than **estimated**, and that the number is within 1 ms of a scope or a click-track measurement | ⛔ A figure labelled *measured* that came from `latency::estimate`. The whole module exists so that cannot happen; only a real cable proves it. ⚠ **Without a cable the correct result is *estimated*** — that is a pass, not a failure |
| ☐ | ⛔ **Kill the process mid-take** (Task Manager / `kill -9`), relaunch, and open the take | ⛔ A file that will not open. The header is written before the first sample and `wav::repair` recovers the length from the file size — but only a real hard kill proves the bytes reached the disk |
| ☐ | **Record a take, then play a loud transient** and watch the meter | ⛔ A peak the meter missed. The bank accumulates so a transient between two frames cannot be lost; a real signal at a real frame rate is what tests it |
| ☐ | ⚠ **Arm a track with a microphone in front of the monitors** and confirm monitoring is **off** until it is switched on | ⛔ Feedback the moment an input is selected. `Channel::monitor` defaults false precisely to prevent it |
| ☐ | **The status strip on a real device**: the device is named, the rate is right, the dropout count is visible at zero | A readout that only appears when something is wrong is one nobody trusts when it is absent |
| ☐ | ⛔ **Unplug mid-playback, then press *Resume*** | The device reopens but the mixer comes back at unity — the reopen rebuilds the plan from the live mixer, and only a real unplug proves it |
| ☐ | **A per-track meter moves**, not just the master's | ⛔ Strips whose meters never leave the floor. ⚠ **Was broken at Phase Gate 2 and fixed there** — both halves: the plan now taps every channel, and the seam hands each strip its own slot |
| ☐ | **Record with a track armed, in the packaged build** | ⛔ Silence, or no file at all. ⚠ **Was broken at Phase Gate 2 and fixed there** — the callback passed no record tap, so recording never ran outside the tests |
| ☐ | ⛔ **Any meter moves AT ALL in the packaged build** | ⛔ Every meter frozen at −∞ for the whole session. The snapshot is served from a different origin than the page, so the response needs `Access-Control-Allow-Origin` — **CSP is not CORS**, and a dev server does not show this |
| ☐ | ⛔ **A loop that does NOT start at bar 1** — set one at bars 5–9 and let it run for a minute | ⛔ The playhead leaving the loop. It used to land near bar 1, play forward for seconds, re-enter and drop again. ⚠ There is now a regression test, but only a real session proves it is audibly seamless |
| ☐ | **Monitor an input while a loop wraps mid-block** | A stutter or a repeat on every pass — each span now reads its own slice of the input rather than the head of the block |
| ☐ | ⛔ **Press *Stop* on a take being written to a network share or a nearly-full disk** | ⛔ The window freezing. Wavelyne draws its own titlebar, so a blocked UI thread has no OS chrome to fall back on — the file is now closed off-thread |
| ☐ | **A Bluetooth headset that idles out, or a device another app holds exclusively** | The device opening and closing several times a second for the rest of the session. It must offer *Resume* and wait to be asked |
| ☐ | ⛔ **Press *Resume* a moment too early** after replugging a USB interface | ⛔ A status strip reporting a healthy device while the application is silent, with no *Resume* offered — unrecoverable short of a restart |

⛔ **Every row in the second block above exists because Phase Gate 2's review
found a real defect, and all of them are now fixed in the tree.** They are
listed rather than quietly closed because **a passing test is not a working
application** — three of these were fully built, fully unit-tested, and did not
work at all in the shipped binary:

- the audio callback passed **no record tap**, so recording never ran outside
  the tests;
- a strip's meter slot was assigned **only to the master**, so every track meter
  was dead — and the bank was sized for two channels regardless;
- the meter snapshot is served from a **different origin** than the page and
  carried no CORS header, so **no meter could ever move in the packaged build**.

⚠ **What that pattern says, and it is the reason this list exists:** each was
invisible to CI, because the tests exercised the pieces and never the seam
between them. These rows stay `☐` until somebody runs them on real hardware.
⛔ **A green CI run is necessary, not sufficient** — which is what the top of
this document already says, now with three examples behind it.

⚠ **Added 2026-08-25 with the Windows audio decision** (standing decision 0a:
ASIO is out, WASAPI is the route). These belong to **TASK-097B at `v0.4.0`** and
are listed now so the decision is testable when it lands, not re-derived then.

✅ **UNBLOCKED 2026-09-03 — TASK-097C built the stream these rows test.**
`crates/wavelyne-audio/src/wasapi.rs` opens `IAudioClient3` ▸
`InitializeSharedAudioStream`, and on this machine both Realtek endpoints answer
**480 frames at 48 kHz**. ▸ Every row below is now runnable; until today the top
two could not be attempted at all.

⛔⛔ **AND THE MMCSS ROW WOULD HAVE TESTED SOMETHING THAT WAS NOT THERE.** It has
named `AvSetMmThreadCharacteristics("Pro Audio")` as the mechanism since the day
it was written, and the render thread did not call it — found while building
TASK-097C, because the row named the API precisely enough to check. ✅ It is
called now, and a gate reads the render thread's own priority from inside the
callback: **0 → 15**. ⚠ The row stays `☐`: a gate proves the thread is in the
Pro Audio class, and only a loaded machine proves that is *enough*.

| | test | what would be a finding |
|---|---|---|
| ☐ | ⛔ **WASAPI exclusive vs `IAudioClient3` vs shared, measured round-trip on one interface** | ⛔ Exclusive mode no better than shared — which would mean it is not really exclusive. ⚠ Record the three numbers; they are the evidence the ASIO decision rests on |
| ☐ | ⛔ **`IAudioClient3` while another application is playing audio** | The other application going silent. ⚠ **This is the whole point of `IAudioClient3` over ASIO** — low latency *without* seizing the device |
| ☐ | **A driver that does NOT support small periods** (onboard codec) | A crash or a hang rather than a graceful fall back to shared mode with the mode named in the picker |
| ☐ | ⛔ **MMCSS: run at 128 frames with a heavy UI load** — drag a window, scroll a list | ⛔ Xruns that disappear when the UI is idle. `AvSetMmThreadCharacteristics("Pro Audio")` is what prevents them, and only a loaded machine tests it |
| ☐ | ⛔ **RAW mode: record a quiet passage and a loud one on a laptop mic** | ⛔ Audible gain riding or noise gating — **Windows applies AGC and noise suppression to capture streams by default**, and `AUDCLNT_STREAMOPTIONS_RAW` is what turns it off. ⚠ Compare against the same take without RAW |
| ☐ | **A hybrid CPU (Intel 12th-gen+) on Windows 10 vs Windows 11** | ⚠ Not a pass/fail — a measurement. Windows 11's scheduler is hybrid-aware and Windows 10's is not; record whether it matters enough to raise the floor |

## ▶▶▶ THE PROJECT MATRIX — from Phase 3

⛔ The project model, the operation log, the `.ronin` container and crash
recovery. ⚠ **Most of this phase IS testable in CI** — it is a data structure,
not a device — so this list is deliberately short and every row on it is here
because a runner genuinely cannot produce the condition.

| | test | what would be a finding |
|---|---|---|
| ☐ | ⛔ **Launch Wavelyne, then launch it again** — from the Start menu, from the installed shortcut, and by double-clicking the executable | ⛔ A second window, **or nothing visible happening at all**. The first window must come to the front. A double-click that appears to do nothing is a bug report, and the user's next move is to double-click again |
| ☐ | ⛔ **Kill it with Task Manager, then launch it** | ⛔ A refusal to start. This is the stale-lock case, it is the reason this is a mutex and not a file somebody has to remember to delete, and **no automated test on a runner will ever produce it** |
| ☐ | ⚠ **Launch the second instance while the FIRST is still on its splash** | ⛔ The main window appearing early, half-drawn, underneath or in front of the splash. `focus_existing` focuses whichever window is *visible* and never calls `show()` for exactly this |
| ☐ | **Launch the second instance while the first is minimised** | A taskbar button that flashes and no window. `unminimize` runs before `set_focus`, in that order, precisely because focus alone leaves it minimised on Windows |
| ⊘ | ⛔ **Double-click a `.wavelyne` file while Wavelyne is already running** | ⛔ The file not opening. ⚠ **NOT YET TESTABLE — `argv` is not wired**, promised in TASK-036A's record and dropped at TASK-041. TASK-045B |
| ⊘ | ⛔ **Hard-kill mid-edit** (Task Manager / `kill -9`), relaunch, and take the recovery offer | ⛔ Losing more than the last operation. ⚠ And ⛔ **the user's own `.ronin` file must be untouched** until they accept — the recovery is offered, never applied |
| ⊘ | ⛔ **Hard-kill mid-edit, relaunch, and DISCARD the recovery** | ⛔ The offer returning on the next launch, or the saved file having moved. Discard means discard |
| ⊘ | **Pull the power** (or force-reset the machine) mid-edit, then relaunch | More than one flush interval lost. ⚠ Only `fsync` survives this, and the interval is deliberately not per-operation — see TASK-042 |
| ☐ | ⛔ **Open a `.wavelyne` from a newer Wavelyne** — bump `SCHEMA_VERSION`, save, revert, open | ⛔ Anything other than a refusal that **names both version numbers**. Silently dropping fields it does not understand is the failure this row exists for |
| ☐ | **Recent projects: unplug the drive a recent project lives on, relaunch** | A row that vanished. It greys out and keeps its row, so plugging the drive back in restores it |
| ☐ | ⛔ **Recent projects: *Reveal in file manager* on each OS** | Explorer, Finder or the desktop's default not opening, or opening the wrong folder |
| ☐ | **Save a default session, quit, relaunch, File → New** | The tracks, names, colours and routing not coming back — ⛔ or a **clip or a take** coming back, which a template must never carry |
| ⊘ | ⚠ **A 10,000-operation session, by hand rather than by test** — build one up over a real hour of work | Undo that has become visibly slow, or memory that has climbed past the 200 MB the acceptance criterion names. ⚠ The test asserts both on synthetic operations; a real session is a different shape |
| ☐ | ⛔ **The Save As and Open dialogs, on each OS** — Windows, macOS, and Linux **both** with the XDG desktop portal present and without it | ⛔ A dialog that never appears, or one that appears behind the window. ⚠ `tauri-plugin-dialog` is built with the `xdg-portal` backend rather than GTK3, so a Linux desktop with no portal is the case that needs a real machine |
| ☐ | ⚠ **Cancel every dialog** — Save As, Open, and Save on a project with no path | Anything other than nothing happening. Cancelling is not an error and must raise none |
| ☐ | ⛔ **Save to a read-only folder, and to a full disk** | ⛔ The previous version of the project being gone. The write goes to a sibling temporary and is renamed over, so a failure must leave the old file exactly as it was |
| ☐ | ⛔ **Save over a project on a network share, then pull the network mid-save** | ⛔ A `.wavelyne.saving` left behind AND the original damaged. The original must survive; the stray temporary is acceptable and should be reported |
| ☐ | **A project name with emoji, RTL text, and 500 characters of Japanese** | A titlebar that grows past the window, or a name that will not round-trip through the file |
| ⊘ | ⚠ **`Ctrl`+`Z` while typing in a track name** | ⛔ The project undoing instead of the field. `isTyping` guards it, and only a real text field proves it |
| ☐ | **Open the File menu at 150 % scaling in German and Arabic** | A popover clipped by the window edge, or one that opened on the wrong side in RTL |
| ☐ | ⛔ **Save a project into a folder that already contains a symlink named after its temporary** — on macOS or Linux, `ln -s ~/.bashrc song.wavelyne.saving.XXXX` | ⛔ The link target being written through. The name carries a UUID and the file is created with `O_EXCL`, so there should be nothing to plant and nothing to follow — but only a real symlink on a real file system proves it |
| ☐ | ⚠ **Save to a folder on a network share, twice, and look for leftovers** | Any `.wavelyne.saving.*` sibling left beside the project. A failed save removes its own temporary; a killed process cannot, and that is the case worth seeing |

⛔ **SIX ROWS ABOVE ARE `⊘` — NOT YET TESTABLE, AND THAT IS THE FINDING.**
Nothing in the UI commits a project operation: the mixer's *Add track* is
`wavelyne-audio`'s mixer, not `wavelyne-project`'s. So **Undo and Redo are permanently
greyed out, the unsaved marker never appears, and the recovery offer never
appears** — the journal is always empty because there are no operations to
journal. ⚠ Phase 3's own demoable outcome cannot be driven through the shipped
application. **TASK-045B**, at the head of Phase 4.

⚠ **The gate did not catch this**, and the reason is worth keeping: eleven
steps, three review passes and a sabotage pass on every new test, and not one of
them asked *"can the owner do the thing this phase promised?"*

⛔ **Three of the rows above exist because Phase Gate 3 found a real defect, and
all three are fixed in the tree.** They are listed rather than quietly closed
because the pattern is the same one Phase Gate 2 paid for — ⚠ **every piece
worked and the seam between them did not**:

- **Opening a project after a crash destroyed its own recovery.** `Session::adopt`
  reset the journal one line before the offer would have been read. The journal
  worked, the recovery worked, the open worked.
- **A brand-new session offered to undo the template's own tracks**, so `Ctrl`+`Z`
  on a fresh project deleted a track the producer had not put there.
- **The wire format sent `source_id` where the protocol says `sourceId`** —
  `#[serde(rename_all)]` renames *variants*, not a struct variant's *fields*.
  ⚠ A round-trip test could never have seen it, because Rust wrote and read the
  same wrong name.

⚠ **What that pattern says, again:** the tests that found all three were the ones
that asked *"what would a producer see"* rather than *"does this function return
the right value"*. ⛔ A green CI run is necessary, not sufficient.

## ▶▶▶ THE ARRANGEMENT MATRIX — from Phase 4

⛔ **Run this before ticking Phase Gate 4.** The rule written after Phase Gate 3
was ticked without it: *drive the phase's own demoable outcome through the
SHIPPED UI.* Every row here is something no automated suite can reach — a drag
is a physical gesture, and "does it feel right" has no assertion.

⚠ **The installer to test with** is
`target/release/bundle/msi/Freally Ronin_0.1.0_x64_en-US.msi`, built from this
branch. The NSIS one is beside it.

| | test | what would be a finding |
|---|---|---|
| ☐ | ⛔ **THE DEMOABLE OUTCOME.** Add tracks, place clips, drag them, trim both edges, split with the blade, drag a fade from a top corner, `Alt`-drag a copy — then **undo every one of them and redo them**, save, quit, reopen | Any gesture that takes more than one undo press, or does not come back after a reopen. That is the whole phase |
| ☐ | ⛔ **Phase 3's demoable outcome, which was unreachable until now.** Move a fader, mute, solo, arm, rename a track, add and delete tracks — **watch the unsaved marker appear and Undo stop being greyed out** | Undo greyed out after an edit. That was the state the whole of Phase 3 shipped in |
| ☐ | **Undo 500 changes and redo them**, then save, quit and reopen and check the undo stack is still there | A shallow stack, or a reopen that loses it |
| ☐ | ⛔ **The playhead tracks the audio.** Press Play and watch it move against a click or a take. It must be **smooth at 60 fps** and must never run ahead of what you hear | A playhead that stutters, or one that leads the audio — it is drawn from the position the audio thread published and must never predict |
| ☐ | **Click the ruler to locate, drag to scrub.** `Alt`-drag draws a loop brace | A locate that lands somewhere other than where you clicked |
| ☐ | ⛔ **Drag the end marker past two hours.** It must **stop and say why**, naming 120 minutes | A silent refusal, or a drag that goes further |
| ☐ | **Zoom with `Ctrl`+wheel.** The bar under the pointer must stay under the pointer | Zoom that drifts — the anchor is the whole point |
| ☐ | **Adaptive snap.** Zoom right out and right in; the grid must always be a division you can actually see | A grid finer than the eye at any zoom |
| ☐ | ⛔ **Select a strip and press `Delete`.** The next track is selected. Try it on the master — nothing may happen | The master disappearing. Everything sums into it |
| ☐ | ⛔ **Drag strips to reorder.** Drag the first onto the second — it must **move**, not sit still | A drag that appears to do nothing, which is the classic reorder off-by-one |
| ☐ | ⛔ **The fader looks like a fader** and its cap is clearly not the strip behind it, **in both themes** | Owner's report of 2026-08-26 returning |
| ☐ | ⛔ **Record starts on the press.** Arm a track, press Record, and check the take begins where you pressed — not late. Press Record again to stop | Audio missing from the front of the take, or a second press that does not stop it |
| ☐ | **Settings → Recording → count-in.** Off by default. Set 4 bars and check you get four bars of clicks and **nothing written** during them | A count-in when none was asked for, or a take that captured the count |
| ☐ | ⛔ **Every button feels immediate** — Play, Stop, Record, M, S, R, I. A press must acknowledge itself at once | A press that appears to do nothing for a beat. That was the report |
| ☐ | **Import a `.wav`** onto an audio track and check the waveform is the audio | A waveform that does not match, or a clip that draws nothing |
| ☐ | **Double-click an empty MIDI track** to place a pattern; place it several times and check editing one changes all of them | Placements that do not share their pattern — that is what makes a pattern a pattern |
| ☐ | **Drag a track header onto a group.** Mute the group and check everything in it goes silent | A group that is only a drawing |
| ☐ | ⛔ **Double-click a `.wavelyne` file** with Wavelyne running, and again with it closed. Both must open it | Nothing happening. It was promised at TASK-036A and dropped at TASK-041 |
| ☐ | **200 tracks with clips across them.** Scroll and zoom and check it stays smooth | Anything below 60 fps. The Rust side is measured; the drawing is not |
| ☐ | ⛔ **CLIPS PLAY.** TASK-053A, built 2026-08-27. Import or record a clip, press Play, and **hear it**. Then trim it from the left and play again — the material must stay where it was, not restart from the file's beginning | Silence. Or a trimmed clip that replays its own opening, which is what a wrong `content_offset` sounds like |
| ☐ | ⚠ **A 44.1 kHz file plays at the WRONG SPEED, and that is expected.** Sample-rate conversion is carried to TASK-055A | Reporting it as a bug. ⚠ Reporting it as *fine* if it is still true after Phase 5 |


### ⛔ Added 2026-08-27 — the owner's own requests, and the seams that had none

⚠ **Every row here is a feature whose model, reader and drawing already
existed and whose CONTROL did not.** They are new the way a door is new when the
wall already had a hole in it — so drive them, do not skim them.

| | test | what would be a finding |
|---|---|---|
| ☐ | ⛔ **The metronome makes a SOUND.** Press the `M` in the transport strip, press Play. You must hear a click on every beat, with a different pitch on the downbeat | Silence. It had a project setting, an operation and an engine flag, and no path joining any of them |
| ☐ | ⛔ **The beat dots swap on every beat** — `● M ○` then `○ M ●` — and **rest when the transport is stopped** | Dots that swap over a stopped transport, or that drift out of step with what you hear. They are drawn from the beat the audio thread reached |
| ☐ | ⚠ **The dots SNAP.** Watch one beat closely: the fill appears at once, covers the whole dot, and neither dot changes size | A fade. Both dots are part-painted during one, which reads as a late beat |
| ☐ | ⛔ **The count-in is a number you can watch.** Settings → Recording → 4 bars, arm a track, press Record. A countdown appears beside the transport, counts DOWN, and reaches 1 — never 0 — before the take starts | A count that shows 0 while you still have a beat left, or one that does not move. ⚠ Try it with the mixer AND arrangement both closed: the count is driven by the meter poller |
| ☐ | ⛔ **Record over an existing take.** Punch in over the middle of one. The old audio must **stop dead** where the new one starts, with no doubling and no gap — and **one press of Undo** must put the old clip back whole | Both takes playing at once. That is the one thing a punch-in must never do |
| ☐ | ⛔ **The readout says where the playhead IS** — bar.beat, the time, where the track ends, and 120 min. Press Play and watch all of it move | A readout that only says how long the project is, or one that jumps to 0:00 for a frame |
| ☐ | ⛔ **The loop brace is already there** when a new project opens — bar 1 to bar 5, dimmed because it is off. **`Ctrl`-click** it to switch it on | No brace at all. It was `LoopSpan::default()` — all zeros, which draws nothing and can be grabbed by nothing |
| ☐ | ⛔ **Drag the loop's CONNECTOR** (between the handles): both ends move, the length stays. **Drag a HANDLE**: only that end moves | A drag that resizes when it should slide, or vice versa |
| ☐ | ⛔ **Drag one loop handle past the other.** It must stop at **one bar** and never invert | A loop that turns inside out, or one that clamps to the wrong length in 6/8 |
| ☐ | **Turn the loop on and play into it.** The playhead must return to the loop start at the loop end. Turn it off and the playhead runs straight through | A loop that does not repeat, or one that repeats when it is off |
| ☐ | ⛔ **Click anywhere in the timeline** — the clip area, not the ruler — to put the playhead there. A **drag** must still be a marquee, and `Shift`-click must still extend a selection | A click that starts a marquee instead of locating, or a marquee that locates |
| ☐ | ⛔ **Change the metre** in the picker beside the tempo. Bar lines must redraw, and clips must snap to the NEW bars | A picker that changes nothing, or bar lines that disagree with where clips land |
| ☐ | ⚠ **Drag a track's bottom edge to resize it, then have the OS steal the pointer** mid-drag (touch a scroll, `Alt`-Tab away). The header must go **back** to its old height | A header stuck at the dragged size for the rest of the session |
| ☐ | ⛔ **Dragging a file onto the timeline does NOTHING, and that is expected.** TASK-049 is unchecked; import through **File** instead | Reporting it as a regression. ⚠ It never worked — see HANDOFF for the two designs and the decision that is yours |
| ☐ | ⛔ **You cannot delete a marker, and that is expected.** The gesture is your decision — two designs in HANDOFF | Reporting it as a bug rather than making the call |

---

## ▶▶▶ THE EDITOR MATRIX — from Phase 5

⛔ **Run this before ticking Phase Gate 5.** Same rule as the arrangement's:
drive the phase's own demoable outcome through the **SHIPPED** UI, not
`npm run dev`. Every row is something no automated suite can reach.

⚠ A DAW's editors are judged by hand and ear. A green suite over an editor
that feels wrong is the exact failure Phase Gate 4 was written against.

| | test | what would be a finding |
|---|---|---|
| ☐ | ⛔ **THE DEMOABLE OUTCOME, part one.** Double-click a MIDI clip, write a
four-bar part **using only the keyboard**, then undo the whole thing one press
at a time | Any gesture the keyboard cannot reach, or an edit that takes more than one press to undo |
| ☐ | ⛔ **THE ROUTING RULE.** Double-click a MIDI clip → the piano roll. Double-click an **audio** clip → the waveform editor. Then double-click the other kind **without closing the first** | The wrong editor opening, or both panels holding a clip at once |
| ☐ | ⛔ **The audio editor's zoom goes down to the sample.** `Ctrl`+wheel in until individual sample excursions are visible, then keep going | A waveform that turns into a flat line, or a rectangle, at high zoom. That means the file read never happens and the peak cache is being stretched |
| ☐ | ⚠ **Zoom is anchored under the pointer.** Put the pointer on a transient and zoom in and out. It must stay under the pointer | A zoom that walks away from what you were looking at |
| ☐ | ⛔ **Draw a gain envelope** (`Alt`-drag across the waveform), **play it, and hear the level move.** Then undo — ONE press for the whole sweep | A curve that draws and does not sound, or an undo stack with a step per pixel |
| ☐ | ⛔ **Silence a range and hear the hole.** Drag a span, press Silence, play it | A silence you can see and not hear — or a fade into it instead of an edge |
| ☐ | ⛔ **Reverse a clip and hear it backwards**, with the waveform drawn backwards to match | A drawing that disagrees with the sound. That is worse than no drawing |
| ☐ | ⛔ **Remove DC on a file that has an offset**, and confirm the waveform sits on the centre line afterwards | A button that changes nothing, or a click at the moment it takes effect |
| ☐ | ⚠ **Drag a fade handle in the editor, then look at the arrangement.** The same fade must be there | Two surfaces disagreeing about one clip |
| ☐ | ⛔ **Play, and watch the playhead cross the waveform.** It must not appear before the clip starts or stick at the edge after it ends | A playhead pinned to an edge — a readout that lies |
| ☐ | ⛔ **Open a 44.1 kHz file in a 48 kHz session and LISTEN.** It must be at the right pitch, and the top end must not sound glassy or grainy | A pitch that is out — the conversion is not running. Or artefacts: the tests assert pitch, level, length and aliasing, and none of them can hear |
| ☐ | ⛔ **Put the same material at 44.1 and at 48 on two tracks and null them.** Line them up and flip one out of phase | A residue much above the noise floor. ⚠ A resampler is not sample-identical and a perfect null is not the bar; an audible one is a finding |
| ☐ | ⛔ **Turn a clip's Repeat on, over a clip longer than its material, and play it.** The material must repeat seamlessly to the end of the clip | A gap, a click, or a stutter at each repeat. ⚠ The wrap is read in two pieces on the worker; a click there is the seam |
| ☐ | ⚠ **Turn Repeat off again.** The clip must play once and then silence | A button that only ever turns it on |
| ☐ | ⛔ **Press Find hits on a drum break and look at the markers.** They belong on the attacks | Markers between the hits, or four markers on one snare, or none at all on an obvious break |
| ☐ | ⚠ **Press Find hits on a pad or a sustained vocal.** Almost nothing should be marked | A marker every few hops. That is the adaptive threshold failing on a steady sound |
| ☐ | ⛔ **Trim a clip from the left, then Find hits.** Every marker must line up with a hit you can see on the waveform | Markers offset by the trim — the scan reading from the file's start rather than the clip's |
| ☐ | ⛔ **Nothing here touches the file.** After reversing, normalising, silencing and removing DC, open the source `.wav` in another editor | Any change to the file on disk. A producer's sample library is not ours to edit |
| ☐ | ⛔ **Mark a track as a kit and open a clip on it.** The drum grid opens, with named lanes, not a piano roll | The wrong editor — the routing rule has a second copy somewhere |
| ☐ | ⛔ **Set a choke group on an open hat and a closed one, then play them overlapping.** The closed one must stop the open one | Two hats ringing together. A choke group that draws and does not sound |
| ☐ | ⚠ **Sweep across a row of sixteenths in the grid.** Every cell in the sweep goes the same way as the first one | Cells toggling back where the pointer wobbled |
| ☐ | ⛔ **Draw a volume automation curve and PLAY IT.** The fader must move and the level must follow | A curve that draws and does not sound. Or a fader that jumps at block boundaries rather than sweeping |
| ☐ | ⛔ **Draw a curve a hundred bars into the session and play it there** | A fader that steps once a pass rather than sweeping, or one that runs ahead of the playhead. The curve is anchored where the span begins, and that was wrong everywhere except bar 1 |
| ☐ | ⛔ **Stamp a Kata, then PLAY it and LOOK at the lane** | A shape that is saved and counted and neither sounds nor draws. Both come from `value_at_with` now; before the gate, neither did |
| ☐ | ⛔ **Play a six-channel stem, and again with Repeat on** | Silence after the first 28 ms, or all playback dying for the rest of the session. The scratch is two channels wide and a file is not |
| ☐ | ⛔ **Put a loop point in the middle of a curve and play round it.** The curve must be right on both sides of the loop | A sweep that runs backwards through the loop point — the span mechanism failing |
| ☐ | ⚠ **Write automation in Latch, then Touch, and hear the difference.** Latch keeps writing after you let go; Touch stops | Two modes that behave identically |
| ☐ | ⛔ **Stamp one Kata three times, then edit the shape.** All three must change | A stamp that is a copy. It looks identical until this exact test |
| ☐ | ⛔ **Record three takes over the same bars, then swipe a comp across them WHILE PLAYING** | Swipe that only works stopped, or a take that vanishes |
| ☐ | ⛔ **Listen at every comp seam on something sustained** — a held note, room tone, a pad | A dip in the middle of the join. That is a linear crossfade where an equal-power one belongs |
| ☐ | ⛔ **Delete nothing, and find an unchosen take again.** Every take you did not pick is still there | A take that is gone. Nothing is ever deleted without an explicit *Delete take* |
| ☐ | ⛔ **Draw a blade stroke at a shallow angle across several clips.** One press of undo takes the whole stroke back | A stroke that undoes clip by clip |
| ☐ | ⚠ **Watch the millisecond readout while drawing the stroke**, and check the fade you get matches what it said | A readout that does not match the result |
| ☐ | ⛔ **Open Session Rewind, drag it back, and watch the arrangement rebuild.** Then press *Return to now* | Anything that changes without being asked. A scrub that commits is the most frightening gesture in the product |
| ☐ | ⛔ **Branch from a moment, then check BOTH sides survive.** The future you branched away from is still there | A branch that discards the future |
| ☐ | ⚠ **Scrub a session with a few hundred operations in it.** It must stay interactive | A scrub that stalls — the snapshots are not being used |

---

## ▶▶▶ THE MULTI-WINDOW MATRIX — from Phase 5, FR-008

⛔ **This one needs a SECOND DISPLAY, and that is the point.** Everything below
passes on one screen and proves nothing: the requirement is *"editors, mixer and
room detachable to a second display"*.

⚠ Every row is about two windows AGREEING. A detached panel that draws is easy;
a detached panel that draws what is true right now is the feature.

| | test | what would be a finding |
|---|---|---|
| ☐ | ⛔ **Detach the mixer onto the second display and PLAY.** Both windows' meters must move, and the detached one must read the same as the strip in the main window did | Meters at half level, or flickering, in either window. The bank is drained by reading it and two readers would each see half the peaks |
| ☐ | ⛔ **Move a fader in the detached mixer and watch the arrangement.** And the other way round | A window that does not follow. Every webview has its own stores and only the broadcast keeps them together |
| ☐ | ⛔ **Select a track in the detached mixer**, then look at the arrangement's headers, then arm and record | Recording into a track you did not expect — which is the owner's own words for why the rule exists |
| ☐ | ⛔ **Detach the editor, then double-click a clip in the main window.** It must open in the detached window, and that window must come forward | A clip that opens nowhere, or a second editor drawn inside the main window as well |
| ☐ | ⛔ **Close a detached panel with its own X.** The region must come back INSIDE the application | A region that vanishes and cannot be got back without restarting |
| ☐ | ⛔ **Reopen it.** It must come back exactly where and how it was — same position, same size, same scroll | A fresh window in a default spot. It is hidden, never destroyed |
| ☐ | ⛔ **Detach a panel, then RESTART.** Every panel must come back inside the application | A window restored onto a display you have unplugged. That is unreachable, and restarting is the fix a producer reaches for |
| ☐ | ⛔ **Hide a detached mixer while the transport rolls, and watch the main window's meters and xrun count** | Any change. A hidden webview still runs, and a hidden mixer polling the meter bank is work for a window nobody can see |
| ☐ | ⚠ **Drag a detached panel by its bar, and press its button.** Both must work | A button that does nothing — the drag region swallowing the click, which is the classic custom-titlebar bug |
| ☐ | ⚠ **Point at a control in a detached window** and read the status bar at its bottom | Silence. It is the one place in the product where pointing at something could tell you nothing |
| ☐ | ⚠ **Use a keyboard shortcut in a detached editor** — quantize, nudge, delete | A chord that works in one window and not the other |
| ☐ | ⚠ **Change the theme and the language in Settings, then detach a panel.** The new window must open in them | A window in the wrong theme. Preferences are applied per window at creation |
| ☐ | ⛔ **Unplug the second display while a panel is on it** | A panel that is now unreachable with no way back short of restarting |
| ☐ | ⛔ **Detach a panel, then press Play.** Every clip must still sound | Silence. The automation pass republishes the plan fifty times a second and a plan without its streams is inert — see `publish_plan` |
| ☐ | ⛔ **Detach a panel and watch it for a minute with the transport rolling** | Anything at frame rate: a fader stepping, a meter flickering, the CPU climbing. The counters must move only when something changed |
| ☐ | ⚠ **Open a project with no edits in it and detach a panel.** Both windows draw the session | Empty regions. A session nobody has edited answers with serial zero, and that is a real answer |

---

## ▶▶▶ THE PLUGIN HOST MATRIX — from Phase 6

⛔⛔ **THIS IS THE MOST IMPORTANT MATRIX IN THIS FILE RIGHT NOW.** Phase 6 is
built and **not one plugin has ever been loaded by it**: there is none on the
build machine and none on a CI runner. Every *error* path is driven against the
shipped `wavelyne-hostproc` binary — a plugin that is not there, a file that is not
a plugin, a hostile block, a process killed from outside. ⛔ **Every success path
below is untested against real code.**

⚠ **And the gate found exactly why that matters.** The VST 3 class id was being
passed through `CString::new`, which refuses an interior nul — and a TUID is
sixteen raw bytes, about six in ten of which contain a zero. Roughly two-thirds
of a real collection would have failed to load, reporting *"no such plugin"*
about a plugin sitting right there. It was found by **reading**, because no test
in the tree exercises the success path. Assume there are more.

⚠ `clap-validator` and `pluginval` prove the contract. They prove nothing about
whether a producer's favourite plugin loads. ⛔ **Neither is used**: Wavelyne's own
`scripts/host-conformance.mjs` drives the binary that ships, and downloading an
executable to run it is the supply-chain shape `prd.md` § 2.7 forbids.

**Before anything below**: put the plugins in `plugins/` (or point
`WAVELYNE_PLUGIN_CACHE` at where they already are), run
`node scripts/host-conformance.mjs`, and paste the SHA256 it prints into
`PINNED` in that file. Then run it again with `--require`.

| plugin | format | load | render | automate | state save/reload | editor + HiDPI |
|---|---|---|---|---|---|---|
| Vital | VST3 / CLAP | ☐ | ☐ | ☐ | ☐ | ☐ |
| Surge XT | VST3 / CLAP | ☐ | ☐ | ☐ | ☐ | ☐ |
| Dexed | VST3 | ☐ | ☐ | ☐ | ☐ | ☐ |
| TDR Nova | VST3 | ☐ | ☐ | ☐ | ☐ | ☐ |
| Valhalla Supermassive | VST3 | ☐ | ☐ | ☐ | ☐ | ☐ |
| **Freally MIDI Master** | CLAP | ☐ | ☐ | ☐ | ☐ | ☐ |
| **Freally Secretarium** | CLAP / VST3 | ☐ | ☐ | ☐ | ☐ | ☐ |
| A known-bad plugin | any | ☐ | — | — | — | ⛔ must grey out, not take the DAW down |

- ☐ **Kill a plugin's sandbox from Task Manager mid-playback.** The transport must
  keep running and the device must grey out with its name. ⚠ The equivalent is
  automated — `the_real_sandbox.rs` kills the child and asserts the card greys
  and the audio path keeps rendering — but **with no plugin loaded**, so the
  by-hand version is the one that proves it with somebody's synth in it.
- ☐ **Move a plugin's file and reopen the project.** A named placeholder that
  kept its state and automation, with *Locate…*.
- ☐ ⛔ **Point *Locate…* at the WRONG plugin.** It must refuse and name both —
  *"this device is Vital, and that file holds Surge XT"* — never bind silently.
  A silent rebind keeps the old plugin's state, which loads as garbage or
  crashes.
- ☐ ⛔ **A plugin that reports LATENCY, and the null test by ear.** Put TDR Nova
  in a mode that reports delay on one track and nothing on another, play
  something with a transient on both, and listen for flam. ⚠ The automated null
  test cancels to *exactly* zero — but through a delay line standing in for a
  plugin, not through a plugin.
- ☐ ⛔ **Bypass a latent plugin while the transport rolls.** Nothing else may
  move. A bypass that changed the track's delay is the failure users notice.
- ☐ ⛔ **Two instances of the SAME plugin on one track**, with different presets.
  They must not share state — they are two `DeviceId`s and two processes.
- ☐ **A bundle holding several plugins** — Surge XT is one file with four. All
  four must appear as separate rows, and adding one must add that one.
- ☐ ⚠ **Open a plugin's editor on a 200 % display and then on a 100 % one.**
  ⛔ The size must not be multiplied twice — that is the host whose plugin
  windows are enormous on a 4K laptop, and it is the single most common HiDPI
  bug. `win32` and `x11` report **physical** pixels; `cocoa` reports points.
- ☐ ⚠ **On macOS, confirm the editor is a floating window and not a broken
  child.** An `NSView` cannot be a subview of a view in another process, and
  `editor::Embedding::native` says so — this is the check that it behaves.
- ☐ **Add five plugin folders, then try a sixth.** *Add folder* must be disabled
  and its tooltip must say why.
- ☐ **Unplug a drive with a plugin folder on it and rescan.** The row is shown
  as missing and **kept**.
- ☐ **Scan a folder with several hundred plugins in it and keep working.** ⛔ The
  interface must stay responsive and the progress line must name the file it is
  looking at.
- ☐ **Freeze a track with three plugins on it and watch Task Manager.** Three
  `wavelyne-hostproc` processes must go away. Then edit a clip on it: it must
  **thaw**, not play the old audio.

## ▶▶▶ THE DEVICE MATRIX — from Phase 7

⛔ Wavelyne's own devices. The gate suite measures every one of them; **none of
these rows is something a measurement can answer.**

⚠ Run these against the SHIPPED binary over CDP or by hand, not against a test
harness. Phase Gates 4, 5 and 6 each found defects that only the shipped
application could show.

| | test | what would be a finding |
|---|---|---|
| ☐ | ⛔ **Add one of Ronin's own devices to a track from the browser.** ⚠ This is the row that was missing when the whole roster turned out to be unreachable — the browser listed only scanned plugins and `device_add` refused every stock uid. Check the badge says **Ronin**, not CLAP | A producer who cannot reach a single one of the devices this phase built |
| ☐ | ⛔ **Type "compressor" into the browser's filter.** `Vise` must come up. Then "reverb", "delay", "tape" — every one of Wavelyne's names is evocative and none of them says what it does | Seventy-five names nobody can find, which § 1 says is worse than generic ones |
| ☐ | **Open every one of the 54 built panels in turn.** Each draws its controls, its readout moves with the knob, and the readout matches what the DSP is using | A panel that draws nothing, or a readout stuck at its default |
| ☐ | **Open a panel for one of the 21 declared devices.** It must show its name and what it is, and **no controls at all** | Invented ranges that look authoritative |
| ☐ | ⛔ **Read a curve off an equaliser panel and check it against the sound.** Sweep a band and confirm the drawn dip is where you hear the dip | A curve that is decoration rather than measurement |
| ☐ | **Copy a recipe from a device, paste it into a chat client, paste it back.** It must survive the round trip unbroken — no wrapping, no autolinking, no smart quotes | A line that arrives in two pieces at the other end |
| ☐ | ⛔ **Paste a DELIBERATELY DAMAGED recipe.** Delete a character from the middle, add one, change the version to `9`. Each must produce a sentence naming what is wrong and change nothing | A silent no-op, or a device that half-applied |
| ☐ | **Paste a recipe for a different device onto a device.** It must say which device it is for rather than applying whatever indices line up | Two eight-control devices taking each other's settings |
| ☐ | ⛔ **Save a chain with a hosted plugin in it, restart Wavelyne, recall it.** The plugin's own state must come back — open its editor and check a control it does not expose to the host | A preset that restores the order and loses the sound |
| ☐ | ⛔ **Recall a chain preset on a machine that does not have one of its plugins.** The other devices must arrive in the right order and the missing one must be a placeholder offering *Locate…* | A refused preset, which is a preset nobody can share |
| ☐ | **Recall a preset saved against an older version of a plugin you have since updated.** The warning must appear and name both versions | A silently mangled state |
| ☐ | **Undo a recalled chain.** ONE press of `Ctrl+Z` | Four devices to undo one gesture |
| ☐ | ⛔ **Listen to `Waypoint` across a section boundary.** It must already be holding the chorus when it arrives, not catching up to it | The advantage claimed and not audible |
| ☐ | ⛔ **Listen for allocation over a long session.** ⚠ The counting allocator now measures every device over one block at every extreme (`no_stock_device_allocates_while_it_is_processing`), so what is left for a human is the case it cannot reach: ten devices at their heaviest settings for five minutes, listening for a click that is not in the audio | An allocation that only happens on the ten-thousandth block — a ring wrapping, a table growing once |

## ▶▶▶ THE ROOM MATRIX — from Phase 9

⛔ Two machines, two networks, and where possible two countries. Nothing in CI
touches a real internet.

| | test | what would be a finding |
|---|---|---|
| ☐ | **Two peers, broker disabled**, from a code pasted through Discord | Anything that needs the broker |
| ☐ | **Code ready in ≤3 s**, with the "preparing your code…" state visible | An instant code (trickle ICE did not finish) or a spinner with no explanation |
| ☐ | **Under 60 s** from *Create room* to a second peer inside | — |
| ☐ | **Four peers**, third and fourth joining with one paste each | A joiner needing more than one exchange |
| ☐ | **Join while the transport is running** | Playback stopping |
| ☐ | ⛔ **A deliberately symmetric-NAT network** (many mobile hotspots) | A spinner instead of the specific diagnosis in FR-C09 |
| ☐ | **Both peers edit the same note at once** | The two machines disagreeing afterwards |
| ☐ | **`Ctrl+Z` after the other person edits** | Undoing *their* work |
| ☐ | **Pull the network cable mid-session** | Anything other than a clean drop, their cursor released and the roster updated |
| ☐ | **Voice for 30 minutes** — echo cancellation, gate, push-to-talk | Echo, or voice auto-disabling to save bandwidth |
| ☐ | **Four cameras + one screen share at once**, upload measured | More than ~3.1 Mbps up |
| ☐ | **Takeover**, passed back and forth ten times | A lost edit, or a revoke that needed confirming |
| ☐ | **Shared File Explorer** — offer, browse, audition, drag a file, revoke mid-transfer | A transfer surviving revocation, or a path escaping the grant |
| ☐ | ⛔ **A full Kumite battle with strangers**, 4 rounds × 8 bars | ⛔ A gesture lost at the buzzer |
| ☐ | **The Split Sheet after that battle** | Numbers that do not match what people remember doing |

### ⛔⛔ THE SAMPLE LICENCE BOUNDARY — TASK-106A/106B/106C

⛔ **These are the rows that decide whether Wavelyne can be accused of moving other
people's sample packs.** The gates prove the bytes are stripped; only two real
machines with two real libraries prove a producer can still work.

| | test | what would be a finding |
|---|---|---|
| ☐ | ⛔⛔ **Join a host whose song uses a pack you ALSO own**, filed at a different path and in a differently-named folder | ⛔ The clips not playing. Owning the pack must be enough, with no locating step |
| ☐ | ⛔⛔ **Join a host whose song uses a pack you do NOT own** | ⛔ A silent clip with no explanation. The panel must name the pack and the file |
| ☐ | ⛔⛔ **Watch the wire** (Wireshark, or the data channel logged) while the host drags a sample onto a track mid-session | ⛔⛔ **ANY audio, ANY absolute path, ANY user name crossing.** This is the finding that matters most on this page |
| ☐ | **Own a DIFFERENT release of the same pack** (16-bit vs 24-bit, or a v1 vs v2) | Wavelyne silently substituting your file — it must say *"you have a different version"* and leave the clip missing |
| ☐ | **The badge, with a pack you both bought** | No mark, or a mark on a pack only one of you has |
| ☐ | **The badge, on a library of 50 GB** | The browser stalling while it hashes. The cheap pass must draw first |
| ☐ | **A pack you renamed the folder of** | No mark — pairing is by digest and must survive a rename |
| ☐ | ⚠ **Your own recording**, made in Wavelyne, in a shared song | It arriving on the far side. It must NOT — and if the owner decides that is wrong, this row is where it changes |
| ☐ | **Leave the room** | The badges staying on screen afterwards |

## ▶▶▶ THE FEEL MATRIX — the things only a producer can judge

| | test | what would be a finding |
|---|---|---|
| ☐ | **Every gesture in FR-021**, by hand, in the piano roll, the drum grid, the automation lane and the arrangement | Any gesture that behaves differently in one of the four |
| ☐ | **The Cut** across four clips at three angles | A fade length that does not match the readout |
| ☐ | **Knob feel** — coarse, `Shift`-fine, double-click default, right-click type | A knob that needs more than one screen height of travel |
| ☐ | **Fader feel** at every window size | A fader whose travel changed with the window |
| ☐ | ⛔ **Resize the window through eight sizes** | ⛔ Any dead gutter at the right-hand end of any toolbar (§ F-35) |
| ☐ | **The panel glyph row at 16 px** | Two glyphs you cannot tell apart at a glance (§ F-34) |
| ☐ | ⛔ **The application icon at 16 px, on a real taskbar, in both a light and a dark OS theme.** Owner instruction 2026-08-24 made the splash figure the icon (`scripts/make-app-icon.mjs`), which overrides the argument in `scripts/generate-icon.mjs` that a full-body figure loses its silhouette when it is shrunk that far. ⚠ **A rendered check at 16/24/32/48 px already says the concern is real**: on a light taskbar the figure reads from about 24 px, on a **dark** one it is a dark smudge at 16 px. That is a judgement for a human at a real machine, not a test. ⚠ **Superseded 2026-09-16**: `images/icon-main.png` is now the icon everywhere — application, installers, favicons and the docs site — and `images/icon-mark.png` was deleted by the owner. Reversing to the drawn mark is two commands, `node scripts/generate-icon.mjs` then `npx tauri icon images/icon-mark.png`, because the mark is still generated on demand but no longer kept in the tree | An icon nobody can pick out of a taskbar, or one that disappears into a dark theme |
| ☐ | **The splash**, then skip it at 100 ms, then with reduced motion on | An animation that delayed the arrangement |
| ☐ | **Chord mode across a whole scale**, played from a MIDI keyboard | A chord that is out of key, or a recorded clip that is not editable note by note |

## ▶▶▶ THE LOCALISATION MATRIX — every phase

| | test |
|---|---|
| ☐ | All 18 languages × 2 themes screenshotted, downloaded and **eyeballed** — a green sweep nobody looked at is the same as no sweep |
| ☐ | Arabic RTL: panels, sliders, the arrangement's direction, the room roster |
| ☐ | German, Russian, Vietnamese at 150 % OS scaling — clipped strings live here |
| ☐ | Japanese, Korean, Chinese: no tofu anywhere, on a machine with default fonts only |
| ☐ | English is first in every picker and the other 17 are alphabetical |
| ☐ | ⛔ **Open a device panel in German, French and Japanese and READ THE KNOBS.** The gates prove every label has a string and that no string is silently English; **no gate can tell you the string is the right word.** A native producer glancing at a compressor is the only check that finds `Ansprechzeit` where `Attack` belonged | A panel that is technically translated and reads like machine output |
| ☐ | ⚠ **The multiband grid specifically**, in German, Russian and French — `Höhen-Ratio Up`, `Порог низких`, `Attack bas-médium`. It is composed from a per-language pattern rather than written out, so an error here is an error in sixteen cells at once | One wrong word order repeated across the whole grid |
| ☐ | **Every label at 150 % scaling in German and Russian.** The longest are `Tonhöhen-Hüllkurvenzeit` and `Кратность передискретизации`; a knob caption has less room than a menu item | A control whose name is clipped to something that reads as a different word |

## ▶▶▶ THE LEGAL AND PRIVACY MATRIX

| | test | what would be a finding |
|---|---|---|
| ☐ | **First run**: nothing works before *Agree* — not the explorer, not a device, not a room | Any feature reachable before acceptance |
| ☐ | Edit `EULA.md`, relaunch | It must ask again |
| ☐ | **Packet-capture a whole session** with the update check off and no room open | ⛔ **Any outbound packet at all** |
| ☐ | Open a room, capture again | Only STUN and the peers — nothing else |
| ☐ | Press *Check for updates* | One request for `latest.json`, nothing about the machine |
| ☐ | Force a panic, then force a render throw | Two report files; playback survives the second one |
| ☐ | Read a crash report end to end | ⛔ Any file path, project name, room code or peer address in it |
