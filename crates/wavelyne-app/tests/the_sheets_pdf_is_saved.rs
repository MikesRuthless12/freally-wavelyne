//! ⛔⛔ **THE SHEETS' PDF, SAVED WHERE THE PRODUCER CHOOSES — AND NOWHERE ELSE** — Phase M4,
//! TASK-396 (PRD FR-110).
//!
//! The page makes the PDF (`src/pdf/`) and hands its bytes to `sheets_pdf_save`
//! (`src-tauri/src/main.rs`), which asks the operating system's own save dialog where to write
//! them. What this holds, on the half that needs no window (`wavelyne_app::sheetpdf`):
//!
//! - ⛔ **the page never names a path**: the command takes the bytes as the request's raw body and
//!   nothing else; arguments (where a path would travel) are refused, and so are bytes that are
//!   a path rather than a PDF — and the command's own signature takes no path at all;
//! - ⛔ **the size is bounded**: nothing empty, nothing past [`MAX_PDF_BYTES`];
//! - a PDF made whole is accepted (its header and its end), a cut one refused;
//! - the file is named for the project, scrubbed by the product's one scrub (`safe_stem`);
//! - ⛔ the bytes land whole, through the product's one hardened writer
//!   (`wavelyne_project::io::write_atomic`) and never a second one.

use wavelyne_app::sheetpdf::{accept, file_name, Body, Refusal, MAX_PDF_BYTES};
use wavelyne_project::io::write_atomic;

// ⚠ Workspace dependencies this test does not use.
use engine as _;
use freally_extract as _;
use freally_library as _;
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
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

/// A PDF as the page makes it: its header, a body, its end.
fn pdf(body: &[u8]) -> Vec<u8> {
    let mut bytes = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    bytes.extend_from_slice(body);
    bytes.extend_from_slice(b"\nstartxref\n9\n%%EOF\n");
    bytes
}

#[test]
fn a_path_from_the_page_is_refused() {
    // ⛔ Arguments — `{ path: "C:\\…" }` — are where a path would travel: refused whole.
    assert_eq!(accept(Body::Arguments), Err(Refusal::NotBytes));
    // ⛔ And bytes that are a path, not a PDF.
    for path in [
        &b"C:\\Windows\\System32\\drivers\\etc\\hosts"[..],
        b"../../../../etc/passwd",
        b"/home/someone/.ssh/authorized_keys",
    ] {
        assert_eq!(accept(Body::Bytes(path)), Err(Refusal::NotPdf), "{path:?}");
    }
}

#[test]
fn the_command_takes_no_path_from_the_page() {
    // ⛔ The wrapper's own parameters: the app (for the dialog), the project (for its name) and
    // the request (for its raw body). A `String` or `PathBuf` here would be a path from the page.
    let main = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src-tauri/src/main.rs"
    ))
    .expect("src-tauri/src/main.rs is readable");
    let at = main
        .find("\nfn sheets_pdf_save(")
        .expect("main.rs declares sheets_pdf_save");
    let attributes = &main[main[..at].rfind("\n\n").unwrap_or(0)..at];
    assert!(
        attributes.contains("#[tauri::command(async)]"),
        "⛔ a dialog never opens on the main thread: sheets_pdf_save must be (async)"
    );
    let signature = &main[at..at + main[at..].find(") ->").expect("its signature ends")];
    // ⚠ Split at the commas between parameters, never the one inside `State<'_, Project>`.
    let mut parameters: Vec<String> = vec![String::new()];
    let mut depth = 0_i32;
    for character in signature
        .split_once('(')
        .map_or("", |(_, rest)| rest)
        .chars()
    {
        match character {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => {
                parameters.push(String::new());
                continue;
            }
            _ => {}
        }
        parameters.last_mut().expect("one at least").push(character);
    }
    let parameters: Vec<&str> = parameters
        .iter()
        .map(|parameter| parameter.trim())
        .filter(|parameter| !parameter.is_empty())
        .collect();
    assert_eq!(
        parameters,
        [
            "app: tauri::AppHandle",
            "project: tauri::State<'_, Project>",
            "request: tauri::ipc::Request<'_>",
        ],
        "⛔ sheets_pdf_save takes the bytes and nothing the page could name a file with"
    );
    assert!(!signature.contains("String") && !signature.contains("Path"));
}

