//! Prints a signed report-page URL for a test report — the end-to-end check
//! that a report signed by this crate is accepted by the live page and backend.
//!
//!     FREALLY_REPORT_KEY=k1:<64 hex> cargo run -p freally-report --example url -- flipcopy [lang]

use freally_report::{clean_location, url, Facts, Key, Kind};

fn main() {
    let mut args = std::env::args().skip(1);
    let product = args.next().unwrap_or_else(|| "flipcopy".to_owned());
    let lang = args.next().unwrap_or_else(|| "en".to_owned());
    let key = Key::from_build(std::env::var("FREALLY_REPORT_KEY").ok().as_deref())
        .expect("FREALLY_REPORT_KEY must be k1:<64 hex>");
    let here = std::panic::Location::caller();
    let facts = Facts::new(&product, "0.0.0-check", "end-to-end", "check").failure(
        Kind::Error,
        "EndToEndCheck",
        "a test report from freally-report's url example; deleted straight away",
        &clean_location(here.file(), here.line(), here.column()),
    );
    println!("{}", url(&facts, &key, &lang));
}
