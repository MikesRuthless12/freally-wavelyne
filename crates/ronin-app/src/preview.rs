//! ⛔⛔ **WHAT THE BROWSER'S PREVIEW PLAYER SHOWS.**
//!
//! ▶ The player itself is [`ronin_audio::preview`] — a voice mixed after the
//! graph. These are the two shapes the panel reads: what it is *doing*, polled
//! while it plays, and what it *looks like*, fetched once per sound and again
//! on a resize.
//!
//! ⚠ They live in this crate rather than beside the Tauri commands because this
//! is where every other type the webview sees is declared, and because a type
//! with `ts_rs` on it belongs where `ts_rs` is a dependency.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use ts_rs::TS;

/// ⛔⛔ **THE FOLDERS THE PRODUCER HAS ACTUALLY CHOSEN.**
///
/// ▶ `SECURITY.md`: *a file path that arrives from the interface is only ever
/// accepted if Ronin already has a record of it.* A browser needs to accept
/// paths from the page — that is what browsing is — so it needs a record. This
/// is that record: roots picked in a **native dialog**, which a page cannot
/// open and cannot choose for somebody.
///
/// ⚠ **Nothing outside a chosen root is reachable**, and that is checked by
/// canonicalising both sides rather than by comparing the strings. A page that
/// sends `…/samples/../../../../etc/passwd` gets `None`, and so does one that
/// sends a path through a symlink pointing out of the tree.
#[derive(Debug, Default)]
pub struct Roots {
    roots: Vec<PathBuf>,
}

impl Roots {
    /// Nothing chosen yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// ⛔ **Record a folder the producer picked.** Canonicalised on the way in,
    /// so every later comparison is against a real, resolved path.
    ///
    /// Answers the canonical form, or `None` if it is not a directory that
    /// exists.
    pub fn remember(&mut self, path: impl AsRef<Path>) -> Option<PathBuf> {
        let canonical = fs::canonicalize(path.as_ref()).ok()?;
        if !canonical.is_dir() {
            return None;
        }
        if !self.roots.contains(&canonical) {
            self.roots.push(canonical.clone());
        }
        Some(canonical)
    }

    /// What has been chosen.
    #[must_use]
    pub fn all(&self) -> &[PathBuf] {
        &self.roots
    }

    /// ⛔⛔ **DOES RONIN HAVE A RECORD OF THIS PATH?**
    ///
    /// ▶ The same question `Session::knows` asks about a project, asked about a
    /// browsed file. Answers the canonical path when it resolves to something
    /// inside a root the producer chose, and `None` otherwise.
    ///
    /// ⚠ **`Path::starts_with` is component-wise**, which is the reason this is
    /// not a string prefix test: `/music-private` does not start with `/music`
    /// as a path, and does as a string.
    #[must_use]
    pub fn knows(&self, path: impl AsRef<Path>) -> Option<PathBuf> {
        let canonical = fs::canonicalize(path.as_ref()).ok()?;
        self.roots
            .iter()
            .any(|root| canonical.starts_with(root))
            .then_some(canonical)
    }
}

/// ⛔⛔ **RENDER A STOCK DEVICE'S OWN DEMONSTRATION.**
///
/// ▶ The seam between the browser and [`ronin_dsp::audition`]. `None` when the
/// device cannot demonstrate itself — a sampler with nothing loaded, or an
/// effect, which has no note to play.
///
/// ⚠ **It lives here rather than in `src-tauri` for the reason the rest of this
/// crate does**: `src-tauri` does not depend on `ronin-dsp` and should not start
/// to. The application's dependency list is what
/// `the_app_cannot_load_a_plugin` reasons about, and widening it for one call
/// is how that argument stops being true.
///
/// ⚠ **Off the audio thread.** It builds a device and renders several seconds.
#[must_use]
pub fn render_audition(type_id: &str, sample_rate: f64) -> Option<(Vec<f32>, f64)> {
    let rendered = ronin_dsp::audition::render(type_id, sample_rate)?;
    Some((rendered.samples, rendered.sample_rate))
}

