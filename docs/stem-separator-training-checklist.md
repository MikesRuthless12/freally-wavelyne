# Your stem separator: the step-by-step checklist (TASK-723A)

*Written 2026-12-01 for the owner, at his word: "set up a step-by-step on how to do this myself … record and do everything within my app … a complete checklist of everything i need to do and i will do it ALL within my own code/project".*

Everything happens in **Freally Wavelyne**, with **Freally MIDI Master** and your own library. It runs on your own PC, for free.
- ✅ **built**: the feature is in Wavelyne today.
- ⏳ **to build**: its task is named, and until it ships the workaround is given.

---

## Before you start: three tasks first (your word, 2026-12-01)

- [ ] **TASK-1201, ASIO:** the lowest latency for recording.
- [ ] **TASK-810, loop recording:** takes back to back.
- [ ] **TASK-722, the training-data generator:** thousands of songs from MIDI Master, with every stem exact.

Your two models start only after these three: the stem separator (TASK-723A) and the vocal chain for the bundled Takelight (TASK-723B, section 12).

## 0. The rules, before anything is recorded

- [ ] **Only your own material, or material you have written permission for.** That means your voice, your playing, your renders, and friends who sign a release (section 7).
- [ ] ⛔ **Never:** bought albums or singles (your "Iceman" FLACs included), streamed music, purchased sample packs (royalty-free or not), sounds bundled with another DAW, or plugins that carry sounds (sample-based instruments and their libraries).
- [ ] **Bought effect plugins** (EQ, compression, reverb) on your own voice: read each one's licence once, then add a line for it in `docs/legal-review.md`.
- [ ] **Google's Lyria:** only after Google's terms for this exact use are read and recorded (TASK-723A).
- [ ] **Your co-produced song:** only with your co-producer's signed release and the sample maker's written yes. Without its stems it cannot train anyway.

## 1. The lowest latency

- [ ] **Today (✅ built):** Settings → Audio.
  - Choose your interface, and **WASAPI exclusive**.
  - Set the smallest buffer that doesn't crackle: try 64 samples, then 128.
  - Pick the sample rate you'll keep for every session: **48 kHz**.
- [ ] **When ASIO ships (⏳ TASK-1201, before v1.0.0):** Settings → Audio → the driver **ASIO**.
  - 64-sample buffer.
  - The driver's own control panel opens from Settings.
  - It comes through Steinberg's free GPLv3 option, with nothing signed and nothing of Steinberg's in your repo.
- [ ] Wavelyne measures the round trip and lines your takes up by it (`latency::report`), so the takes land on the beat.
- [ ] Use headphones while you record, so the beat never bleeds into the vocal mic.

## 2. The session

- [ ] New project. Set the tempo and key, at 48 kHz.
- [ ] **One track per stem**, named the same way every time:
  - `vocal-lead`, `vocal-double`, `vocal-harmony`, `vocal-adlib`;
  - `drums`, `bass`, `keys`, `guitar`, `other`.
- [ ] ⏳ **The training-session template** (TASK-723A) will make these tracks in one click. Until then, make them once and save the project as your template.

## 3. The music, from MIDI Master and your own library

