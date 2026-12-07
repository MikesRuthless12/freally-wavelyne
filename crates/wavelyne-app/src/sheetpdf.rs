//! ⛔⛔ **THE SHEETS' PDF, SAVED WHERE THE PRODUCER CHOOSES** — Phase M4, TASK-396 (PRD FR-110).
//!
//! The page makes the PDF — the cover, the credits, every track's sheet and the full score, each
//! an A4 picture (`src/pdf/`) — and hands its bytes over; `sheets_pdf_save` (`src-tauri`) asks the
//! operating system's own save dialog where they go and writes them there. This is the half that
//! needs no window, so its rules are tested without one (`tests/the_sheets_pdf_is_saved.rs`).
//!
//! # ⛔ THE PAGE NEVER NAMES A PATH
//!
//! The bytes travel as the request's **raw body** and nothing else travels with them: there is no
//! argument a path could ride in. A request that carries arguments instead ([`Body::Arguments`])
//! is refused whole, and so is a body that is not a PDF the page made whole ([`accept`]). Where
//! the file goes is the producer's answer to the dialog; what it is called comes from the
//! project's own name, scrubbed here ([`file_name`]). ⛔ The bytes are written by the product's
//! one hardened writer (`wavelyne_project::io::write_atomic`), never a writer of this module's.
//!
//! # ⛔ BOUNDED
//!
//! [`MAX_PDF_BYTES`]: room for hundreds of A4 pages at print resolution, never a disk's worth.
//! The page checks the same bound before it sends anything, so a producer reads why in their
//! own language; this is the bound that holds whatever the page does.

use crate::takewire::{safe_stem, MAX_TAKE_NAME_CHARS};

/// ⛔ **The most a sheets' PDF may be**: 256 MiB. A page of the sheets at 200 dots to the inch is
/// a few hundred kilobytes as JPEG, so this is several hundred pages — every track of a big
/// project and its full score — and still a bound a desktop holds in memory twice over.
/// ⚠ `src/pdf/export.ts`' `MAX_PDF_BYTES` is the same number.
pub const MAX_PDF_BYTES: usize = 256 * 1024 * 1024;

/// What the page sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body<'a> {
    /// ⛔ The request's raw body: the PDF's bytes, the one thing the command takes.
    Bytes(&'a [u8]),
    /// Arguments (JSON) — where a path would travel. Never taken.
    Arguments,
}

/// Why the bytes were not written. Each is a sentence the page shows as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// The request carried arguments, not the PDF's bytes.
    #[error(
        "The sheets' PDF is sent as its bytes alone, and this request carried something else."
    )]
    NotBytes,
    /// Nothing was sent.
    #[error("The sheets' PDF arrived empty, so nothing was written.")]
    Empty,
    /// Past [`MAX_PDF_BYTES`].
    #[error(
        "The sheets' PDF is {} MB, more than the {} MB a PDF may be, so nothing was written.",
        bytes.div_ceil(1024 * 1024),
        MAX_PDF_BYTES / (1024 * 1024)
    )]
    TooLarge {
        /// How many bytes came.
        bytes: usize,
    },
    /// Not a PDF made whole: no `%PDF-` header, or no `%%EOF` at its end.
    #[error("What arrived is not a whole PDF, so nothing was written.")]
    NotPdf,
}

/// ⛔ **The bytes to write, or why not**: raw bytes only, not empty, within the bound, a PDF's
/// header at the start and its `%%EOF` at the end (whitespace after it allowed, as readers allow
/// it). ⚠ The bound is checked before anything is read.
///
/// # Errors
///
/// [`Refusal`], as said above.
pub fn accept(body: Body<'_>) -> Result<&[u8], Refusal> {
    let Body::Bytes(bytes) = body else {
        return Err(Refusal::NotBytes);
    };
    if bytes.is_empty() {
        return Err(Refusal::Empty);
    }
    if bytes.len() > MAX_PDF_BYTES {
        return Err(Refusal::TooLarge { bytes: bytes.len() });
    }
    let end = bytes.trim_ascii_end();
    if !bytes.starts_with(b"%PDF-") || !end.ends_with(b"%%EOF") {
        return Err(Refusal::NotPdf);
    }
    Ok(bytes)
}

/// ⛔ **What the save dialog suggests**: the project's name through the product's one scrub
/// (`takewire::safe_stem` — any script kept; separators, traversal and device names never),
/// `sheets` when nothing of it is left.
#[must_use]
pub fn file_name(project: &str) -> String {
    format!("{}.pdf", safe_stem(project, MAX_TAKE_NAME_CHARS, "sheets"))
}
