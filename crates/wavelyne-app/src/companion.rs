//! ⛔⛔ **THE `.wavelyne` FILE THAT IS ALSO A FOLDER ANY DAW CAN OPEN** — TASK-125,
//! FR-065, § F-29.
//!
//! ▶ *"Project files are hostage-taking everywhere else."* One file is the whole
//! session in Wavelyne; this is the companion export that resolves it into ordinary
//! stems, ordinary MIDI, a tempo map and a README — so **a collaborator without
//! Wavelyne is never stuck.**
//!
//! ```text
//! MySong.wavelyne.export/
//!   stems/     01-Drums.wav  02-Bass.wav  …
//!   midi/      01-Drums.mid  …
//!   MySong.mid
//!   tempo-map.txt
//!   README.txt
//! ```
//!
//! # ⛔ Why it is here and not in `wavelyne-project`
//!
//! § F-29 and the roadmap both name `crates/wavelyne-project/src/companion.rs`, and
//! **that file cannot exist.** `wavelyne-project` depends on serde, serde_json,
//! thiserror, ts-rs and uuid — it cannot render audio and must not learn how, or
//! the crate that holds the undo history starts pulling in an audio graph. The
//! rendering half lives in `wavelyne-app`, which already owns `bounce`.
//!
//! # ⛔ A muted track is RENDERED and LABELLED, never silently omitted
//!
//! § F-29: *"Never silently omit a muted or frozen track; render it and label
//! it."* ⚠ **`bounce::stems` cannot be used as-is for this**, and finding out why
//! is most of what this module is:
//!
//! - `wavelyne_audio::mixer::audible_with` puts **mute before solo**, so soloing a
//!   muted track for its stem renders **silence**. A correctly-named,
//!   correctly-lengthed silent WAV is § F-29's forbidden *"silently omit"* in its
//!   worst form, because the file looks right. ▶ This clones the mixer and clears
//!   the mute for the render, then says so in the README.
//! - `bounce::stems` **skips tracks with no clips** — right for MixSir, whose
//!   § 1 says the strip count is discovered, and wrong here: an empty track is
//!   not a muted one, and a collaborator counting parts should find them all.
//!
//! # ⚠ What this export does NOT contain, and the README says so
//!
//! ⛔ **Plugins.** `bounce` passes `NoVoices` because it runs on a worker thread
//! and does not own the plugin sandboxes — `src-tauri` does. Every stem is
//! therefore rendered **without any VST 3 or CLAP on the session**. That is a
//! pre-existing defect of the whole bounce path rather than of this task, and
//! shipping it silently would be the worse choice: the README names it.

use std::path::Path;

use wavelyne_audio::mixer::Mixer;
use wavelyne_explorer::smf::{OutNote, OutSong, OutTrack};
use wavelyne_project::project::Project;
use wavelyne_project::track::TrackKind;

use crate::bounce::{BounceError, Stem};
use crate::exporting::Bouncing;

/// What a finished export produced, for the panel to report.
#[derive(Clone, Debug, PartialEq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct CompanionReport {
    /// Where it was written.
    pub folder: String,
    /// ⛔⛔ **Whether the summed mix was written** — `Writes::master`.
    ///
    /// ▶ It could not be, before 2026-09-17: the companion export wrote stems
    /// and MIDI and never a mix, while `Writes::master` defaulted to true. The
    /// panel reports it so *"I asked for the mix"* and *"the mix is there"* are
    /// the same sentence.
    pub master: bool,
    /// How many audio stems were written.
    pub stems: u32,
    /// How many MIDI parts were written.
    pub midi: u32,
    /// ⛔ The tracks that were muted and were rendered anyway, by name. The
    /// panel names them so a producer is not surprised by what a collaborator
    /// can hear.
    pub rendered_muted: Vec<String>,
}