/// Whether a device can demonstrate itself at all, without rendering one.
///
/// ⚠ The browser asks this per row to decide between a play button and the
/// sentence explaining that a sampler needs a file first.
#[must_use]
pub fn can_audition(type_id: &str) -> bool {
    ronin_dsp::registry::find(type_id).is_some_and(|spec| spec.audition.is_some())
}

/// ⛔ **One row in the folder browser.**
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct BrowseEntry {
    /// What to show.
    pub name: String,
    /// The full path, handed back to open or to play it.
    ///
    /// ⚠ **Checked again on the way back in.** A page can send any string, so
    /// the fact that this one came *out* of a listing proves nothing about the
    /// one that comes back — see [`Roots::knows`].
    pub path: String,
    /// Whether it opens rather than plays.
    pub is_folder: bool,
}

/// ⛔ **What one folder holds**, folders first and then audio files.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct BrowseListing {
    /// Where this is a listing of. Empty when nothing has been chosen.
    pub path: String,
    /// The folder above, offered only while it is still inside a chosen root.
    pub parent: Option<String>,
    /// The rows.
    pub entries: Vec<BrowseEntry>,
    /// ⚠ Whether any root has been chosen at all, so the panel can say "choose
    /// a folder" rather than draw an empty list that looks like a failure.
    pub has_root: bool,
}

/// ⛔ **What the preview player is doing**, polled by the panel while it runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PreviewState {
    /// Whether it is sounding.
    pub playing: bool,
    /// Whether it repeats at the end.
    pub looping: bool,
    /// Whether it is running backwards.
    pub reverse: bool,
    /// ⛔ **How far through, in frames.** The playhead, the coloured fill behind
    /// the waveform and the elapsed seconds are all this number.
    #[ts(type = "number")]
    pub position: u64,
    /// How long the whole thing is, in frames.
    #[ts(type = "number")]
    pub frames: u64,
    /// What it was rendered or decoded at, so frames become seconds.
    pub sample_rate: u32,
    /// ⚠ **Bumped on every load.** Without it a panel polling the position
    /// cannot tell a new sound that happens to be at frame 0 from the one it
    /// was already drawing, and the waveform would not be re-fetched.
    pub generation: u32,
}

impl PreviewState {
    /// How far through, `0.0 ..= 1.0`. ⚠ Zero when nothing is loaded, rather
    /// than a division by zero.
    #[must_use]
    pub fn progress(&self) -> f64 {
        if self.frames == 0 {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        {
            (self.position as f64 / self.frames as f64).clamp(0.0, 1.0)
        }
    }

    /// How long it has been playing, in seconds.
    #[must_use]
    pub fn elapsed_seconds(&self) -> f64 {
        self.seconds(self.position)
    }

    /// How long the whole thing is, in seconds.
    #[must_use]
    pub fn total_seconds(&self) -> f64 {
        self.seconds(self.frames)
    }

    #[allow(clippy::cast_precision_loss)]
    fn seconds(&self, frames: u64) -> f64 {
        if self.sample_rate == 0 {
            return 0.0;
        }
        frames as f64 / f64::from(self.sample_rate)
    }
}

/// ⛔ **The drawn shape of whatever is loaded**, one pair per column.
///
/// ▶ **Min and max per column, not every Nth sample.** A waveform drawn by
/// sampling loses every transient between the samples it took — which is
/// exactly the part of a drum hit a producer is looking at, and exactly the
/// part that makes two similar-looking one-shots different.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PreviewShape {
    /// The quietest sample in each column, −1.0…1.0.
    pub low: Vec<f32>,
    /// The loudest sample in each column.
    pub high: Vec<f32>,
    /// How long the whole thing is, in seconds.
    pub seconds: f64,
}