- [ ] Load **Freally MIDI Master** on an instrument track. Today's cleared build, with descriptive style names, is in `_release-builds\2026-12-01\`.
- [ ] Pick a style, then generate drums, bass, chords and melody, **each part on its own track**. A part on its own track is its own stem.
- [ ] Play them with your own sounds: **Wavelyne Modelled Synth** (✅ MIDI Master's 248 instruments), Wavelyne's kits, and your own library.
- [ ] **Vary everything** between sessions: style, tempo, key, kit, sounds, the mix.
- [ ] ⏳ **Thousands of these, automatically** (TASK-722): the data generator renders whole songs from MIDI Master's library by itself. You only start it and leave the PC on.

## 4. Recording your vocals

- [ ] Arm the vocal track (✅), choose the input (✅), and turn monitoring on (✅).
- [ ] Count-in (✅) and metronome (✅) as you like. Use punch in and out (✅) to fix a line.
- [ ] **Takes back to back:**
  - ✅ **comping with take lanes and crossfades**;
  - ✅ **Shadow Takes**, which keeps the unchosen takes, collapsed;
  - ⏳ **loop recording** (TASK-810): until it ships, press record again for each take, and they stack in the lanes.
- [ ] **Comp** the best lead into one clean take. **Keep the raw takes too**: they are training material as well.
- [ ] **Record dry.** No effects printed on the recording; effects come later, in the mix.
- [ ] **Variety is quality.**
  - Different rooms, mics and distances.
  - Sing, rap, whisper, belt.
  - Doubles, harmonies, ad-libs.
  - Quiet and loud.

## 5. Mixing and mastering

- [ ] Mix with Wavelyne's own devices. Bought effects only once they're in `legal-review.md` (section 0).
- [ ] **Each session, several finished mixes:** dry, wet, loud, quiet, a master for each platform (✅ the loudness and platform table on the master).

## 6. Exporting the pairs

- [ ] **Export → stems** (✅): one file per track, all the same length from the same start, 48 kHz / 24-bit WAV.
- [ ] **Export → master** (✅): each mix version.
- [ ] Name them so the pairs are clear:
  - `2026-12-03_session-01_vocal-lead.wav`, `…_drums.wav`;
  - `…_mix_spotify.wav`, `…_mix_dry.wav`.
- [ ] ⏳ TASK-723A adds one command that exports the stems and every mix version as pairs.
- [ ] Check: the stems played together must sound the same as the dry mix. If they don't, something was printed on the master only.

## 7. Friends who sing or rap for it

- [ ] A short written release, signed before their takes are used. Its words should say:
  - who they are and the date;
  - that they recorded the takes;
  - that you may use them to train Freally's stem-separation model;
  - that the model will be free and open source (GPL-3.0) and given to anyone;
  - that the audio itself is never published.

  A lawyer's free clinic can check the wording.
- [ ] Keep the signed release with the session, and add a line in `legal-review.md`.

## 8. The dataset

- [ ] Three folders, never mixed:
  - `train/`, most sessions;
  - `validation/`, a few;
  - `test/`, a few, **never** trained on.
- [ ] A line per session in the provenance log: the date, who performed, the release form, the plugins and their licences.
- [ ] The audio stays on your PC and your Google Drive. It never goes into a repository; the weights and the code do.

## 9. Training (Claude does this part)

- [ ] Claude writes the generator, the training code (built on Demucs's MIT design, starting from random) and the tests.
- [ ] Training runs on your **RTX 4070 Laptop (8 GB)** while you're away: mixed precision, short segments. The RAM floor rule holds.
- [ ] Every run is logged with its data seed and commit. Its weights are hashed and recorded.

## 10. The benchmark against the other DAWs

- [ ] Use only the `test/` songs, never trained on.
- [ ] Separate them with Wavelyne, and with every DAW you own that has a separator (FL Studio, Ableton Live Suite 12.3+, …). Read each one's licence for benchmarking first.
- [ ] Score everything with the **same SDR script**, per stem (vocals, drums, bass, other).
- [ ] ⛔ **Their outputs are measured only, never trained on.**
- [ ] The numbers go in the register and the docs. Nothing is claimed until a measurement says so.

## 12. The vocal-chain model for Takelight (TASK-723B)

- [ ] **Your raw takes, kept raw:** every vocal session from section 4 also exports the comped lead and the raw takes **dry**, with no effects printed.
- [ ] **Your own mix of the same take:** for each session, export the finished vocal you made in Wavelyne, through its devices and Takelight. Name it `…_vocal-lead_mixed.wav`, beside `…_vocal-lead.wav`.
- [ ] **Say the style in words** in the session log: *"bright, upfront, dry rap vocal"*, *"dark, wide, wet R&B vocal"*. ⛔ Never an artist's name.
- [ ] Wavelyne then makes thousands of training pairs from your raw takes on its own: random chains of its own devices, with every setting known. You only leave the PC on.
- [ ] **The A/B:** on takes it never trained on, you compare its suggested chain blind against your own mix, and against the old chain, before that is retired.
- [ ] ⛔ No purchased record, ever. The old chains built from the bought album are disclosed in Takelight's legal review and replaced by this model.

## 11. Done when

- [ ] Both modes ship: *Quick* (DSP) and *High quality* (the model).
- [ ] The SDR table is written down, and the legal row is *cleared*.
- [ ] TASK-547A lets `v1.0.0` be tagged, together with ASIO.