#[test]
fn the_bytes_go_through_the_one_hardened_writer() {
    // ⛔ `SECURITY.md`: every path somebody chose is written beside itself, `O_EXCL` under an
    // unguessable name, then renamed — `wavelyne_project::io::write_atomic`. A writer of the
    // command's own (a predictable `<name>.part`, opened through any link planted there) would
    // make that statement false without touching it.
    let main = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src-tauri/src/main.rs"
    ))
    .expect("src-tauri/src/main.rs is readable");
    let at = main
        .find("\nfn sheets_pdf_save(")
        .expect("main.rs declares sheets_pdf_save");
    let body = &main[at..at + main[at..].find("\n}\n").expect("its body ends")];
    assert!(
        body.contains("wavelyne_project::io::write_atomic(bytes, &chosen)"),
        "⛔ sheets_pdf_save writes through something other than write_atomic"
    );
    let module = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/sheetpdf.rs"))
        .expect("sheetpdf.rs is readable");
    assert!(
        !module.contains("pub fn write(") && !module.contains(".part"),
        "⛔ sheetpdf keeps a writer of its own"
    );
}

#[test]
fn the_size_is_bounded() {
    assert_eq!(accept(Body::Bytes(&[])), Err(Refusal::Empty));
    // ⚠ Zeros, so the bound is what refuses it (checked before anything is read).
    let past = vec![0_u8; MAX_PDF_BYTES + 1];
    assert_eq!(
        accept(Body::Bytes(&past)),
        Err(Refusal::TooLarge {
            bytes: MAX_PDF_BYTES + 1
        })
    );
    // At the bound, a whole PDF is taken.
    let mut at = pdf(b"");
    let fill = MAX_PDF_BYTES - at.len();
    at.splice(9..9, std::iter::repeat_n(b' ', fill));
    assert_eq!(at.len(), MAX_PDF_BYTES);
    assert!(accept(Body::Bytes(&at)).is_ok());
    // ⚠ A sane bound: room for hundreds of A4 pages at print resolution, not a disk's worth.
    const { assert!(MAX_PDF_BYTES >= 64 * 1024 * 1024 && MAX_PDF_BYTES <= 512 * 1024 * 1024) };
}

#[test]
fn a_whole_pdf_is_accepted_and_a_cut_one_refused() {
    let whole = pdf(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj");
    assert_eq!(accept(Body::Bytes(&whole)), Ok(&whole[..]));
    // ⚠ A reader's own tolerance: trailing whitespace after the end is a whole file still.
    let mut spaced = whole.clone();
    spaced.extend_from_slice(b"\r\n \n");
    assert!(accept(Body::Bytes(&spaced)).is_ok());
    // ⛔ Cut short — the transfer stopped — is not a PDF to put on a producer's disk.
    let cut = &whole[..whole.len() - 8];
    assert_eq!(accept(Body::Bytes(cut)), Err(Refusal::NotPdf));
    // ⛔ And something else entirely.
    assert_eq!(
        accept(Body::Bytes(b"\x89PNG\r\n\x1a\n%%EOF")),
        Err(Refusal::NotPdf)
    );
}

#[test]
fn every_refusal_is_a_sentence() {
    for refusal in [
        Refusal::NotBytes,
        Refusal::Empty,
        Refusal::TooLarge { bytes: 1 << 30 },
        Refusal::NotPdf,
    ] {
        let said = refusal.to_string();
        assert!(said.len() > 20 && said.ends_with('.'), "{said}");
    }
}

#[test]
fn the_file_is_named_for_the_project() {
    assert_eq!(file_name("Night Drive"), "Night Drive.pdf");
    // ⛔ The product's one scrub: no separator, no traversal, no device name, any script kept.
    assert_eq!(file_name("../../Windows/evil"), "Windows evil.pdf");
    assert_eq!(file_name("C:\\x\\y"), "C  x y.pdf");
    assert_eq!(file_name("夜のドライブ"), "夜のドライブ.pdf");
    for nothing in ["", "   ", "...", "CON", "nul"] {
        assert_eq!(file_name(nothing), "sheets.pdf", "{nothing:?}");
    }
}

#[test]
fn the_bytes_land_whole() {
    let dir = std::env::temp_dir().join(format!("wavelyne-sheetpdf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    let path = dir.join("Night Drive.pdf");
    let bytes = pdf(&[7_u8; 4096]);
    write_atomic(&bytes, &path).expect("written");
    assert_eq!(std::fs::read(&path).expect("read back"), bytes);
    // ⚠ Over a file the producer chose to replace: the new bytes, and nothing left beside them.
    let shorter = pdf(b"x");
    write_atomic(&shorter, &path).expect("written again");
    assert_eq!(std::fs::read(&path).expect("read back"), shorter);
    let left: Vec<_> = std::fs::read_dir(&dir)
        .expect("listed")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name())
        .collect();
    assert_eq!(left.len(), 1, "{left:?}");
    std::fs::remove_dir_all(&dir).ok();
}