impl PreviewShape {
    /// ⛔ **Reduce interleaved stereo to `columns` min/max pairs.**
    ///
    /// ⚠ **The mix of the two lanes.** A waveform strip in a browser panel has
    /// no room to draw two, and every DAW draws the sum.
    ///
    /// ⚠ Empty in, empty out — a shape with no columns is how the panel knows
    /// to draw its "nothing loaded" state rather than a flat line, which would
    /// look like a silent file.
    #[must_use]
    pub fn of(samples: &[f32], channels: usize, sample_rate: f64, columns: usize) -> Self {
        let channels = channels.max(1);
        let columns = columns.clamp(1, 4_096);
        let frames = samples.len() / channels;
        if frames == 0 || sample_rate <= 0.0 {
            return Self::default();
        }

        let mut low = Vec::with_capacity(columns);
        let mut high = Vec::with_capacity(columns);
        for column in 0..columns {
            let from = frames * column / columns;
            let to = (frames * (column + 1) / columns).max(from + 1).min(frames);
            let mut lowest = 0.0_f32;
            let mut highest = 0.0_f32;
            for frame in from..to {
                let base = frame * channels;
                let mut sum = 0.0_f32;
                for lane in 0..channels {
                    sum += samples.get(base + lane).copied().unwrap_or(0.0);
                }
                #[allow(clippy::cast_precision_loss)]
                let mixed = sum / channels as f32;
                lowest = lowest.min(mixed);
                highest = highest.max(mixed);
            }
            low.push(lowest);
            high.push(highest);
        }

        Self {
            low,
            high,
            #[allow(clippy::cast_precision_loss)]
            seconds: frames as f64 / sample_rate,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A temporary tree, cleaned up when the test ends.
    struct Tree(PathBuf);

    impl Tree {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("ronin-roots-{name}"));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(path.join("samples").join("kicks")).expect("made");
            fs::write(path.join("samples").join("kicks").join("a.wav"), b"x").expect("wrote");
            fs::create_dir_all(path.join("private")).expect("made");
            fs::write(path.join("private").join("secret.txt"), b"x").expect("wrote");
            Self(path)
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_file_inside_a_chosen_root_is_known() {
        let tree = Tree::new("inside");
        let mut roots = Roots::new();
        roots.remember(tree.0.join("samples")).expect("remembered");
        assert!(
            roots
                .knows(tree.0.join("samples").join("kicks").join("a.wav"))
                .is_some(),
            "a file the producer browsed to was refused"
        );
    }

    #[test]
    fn nothing_is_known_before_a_root_is_chosen() {
        // ⛔ The default must be **refuse**, not allow. A browser that answered
        // any path until a root was picked would be the whole vulnerability.
        let tree = Tree::new("empty");
        let roots = Roots::new();
        assert!(roots
            .knows(tree.0.join("private").join("secret.txt"))
            .is_none());
    }

    #[test]
    fn climbing_out_of_a_root_with_dot_dot_is_refused() {
        // ⛔⛔ **THE ATTACK THIS EXISTS FOR.** A page can send any string; this
        // one resolves to a real file that the producer never chose.
        let tree = Tree::new("climb");
        let mut roots = Roots::new();
        roots.remember(tree.0.join("samples")).expect("remembered");
        let climbed = tree
            .0
            .join("samples")
            .join("..")
            .join("private")
            .join("secret.txt");
        assert!(
            roots.knows(&climbed).is_none(),
            "a path climbed out of the chosen root and was accepted: {}",
            climbed.display()
        );
    }

    #[test]
    fn a_sibling_folder_with_the_same_prefix_is_refused() {
        // ⛔ **The reason this is `Path::starts_with` and not a string prefix.**
        // `…/samples-private` starts with `…/samples` as text and is a
        // different folder.
        let tree = Tree::new("prefix");
        fs::create_dir_all(tree.0.join("samples-private")).expect("made");
        fs::write(tree.0.join("samples-private").join("b.wav"), b"x").expect("wrote");
        let mut roots = Roots::new();
        roots.remember(tree.0.join("samples")).expect("remembered");
        assert!(
            roots
                .knows(tree.0.join("samples-private").join("b.wav"))
                .is_none(),
            "a sibling folder sharing a name prefix was treated as inside the root"
        );
    }

    #[test]
    fn a_path_that_does_not_exist_is_refused_rather_than_guessed_at() {
        let tree = Tree::new("missing");
        let mut roots = Roots::new();
        roots.remember(tree.0.join("samples")).expect("remembered");
        assert!(roots
            .knows(tree.0.join("samples").join("nope.wav"))
            .is_none());
    }

    #[test]
    fn remembering_a_file_rather_than_a_folder_is_refused() {
        let tree = Tree::new("file");
        let mut roots = Roots::new();
        assert!(roots
            .remember(tree.0.join("private").join("secret.txt"))
            .is_none());
        assert!(roots.all().is_empty());
    }

    #[test]
    fn the_same_root_chosen_twice_is_recorded_once() {
        let tree = Tree::new("twice");
        let mut roots = Roots::new();
        roots.remember(tree.0.join("samples")).expect("remembered");
        roots.remember(tree.0.join("samples")).expect("remembered");
        assert_eq!(roots.all().len(), 1);
    }

    #[test]
    fn nothing_loaded_draws_nothing_rather_than_a_flat_line() {
        // ⛔ A flat line is what a silent file looks like. "Nothing here" and
        // "this file is silent" must not draw the same.
        let shape = PreviewShape::of(&[], 2, 48_000.0, 100);
        assert!(shape.low.is_empty());
        assert!(shape.high.is_empty());
        assert_eq!(shape.seconds, 0.0);
    }

    #[test]
    fn a_transient_between_columns_survives() {
        // ⛔⛔ **THE REASON THIS IS MIN AND MAX RATHER THAN A SAMPLE.**
        //
        // One spike, in a buffer that is otherwise silent, at a frame no
        // every-Nth-sample scheme would land on. It has to show up.
        let mut samples = vec![0.0_f32; 1_000 * 2];
        samples[777 * 2] = 0.9;
        samples[777 * 2 + 1] = 0.9;
        let shape = PreviewShape::of(&samples, 2, 48_000.0, 10);
        let loudest = shape.high.iter().fold(0.0_f32, |peak, v| peak.max(*v));
        assert!(
            loudest > 0.8,
            "the spike was drawn away: loudest column {loudest}"
        );
    }

    #[test]
    fn both_halves_of_the_wave_are_kept() {
        // ⚠ A waveform drawn only from the positive half is a rectified one,
        // and looks nothing like the sound.
        let samples: Vec<f32> = (0..2_000)
            .map(|n| if n % 4 < 2 { 0.5 } else { -0.5 })
            .collect();
        let shape = PreviewShape::of(&samples, 2, 48_000.0, 8);
        assert!(shape.low.iter().any(|v| *v < -0.4), "no negative half");
        assert!(shape.high.iter().any(|v| *v > 0.4), "no positive half");
    }

    #[test]
    fn the_seconds_are_the_frames_over_the_rate() {
        let shape = PreviewShape::of(&vec![0.1_f32; 48_000 * 2], 2, 48_000.0, 16);
        assert!((shape.seconds - 1.0).abs() < 1e-9, "{}", shape.seconds);
    }

    #[test]
    fn a_mono_source_is_reduced_the_same_way() {
        let shape = PreviewShape::of(&vec![0.5_f32; 1_000], 1, 48_000.0, 4);
        assert_eq!(shape.high.len(), 4);
        assert!(shape.high.iter().all(|v| (*v - 0.5).abs() < 1e-6));
    }

    #[test]
    fn the_progress_and_the_seconds_a_panel_shows() {
        let state = PreviewState {
            position: 24_000,
            frames: 96_000,
            sample_rate: 48_000,
            ..PreviewState::default()
        };
        assert!((state.progress() - 0.25).abs() < 1e-9);
        assert!((state.elapsed_seconds() - 0.5).abs() < 1e-9);
        assert!((state.total_seconds() - 2.0).abs() < 1e-9);
    }

    #[test]
    fn an_empty_preview_does_not_divide_by_zero() {
        let state = PreviewState::default();
        assert_eq!(state.progress(), 0.0);
        assert_eq!(state.elapsed_seconds(), 0.0);
        assert_eq!(state.total_seconds(), 0.0);
    }
}
