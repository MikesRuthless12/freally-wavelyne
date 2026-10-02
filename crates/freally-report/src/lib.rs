//! A bug report from a Freally app (owner, 2026-10-01).
//!
//! ⛔ **Only from an error message box or a crash.** The app decides when; this
//! crate makes the report:
//!
//! 1. [`Facts`] — what the app knows: where the code failed (`file:line:col`),
//!    what kind of error, its message, the version, the build, the system and
//!    the host, a report id and the time.
//! 2. [`encode`] writes them as base64url JSON (`p`), and [`sign`] signs **those
//!    exact characters** with HMAC-SHA-256 under the product's key (`s`). The
//!    backend checks all 64 characters: change one character of a line number
//!    and the report is refused. ⚠ Signing the encoded string — not a
//!    re-serialised object — means no JSON canonicalisation has to agree
//!    between Rust, the page and the backend.
//! 3. [`url`] is the product's report page on the docs site with `p`, `s` and
//!    the app's language in the fragment (never sent to the web server); [`open`]
//!    asks the operating system to open it. The page shows the facts read-only,
//!    the person adds what happened, and only they press Send.
//!
//! [`crash`] keeps a panic for the next launch: a crashing plugin is no place to
//! open a browser.
//!
//! ⚠ **The key ships inside the app**, so someone who takes the app apart can
//! sign a report. The signature stops scripts and hand-made reports; the
//! backend's rate limit and crash-id dedupe, and the owner's spam button, are
//! the rest. A build without a key ([`Key::from_build`] → `None`) offers no
//! report at all.

pub mod crash;

use std::io;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The docs sites. A report page is `SITE/freally-<product>/report/`.
pub const SITE: &str = "https://freallyproducts.com";

/// The payload's format; the backend refuses any other.
pub const VERSION: u8 = 1;

/// What kind of failure a report is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The app stopped (a crash outside Rust's unwinding).
    Crash,
    /// A Rust panic.
    Panic,
    /// An error the app showed in a message box.
    Error,
}

/// What the app knows about a failure — every field is signed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Facts {
    /// Always [`VERSION`].
    pub v: u8,
    /// The key's id ([`Key::id`]), so a key can be replaced without breaking old reports.
    pub kid: String,
    /// The product's slug: `flipcopy`, `midi-master`, `wavelyne`, `unloop`, …
    pub product: String,
    pub version: String,
    /// A build id (a git commit, or `release`/`debug`).
    pub build: String,
    pub os: String,
    /// What the app was running in: a DAW's name, `plugin` or `standalone`.
    pub host: String,
    pub kind: Kind,
    /// The error's type or key, e.g. `copier.writeFailed` or `index out of bounds`.
    #[serde(rename = "type")]
    pub error_type: String,
    pub message: String,
    /// Where the code failed, `file:line:col`, with no local path in it ([`clean_location`]).
    pub location: String,
    /// Stack frames as `module+0xoffset`, newest first (may be empty).
    pub frames: Vec<String>,
    /// A random id: the backend stores one report per id.
    pub crash_id: String,
    /// Unix seconds when it happened.
    pub time: u64,
}

impl Facts {
    /// The fields every report from one app shares; the rest are filled per failure.
    pub fn new(product: &str, version: &str, build: &str, host: &str) -> Self {
        Self {
            v: VERSION,
            kid: String::new(),
            product: product.to_owned(),
            version: version.to_owned(),
            build: build.to_owned(),
            os: os(),
            host: host.to_owned(),
            kind: Kind::Error,
            error_type: String::new(),
            message: String::new(),
            location: String::new(),
            frames: Vec::new(),
            crash_id: crash_id(),
            time: now(),
        }
    }

    /// These facts as a failure of `kind`, at `location` (already cleaned).
    pub fn failure(mut self, kind: Kind, error_type: &str, message: &str, location: &str) -> Self {
        self.kind = kind;
        self.error_type = error_type.to_owned();
        self.message = message.to_owned();
        self.location = location.to_owned();
        self.crash_id = crash_id();
        self.time = now();
        self
    }
}

/// A product's signing key: its id and its secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub id: String,
    secret: Vec<u8>,
}

impl Key {
    /// A key from 64 hex characters; `None` if they are not.
    pub fn from_hex(id: &str, hex: &str) -> Option<Self> {
        let hex = hex.trim();
        if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let secret = (0..32)
            .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok())
            .collect::<Option<Vec<u8>>>()?;
        Some(Self {
            id: id.to_owned(),
            secret,
        })
    }

    /// The key a release build was made with: `option_env!("FREALLY_REPORT_KEY")`
    /// in the app, as `k1:<64 hex>` or bare hex (id `k1`). `None` — no key, no
    /// report button — in a build made without one (development, CI).
    pub fn from_build(value: Option<&str>) -> Option<Self> {
        let value = value?.trim();
        match value.split_once(':') {
            Some((id, hex)) => Self::from_hex(id, hex),
            None => Self::from_hex("k1", value),
        }
    }
}

