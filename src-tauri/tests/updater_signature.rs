//! ⛔⛔ **A TAMPERED ARTIFACT MUST NOT INSTALL — TASK-128, § F-32.**
//!
//! ▶ The auto-updater is the one thing in this product that downloads an
//! executable and runs it. Everything else the charter promises — no telemetry,
//! no AI, no server — is a promise about what Wavelyne *does not* do; this is a
//! promise about what it *will* do with a file it was handed by a host neither
//! Wavelyne nor the producer controls. The MiniSign signature is the whole of
//! that promise.
//!
//! ## ⚠ What this drives, and why it is not a mock
//!
//! `minisign-verify` is **the verifier `tauri-plugin-updater` itself uses** — it
//! is already in the graph through the plugin, so naming it as a dev-dependency
//! adds nothing to `THIRD-PARTY-NOTICES.md`. So these assertions are made
//! against the real algorithm, and the fifth one is made against **the public
//! key that is actually shipped in `tauri.conf.json`**.
//!
//! ⛔ **Anti-vacuity, and it is the point of the first test.** A gate that only
//! proves a bad signature fails would pass with a verifier that refuses
//! everything — including every real release, which is the failure that looks
//! like "no update available" for ever. So the good signature is asserted to
//! *succeed* first, and every refusal below is a departure from a case that is
//! known to work.
//!
//! ## ⚠ Where the fixture came from, and what is deliberately NOT here
//!
//! `test-signing.pub`, `payload.bin` and `payload.bin.sig` were produced with
//! `tauri signer generate` and `tauri signer sign`. ⛔ **The private half was
//! never written into the repository and does not exist any more** — a signing
//! key in a tree is a signing key in the history, and this one would be
//! indistinguishable from the real one to anybody reading the directory.
//!
//! ⚠ **Made again on 2026-12-04, with a new key.** The product's rename
//! (2026-12-01) rewrote every blob of the history, `payload.bin`'s text with
//! them, so the 2026-09-12 signature no longer covered its bytes and
//! `an_untouched_artifact_verifies` went red. The new key pair lived only in a
//! shell variable for the one signing: no file ever held its private half.
//!
//! ⚠ That is also why there is no "sign something new" test: signing needs a
//! secret, and a test that needed one would either have to carry it or be
//! skipped, and a skipped signature test is worse than none.

// ⛔ `webkit2gtk` is a dependency of this crate on Linux only, and
// `unused_crate_dependencies` is `-D warnings` — so EVERY test binary must
// name it or the Linux build fails. ⚠ The cfg must match the one in
// `Cargo.toml`, or this line will not resolve on Windows or macOS.
#[cfg(all(unix, not(target_os = "macos")))]
use webkit2gtk as _;

// ⚠ Linked on every platform (TASK-367).
use freally_drag as _;
use freally_window_picture as _;

// ⛔ Every dependency this test crate links, acknowledged in one place — see
// `tests/common/mod.rs`. ⚠ `unused_crate_dependencies` is a per-crate lint, so a
// `use` inside this module satisfies it for the whole binary.
#[allow(unused_imports, dead_code)]
mod common;

use std::fs;
use std::path::{Path, PathBuf};

use minisign_verify::{PublicKey, Signature};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("updater")
        .join(name)
}

fn read(name: &str) -> Vec<u8> {
    match fs::read(fixture(name)) {
        Ok(bytes) => bytes,
        Err(error) => panic!("cannot read the fixture {name}: {error}"),
    }
}

/// ⛔ **The wire form Tauri uses for both a key and a signature: base64 of the
/// whole minisign text file.**
///
/// ⚠ That double encoding is exactly what `latest.json` carries and what
/// `tauri.conf.json`'s `pubkey` carries, so decoding it here is decoding the
/// thing the shipped product handles rather than a convenient alternative.
fn decode_tauri_base64(encoded: &str) -> String {
    // ⚠ A dependency-free decoder. `base64` is not in this crate's graph and
    // adding one to read 150 bytes in a test would put a crate in
    // `THIRD-PARTY-NOTICES.md` for the sake of a fixture.
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    // ⚠ `usize` throughout, so there is no conversion to get wrong: an index
    // from `position` is already one, and the workspace forbids `expect` on a
    // `Result` even in a test.
    let mut bits: usize = 0;
    let mut held: usize = 0;
    let mut out: Vec<u8> = Vec::new();
    for byte in encoded.bytes() {
        if byte == b'=' || byte.is_ascii_whitespace() {
            continue;
        }
        let Some(index) = ALPHABET.iter().position(|candidate| *candidate == byte) else {
            panic!("the value is not base64: it contains {:?}", byte as char);
        };
        bits = (bits << 6) | index;
        held += 6;
        if held >= 8 {
            held -= 8;
            // ⚠ Masked to a byte first, so the conversion cannot fail — and it
            // says so with `unwrap_or` rather than asserting it with a panic
            // that could never fire.
            out.push(u8::try_from((bits >> held) & 0xFF).unwrap_or(0));
        }
    }
    match String::from_utf8(out) {
        Ok(text) => text,
        Err(error) => panic!("the decoded value is not text: {error}"),
    }
}

