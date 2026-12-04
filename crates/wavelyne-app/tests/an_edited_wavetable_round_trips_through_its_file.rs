//! ⛔⛔ **A TABLE MADE IN THE WAVETABLE EDITOR, EXPORTED AND IMPORTED, IS THE SAME TABLE TO THE
//! BIT** — TASK-663's Verify, on the path a producer's table really takes:
//!
//! ```text
//!   the editor (wavelyne_dsp::devices::wavetable::tables::editor) — a table made
//!     → TableEditor::export_wav: the common 2,048-sample layout, written to disk
//!       → wavelyne_app::samples::sample_from_path: the app's one decoder
//!         → tables::from_file: what an oscillator's slot builds from it
//! ```
//!
//! ⛔ Every sample read back is compared by its bits, and the table the slot builds is compared
//! whole with the one the editor plays.

use wavelyne_app::samples::sample_from_path;
use wavelyne_dsp::devices::wavetable::tables::editor::{Command, TableEditor};
use wavelyne_dsp::devices::wavetable::tables::{from_file, import};

// ⚠ Workspace dependencies this test does not use.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_audio as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_project as _;
use wavelyne_score as _;
use wavelyne_studio as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

#[test]
fn an_edited_table_exported_and_imported_is_the_same_table_to_the_bit() {
    let mut editor = TableEditor::default();
    for command in [
        Command::New { frames: 48 },
        Command::Formula {
            text: "sin(2 * pi * x + 3 * t * sin(4 * pi * x)) * (0.6 + 0.4 * t)".to_owned(),
            harmonics: false,
            frame: None,
        },
        Command::Formula {
            text: "1 / h ^ (2 - t)".to_owned(),
            harmonics: true,
            frame: Some(20),
        },
    ] {
        editor.apply(command).expect("the editor takes it");
    }
    let bytes = editor.export_wav();
    let path = std::env::temp_dir().join(format!(
        "wavelyne-663-round-trip-{}.wav",
        std::process::id()
    ));
    std::fs::write(&path, &bytes).expect("the export is written");
    let sample = sample_from_path(&path).expect("the app's decoder reads the export");
    let _ = std::fs::remove_file(&path);

    // Every sample back by its bits, on both lanes (a mono file is both).
    let made = editor.frames().samples().to_vec();
    assert_eq!(sample.frames(), made.len());
    for lane in 0..2 {
        for (at, (back, sent)) in sample.lane(lane).iter().zip(&made).enumerate() {
            assert_eq!(back.to_bits(), sent.to_bits(), "lane {lane}, sample {at}");
        }
    }
    // The table the oscillator's slot builds is the one the editor plays.
    let played = from_file(&sample).expect("whole frames");
    assert_eq!(played, editor.table());
    // And the editor opens the file again as it left it.
    let reopened = import::from_table_file(&bytes, &sample).expect("whole frames");
    assert_eq!(reopened.samples(), made.as_slice());
}