/// HMAC-SHA-256 (RFC 2104) over `sha2`.
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut block = [0u8; BLOCK];
    if key.len() > BLOCK {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner = Sha256::new();
    inner.update(block.map(|b| b ^ 0x36));
    inner.update(message);
    let inner = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(block.map(|b| b ^ 0x5c));
    outer.update(inner);
    outer.finalize().into()
}

/// base64url without padding (RFC 4648 § 5).
pub fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        let take = chunk.len() + 1;
        for i in 0..take {
            out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

/// The facts as the payload `p`: base64url of their JSON.
pub fn encode(facts: &Facts) -> String {
    let json = serde_json::to_vec(facts).expect("facts are plain data and always serialise");
    base64url(&json)
}

/// The signature `s` of payload `p`: lowercase hex HMAC-SHA-256.
pub fn sign(key: &Key, p: &str) -> String {
    hmac_sha256(&key.secret, p.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The product's report page with these facts, signed, in language `lang`.
pub fn url(facts: &Facts, key: &Key, lang: &str) -> String {
    let mut facts = facts.clone();
    facts.kid = key.id.clone();
    let p = encode(&facts);
    let s = sign(key, &p);
    let lang: String = lang
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(16)
        .collect();
    format!(
        "{SITE}/freally-{}/report/#p={p}&s={s}&l={lang}",
        facts.product
    )
}

/// Asks the operating system to open `url` in the person's browser.
///
/// ⛔ Only a report page on [`SITE`]: anything else is refused, so this can
/// never be turned into a general "open any address" door.
pub fn open(url: &str) -> io::Result<()> {
    if !url.starts_with(&format!("{SITE}/")) || url.chars().any(|c| c.is_whitespace() || c == '"') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a Freally report page",
        ));
    }
    let mut command = if cfg!(target_os = "windows") {
        // ⚠ Not `cmd /c start`: the `&` in the fragment would split the line.
        let mut c = Command::new("rundll32.exe");
        c.arg("url.dll,FileProtocolHandler").arg(url);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg(url);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };
    command.spawn().map(drop)
}

/// `file:line:col` with no local path in it: a crate from the registry or a git
/// checkout keeps only `crate/…`, and the home folder becomes `~`.
pub fn clean_location(file: &str, line: u32, column: u32) -> String {
    let path = file.replace('\\', "/");
    let path = strip_cargo(&path).unwrap_or_else(|| strip_home(&path));
    format!("{path}:{line}:{column}")
}

fn strip_cargo(path: &str) -> Option<String> {
    // …/.cargo/registry/src/<index>/<crate-version>/src/x.rs → <crate-version>/src/x.rs
    if let Some(at) = path.find("/.cargo/registry/src/") {
        let rest = &path[at + "/.cargo/registry/src/".len()..];
        return rest.split_once('/').map(|(_, tail)| tail.to_owned());
    }
    // …/.cargo/git/checkouts/<repo-hash>/<rev>/<crate>/src/x.rs → <repo>/<crate>/src/x.rs
    if let Some(at) = path.find("/.cargo/git/checkouts/") {
        let rest = &path[at + "/.cargo/git/checkouts/".len()..];
        let mut parts = rest.splitn(3, '/');
        let repo = parts.next()?;
        let _rev = parts.next()?;
        let tail = parts.next()?;
        let repo = repo.rsplit_once('-').map_or(repo, |(name, _hash)| name);
        return Some(format!("{repo}/{tail}"));
    }
    None
}

fn strip_home(path: &str) -> String {
    for var in ["USERPROFILE", "HOME"] {
        if let Ok(home) = std::env::var(var) {
            let home = home.replace('\\', "/");
            if !home.is_empty() && path.to_lowercase().starts_with(&home.to_lowercase()) {
                return format!("~{}", &path[home.len()..]);
            }
        }
    }
    path.to_owned()
}