/// The public key the fixture was signed with.
fn fixture_key() -> PublicKey {
    let Ok(encoded) = String::from_utf8(read("test-signing.pub")) else {
        panic!("the fixture public key is not text");
    };
    match PublicKey::decode(&decode_tauri_base64(encoded.trim())) {
        Ok(key) => key,
        Err(error) => panic!("the fixture public key does not parse: {error}"),
    }
}

/// The signature over the untouched fixture payload.
fn fixture_signature() -> Signature {
    let Ok(encoded) = String::from_utf8(read("payload.bin.sig")) else {
        panic!("the fixture signature is not text");
    };
    match Signature::decode(&decode_tauri_base64(encoded.trim())) {
        Ok(signature) => signature,
        Err(error) => panic!("the fixture signature does not parse: {error}"),
    }
}

/// `tauri.conf.json`, parsed.
///
/// ⚠ One reader for the three tests that want it, and no `expect` on a
/// `Result` — the workspace forbids that even here, and a `panic!` with the
/// reason in it is the same failure with a better message.
fn read_config(path: &Path) -> serde_json::Value {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => panic!("cannot read {}: {error}", path.display()),
    };
    match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(error) => panic!("{} is not valid JSON: {error}", path.display()),
    }
}

/// ⛔ **The public key this build actually ships**, straight out of the file the
/// updater reads.
fn shipped_key() -> PublicKey {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json");
    let config = read_config(&path);
    let Some(encoded) = config
        .get("plugins")
        .and_then(|plugins| plugins.get("updater"))
        .and_then(|updater| updater.get("pubkey"))
        .and_then(serde_json::Value::as_str)
    else {
        panic!("⛔ tauri.conf.json has no plugins.updater.pubkey — every update would be refused");
    };
    match PublicKey::decode(&decode_tauri_base64(encoded)) {
        Ok(key) => key,
        Err(error) => panic!(
            "⛔ the SHIPPED public key does not parse as a minisign key: {error}. \
             Every update this build is ever offered would be refused, and it would \
             look to a producer exactly like no update existing."
        ),
    }
}

#[test]
fn an_untouched_artifact_verifies() {
    // ⛔⛔ **THE ANTI-VACUITY CASE.** Without it every assertion below would
    // pass against a verifier that refuses everything — which is the failure
    // mode that silently means "this product can never be updated again".
    fixture_key()
        .verify(&read("payload.bin"), &fixture_signature(), false)
        .expect("⛔ the fixture does not verify, so nothing below proves anything");
}

#[test]
fn one_flipped_byte_is_refused() {
    let mut tampered = read("payload.bin");
    // ⚠ The middle, not the end: a length check or a truncation guard would
    // catch a shortened file without the signature being involved at all, and
    // this test is about the signature.
    let middle = tampered.len() / 2;
    tampered[middle] ^= 0x01;

    assert!(
        fixture_key()
            .verify(&tampered, &fixture_signature(), false)
            .is_err(),
        "⛔ AN ARTIFACT WITH ONE BIT CHANGED VERIFIED. An installer can be \
         rewritten in flight or on a mirror, and this is the only thing between \
         that and a producer's machine."
    );
}

#[test]
fn an_artifact_that_grew_is_refused() {
    // ⚠ Appending rather than flipping: a signature scheme that hashed only a
    // prefix would pass the test above and fail here, and "the installer plus
    // something extra on the end" is the realistic shape of the attack.
    let mut tampered = read("payload.bin");
    tampered.extend_from_slice(b"\x00and something else");

    assert!(
        fixture_key()
            .verify(&tampered, &fixture_signature(), false)
            .is_err(),
        "⛔ an artifact with extra bytes appended verified"
    );
}

#[test]
fn a_signature_from_another_key_is_refused() {
    // ⛔⛔ **THE ONE THAT USES THE REAL SHIPPED KEY.** The fixture's signature
    // is perfectly valid — it just was not made by Wavelyne's signing key — so
    // this is precisely "somebody else signed an installer and put it where
    // ours goes".
    assert!(
        shipped_key()
            .verify(&read("payload.bin"), &fixture_signature(), false)
            .is_err(),
        "⛔⛔ A SIGNATURE MADE BY A KEY THAT IS NOT WAVELYNE'S VERIFIED AGAINST \
         THE SHIPPED PUBLIC KEY. Anybody could hand this application an \
         executable and it would run it."
    );
}

#[test]
fn the_shipped_key_is_a_real_key_and_not_a_placeholder() {
    // ⛔ `shipped_key` panics with the reason if it is not. ⚠ The assertion
    // beyond that is that it is not the *fixture* key — which is the mistake a
    // hurried copy-and-paste makes, and it would put a key whose private half
    // was published in a test folder in front of every installation.
    let shipped = shipped_key();
    let fixture = fixture_key();
    assert!(
        shipped
            .verify(&read("payload.bin"), &fixture_signature(), false)
            .is_err()
            && fixture
                .verify(&read("payload.bin"), &fixture_signature(), false)
                .is_ok(),
        "⛔⛔ THE SHIPPED PUBLIC KEY IS THE TEST FIXTURE'S KEY."
    );
}

