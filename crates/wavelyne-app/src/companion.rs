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
//! ⛔⛔ **Plugins it could not run — and until TASK-368, every one.** `bounce`
//! passed `NoVoices`, because it runs on a worker thread and does not own the
//! plugin sandboxes, so every stem and every mix came out **without any VST 3
//! or CLAP on the session**, and the README said so. ▶ [`export_hosted`] is
//! handed the session's plugins by its caller — `src-tauri` starts an instance
//! of each for the export — and the README now names only the ones that could
//! not be run: not on this machine, would not start, or stopped answering.

use std::path::Path;

use wavelyne_audio::mixer::{Mixer, NoVoices};
use wavelyne_explorer::smf::{OutNote, OutSong, OutTrack};
use wavelyne_project::project::Project;
use wavelyne_project::track::{DeviceKind, Track, TrackKind};

use crate::bounce::{BounceError, Plugins};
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
    /// ⛔⛔ **The MIDI tracks whose notes stayed in Wavelyne**, by name — a
    /// classic's melody, counter or bass, or a track playing one's notes
    /// (FR-118, TASK-408; review 425.2). Only a classic's chords may leave the
    /// app as notes, so each is left out of `midi/` and of the type-1 file, and
    /// the README names it, as it names a muted part.
    pub kept_in_app: Vec<String>,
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
/// width grows with the count — and two tracks that share a name are still two
/// files, rather than the second written over the first. ⚠ A drag out of the
/// window names its files the same way (`crate::dragout`).
pub(crate) fn numbered(index: usize, total: usize, name: &str, extension: &str) -> String {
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
pub(crate) fn safe(name: &str) -> String {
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

/// ⛔⛔ **EVERY PLUGIN ON THE SESSION THIS EXPORT RENDERED WITHOUT** — TASK-368.
///
/// ⚠ Asked of `plugins` AFTER the renders, so a plugin that stopped answering
/// half-way is named too. Named with its track, because two tracks can carry
/// the same plugin and only one of them may be missing it. ⚠ A device the
/// producer switched off is not missing: it is not in the mix live either.
fn rendered_without(project: &Project, plugins: &dyn Plugins) -> (usize, Vec<String>) {
    let mut hosted = 0;
    let mut missing = Vec::new();
    for track in project.tracks() {
        for device in track.chain.devices.iter().filter(|device| device.enabled) {
            let (DeviceKind::Vst3 { identity } | DeviceKind::Clap { identity }) = &device.kind
            else {
                continue;
            };
            hosted += 1;
            if let Some(why) = plugins.absent(device.id.to_bytes()) {
                missing.push(format!("{}, on {}: {why}", identity.name, track.name));
            }
        }
    }
    (hosted, missing)
}

/// ⛔ **The README — what this folder is, and what it is missing.**
///
/// `hosted` is how many plugins the session has switched on, and `missing` the
/// ones of them this export rendered without — see [`rendered_without`].
fn readme(
    project: &Project,
    report: &CompanionReport,
    hosted: usize,
    missing: &[String],
) -> String {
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
    out.push_str("                 signature by tick.\n");
    // ⛔ TASK-368 — what the audio was rendered through, said either way.
    if hosted == 0 {
        out.push_str("  Plug-ins: the session has none; Wavelyne's own devices are rendered\n");
        out.push_str("           into the audio.\n\n");
    } else if missing.is_empty() {
        out.push_str("  Plug-ins: every VST 3 and CLAP on the session is rendered into the\n");
        out.push_str("           audio, with the settings it had when the export began.\n\n");
    } else {
        out.push_str("  Plug-ins: rendered into the audio, except the ones listed below.\n\n");
    }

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
    // ⚠ TASK-368: it named EVERY plug-in, because the export ran none; it names
    // the ones this export could not run, and why.
    out.push_str("WHAT IS NOT HERE\n");
    // ⛔ FR-118 (review 425.2): a classic's parts left out of the MIDI, named.
    if !report.kept_in_app.is_empty() {
        out.push_str("  MIDI of a classic's melody, counter or bass, which stays in Wavelyne:\n");
        out.push_str("  only a classic's chords may leave it as notes. Not written:\n");
        for name in &report.kept_in_app {
            out.push_str(&format!("    - {name}\n"));
        }
        out.push('\n');
    }
    if !missing.is_empty() {
        out.push_str("  Plug-ins that could not be run for this export, so a part that got\n");
        out.push_str("  its sound from one of them will not sound like it did. Wavelyne's own\n");
        out.push_str("  devices ARE included:\n");
        for line in missing {
            out.push_str(&format!("    - {line}\n"));
        }
        out.push('\n');
    }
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
/// ⛔⛔ **EVERY VST 3 AND CLAP IS A PLACEHOLDER HERE** — this is
/// [`export_hosted`] handed `NoVoices`, for the gates, which own no plugin host.
/// ⚠ The product's export command calls [`export_hosted`] with the session's
/// plugins (TASK-368), and the README this writes names every plugin as one it
/// rendered without.
///
/// # Errors
/// [`CompanionError`] — the render refused, or the disk did.
pub fn export(
    project: &Project,
    mixer: &Mixer,
    projection: &crate::mixer::Projection,
    into: &Path,
    settings: &crate::exporting::ExportSettings,
    report_progress: &dyn Fn(Bouncing),
) -> Result<CompanionReport, CompanionError> {
    export_hosted(
        project,
        mixer,
        projection,
        into,
        settings,
        &mut NoVoices,
        report_progress,
    )
}

/// ⛔⛔ **[`export`], WITH THE PRODUCER'S PLUGINS IN EVERY FILE** — TASK-368.
///
/// ⚠ `plugins` renders the mix and every stem — the same instances, rewound
/// before each file (`bounce::Plugins::rewind`) — and is asked afterwards which
/// plugins it rendered without, for the README.
///
/// # Errors
/// [`CompanionError`] — the render refused, or the disk did.
#[allow(clippy::too_many_arguments)]
pub fn export_hosted(
    project: &Project,
    mixer: &Mixer,
    projection: &crate::mixer::Projection,
    into: &Path,
    settings: &crate::exporting::ExportSettings,
    plugins: &mut dyn Plugins,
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
    // ▶ This made its folder and then asked the render, which refused — leaving
    // a producer an empty `*.wavelyne.export`. ⚠ Asked once, up front.
    //
    // ⛔⛔ **AND SINCE TASK-422 THE ONLY ONE LEFT IS AN EMPTY ARRANGEMENT.**
    // Every file is written as it renders (`write_rendered`), so an export holds
    // a block whatever the song's length: the ten-minute cap and the memory
    // refusal were about a buffer this export no longer makes.
    //
    // ⛔⛔ **AND A FILE ITS HEADER CANNOT MEASURE** — review 425.2. A WAV's or
    // an AIFF's lengths are 32-bit, and that was asked only when the file was
    // finished: a 47-minute set at 192 kHz in float WAV rendered whole and
    // wrote 4 GB to be refused at the end. ⚠ Every file here — the mix and each
    // stem — is the song's whole length in the same format, so one question.
    if settings.writes.master || settings.writes.stems {
        let frames = crate::bounce::preflight_streaming(project, sample_rate, tail_frames)?;
        plan_for(into, settings, sample_rate)
            .holds(frames as u64)
            .map_err(refused)?;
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
        kept_in_app: Vec::new(),
    };

    // ⚠ **Empty when the producer unticked MIDI.** Everything MIDI below — the
    // per-track files, the combined file, the folder itself, the denominator —
    // is driven off this list, so one filter is the whole of honouring
    // `Writes::midi`.
    //
    // ⛔⛔ **AND A CLASSIC'S MELODY, COUNTER AND BASS ARE NOT IN IT** — FR-118
    // (TASK-408; review 425.2). ▶ The drag refused a marked track and this
    // export wrote it, while the app's own words say a classic's melody can't
    // be dragged *or exported*. ⚠ Left out and named ([`stays_in_app`]), never
    // a refusal of the whole export: the chords, the stems and the rest of the
    // song are the producer's to take.
    let midi_tracks: Vec<_> = if settings.writes.midi {
        tracks
            .iter()
            .filter(|t| t.kind == TrackKind::Midi)
            .filter(|t| {
                let stays = stays_in_app(project, t);
                if stays {
                    report.kept_in_app.push(t.name.clone());
                }
                !stays
            })
            .copied()
            .collect()
    } else {
        Vec::new()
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
    // one MIDI file per MIDI track that leaves, and the one combined MIDI file
    // when there is any MIDI at all. ⚠ The tempo map and the README are not counted: they are
    // two small text writes and a bar that jumped for them would be noise.
    //
    // ⛔⛔ **AND IT COUNTS WHAT THIS EXPORT WILL WRITE, NOT WHAT AN EXPORT CAN.**
    // ⚠ `Writes` is three checkboxes, and a denominator that ignored them
    // would leave the bar stuck below 100 % for the whole of a stems-only
    // export — which reads as a job that never finished.
    let midi_count = midi_tracks.len();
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
    // ⚠ `solo: None` is the whole difference: the same render, soloing nothing
    // of its own, is the summed mix through the same master chain. ⛔ CRAPP2:
    // the session as it plays — its mutes AND its solos, as the drag's mix
    // (`dragout`); a part the producer has soloed is the mix they hear, and the
    // mix written (review 425.2 corrected *"with nothing soloed"*:
    // `the_mix_keeps_the_sessions_solo_as_it_plays`).
    if settings.writes.master {
        report_progress(Bouncing {
            file: 1,
            files,
            permille: 0,
        });
        // ⚠ In the folder's ROOT, not in `stems/`. It is the thing a
        // collaborator opens first, and burying it among thirty files is the
        // opposite of § F-29's *"must never be stuck"*.
        let path = into.join(format!(
            "{}.{}",
            safe(&settings.stem_name(project.name(), "mix")),
            settings.chosen_format().extension()
        ));
        write_rendered(&path, settings, sample_rate, &mut |sink| {
            crate::bounce::render_streaming(
                project,
                // ⛔ CRAPP2 — the session's own mutes. See `unmuted`.
                mixer,
                projection,
                sample_rate,
                None,
                crate::bounce::Reading::Audible,
                tail_frames,
                // ⛔ TASK-368 — the session's plugins, in the mix.
                &mut *plugins,
                &|permille| {
                    report_progress(Bouncing {
                        file: 1,
                        files,
                        permille,
                    });
                },
                sink,
            )
        })?;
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
        write_rendered(&path, settings, sample_rate, &mut |sink| {
            crate::bounce::render_streaming(
                project,
                &unmuted,
                projection,
                sample_rate,
                Some(track.id),
                // ⛔ **Only what can be heard**, or this loop decodes every file
                // once per track — a disk read that is squared in the track count.
                crate::bounce::Reading::Audible,
                tail_frames,
                // ⛔ TASK-368 — and in every stem, through the same instances.
                &mut *plugins,
                &|permille| {
                    report_progress(Bouncing {
                        file,
                        files,
                        permille,
                    });
                },
                sink,
            )
        })?;
        report.stems += 1;
    }

    // ⛔ MIDI, one file per MIDI track plus one type-1 file holding them all.
    let midi_dir = into.join("midi");
    let mut whole = song_header(project);
    // ⚠ `midi_tracks` — see where it is made, above the denominator.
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
    // ⚠ After every render, so a plugin that stopped half-way is named.
    let (hosted, missing) = rendered_without(project, plugins);
    std::fs::write(
        into.join("README.txt"),
        readme(project, &report, hosted, &missing),
    )?;
    Ok(report)
}

/// ⛔⛔ **WHETHER A TRACK'S NOTES STAY IN WAVELYNE** — FR-118 (TASK-408;
/// review 425.2): a classic's melody, counter or bass, or a track playing one's
/// notes — its pattern moved there included (AR12: the lock follows the
/// material).
///
/// ⚠ **The drag's own rule** ([`crate::dragout::stays_in`]), so a part the
/// arrangement's handle refuses is never written here and the two cannot
/// drift apart. ▶ It was asked through the drag's public door — a one-track
/// MIDI drag refused — which built the track's MIDI file only to answer
/// (CR12); the rule itself answers, the same answer.
fn stays_in_app(project: &Project, track: &Track) -> bool {
    crate::dragout::stays_in(project, &[track]).is_err()
}

/// ⚠ **The song's header with no tracks in it — its resolution, its tempo map
/// and its metres**: every MIDI file the export or a drag writes carries the
/// whole map, so a part after a tempo change lands in time in whatever opens
/// it.
pub(crate) fn song_header(project: &Project) -> OutSong {
    OutSong {
        ppq: u16::try_from(project.ppq()).unwrap_or(960),
        tempo: tempo_events(project),
        time_sig: project
            .time_sig_map()
            .iter()
            .map(|mark| (mark.tick, mark.numerator, mark.denominator))
            .collect(),
        tracks: Vec::new(),
    }
}

/// ⛔ **How many steps every ramp in one file is written as, together, at
/// most** — so a hostile map of long ramps cannot make a file of millions of
/// tempo events. ⚠ Past it the steps grow longer, never fewer per ramp than
/// the ramp's own length allows.
const MAX_RAMP_STEPS: u64 = 16_384;

/// ⛔⛔ **THE TEMPO MAP AS A MIDI FILE CAN HOLD IT** — A1-6, review of
/// 2026-10-30.
///
/// ▶ Every mark went out as its `(tick, bpm)` and its curve was dropped: a
/// `Linear` ramp became a jump at its end, and every note after the ramp began
/// landed late in whatever opened the file — seconds late, after a long one.
/// ⛔ **A file holds only instant tempo changes, so a ramp is written as a run
/// of them**, a step every sixteenth note, each the one tempo that takes its
/// sixteenth exactly as long as the ramp does — measured by the project's own
/// `timeline::seconds_at` over the ramp's two marks. ⚠ So every step's edge is
/// where the project plays it, and between edges the ramp moves a sixteenth's
/// worth: under a millisecond, and the file's own microsecond rounding is the
/// rest.
fn tempo_events(project: &Project) -> Vec<(u64, f64)> {
    use wavelyne_project::project::TempoCurve;
    let map = project.tempo_map();
    let ppq = project.ppq();
    let ramps = |left: &wavelyne_project::project::TempoMark,
                 right: &wavelyne_project::project::TempoMark| {
        right.curve == TempoCurve::Linear && right.tick > left.tick && right.bpm != left.bpm
    };
    let ramped: u64 = map
        .windows(2)
        .filter(|pair| ramps(&pair[0], &pair[1]))
        .map(|pair| pair[1].tick - pair[0].tick)
        .fold(0, u64::saturating_add);
    let step = (u64::from(ppq) / 4)
        .max(1)
        .max(ramped.div_ceil(MAX_RAMP_STEPS));

    let mut out = Vec::with_capacity(map.len());
    for (index, mark) in map.iter().enumerate() {
        let Some(next) = map.get(index + 1).filter(|next| ramps(mark, next)) else {
            out.push((mark.tick, mark.bpm));
            continue;
        };
        // ⚠ The ramp alone, moved to start at tick 0: `seconds_at` walks from
        // zero, and a ramp that started later would be measured from there.
        let ramp = [
            wavelyne_project::project::TempoMark { tick: 0, ..*mark },
            wavelyne_project::project::TempoMark {
                tick: next.tick - mark.tick,
                ..*next
            },
        ];
        let seconds =
            |tick: u64| wavelyne_project::timeline::seconds_at(tick - mark.tick, ppq, &ramp);
        let mut from = mark.tick;
        while from < next.tick {
            let to = from.saturating_add(step).min(next.tick);
            let took = seconds(to) - seconds(from);
            #[allow(clippy::cast_precision_loss)]
            let quarters = (to - from) as f64 / f64::from(ppq.max(1));
            let bpm = if took > 0.0 && took.is_finite() {
                quarters * 60.0 / took
            } else {
                wavelyne_project::timeline::tempo_at(from - mark.tick, &ramp)
            };
            out.push((from, bpm));
            from = to;
        }
    }
    out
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
///
/// ⛔ **A part dragged out of the window is read here too** (`crate::dragout`),
/// so a dragged `.mid` and the exported one hold the same notes.
pub(crate) fn notes_of(project: &Project, track: wavelyne_project::id::TrackId) -> Vec<OutNote> {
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

/// Writes one file of the export as it renders, through the product's ONE writer
/// — TASK-422: `render` hands its blocks to the writer (or, normalised, to a
/// spool first), so the file is never held whole.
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
fn write_rendered(
    path: &Path,
    settings: &crate::exporting::ExportSettings,
    sample_rate: u32,
    render: &mut dyn FnMut(crate::bounce::BlockSink<'_>) -> Result<usize, BounceError>,
) -> Result<(), CompanionError> {
    let plan = plan_for(path, settings, sample_rate);
    let mut writer = wavelyne_audio::export::FileWriter::create(&plan).map_err(refused)?;
    // ⛔⛔ **NORMALISE, HERE, SO EVERY WRITTEN FILE GOES THROUGH IT.**
    //
    // ▶ `ExportSettings::normalise` had no reader: the switch was ticked and
    // the file was identical. ⚠ **Per file, not per export** — normalising a
    // whole stem set to one factor would be a mix decision, and normalising each
    // stem to its own peak is what the switch beside a stem export means. The
    // mix is one file and gets its own.
    //
    // ⛔ TASK-422: the peak is known only once the whole file has rendered, so a
    // normalised file renders into a spool on disk first (`crate::spool`) and is
    // written from it, scaled; every other file goes straight to the writer.
    if settings.normalise {
        let mut spool = crate::spool::Spool::create(
            &path.with_extension("render.part"),
            usize::from(crate::bounce::CHANNELS),
        )?;
        render(&mut |block| {
            spool
                .push(block)
                .map_err(|error| BounceError::Write(error.to_string()))
        })?;
        let gain = settings.normalise_gain(spool.peak());
        let unity = (gain - 1.0).abs() <= f32::EPSILON;
        let mut scaled = Vec::new();
        spool.read(&mut |block| {
            let samples = if unity {
                block
            } else {
                scaled.clear();
                scaled.extend(block.iter().map(|sample| sample * gain));
                &scaled[..]
            };
            writer
                .push(samples)
                .map_err(|error| std::io::Error::other(error.to_string()))
        })?;
    } else {
        render(&mut |block| {
            writer
                .push(block)
                .map_err(|error| BounceError::Write(error.to_string()))
        })?;
    }
    writer.finish().map_err(refused)?;
    Ok(())
}

/// ⛔ **What one file of the export is written as** — the producer's format,
/// depth and dither at `sample_rate`: [`write_rendered`]'s plan, and the one
/// [`export_hosted`] asks before anything renders whether a file that long can
/// be written at all.
fn plan_for(
    path: &Path,
    settings: &crate::exporting::ExportSettings,
    sample_rate: u32,
) -> wavelyne_audio::export::Plan {
    wavelyne_audio::export::Plan {
        path: path.to_path_buf(),
        format: settings.chosen_format(),
        // ⚠ The depth the producer chose, or 24-bit for a format that has no
        // depth — `sanitised` has already rejected a bit count nothing knows.
        depth: settings
            .chosen_depth()
            .unwrap_or(wavelyne_audio::export::Depth::Int24),
        sample_rate,
        channels: 2,
        range: wavelyne_audio::export::Range { from: 0, to: 0 },
        dither: settings.dithers(),
    }
}

/// The writer's refusal, as the export's.
#[allow(clippy::needless_pass_by_value)]
fn refused(error: wavelyne_audio::export::ExportError) -> CompanionError {
    CompanionError::Io(std::io::Error::other(format!("{error}")))
}