/// The operating system and architecture, e.g. `windows x86_64`.
pub fn os() -> String {
    format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Unix seconds now.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// A fresh 32-hex-character id: the time, the process, the thread and a counter, hashed.
pub fn crash_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut hash = Sha256::new();
    hash.update(nanos.to_le_bytes());
    hash.update(std::process::id().to_le_bytes());
    hash.update(format!("{:?}", std::thread::current().id()).as_bytes());
    hash.update(COUNTER.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    hash.finalize()[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Whether `dir` exists and is writable enough to keep a crash in (used by apps
/// that want to say so in their settings).
pub fn can_keep_crashes(dir: &Path) -> bool {
    std::fs::create_dir_all(dir).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn hmac_matches_rfc_4231() {
        // Test case 1
        assert_eq!(
            hex(&hmac_sha256(&[0x0b; 20], b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        // Test case 2
        assert_eq!(
            hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        // Test case 6: a key longer than the block is hashed first.
        assert_eq!(
            hex(&hmac_sha256(
                &[0xaa; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First"
            )),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn signs_exactly_as_the_backend_does() {
        // ⛔ The value Python's `hmac.new(key, p, sha256)` gives — the backend's check.
        let key = Key::from_hex("k1", &"11".repeat(32)).unwrap();
        assert_eq!(
            sign(&key, "eyJ2IjoxfQ"),
            "2670a9609e3ef9fe021aff261697fe1e827eeb3f9374f69f00357d4114fc4335"
        );
    }

    #[test]
    fn base64url_has_no_padding_and_the_url_alphabet() {
        assert_eq!(base64url(b""), "");
        assert_eq!(base64url(b"f"), "Zg");
        assert_eq!(base64url(b"fo"), "Zm8");
        assert_eq!(base64url(b"foo"), "Zm9v");
        assert_eq!(base64url(b"foob"), "Zm9vYg");
        assert_eq!(base64url(&[0xfb, 0xff]), "-_8");
    }

    #[test]
    fn the_payload_is_the_facts_json() {
        let facts = Facts::new("flipcopy", "0.3.0", "6d52773", "standalone").failure(
            Kind::Panic,
            "index out of bounds",
            "the len is 3 but the index is 7",
            "convert/src/collate.rs:212:17",
        );
        let p = encode(&facts);
        let json = decode_for_test(&p);
        assert_eq!(json["v"], 1);
        assert_eq!(json["kind"], "panic");
        assert_eq!(json["type"], "index out of bounds");
        assert_eq!(json["location"], "convert/src/collate.rs:212:17");
        assert_eq!(json["frames"], serde_json::json!([]));
    }

    #[test]
    fn the_url_is_the_products_report_page_signed() {
        let key = Key::from_hex("k1", &"22".repeat(32)).unwrap();
        let facts = Facts::new("midi-master", "1.0.0", "abc", "Ableton Live").failure(
            Kind::Error,
            "copier.writeFailed",
            "x",
            "a.rs:1:1",
        );
        let url = url(&facts, &key, "pt-BR\"><");
        assert!(url.starts_with("https://freallyproducts.com/freally-midi-master/report/#p="));
        let (rest, lang) = url.split_once("&l=").unwrap();
        assert_eq!(lang, "pt-BR");
        let (p, s) = rest.split_once("#p=").unwrap().1.split_once("&s=").unwrap();
        assert_eq!(s, sign(&key, p));
        assert_eq!(decode_for_test(p)["kid"], "k1");
    }

    #[test]
    fn a_build_without_a_key_offers_no_report() {
        assert_eq!(Key::from_build(None), None);
        assert_eq!(Key::from_build(Some("not hex")), None);
        assert_eq!(Key::from_build(Some(&"ab".repeat(31))), None);
        assert_eq!(Key::from_build(Some(&"ab".repeat(32))).unwrap().id, "k1");
        assert_eq!(
            Key::from_build(Some(&format!("k2:{}", "ab".repeat(32))))
                .unwrap()
                .id,
            "k2"
        );
    }

    #[test]
    fn open_refuses_anything_but_a_report_page() {
        for url in [
            "https://example.com/",
            "https://freallyproducts.com.evil.example/x",
            "file:///C:/Windows/System32/calc.exe",
            "https://freallyproducts.com/x y",
            "https://freallyproducts.com/x\"",
        ] {
            assert!(open(url).is_err(), "{url}");
        }
    }

    #[test]
    fn locations_carry_no_local_path() {
        assert_eq!(
            clean_location("convert/src/lib.rs", 3, 9),
            "convert/src/lib.rs:3:9"
        );
        assert_eq!(
            clean_location(
                r"C:\Users\someone\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\serde_json-1.0.140\src\de.rs",
                10,
                2
            ),
            "serde_json-1.0.140/src/de.rs:10:2"
        );
        assert_eq!(
            clean_location(
                "/home/someone/.cargo/git/checkouts/nih-plug-1f1c3074561be4b2/df47239/src/wrapper/util.rs",
                120,
                5
            ),
            "nih-plug/src/wrapper/util.rs:120:5"
        );
        assert_eq!(
            clean_location("/rustc/abc/library/core/src/panicking.rs", 1, 1),
            "/rustc/abc/library/core/src/panicking.rs:1:1"
        );
    }

    #[test]
    fn ids_are_unique() {
        let a = crash_id();
        let b = crash_id();
        assert_ne!(a, b);
        assert_eq!(a.len(), 32);
    }

    pub(crate) fn decode_for_test(p: &str) -> serde_json::Value {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut bits = 0u32;
        let mut count = 0;
        let mut out = Vec::new();
        for c in p.bytes() {
            let v = ALPHABET.iter().position(|&a| a == c).unwrap() as u32;
            bits = (bits << 6) | v;
            count += 6;
            if count >= 8 {
                count -= 8;
                out.push((bits >> count & 0xff) as u8);
            }
        }
        serde_json::from_slice(&out).unwrap()
    }
}