/// ⛔⛔ **THE TRANSPORT AND THE ENDPOINT, READ FROM THE FILE THE UPDATER READS.**
///
/// ⚠ `wavelyne_app::update` has its own test that the constant is HTTPS. That
/// one guards the string; this one guards the **configuration**, and they are
/// different failures: a constant nothing reads is worth nothing, and a config
/// nothing checks can name a second endpoint tomorrow.
#[test]
fn the_updater_config_is_https_only_and_names_one_endpoint() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json");
    let config = read_config(&path);
    let updater = config
        .get("plugins")
        .and_then(|plugins| plugins.get("updater"))
        .expect("⛔ tauri.conf.json has no updater block");

    let endpoints = updater
        .get("endpoints")
        .and_then(serde_json::Value::as_array)
        .expect("⛔ the updater block declares no endpoints");

    assert_eq!(
        endpoints.len(),
        1,
        "⛔⛔ THE CHARTER'S EXCEPTION IS ONE ENDPOINT. A second is a second thing \
         this application talks to, and `check-denylist.mjs`'s allowlist entry \
         says in writing that there is one. Found: {endpoints:?}"
    );

    let endpoint = endpoints[0].as_str().expect("the endpoint is a string");
    assert!(
        wavelyne_app::update::endpoint_is_safe(endpoint),
        "⛔ the updater endpoint is not HTTPS: {endpoint}"
    );
    assert_eq!(
        endpoint,
        wavelyne_app::update::MANIFEST_ENDPOINT,
        "⛔⛔ THE CONFIGURED ENDPOINT AND THE DISCLOSED ONE DISAGREE. Settings → \
         Updates draws `MANIFEST_ENDPOINT` and tells the producer that is what \
         would be contacted; the plugin contacts this. One of those two \
         sentences is a lie the moment they differ."
    );

    assert_eq!(
        updater.get("dangerousInsecureTransportProtocol"),
        Some(&serde_json::Value::Bool(false)),
        "⛔ plain HTTP is not explicitly refused — § F-32: never fall back to it"
    );

    // ⚠ Windows' installer mode is part of the promise too: `passive` shows a
    // progress window and needs no clicks, which is what "the producer chose
    // this, now get on with it" looks like. A silent mode would install with
    // nothing on screen at all.
    assert_eq!(
        updater
            .get("windows")
            .and_then(|windows| windows.get("installMode"))
            .and_then(serde_json::Value::as_str),
        Some("passive"),
        "⛔ the Windows install mode is not `passive`"
    );
}

/// ⛔ **A LOCAL BUILD MUST NOT NEED THE SIGNING KEY.**
///
/// ▶ `bundle.createUpdaterArtifacts` is `false` in the committed config on
/// purpose: with it `true`, `npm run tauri:build` fails on every machine that
/// does not hold `TAURI_SIGNING_PRIVATE_KEY` — which is every machine except
/// the release runner, including a contributor's following `README.md`'s
/// *Building from source*, the one path this product has instead of downloads.
///
/// ⚠ The release workflow turns it on through a config overlay. That is
/// `tauri.updater.conf.json`, and `scripts/build-updater-manifest.mjs` is what
/// reads what it produced.
#[test]
fn the_committed_config_does_not_demand_a_signing_key() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json");
    let config = read_config(&path);
    assert_eq!(
        config
            .get("bundle")
            .and_then(|bundle| bundle.get("createUpdaterArtifacts")),
        Some(&serde_json::Value::Bool(false)),
        "⛔ `bundle.createUpdaterArtifacts` is not `false` in the committed \
         config, so building from source now requires a private key nobody \
         outside the project has."
    );
}

#[test]
fn the_verifier_driven_here_is_the_one_the_updater_ships() {
    // ⛔ C12 (488.2): every test above drives `minisign-verify` as THE updater's verifier. That
    // holds only while the dev-dependency resolves to the very version `tauri-plugin-updater`
    // links: on 0.16.0's lock the plugin had moved to 0.3.0 while the pin here still said
    // "0.2", so these tests drove 0.2.5 and proved nothing about the shipped algorithm. One
    // version in the lock, or the pin has drifted.
    let lock = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("Cargo.lock"),
    )
    .expect("the workspace's Cargo.lock");
    let versions: Vec<&str> = lock
        .split("[[package]]")
        .filter(|entry| entry.contains("\nname = \"minisign-verify\"\n"))
        .filter_map(|entry| {
            entry
                .lines()
                .find_map(|line| line.strip_prefix("version = \""))
                .map(|rest| rest.trim_end_matches('"'))
        })
        .collect();
    assert_eq!(
        versions.len(),
        1,
        "⛔ Cargo.lock holds minisign-verify {versions:?}: the dev-dependency in \
         src-tauri/Cargo.toml no longer resolves to the version tauri-plugin-updater ships, \
         so these tests drive another verifier. Pin it to the updater's."
    );
}
