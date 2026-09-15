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
use std::sync::Arc;

use wavelyne_audio::mixer::Mixer;
use wavelyne_audio::player::PlayerBank;
use wavelyne_explorer::smf::{OutNote, OutSong, OutTrack};
use wavelyne_project::project::Project;
use wavelyne_project::track::TrackKind;

use crate::bounce::{BounceError, Stem};
use crate::exporting::Bouncing;
use crate::playback::Playback;

/// What a finished export produced, for the panel to report.
#[derive(Clone, Debug, PartialEq, serde::Serialize, ts_rs::TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct CompanionReport {
    /// Where it was written.
    pub folder: String,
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
    out.push_str("  tempo-map.txt  every tempo and time-signature change, by tick and bar.\n\n");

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
    out.push_str("  Automation is baked into the audio, not exported separately.\n");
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
    playback: &mut Playback,
    players: &Arc<PlayerBank>,
    notes: &Arc<wavelyne_audio::notes::NoteBank>,
    projection: &crate::mixer::Projection,
    sample_rate: u32,
    into: &Path,
    report_progress: &dyn Fn(Bouncing),
) -> Result<CompanionReport, CompanionError> {
    std::fs::create_dir_all(into)?;
    let stems_dir = into.join("stems");
    std::fs::create_dir_all(&stems_dir)?;

    // ⛔ **Every track, including empty and muted ones.** See the module header
    // for why `bounce::stems` cannot be reused here.
    let tracks = project.tracks();
    let mut report = CompanionReport {
        folder: into.display().to_string(),
        stems: 0,
        midi: 0,
        rendered_muted: Vec::new(),
    };

    // ⛔ **A copy with every mute cleared, so a muted part is rendered rather
    // than handed over as a silent file that looks correct.**
    //
    // ⚠ **Built once, outside the loop.** It was rebuilt per track, and it does
    // not depend on the track: the same whole mixer — every channel, every
    // device chain — was deep-copied thirty-two times to export thirty-two
    // stems, and every copy was identical.
    let mut unmuted = mixer.clone();
    unmuted.clear_mutes();

    // ⛔ **The denominator is known before the first file is written.** A bar
    // whose total arrives late reads as a job that keeps getting longer — so
    // every file this function will write is counted first: one stem per track,
    // one MIDI file per MIDI track, and the one combined MIDI file when there is
    // any MIDI at all. ⚠ The tempo map and the README are not counted: they are
    // two small text writes and a bar that jumped for them would be noise.
    let midi_count = tracks.iter().filter(|t| t.kind == TrackKind::Midi).count();
    let files = u32::try_from(tracks.len() + midi_count + usize::from(midi_count > 0))
        .unwrap_or(u32::MAX);
    let at = |file: usize| u32::try_from(file).unwrap_or(u32::MAX);

    for (index, track) in tracks.iter().enumerate() {
        if let Some(channel) = projection.channel_of(track.id) {
            if mixer.get(channel).is_some_and(|c| c.mute) {
                report.rendered_muted.push(track.name.clone());
            }
        }
        // ⚠ **1-based**, because `0` is how the courier says nothing is running.
        let file = at(index + 1);
        report_progress(Bouncing {
            file,
            files,
            permille: 0,
        });
        let samples = crate::bounce::render(
            project,
            &unmuted,
            playback,
            players,
            notes,
            projection,
            sample_rate,
            Some(track.id),
            // ⛔ **Only what can be heard**, or this loop decodes every file
            // once per track — a disk read that is squared in the track count.
            crate::bounce::Reading::Audible,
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
        let path = stems_dir.join(numbered(index, tracks.len(), &track.name, "wav"));
        write_wav(&path, &stem)?;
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
    let midi_tracks: Vec<_> = tracks
        .iter()
        .filter(|t| t.kind == TrackKind::Midi)
        .copied()
        .collect();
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
            file: at(tracks.len() + index + 1),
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
fn notes_of(project: &Project, track: wavelyne_project::id::TrackId) -> Vec<OutNote> {
    let mut out = Vec::new();
    for clip in project.clips_on(track) {
        let wavelyne_project::clip::ClipContent::Midi { source_id, .. } = clip.content else {
            continue;
        };
        let Some(source) = project.midi_source(source_id) else {
            continue;
        };
        for note in source.notes.values() {
            // ⚠ Notes past the clip's own length are not played and are not
            // exported — a looping clip's source can be longer than the clip.
            if note.start_tick >= clip.length_ticks.saturating_add(clip.content_offset_ticks) {
                continue;
            }
            let start = clip
                .start_tick
                .saturating_add(note.start_tick)
                .saturating_sub(clip.content_offset_ticks);
            out.push(OutNote {
                start_tick: start,
                length_ticks: note.length_ticks,
                pitch: note.pitch,
                velocity: note.velocity,
            });
        }
    }
    out.sort_by_key(|note| (note.start_tick, note.pitch));
    out
}

/// Writes one stem as a 24-bit WAV, through the product's ONE writer.
///
/// ⛔ `wavelyne_audio::export::write` rather than a second encoder here — it is
/// where dither, depth and the header live, and a companion export that wrote its
/// own WAVs would be a second answer to what a Wavelyne file sounds like.
/// ⚠ 24-bit: the usual delivery depth, and what a collaborator expects to be
/// handed.
fn write_wav(path: &Path, stem: &Stem) -> Result<(), CompanionError> {
    let plan = wavelyne_audio::export::Plan {
        path: path.to_path_buf(),
        format: wavelyne_audio::export::Format::Wav,
        depth: wavelyne_audio::export::Depth::Int24,
        sample_rate: stem.sample_rate,
        channels: 2,
        range: wavelyne_audio::export::Range { from: 0, to: 0 },
        dither: false,
    };
    wavelyne_audio::export::write(
        &plan,
        &stem.samples,
        &wavelyne_audio::export::Cancel::default(),
        |_| {},
    )
    .map_err(|error| CompanionError::Io(std::io::Error::other(format!("{error}"))))?;
    Ok(())
}