/// Why an export could not be written.
#[derive(Debug, thiserror::Error)]
pub enum CompanionError {
    /// The render refused.
    #[error("{0}")]
    Bounce(#[from] BounceError),
    /// The filesystem refused.
    #[error("the folder could not be written: {0}")]
    Io(#[from] std::io::Error),
}

/// ⚠ Two digits, so a folder listing sorts the way the arrangement reads. A
/// session with more than ninety-nine parts still sorts correctly because the
/// width grows with the count.
fn numbered(index: usize, total: usize, name: &str, extension: &str) -> String {
    let width = total.to_string().len().max(2);
    format!(
        "{:0width$}-{}.{extension}",
        index + 1,
        safe(name),
        width = width
    )
}

/// ⛔ **A file name a producer's operating system will actually accept.**
///
/// ⚠ [`crate::takewire::safe_stem`] is the rule, shared with the take wire and
/// the session card. ⛔ It was written out here character for character, and the
/// three copies had already drifted on the length cap.
fn safe(name: &str) -> String {
    crate::takewire::safe_stem(name, crate::takewire::MAX_TAKE_NAME_CHARS, "part")
}

/// ⛔⛔ **WHERE AN EXPORT GOES — and the ONLY way to work it out.**
///
/// ▶ **`main.rs` built this itself and used the project name RAW.** Every
/// *track* name that becomes a filename goes through [`safe`]; the project name,
/// which becomes a whole **path component of the destination**, did not. ⛔ The
/// name is arbitrary attacker text: `room_adopt_snapshot` takes a snapshot
/// straight from the page, `Project::shared` deliberately clears `path`,
/// `embedded` and `peaks_chunk` but **not** `name`, and the only constraint
/// anywhere is a 512-byte length cap.
///
/// # ⛔ On Windows this is worse than `..`
///
/// `Path::join` does not merely append. Per `PathBuf::push`:
/// - `..\..\x` — resolved by `create_dir_all`, so the export escapes the folder
///   the producer picked.
/// - `C:\Windows\Temp\x` or `\\attacker.example\share\loot` — prefix **and**
///   root, so the join **discards the chosen folder entirely**. The producer's
///   dialog choice is ignored and a UNC name opens an SMB session to a machine
///   the attacker names, carrying the producer's Windows credentials and then
///   their fully rendered stems.
/// - `C:foo` — a prefix with no root replaces `self` outright (drive-relative).
/// - `\Windows\x` — a root with no prefix replaces everything but the drive.
///
/// ⚠ And a plain `/` from an entirely **benign** collaborator does the same
/// thing quietly.
///
/// ▶ **So the caller does not get to build this path.** It hands over the folder
/// the producer chose and the project; the leaf is scrubbed here, by the same
/// rule every other name in the export follows, and
/// `a_project_name_cannot_escape_the_folder_the_producer_chose` drives the whole
/// list above at this function.
#[must_use]
pub fn folder_in(chosen: &Path, project: &Project) -> std::path::PathBuf {
    chosen.join(format!("{}.wavelyne.export", safe(project.name())))
}

/// ⛔ **The tempo map, as plain text.**
///
/// ⚠ Every mark, not just the first — a song that slows down at bar nine is a
/// song whose collaborator needs to know that.
fn tempo_map(project: &Project) -> String {
    // ⚠ **Tick and SECONDS, not bar.** `Project` has no bar accessor, and working
    // one out here would be a second answer to "which bar is this" beside the
    // ruler's own — the shape of duplicate this codebase keeps finding. Seconds
    // is unambiguous and is what an importing DAW can actually line up against.
    let mut out = String::from(
        "# Tempo map
#
# tick	seconds	bpm
",
    );
    let marks = project.tempo_map();
    if marks.is_empty() {
        out.push_str(
            "0	0.000	120.00
",
        );
    } else {
        for mark in marks {
            out.push_str(&format!(
                "{}	{:.3}	{:.2}
",
                mark.tick,
                project.seconds_at(mark.tick),
                mark.bpm
            ));
        }
    }
    out.push_str(
        "
# Time signatures
#
# tick	numerator/denominator
",
    );
    for mark in project.time_sig_map() {
        out.push_str(&format!(
            "{}	{}/{}
",
            mark.tick, mark.numerator, mark.denominator
        ));
    }
    out
}

/// ⛔ **The README — what this folder is, and what it is missing.**
fn readme(project: &Project, report: &CompanionReport) -> String {
    let mut out = String::new();
    out.push_str(&format!("{}\n", project.name()));
    out.push_str(&"=".repeat(project.name().chars().count().max(3)));
    out.push_str("\n\nThis folder was exported from Freally Wavelyne so that it can be\n");
    out.push_str("opened without Wavelyne. Everything here is an ordinary file.\n\n");

    out.push_str("WHAT IS HERE\n");
    out.push_str(&format!(
        "  stems/   {} audio parts, each the full length of the song, so\n",
        report.stems
    ));
    out.push_str("           they line up if you drop them all at bar 1.\n");
    if report.midi > 0 {
        out.push_str(&format!(
            "  midi/    {} MIDI parts, one per part.\n",
            report.midi
        ));
        out.push_str("           The same parts in one type-1 file are beside this README.\n");
    }
    // ⛔ IA7 — what `tempo_map` actually writes: tempo by tick and seconds, metre
    // by tick. It said "by tick and bar" over a file with no bars in it.
    out.push_str("  tempo-map.txt  every tempo change by tick and seconds, and every time\n");
    out.push_str("                 signature by tick.\n\n");

    out.push_str("TEMPO\n");
    let bpm = project.tempo_map().first().map_or(120.0, |mark| mark.bpm);
    out.push_str(&format!(
        "  Starts at {bpm:.2} BPM. See tempo-map.txt for changes.\n\n"
    ));

    if !report.rendered_muted.is_empty() {
        out.push_str("MUTED PARTS, RENDERED ANYWAY\n");
        out.push_str("  These were muted in the session and have been rendered so you\n");
        out.push_str("  have them. Mute them again if you want what was being heard:\n");
        for name in &report.rendered_muted {
            out.push_str(&format!("    - {name}\n"));
        }
        out.push('\n');
    }

    // ⛔ THE HONEST PARAGRAPH. Shipping this silently would be the worse choice.
    out.push_str("WHAT IS NOT HERE\n");
    out.push_str("  Plug-ins. Wavelyne renders these stems without any VST 3 or CLAP\n");
    out.push_str("  instrument or effect that was on the session, so a part that got\n");
    out.push_str("  its sound from a plug-in will not sound like it did. Wavelyne's own\n");
    out.push_str("  devices ARE included. This is a known limit of the export and not\n");
    out.push_str("  something you have done wrong.\n\n");
    // ⚠ True since CRAPP1: the render sweeps each track's volume lane per
    // block, as the live worker does. Volume is the one lane the engine plays.
    out.push_str("  Volume automation is baked into the audio, not exported separately.\n");
    out
}

/// ⛔ **Writes the whole companion folder.**
///
/// `into` is the folder to create — the caller has already asked the producer
/// where. Every part is rendered at the song's full length so they line up when
/// dropped at bar 1.
///
/// ⚠ **`report` is called with a [`Bouncing`] as each file begins and as the
/// blocks of it land** — TASK-097A's *"per-file progress AND overall progress
/// when writing stems, because 'file 7 of 24' is the number a producer actually
/// wants."* ⛔ It reaches the page through the meter snapshot and nothing else;
/// see [`crate::exporting::Permille`].
///
/// # Errors
/// [`CompanionError`] — the render refused, or the disk did.
#[allow(clippy::too_many_arguments)]
pub fn export(
    project: &Project,
    mixer: &Mixer,
    projection: &crate::mixer::Projection,
    into: &Path,
    settings: &crate::exporting::ExportSettings,
    report_progress: &dyn Fn(Bouncing),
) -> Result<CompanionReport, CompanionError> {
    // ⛔⛔ **IA6 — THE RATE THE PRODUCER CHOSE, NOT THE ONE THE INTERFACE RUNS
    // AT.** `ExportSettings::sample_rate` had no production reader: Settings ▸
    // Export offered 44.1 to 192 kHz and every file came out at the session's
    // rate, whatever the header was asked to say. ⚠ `bounce::render` renders at
    // it — devices, clip streams and all — see its IA6 note. ⛔ And never above
    // what the format holds: an MP3 renders at 48 kHz at most (review item 7).
    let sample_rate = settings.render_rate();

    // ⛔⛔ **WHAT THE PRODUCER ASKED FOR, AND UNTIL 2026-09-17 NOBODY ASKED.**
    //
    // ▶ Settings ▸ Export has offered a format, a depth, a dither, a sample
    // rate, three *Writes* checkboxes, a stem pattern, a folder, a normalise
    // switch and a tail for two phases. Every one of them was written to
    // `preferences.json` and **read by nothing**: `ExportSettings` was a type
    // the product never constructed, and `export` hard-coded 24-bit WAV, its own
    // numbering, and every track whatever the checkboxes said.
    //
    // ⚠ `Writes::default()` is master off, stems on, MIDI on — no, it is
    // *master on* — so a producer who never opens Settings gets the mix, which
    // is what "export" means when nobody has said otherwise.
    let tail_frames = settings.tail_frames(sample_rate);

    // ⛔⛔ **EVERY REFUSAL A RENDER CAN MAKE, BEFORE THE FOLDER EXISTS** —
    // review item 9, 2026-09-25.
    //
    // ▶ This made its folder and then asked the render, which refused a song
    // past the cap — in FRAMES — leaving a producer an empty
    // `*.wavelyne.export` and a number they could not read. ⚠ Asked once, up
    // front: past ten minutes at any rate, or more than the machine can set
    // aside, the answer names the minutes and the rate and nothing is written.
    //
    // ⚠ **What one file holds at its peak**: the render, plus a scaled copy
    // when it is normalised, plus FLAC's integer copy — `write_stem` and
    // `export::encode_flac` each build one beside it. ⚠ One file at a time: a
    // render is written and dropped before the next begins.
    if settings.writes.master || settings.writes.stems {
        let buffers = 1
            + usize::from(settings.normalise)
            + usize::from(settings.chosen_format() == wavelyne_audio::export::Format::Flac);
        crate::bounce::preflight(project, sample_rate, tail_frames, buffers)?;
    }
    std::fs::create_dir_all(into)?;

    let stems_dir = into.join("stems");
    if settings.writes.stems {
        std::fs::create_dir_all(&stems_dir)?;
    }

    // ⛔ **Every track, including empty and muted ones.** See the module header
    // for why `bounce::stems` cannot be reused here.
    let tracks = project.tracks();
    let mut report = CompanionReport {
        folder: into.display().to_string(),
        master: false,
        stems: 0,
        midi: 0,
        rendered_muted: Vec::new(),
    };

    // ⛔ **A copy with every mute cleared, so a muted part's STEM is rendered
    // rather than handed over as a silent file that looks correct.**
    //
    // ⚠ **Built once, outside the loop.** It was rebuilt per track, and it does
    // not depend on the track: the same whole mixer — every channel, every
    // device chain — was deep-copied thirty-two times to export thirty-two
    // stems, and every copy was identical.
    //
    // ⛔⛔ **CRAPP2 — FOR THE STEMS, AND ONLY FOR THE STEMS.** The mix below
    // was rendered from this copy too, so the file a producer sends as *the
    // mix* had every part they had muted playing in it. The mix is what the
    // session plays, mutes and all.
    let mut unmuted = mixer.clone();
    unmuted.clear_mutes();

    // ⛔ **The denominator is known before the first file is written.** A bar
    // whose total arrives late reads as a job that keeps getting longer — so
    // every file this function will write is counted first: one stem per track,
    // one MIDI file per MIDI track, and the one combined MIDI file when there is
    // any MIDI at all. ⚠ The tempo map and the README are not counted: they are
    // two small text writes and a bar that jumped for them would be noise.
    //
    // ⛔⛔ **AND IT COUNTS WHAT THIS EXPORT WILL WRITE, NOT WHAT AN EXPORT CAN.**
    // ⚠ `Writes` is three checkboxes, and a denominator that ignored them
    // would leave the bar stuck below 100 % for the whole of a stems-only
    // export — which reads as a job that never finished.
    let midi_count = if settings.writes.midi {
        tracks.iter().filter(|t| t.kind == TrackKind::Midi).count()
    } else {
        0
    };
    let stem_count = if settings.writes.stems {
        tracks.len()
    } else {
        0
    };
    let master_count = usize::from(settings.writes.master);
    let files = u32::try_from(master_count + stem_count + midi_count + usize::from(midi_count > 0))
        .unwrap_or(u32::MAX);
    let at = |file: usize| u32::try_from(file).unwrap_or(u32::MAX);

    // ⛔⛔ **THE MIX ITSELF — `Writes::master`, WHICH NOTHING COULD PRODUCE.**
    //
    // ▶ `Writes` has meant *master, stems, MIDI* since TASK-097A and
    // `master` defaults to **true** — *"the thing a producer means by export
    // when they have not said otherwise"*. ⛔ The companion export wrote stems
    // and MIDI and **never a mix**, so the one output the default asks for was
    // the one output the product could not make.
    //
    // ⚠ `solo: None` is the whole difference: the same render, with nothing
    // soloed, is the summed mix through the same master chain.
    if settings.writes.master {
        report_progress(Bouncing {
            file: 1,
            files,
            permille: 0,
        });
        let samples = crate::bounce::render(
            project,
            // ⛔ CRAPP2 — the session's own mutes. See `unmuted`.
            mixer,
            projection,
            sample_rate,
            None,
            crate::bounce::Reading::Audible,
            tail_frames,
            &|permille| {
                report_progress(Bouncing {
                    file: 1,
                    files,
                    permille,
                });
            },
        )?;
        let mix = Stem {
            track: None,
            name: project.name().to_owned(),
            samples,
            sample_rate,
        };
        // ⚠ In the folder's ROOT, not in `stems/`. It is the thing a
        // collaborator opens first, and burying it among thirty files is the
        // opposite of § F-29's *"must never be stuck"*.
        let path = into.join(format!(
            "{}.{}",
            safe(&settings.stem_name(project.name(), "mix")),
            settings.chosen_format().extension()
        ));
        write_stem(&path, &mix, settings)?;
        report.master = true;
    }

    for (index, track) in tracks.iter().enumerate().take(stem_count) {
        if let Some(channel) = projection.channel_of(track.id) {
            if mixer.get(channel).is_some_and(|c| c.mute) {
                report.rendered_muted.push(track.name.clone());
            }
        }
        // ⚠ **1-based**, because `0` is how the courier says nothing is
        // running — and after the mix, when one was written.
        let file = at(master_count + index + 1);
        report_progress(Bouncing {
            file,
            files,
            permille: 0,
        });
        let samples = crate::bounce::render(
            project,
            &unmuted,
            projection,
            sample_rate,
            Some(track.id),
            // ⛔ **Only what can be heard**, or this loop decodes every file
            // once per track — a disk read that is squared in the track count.
            crate::bounce::Reading::Audible,
            tail_frames,
            &|permille| {
                report_progress(Bouncing {
                    file,
                    files,
                    permille,
                });
            },
        )?;
        let stem = Stem {
            track: Some(track.id),
            name: track.name.clone(),
            samples,
            sample_rate,
        };
        // ⛔⛔ **THE PRODUCER'S OWN NAMING**, `{project}` and `{track}` —
        // `ExportSettings::stem_pattern`, which had no reader. ⚠ Still
        // numbered and still put through `safe`: the number is what keeps a
        // folder in the session's order, and two tracks may share a name.
        let named = settings.stem_name(project.name(), &track.name);
        let path = stems_dir.join(numbered(
            index,
            tracks.len(),
            &named,
            settings.chosen_format().extension(),
        ));
        write_stem(&path, &stem, settings)?;
        report.stems += 1;
    }

    // ⛔ MIDI, one file per MIDI track plus one type-1 file holding them all.
    let midi_dir = into.join("midi");
    let mut whole = OutSong {
        ppq: u16::try_from(project.ppq()).unwrap_or(960),
        tempo: project
            .tempo_map()
            .iter()
            .map(|m| (m.tick, m.bpm))
            .collect(),
        time_sig: project
            .time_sig_map()
            .iter()
            .map(|m| (m.tick, m.numerator, m.denominator))
            .collect(),
        tracks: Vec::new(),
    };
    // ⚠ **Empty when the producer unticked MIDI.** Everything below — the
    // per-track files, the combined file, the folder itself — is driven off
    // this list, so one filter is the whole of honouring `Writes::midi`.
    let midi_tracks: Vec<_> = if settings.writes.midi {
        tracks
            .iter()
            .filter(|t| t.kind == TrackKind::Midi)
            .copied()
            .collect()
    } else {
        Vec::new()
    };
    if !midi_tracks.is_empty() {
        std::fs::create_dir_all(&midi_dir)?;
    }
    // ⛔ **The per-track file borrows the song's header rather than copying it.**
    //
    // ⚠ **This was `..whole.clone()`, and `whole` GROWS.** Track *n* cloned the
    // n−1 tracks already accumulated — every note of them — to write a file
    // containing none of them. That is quadratic in the notes of the project:
    // a thirty-track song copied its own MIDI about four hundred and fifty
    // times to write thirty single-track files.
    //
    // ▶ The tempo and time-signature maps are what a single-track file needs
    // from the song, and they do not change as tracks are added — so they are
    // cloned ONCE here, before the loop, and reused.
    let header = OutSong {
        ppq: whole.ppq,
        tempo: whole.tempo.clone(),
        time_sig: whole.time_sig.clone(),
        tracks: Vec::new(),
    };
    for (index, track) in midi_tracks.iter().enumerate() {
        // ⚠ **Whole files, not fractions.** Writing one MIDI track is a
        // millisecond; a per-block figure for it would be a bar that flickered
        // through a thousandth of the job.
        report_progress(Bouncing {
            file: at(master_count + stem_count + index + 1),
            files,
            permille: 1_000,
        });
        let part = OutTrack {
            name: track.name.clone(),
            notes: notes_of(project, track.id),
        };
        let single = OutSong {
            tracks: vec![part.clone()],
            ppq: header.ppq,
            tempo: header.tempo.clone(),
            time_sig: header.time_sig.clone(),
        };
        let path = midi_dir.join(numbered(index, midi_tracks.len(), &track.name, "mid"));
        std::fs::write(path, wavelyne_explorer::smf::write(&single))?;
        whole.tracks.push(part);
        report.midi += 1;
    }
    if !whole.tracks.is_empty() {
        report_progress(Bouncing {
            file: files,
            files,
            permille: 1_000,
        });
        let combined = into.join(format!("{}.mid", safe(project.name())));
        std::fs::write(combined, wavelyne_explorer::smf::write(&whole))?;
    }

    std::fs::write(into.join("tempo-map.txt"), tempo_map(project))?;
    std::fs::write(into.join("README.txt"), readme(project, &report))?;
    Ok(report)
}

/// Every note on a track, in ticks from the start of the song.
///
/// ⚠ A clip places a source at a tick, so a note's song position is the clip's
/// start plus the note's own offset. A pattern used twice contributes twice,
/// which is what a collaborator opening this expects to see.
///
/// ⛔⛔ **SP2 / IA3 — THROUGH THE ONE PLACEMENT RULE, `clipwindow::placed_notes`.**
/// ▶ This wrote its own: it added the note and THEN `saturating_sub`bed the
/// trim, so a note the trim had cut away landed BEFORE the clip — in a MIDI file
/// a collaborator opens, a part that starts early; it never cut a note at the
/// clip's end; it ignored the placement's transposition, so a clip moved up a
/// fifth exported at the pattern's pitch; and it exported muted clips, which the
/// mix does not play. ⚠ Every note is written whatever its chance: a MIDI file
/// is the part as written, and a collaborator decides how to perform it.
fn notes_of(project: &Project, track: wavelyne_project::id::TrackId) -> Vec<OutNote> {
    let mut out = Vec::new();
    for clip in project.clips_on(track) {
        for placed in crate::clipwindow::placed_notes(project, clip) {
            out.push(OutNote {
                start_tick: placed.on_tick,
                length_ticks: placed.off_tick - placed.on_tick,
                pitch: placed.pitch,
                velocity: placed.note.velocity,
            });
        }
    }
    out.sort_by_key(|note| (note.start_tick, note.pitch));
    out
}

/// Writes one stem, through the product's ONE writer.
///
/// ⛔ `wavelyne_audio::export::write` rather than a second encoder here — it is
/// where dither, depth and the header live, and a companion export that wrote its
/// own WAVs would be a second answer to what a Wavelyne file sounds like.
///
/// ⛔⛔ **AND IT IS THE PRODUCER'S FORMAT, NOT A CONSTANT.**
///
/// ▶ This said *"24-bit: the usual delivery depth"* and hard-coded
/// `Format::Wav` / `Depth::Int24`. ⛔ Meanwhile Settings ▸ Export offered a
/// format, a depth and a dither checkbox, wrote all three into
/// `preferences.json`, and **nothing anywhere read them** — `ExportSettings` was
/// a type the product never constructed. A producer set FLAC / 32-bit float, ran
/// the only export there is, and got 24-bit WAV, with nothing saying so.
///
/// ⚠ `settings.dithers()` — the switch AND whether dither does anything here:
/// dither at a depth that does not take one, or in a lossy format, is noise for
/// nothing, and the checkbox is disabled by the same question.
///
/// ⛔⛔ **IT WAS `dither_applies()` ALONE, WHICH NEVER ASKED THE SWITCH** —
/// found 2026-09-25. Every 16- and 24-bit export was dithered whether the
/// producer ticked Dither or not, and the switch defaults to OFF. It hid while
/// every file carried the same noise; seeded per file (review item 16), a mix
/// and a stem of the same audio stopped matching and
/// `the_dither_switch_off_means_no_dither` says why.
fn write_stem(
    path: &Path,
    stem: &Stem,
    settings: &crate::exporting::ExportSettings,
) -> Result<(), CompanionError> {
    let format = settings.chosen_format();
    // ⛔⛔ **NORMALISE, HERE, SO EVERY WRITTEN FILE GOES THROUGH IT.**
    //
    // ▶ `ExportSettings::normalise` had no reader: the switch was ticked and
    // the file was identical. ⚠ **Per file, not per export** — normalising a
    // whole stem set to one factor would be a mix decision, and normalising each
    // stem to its own peak is what the switch beside a stem export means. The
    // mix is one file and gets its own.
    let gain = settings.normalise_gain(stem.peak());
    let scaled;
    let samples = if (gain - 1.0).abs() <= f32::EPSILON {
        // ⚠ The common path allocates nothing: the switch is off by default.
        &stem.samples
    } else {
        scaled = stem
            .samples
            .iter()
            .map(|sample| sample * gain)
            .collect::<Vec<f32>>();
        &scaled
    };
    let plan = wavelyne_audio::export::Plan {
        path: path.to_path_buf(),
        format,
        // ⚠ The depth the producer chose, or 24-bit for a format that has no
        // depth — `sanitised` has already rejected a bit count nothing knows.
        depth: settings
            .chosen_depth()
            .unwrap_or(wavelyne_audio::export::Depth::Int24),
        sample_rate: stem.sample_rate,
        channels: 2,
        range: wavelyne_audio::export::Range { from: 0, to: 0 },
        dither: settings.dithers(),
    };
    wavelyne_audio::export::write(
        &plan,
        samples,
        &wavelyne_audio::export::Cancel::default(),
        |_| {},
    )
    .map_err(|error| CompanionError::Io(std::io::Error::other(format!("{error}"))))?;
    Ok(())
}
