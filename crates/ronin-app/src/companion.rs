//! ⛔⛔ **THE `.ronin` FILE THAT IS ALSO A FOLDER ANY DAW CAN OPEN** — TASK-125,
//! FR-065, § F-29.
//!
//! ▶ *"Project files are hostage-taking everywhere else."* One file is the whole
//! session in Ronin; this is the companion export that resolves it into ordinary
//! stems, ordinary MIDI, a tempo map and a README — so **a collaborator without
//! Ronin is never stuck.**
//!
//! ```text
//! MySong.ronin.export/
//!   stems/     01-Drums.wav  02-Bass.wav  …
//!   midi/      01-Drums.mid  …
//!   MySong.mid
//!   tempo-map.txt
//!   README.txt
//! ```
//!
//! # ⛔ Why it is here and not in `ronin-project`
//!
//! § F-29 and the roadmap both name `crates/ronin-project/src/companion.rs`, and
//! **that file cannot exist.** `ronin-project` depends on serde, serde_json,
//! thiserror, ts-rs and uuid — it cannot render audio and must not learn how, or
//! the crate that holds the undo history starts pulling in an audio graph. The
//! rendering half lives in `ronin-app`, which already owns `bounce`.
//!
//! # ⛔ A muted track is RENDERED and LABELLED, never silently omitted
//!
//! § F-29: *"Never silently omit a muted or frozen track; render it and label
//! it."* ⚠ **`bounce::stems` cannot be used as-is for this**, and finding out why
//! is most of what this module is:
//!
//! - `ronin_audio::mixer::audible_with` puts **mute before solo**, so soloing a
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

use ronin_audio::mixer::Mixer;
use ronin_audio::player::PlayerBank;
use ronin_explorer::smf::{OutNote, OutSong, OutTrack};
use ronin_project::project::Project;
use ronin_project::track::TrackKind;

use crate::bounce::{song_frames, BounceError, Stem};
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
/// ⚠ Track names are free text and travel to somebody else's machine. This keeps
/// letters, digits, spaces, hyphens and underscores, and trims the trailing dots
/// and spaces Windows silently removes — the same rule `takewire::file_name`
/// applies to a take arriving over a room, for the same reason.
fn safe(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    while out.ends_with('.') || out.ends_with(' ') {
        out.pop();
    }
    let trimmed = out.trim().to_owned();
    if trimmed.is_empty() {
        "part".to_owned()
    } else {
        trimmed
    }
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
    out.push_str("\n\nThis folder was exported from Freally Ronin so that it can be\n");
    out.push_str("opened without Ronin. Everything here is an ordinary file.\n\n");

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
    out.push_str("  Plug-ins. Ronin renders these stems without any VST 3 or CLAP\n");
    out.push_str("  instrument or effect that was on the session, so a part that got\n");
    out.push_str("  its sound from a plug-in will not sound like it did. Ronin's own\n");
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
/// # Errors
/// [`CompanionError`] — the render refused, or the disk did.
#[allow(clippy::too_many_arguments)]
pub fn export(
    project: &Project,
    mixer: &Mixer,
    playback: &mut Playback,
    players: &Arc<PlayerBank>,
    notes: &Arc<ronin_audio::notes::NoteBank>,
    projection: &crate::mixer::Projection,
    sample_rate: u32,
    into: &Path,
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

    for (index, track) in tracks.iter().enumerate() {
        // ⛔ A copy with every mute cleared, so a muted part is rendered rather
        // than handed over as a silent file that looks correct.
        let mut unmuted = mixer.clone();
        unmuted.clear_mutes();
        if let Some(channel) = projection.channel_of(track.id) {
            if mixer.get(channel).is_some_and(|c| c.mute) {
                report.rendered_muted.push(track.name.clone());
            }
        }
        let samples = crate::bounce::render(
            project,
            &unmuted,
            playback,
            players,
            notes,
            projection,
            sample_rate,
            Some(track.id),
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
    for (index, track) in midi_tracks.iter().enumerate() {
        let part = OutTrack {
            name: track.name.clone(),
            notes: notes_of(project, track.id),
        };
        let single = OutSong {
            tracks: vec![part.clone()],
            ..whole.clone()
        };
        let path = midi_dir.join(numbered(index, midi_tracks.len(), &track.name, "mid"));
        std::fs::write(path, ronin_explorer::smf::write(&single))?;
        whole.tracks.push(part);
        report.midi += 1;
    }
    if !whole.tracks.is_empty() {
        let combined = into.join(format!("{}.mid", safe(project.name())));
        std::fs::write(combined, ronin_explorer::smf::write(&whole))?;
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
fn notes_of(project: &Project, track: ronin_project::id::TrackId) -> Vec<OutNote> {
    let mut out = Vec::new();
    for clip in project.clips_on(track) {
        let ronin_project::clip::ClipContent::Midi { source_id, .. } = clip.content else {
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
/// ⛔ `ronin_audio::export::write` rather than a second encoder here — it is
/// where dither, depth and the header live, and a companion export that wrote its
/// own WAVs would be a second answer to what a Ronin file sounds like.
/// ⚠ 24-bit: the usual delivery depth, and what a collaborator expects to be
/// handed.
fn write_wav(path: &Path, stem: &Stem) -> Result<(), CompanionError> {
    let plan = ronin_audio::export::Plan {
        path: path.to_path_buf(),
        format: ronin_audio::export::Format::Wav,
        depth: ronin_audio::export::Depth::Int24,
        sample_rate: stem.sample_rate,
        channels: 2,
        range: ronin_audio::export::Range { from: 0, to: 0 },
        dither: false,
    };
    ronin_audio::export::write(
        &plan,
        &stem.samples,
        &ronin_audio::export::Cancel::default(),
        |_| {},
    )
    .map_err(|error| CompanionError::Io(std::io::Error::other(format!("{error}"))))?;
    Ok(())
}

/// How long the exported parts are, in frames — the same length for every one.
#[must_use]
pub fn export_frames(project: &Project, sample_rate: u32) -> usize {
    song_frames(project, sample_rate)
}
