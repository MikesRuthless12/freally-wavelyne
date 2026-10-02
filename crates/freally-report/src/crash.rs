//! A crash kept for the next launch.
//!
//! ⛔ **A crashing plugin is no place to open a browser** — the host may be
//! going down with it. So the panic hook only writes the facts (where it
//! failed, the message) to `<dir>/crash-pending.json`; the next time the app
//! starts it reads [`pending`], says what happened, and offers to report it.
//! Nothing is ever sent: reporting opens the report page, where the person
//! decides.
//!
//! ⚠ **Install after the plugin framework's own hook.** nih-plug installs a
//! logging hook without chaining at CLAP init and at the start of the
//! standalone; [`install`] chains whatever hook is already set, so call it from
//! the plugin's `Default` (after the framework's) and both run.

use std::fs;
use std::io;
use std::panic::{self, PanicHookInfo};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::{clean_location, Facts, Kind};

const FILE: &str = "crash-pending.json";

struct Context {
    dir: PathBuf,
    facts: Facts,
}

static CONTEXT: OnceLock<Mutex<Context>> = OnceLock::new();

/// Keeps every panic in `dir` for the next launch, as `facts` (the app's
/// product, version, build and host) plus where it failed and its message.
///
/// Safe to call more than once: the first call installs the hook, later calls
/// only update the context (a plugin instance can be created many times).
pub fn install(dir: &Path, facts: Facts) {
    let context = Context {
        dir: dir.to_path_buf(),
        facts,
    };
    if let Some(slot) = CONTEXT.get() {
        if let Ok(mut current) = slot.lock() {
            *current = context;
        }
        return;
    }
    if CONTEXT.set(Mutex::new(context)).is_err() {
        return;
    }
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        keep(info);
        previous(info);
    }));
}

/// Writes the pending crash. Never panics: a panic inside a panic hook aborts.
fn keep(info: &PanicHookInfo<'_>) {
    let Some(slot) = CONTEXT.get() else { return };
    let Ok(context) = slot.try_lock() else { return };
    let location = info
        .location()
        .map(|l| clean_location(l.file(), l.line(), l.column()))
        .unwrap_or_default();
    let message = info
        .payload()
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| info.payload().downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panic".to_owned());
    let thread = std::thread::current()
        .name()
        .unwrap_or("unnamed")
        .to_owned();
    let facts = context.facts.clone().failure(
        Kind::Panic,
        &format!("panic in thread '{thread}'"),
        &message,
        &location,
    );
    let _ = write(&context.dir, &facts);
}

/// Writes `facts` as the pending crash in `dir`, whole or not at all.
pub fn write(dir: &Path, facts: &Facts) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let json = serde_json::to_vec_pretty(facts).map_err(io::Error::other)?;
    let staged = dir.join(format!("{FILE}.tmp"));
    fs::write(&staged, json)?;
    fs::rename(&staged, dir.join(FILE))
}

/// The crash kept from an earlier run, if any.
pub fn pending(dir: &Path) -> Option<Facts> {
    let bytes = fs::read(dir.join(FILE)).ok()?;
    if bytes.len() > 64 * 1024 {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

/// Forgets the pending crash — after it was reported or dismissed.
pub fn clear(dir: &Path) {
    let _ = fs::remove_file(dir.join(FILE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_is_kept_with_where_it_happened_and_cleared_after() {
        let dir = std::env::temp_dir().join(format!("freally-report-{}", crate::crash_id()));
        install(&dir, Facts::new("flipcopy", "0.3.0", "test", "standalone"));
        let line = line!() + 2;
        let result = std::thread::spawn(|| {
            panic!("the len is 3 but the index is 7");
        })
        .join();
        assert!(result.is_err());

        let kept = pending(&dir).expect("the panic was kept");
        assert_eq!(kept.kind, Kind::Panic);
        assert_eq!(kept.message, "the len is 3 but the index is 7");
        assert!(
            kept.location.ends_with(&format!("crash.rs:{line}:13")),
            "{}",
            kept.location
        );
        assert!(
            !kept.location.contains(":/") && !kept.location.contains(":\\"),
            "{}",
            kept.location
        );
        assert_eq!(kept.product, "flipcopy");

        clear(&dir);
        assert!(pending(&dir).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_or_huge_file_is_ignored() {
        let dir = std::env::temp_dir().join(format!("freally-report-{}", crate::crash_id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FILE), b"not json").unwrap();
        assert!(pending(&dir).is_none());
        fs::write(dir.join(FILE), vec![b' '; 70 * 1024]).unwrap();
        assert!(pending(&dir).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
