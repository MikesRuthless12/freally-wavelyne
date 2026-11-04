//! ⛔⛔ **THE SPEC GATE'S REPORT, SAVED WHERE THE PRODUCER CHOOSES** — Phase M6,
//! TASK-419 (Finalcheck FR-042): HTML, JSON or PDF.
//!
//! The page makes the report — in the producer's language, from the
//! [`super::specgate::SpecReport`] it was handed — and its bytes cross as the
//! request's raw body; `finalcheck_report_save` (`src-tauri`) asks the
//! operating system's save dialog where they go. ⛔ **The PDF is the sheets'
//! own writer's** (`src/pdf/pdf.ts`, TASK-396): no library was added.
//!
//! # ⛔ THE PAGE NEVER NAMES A PATH
//!
//! What crosses is the bytes, which kind they are, and a name for the file —
//! scrubbed here as every exported name is. Each kind is checked for being what
//! it says before anything is written: a PDF made whole, an HTML document, JSON
//! that parses. Bounded by [`MAX_REPORT_BYTES`].

use crate::takewire::{safe_stem, MAX_TAKE_NAME_CHARS};

/// ⛔ The most a report may be: 32 MiB — a one-page report is kilobytes, its
/// PDF picture a megabyte or two.
pub const MAX_REPORT_BYTES: usize = 32 * 1024 * 1024;

/// What a report is written as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A self-contained HTML page.
    Html,
    /// The report's data.
    Json,
    /// A PDF, one page.
    Pdf,
}

impl Kind {
    /// The kind a request names, or `None`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "html" => Some(Self::Html),
            "json" => Some(Self::Json),
            "pdf" => Some(Self::Pdf),
            _ => None,
        }
    }

    /// Its extension.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Html => "html",
            Self::Json => "json",
            Self::Pdf => "pdf",
        }
    }

    /// What the save dialog's filter calls it.
    #[must_use]
    pub const fn filter(self) -> &'static str {
        match self {
            Self::Html => "HTML",
            Self::Json => "JSON",
            Self::Pdf => "PDF",
        }
    }
}

/// Why a report was not written. Each is a sentence the page shows as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// The request named no kind this writes.
    #[error("A report is saved as HTML, JSON or PDF, and this request named none of them.")]
    NoKind,
    /// Nothing, or too much, was sent.
    #[error("The report arrived empty or larger than a report can be, so nothing was written.")]
    Size,
    /// The bytes are not what their kind says.
    #[error("What arrived is not the report it says it is, so nothing was written.")]
    NotWhatItSays,
}

/// ⛔ **The bytes to write, or why not.**
///
/// # Errors
/// [`Refusal`].
pub fn accept(kind: Option<&str>, bytes: &[u8]) -> Result<Kind, Refusal> {
    let kind = kind.and_then(Kind::named).ok_or(Refusal::NoKind)?;
    if bytes.is_empty() || bytes.len() > MAX_REPORT_BYTES {
        return Err(Refusal::Size);
    }
    let fits = match kind {
        Kind::Pdf => crate::sheetpdf::accept(crate::sheetpdf::Body::Bytes(bytes)).is_ok(),
        Kind::Html => {
            let head = &bytes[..bytes.len().min(64)];
            String::from_utf8_lossy(head)
                .trim_start()
                .to_ascii_lowercase()
                .starts_with("<!doctype html>")
                && std::str::from_utf8(bytes).is_ok()
        }
        Kind::Json => {
            serde_json::from_slice::<serde_json::Value>(bytes).is_ok_and(|value| value.is_object())
        }
    };
    if fits {
        Ok(kind)
    } else {
        Err(Refusal::NotWhatItSays)
    }
}

/// ⛔ **The file's name**: the name the page suggested, scrubbed, with the
/// kind's extension — never a path.
#[must_use]
pub fn file_name(suggested: &str, kind: Kind) -> String {
    format!(
        "{}.{}",
        safe_stem(suggested, MAX_TAKE_NAME_CHARS, "spec gate report"),
        kind.extension()
    )
}

/// ⚠ **A suggested name as it crosses**: percent-encoded UTF-8, because a
/// request header carries ASCII alone and a project may be named in any script.
/// A malformed escape is kept as it was written.
#[must_use]
pub fn decode_name(encoded: &str) -> String {
    let bytes = encoded.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = |byte: u8| char::from(byte).to_digit(16);
        if bytes[at] == b'%' && at + 2 < bytes.len() {
            if let (Some(high), Some(low)) = (hex(bytes[at + 1]), hex(bytes[at + 2])) {
                #[allow(clippy::cast_possible_truncation)]
                out.push((high * 16 + low) as u8);
                at += 3;
                continue;
            }
        }
        out.push(bytes[at]);
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_in_any_script_crosses_percent_encoded() {
        assert_eq!(decode_name("My%20Song"), "My Song");
        assert_eq!(decode_name("%E6%AD%8C"), "歌");
        assert_eq!(decode_name("100%"), "100%");
        assert_eq!(decode_name("%zz"), "%zz");
    }

    #[test]
    fn each_kind_is_checked_for_being_what_it_says() {
        let html = b"<!DOCTYPE html><html><body>ok</body></html>";
        assert_eq!(accept(Some("html"), html), Ok(Kind::Html));
        assert_eq!(accept(Some("json"), b"{\"passed\":true}"), Ok(Kind::Json));
        assert_eq!(
            accept(Some("pdf"), b"%PDF-1.4\n...\n%%EOF\n"),
            Ok(Kind::Pdf)
        );
        assert_eq!(accept(Some("pdf"), html), Err(Refusal::NotWhatItSays));
        assert_eq!(accept(Some("json"), b"[1,2]"), Err(Refusal::NotWhatItSays));
        assert_eq!(
            accept(Some("html"), b"{\"a\":1}"),
            Err(Refusal::NotWhatItSays)
        );
        assert_eq!(accept(Some("exe"), html), Err(Refusal::NoKind));
        assert_eq!(accept(None, html), Err(Refusal::NoKind));
        assert_eq!(accept(Some("json"), b""), Err(Refusal::Size));
    }

    #[test]
    fn a_name_is_never_a_path() {
        for hostile in ["..\\..\\x", "C:\\Windows\\x", "\\\\host\\share\\x", "a/b"] {
            let name = file_name(hostile, Kind::Html);
            assert!(!name.contains('\\') && !name.contains('/'), "{name}");
            assert!(name.ends_with(".html"));
        }
        assert_eq!(file_name("", Kind::Pdf), "spec gate report.pdf");
    }
}
