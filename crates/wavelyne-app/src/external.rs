//! ⛔ **What the page may hand to the operating system's opener** — the one
//! rule `open_external` applies before anything leaves the application.
//!
//! The URL comes from the front end, and the opener (`explorer`, `open`,
//! `xdg-open`) will happily launch a `file:` path or a registered protocol
//! handler, so anything that is not explicitly allowed here is refused.
//!
//! ## The two shapes allowed
//!
//! - **`https://` anything** — a link the producer pressed (the manual, a
//!   licence). Wavelyne itself makes no request; the browser does.
//! - **One `mailto:`, exactly** — the crash reporter's *Email it* (owner,
//!   2026-10-06: *"put to contact freallyproducts@gmail.com for … bug
//!   reports"*), to [`REPORT_ADDRESS`] and nobody else, carrying only a
//!   `subject` and a `body`. ⛔ No `cc`, `bcc`, `to` or second recipient can
//!   ride along: a page that could add one could send a producer's report to a
//!   stranger in their own name.
//!
//! ⚠ It replaced *Open an issue*, which pointed at a GitHub repository that
//! never existed (every report ended on a 404), and the source repositories
//! are private (owner, 2026-10-09).

/// Where bug reports go — the Freally contact, never a personal address.
pub const REPORT_ADDRESS: &str = "freallyproducts@gmail.com";

/// The only query fields a report e-mail may carry.
const MAIL_FIELDS: [&str; 2] = ["subject", "body"];

/// ⛔ **May `url` be handed to the platform opener?**
#[must_use]
pub fn may_open(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    let Some(rest) = url.strip_prefix("mailto:") else {
        return false;
    };
    let (to, query) = rest.split_once('?').unwrap_or((rest, ""));
    if to != REPORT_ADDRESS {
        return false;
    }
    // ⚠ Every field named, and named once: a repeated `body` is harmless, but a
    // field this list does not hold — `cc`, `bcc`, `to` — is the whole risk.
    query.is_empty()
        || query.split('&').all(|pair| {
            let name = pair.split_once('=').map_or(pair, |(name, _)| name);
            MAIL_FIELDS.contains(&name.to_ascii_lowercase().as_str())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_opens_and_nothing_else_unasked_for_does() {
        assert!(may_open("https://freallyproducts.com/freally-wavelyne/"));
        for refused in [
            "http://example.com/",
            "file:///C:/Windows/System32/calc.exe",
            r"C:\Windows\System32\calc.exe",
            "ms-settings:privacy",
            "javascript:alert(1)",
            "",
        ] {
            assert!(!may_open(refused), "{refused:?} reached the opener");
        }
    }

    #[test]
    fn the_report_email_opens_with_a_subject_and_a_body() {
        assert!(may_open("mailto:freallyproducts@gmail.com"));
        assert!(may_open(
            "mailto:freallyproducts@gmail.com?subject=Something%20went%20wrong&body=boom%0Aat%20load"
        ));
        assert!(may_open(
            "mailto:freallyproducts@gmail.com?Subject=x&BODY=y"
        ));
    }

    #[test]
    fn no_other_address_and_no_extra_recipient_can_ride_along() {
        for refused in [
            "mailto:someone@example.com?body=report",
            "mailto:freallyproducts@gmail.com,someone@example.com?body=x",
            "mailto:freallyproducts@gmail.com?cc=someone@example.com&body=x",
            "mailto:freallyproducts@gmail.com?body=x&bcc=someone@example.com",
            "mailto:freallyproducts@gmail.com?to=someone@example.com",
            "mailto:FREALLYPRODUCTS@gmail.com.evil.example?body=x",
        ] {
            assert!(!may_open(refused), "{refused:?} was allowed");
        }
    }
}
