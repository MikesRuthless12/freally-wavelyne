//! ⛔⛔ **A TAKE, AS TEXT, SO IT CAN CROSS A ROOM.**
//!
//! ▶ **Owner, 2026-09-07:** recordings travel; bought samples do not. A room's
//! transport is text — an envelope is `OSCILLATER1\n<from>\n<to>\n<kind>\n<body>` and
//! everything through the page is a `String` — so a take's bytes need an
//! encoding that survives it.
//!
//! ## ⚠ Why this is written here rather than taken from a crate
//!
//! `base64` is not a dependency of this workspace, and adding one is not free:
//! the supply-chain gates walk the whole dependency graph, and
//! `THIRD-PARTY-NOTICES.md` and the credits file are generated from it. ▶ The
//! same reasoning already produced `pack::hex` rather than a `hex` crate. This
//! is thirty lines with a round-trip gate over it, including every padding case.
//!
//! ⚠ **Standard alphabet with padding** (RFC 4648 §4), because that is what the
//! far side's own decoder here expects and nothing else ever reads it.

/// ⛔ **The largest take that may cross a room.**
///
/// ⚠ **A bound against a hostile peer and against a bad idea, not a product
/// limit.** Thirty-two mebibytes is about three minutes of stereo 16-bit at
/// 44.1 kHz — far longer than the take somebody records during a jam, and short
/// enough that it is minutes rather than an evening on a domestic upload. ▶ A
/// take larger than this is refused **and named**, so the producer can send it
/// another way rather than watch a room stall.
pub const MAX_TAKE_BYTES: usize = 32 * 1024 * 1024;

/// ⛔⛔ **THE LONGEST TEXT THAT COULD BE A TAKE**, derived from
/// [`MAX_TAKE_BYTES`] and the encoding rather than chosen beside it.
///
/// ⚠ **It exists so the bound is reached before an allocator is.** ▶ The
/// project's own rule for untrusted input: *length-prefix and bounds-check
/// before the length reaches an allocator*. [`decode`] sizes a `Vec` from the
/// text's length, and that length is a number a peer chose.
///
/// ⛔ `src/lib/room/relay.ts` mirrors this — see `MAX_TAKE_CHARS` there, and
/// `bounds a take at exactly what the crate bounds it at`, which reads this file.
pub const MAX_TAKE_CHARS: usize = MAX_TAKE_BYTES.div_ceil(3) * 4;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encodes bytes for the wire.
#[must_use]
pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let a = u32::from(group[0]);
        let b = group.get(1).copied().map_or(0, u32::from);
        let c = group.get(2).copied().map_or(0, u32::from);
        let triple = (a << 16) | (b << 8) | c;
        out.push(ALPHABET[((triple >> 18) & 63) as usize] as char);
        out.push(ALPHABET[((triple >> 12) & 63) as usize] as char);
        // ⚠ Padding rather than truncation: a decoder that has to guess the
        // length from the text is a decoder that gets it wrong on one byte in
        // three.
        out.push(if group.len() > 1 {
            ALPHABET[((triple >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if group.len() > 2 {
            ALPHABET[(triple & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// ⛔ **Decodes what a peer sent.** `None` when it is not this encoding.
///
/// ⚠ **These bytes are a stranger's**, so every shape that is not valid is a
/// refusal rather than a best effort: a wrong length, a character outside the
/// alphabet, padding in the middle. ▶ A decoder that salvages what it can turns
/// a corrupt transfer into a file that plays noise.
#[must_use]
pub fn decode(text: &str) -> Option<Vec<u8>> {
    let raw = text.as_bytes();
    // ⛔⛔ **BEFORE THE `with_capacity` BELOW, NOT AFTER IT.** ⚠ The length is a
    // number a peer chose, and an untrusted length reaching an allocator is an
    // *abort* no handler can catch — the rule this project keeps for every
    // stranger's bytes. ▶ `Session::take_in` bounds the decoded size as well;
    // this one is here so no caller can be the one that forgot.
    if raw.len() > MAX_TAKE_CHARS {
        return None;
    }
    if !raw.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(raw.len() / 4 * 3);
    for (at, group) in raw.chunks(4).enumerate() {
        let last = at == raw.len() / 4 - 1;
        let mut bits = 0_u32;
        let mut taken = 0_usize;
        let mut padded = false;
        for (which, byte) in group.iter().enumerate() {
            if *byte == b'=' {
                // ⛔ Padding is only ever the last one or two characters of the
                // last group.
                if !last || which < 2 {
                    return None;
                }
                padded = true;
                bits <<= 6;
                continue;
            }
            // ⛔⛔ **AND NOTHING MAY FOLLOW A PAD.** ▶ Found by the gate on its
            // first run: `Zg=x` counted three characters and decoded to two
            // bytes, so a corrupt transfer produced a shorter file rather than a
            // refusal — and a `.wav` whose data no longer matches its header.
            if padded {
                return None;
            }
            let value = ALPHABET.iter().position(|entry| entry == byte)?;
            bits = (bits << 6) | value as u32;
            taken += 1;
        }
        let bytes = match taken {
            4 => 3,
            3 => 2,
            2 => 1,
            _ => return None,
        };
        let triple = bits.to_be_bytes();
        out.extend_from_slice(&triple[1..=bytes]);
    }
    Some(out)
}

/// ⛔ **How much of a peer's name for a take may reach a filename.**
///
/// ⚠ **Short on purpose.** The whole path has to stay inside the operating
/// system's limit once the takes folder, a hyphenated UUID and `.wav` are added,
/// and a name is a label for a producer scrolling their Takes folder rather than
/// a record of anything — the record is the project.
pub const MAX_TAKE_NAME_CHARS: usize = 48;

/// ⛔⛔ **WHAT A TAKE FROM A PEER IS CALLED ON THIS DISK.**
///
/// ⛔⛔ **THE PEER NAMES THE SOUND; THIS MACHINE NAMES THE FILE.** ▶ `name` is
/// `AudioSource::name` out of a snapshot a stranger sent, so it is attacker
/// text, and `id` is an [`AudioSourceId`] this machine already parsed — a
/// hyphenated UUID, which is hex and hyphens and nothing else. The id is what
/// makes the result unique and what makes it *land where it is meant to*; the
/// name is decoration, and it is decoration that gets scrubbed.
///
/// ⚠ **The obvious design writes `takes_dir.join(peer_supplied_name)` and is a
/// write-anywhere primitive.** Eight shapes have to be answered and every one of
/// them is a real Windows or POSIX behaviour rather than a hypothetical:
///
/// | shape | what it would do | what happens here |
/// |---|---|---|
/// | `../../.ssh/authorized_keys` | escapes the folder | `.` and both separators are not in the kept set |
/// | `C:\Windows\System32\x` | absolute, ignores the join | the drive letter's `:` is dropped, and the id is appended anyway |
/// | `\host\share\x` | a UNC path has **no colon**, which is how a previous check in this tree was fooled | separators are dropped, so there is no prefix left to be one |
/// | `CON`, `NUL`, `LPT1` | opens a *device*, not a file — even with an extension | refused as a stem, and the id follows it regardless |
/// | `take.` / `take ` | Windows silently strips trailing dots and spaces, so two names become one | trimmed before use |
/// | `` (empty), `...` | no stem at all | falls back to `take` |
/// | a 4 000-character name | blows the path limit | [`MAX_TAKE_NAME_CHARS`] |
/// | a name that is an existing take | overwrites somebody's recording | the id makes it unique, and the writer uses `create_new` as well |
///
/// ⛔ **Kept, rather than denied.** A denylist of separators is a list somebody
/// has to keep complete; this keeps letters, digits, space, hyphen and
/// underscore and drops everything else, so a shape nobody thought of is
/// dropped by default.
#[must_use]
pub fn file_name(name: &str, id: wavelyne_project::AudioSourceId) -> String {
    // ⛔⛔ **THROUGH `safe_stem`, WHICH IS FIFTY LINES BELOW THIS ONE.**
    //
    // ▶ This used to open-code the whole map/cap/trim/device-name pipeline,
    // and `safe_stem`'s own doc names it as one of the three copies it was
    // written to replace. `main.rs` was converted; this one was not.
    //
    // ⛔ **And it carried the bug `safe_stem` exists to have fixed.** The test
    // here was `is_ascii_alphanumeric`, so every character of a Japanese,
    // Cyrillic or Greek take name was replaced with a space and the whole stem
    // came out empty -- landing the file as `take-<uuid>.wav`. In a product that
    // ships eighteen locales. `safe_stem` uses `is_alphanumeric`, which is the
    // same rule for every script.
    format!("{}-{id}.wav", safe_stem(name, MAX_TAKE_NAME_CHARS, "take"))
}

/// ⛔⛔ **THE FILENAME SCRUB — ONE FUNCTION, NOT THREE.**
///
/// ▶ The identical map/cap/trim/device-name pipeline was written out in
/// `companion::safe`, [`file_name`] and `main.rs`'s `session_card_save`.
/// ⚠ **They had already drifted**: two capped at [`MAX_TAKE_NAME_CHARS`] and the
/// third hard-coded sixty. The next rule change would have landed in one or two
/// of the three, which is precisely the shape this project keeps finding.
///
/// ▶ The rules:
/// - **Alphanumeric in ANY script**, plus space, hyphen and underscore — kept;
///   everything else **replaced**, never removed, so `a/b` cannot become `ab`
///   and read as a name the producer never gave anything.
/// - ⛔ **`char::is_alphanumeric`, not `is_ascii_alphanumeric`.** The ASCII rule
///   erased every non-Latin name: a Japanese producer exporting a twelve-track
///   song got `01-part.wav` … `12-part.wav`, in a product that ships eighteen
///   locales. ⚠ It is still safe — `.`, `/`, `\`, `:` and NUL are not
///   alphanumeric in any script, so traversal, drive-relative, UNC and
///   alternate-data-stream shapes remain impossible.
/// - Trailing dots and spaces come off *after* the scrub, because the scrub
///   produces them.
/// - Capped, so a long name cannot blow the path limit once it is joined to a
///   folder somebody else chose.
/// - ⛔ [`is_device_name`] — `CON`, `NUL`, `COM1` and the rest are names Windows
///   will not create.
#[must_use]
pub fn safe_stem(name: &str, max: usize, fallback: &str) -> String {
    let kept: String = name
        .chars()
        .map(|character| {
            if character.is_alphanumeric() || matches!(character, ' ' | '-' | '_') {
                character
            } else {
                ' '
            }
        })
        .take(max)
        .collect();
    let stem = kept.trim().trim_end_matches(['.', ' ']).trim();
    if stem.is_empty() || is_device_name(stem) {
        fallback.to_owned()
    } else {
        stem.to_owned()
    }
}

/// ⛔ **Windows opens these as devices, not as files, with or without an
/// extension.**
///
/// ⚠ **`pub` because it is not takewire's rule, it is the product's.** The
/// companion export and the session card write files a producer hands to
/// somebody else, and each had its own scrub that omitted this check until
/// `/simplify` found them. ⚠ Case-insensitive. ▶ It is checked on every
/// platform: a project written on Windows is opened on Linux and back again,
/// and a file called `AUX.wav` that only exists on one of them is a project
/// that stops opening when it moves.
///
/// ⛔⛔ **Every name `freally_drag::is_plain_name` refuses** — A1-7, review of
/// 2026-10-30. ▶ This knew `COM1`–`COM9`, `LPT1`–`LPT9` and the four bare
/// names; the drag's spool also refuses `COM0`, `LPT0`, `COM¹`–`COM³`,
/// `LPT¹`–`LPT³`, `CONIN$` and `CONOUT$`, so a project called `COM0` named
/// every multi-track drag's Ctrl file `COM0.mid` and the drag failed. ⚠ Its
/// rule as it reads one: the name before its first dot, trailing spaces off.
pub fn is_device_name(stem: &str) -> bool {
    let lower = stem
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
    ) {
        return true;
    }
    let numbered = |prefix: &str| {
        lower.strip_prefix(prefix).is_some_and(|rest| {
            let mut digits = rest.chars();
            matches!(
                (digits.next(), digits.next()),
                (Some('0'..='9' | '¹' | '²' | '³'), None)
            )
        })
    };
    numbered("com") || numbered("lpt")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔⛔ **EVERY LENGTH ROUND-TRIPS, INCLUDING THE PADDING CASES.**
    ///
    /// ⚠ One byte in three is the whole risk here: a take whose length is not a
    /// multiple of three is the common case, and an encoder that drops or adds a
    /// byte at the end produces a `.wav` whose data chunk no longer matches its
    /// header.
    #[test]
    fn every_length_survives_the_round_trip() {
        for length in 0..=64_usize {
            // ⚠ Not all one value — a repeated byte hides a transposition.
            let bytes: Vec<u8> = (0..length).map(|at| (at * 7 + 13) as u8).collect();
            let text = encode(&bytes);
            assert_eq!(
                text.len() % 4,
                0,
                "length {length} is not padded to a group"
            );
            assert_eq!(
                decode(&text).as_deref(),
                Some(bytes.as_slice()),
                "⛔ a take of {length} bytes did not survive the wire"
            );
        }
    }

    /// ⚠ Known vectors, so the encoding is the standard one and not merely
    /// self-consistent — the far side is another copy of this code today, and
    /// might not always be.
    #[test]
    fn it_is_the_standard_alphabet() {
        assert_eq!(encode(b"f"), "Zg==");
        assert_eq!(encode(b"fo"), "Zm8=");
        assert_eq!(encode(b"foo"), "Zm9v");
        assert_eq!(encode(b"foob"), "Zm9vYg==");
        assert_eq!(encode(&[0xff, 0xef, 0xfe]), "/+/+");
    }

    /// ⛔ **A stranger's text is refused rather than salvaged.**
    #[test]
    fn nothing_that_is_not_this_encoding_decodes() {
        for bad in [
            "Zg=",      // not a whole group
            "Zg=x",     // padding followed by data
            "Z===",     // one character and three pads
            "Zm9v!!==", // outside the alphabet
            "Zg==Zg==x",
        ] {
            assert_eq!(decode(bad), None, "⛔ `{bad}` was accepted");
        }
    }

    /// ⛔⛔ **NOTHING A PEER CALLS A TAKE CAN NAME A FILE OUTSIDE THE FOLDER.**
    ///
    /// ⚠ **The assertion is on the JOINED PATH, not on the string.** A test that
    /// checked the name for a `..` would be a test of the denylist somebody
    /// wrote; this asks the operating system's own path type where the file
    /// would actually land, which is the question that matters.
    ///
    /// ▶ **Watch it go red**: return `format!("{name}.wav")` from
    /// [`file_name`] — every row below escapes, and the parent assertion fails
    /// on the first one.
    #[test]
    fn nothing_a_peer_calls_a_take_escapes_the_takes_folder() {
        let id = wavelyne_project::AudioSourceId::new();
        let dir = std::path::Path::new("/takes");
        for hostile in [
            "../../.ssh/authorized_keys",
            r"..\..\Startup\evil",
            "/etc/passwd",
            r"C:\Windows\System32\drivers\etc\hosts",
            // ⛔⛔ A UNC prefix has NO COLON, which is how a check in this tree
            // was fooled once already — see `Need::of`.
            r"\attacker\share\payload",
            "//attacker/share/payload",
            "take\u{0}.wav",
            "take\nsecond line",
            "",
            "...",
            "   ",
            &"n".repeat(4_000),
        ] {
            let made = file_name(hostile, id);
            let landed = dir.join(&made);
            assert_eq!(
                landed.parent(),
                Some(dir),
                "⛔⛔ `{hostile}` named a file outside the takes folder: {made}"
            );
            assert!(
                made.ends_with(&format!("-{id}.wav")),
                "⛔ `{hostile}` produced `{made}`, which does not carry the id \
                 that makes it unique"
            );
            assert!(
                made.len() < 160,
                "⛔ `{hostile}` produced a {} character name",
                made.len()
            );
        }
    }

    /// ⛔ **A Windows device name is not a file, and `CON.wav` opens the
    /// console.** ⚠ Checked on every platform: the project moves between them.
    #[test]
    fn a_reserved_device_name_is_not_used_as_a_stem() {
        let id = wavelyne_project::AudioSourceId::new();
        // ⛔ A1-7, review of 2026-10-30: `COM0`, `LPT0` and the superscript
        // ports are reserved too — `freally_drag::is_plain_name` refuses them,
        // and this listed `com0` as a near miss, so a project called `COM0`
        // named a drag's file one the spool would not write.
        for reserved in [
            "CON", "con", "PRN", "aux", "NUL", "com1", "LPT9", "com0", "LPT0", "COM¹", "lpt³",
        ] {
            let made = file_name(reserved, id);
            assert_eq!(
                made,
                format!("take-{id}.wav"),
                "⛔ `{reserved}` was kept as a filename stem"
            );
        }
        // ⚠ And the near misses are NOT reserved — a gate that refused these too
        // would be renaming ordinary takes for no reason.
        for fine in ["console", "com10", "com¹²", "lpt", "nula"] {
            assert!(
                file_name(fine, id).starts_with(fine),
                "⛔ `{fine}` is not a device name and was renamed anyway"
            );
        }
    }

    /// ⛔ **Windows silently strips a trailing dot or space**, so `take.` and
    /// `take` are one file — and two different takes would fight over it.
    #[test]
    fn a_trailing_dot_or_space_comes_off_here_rather_than_in_the_filesystem() {
        let id = wavelyne_project::AudioSourceId::new();
        for awkward in ["Vocal take 3.", "Vocal take 3 ", "Vocal take 3. . ."] {
            assert_eq!(
                file_name(awkward, id),
                format!("Vocal take 3-{id}.wav"),
                "⛔ `{awkward}` kept a trailing dot or space"
            );
        }
    }

    /// ⛔⛔ **A TEXT LONGER THAN ANY TAKE IS REFUSED BEFORE IT IS SIZED.**
    ///
    /// ⚠ **The length is the attack, not the content.** `decode` sizes a `Vec`
    /// from it, and every character of the input below is a perfectly valid one
    /// — there is nothing else about it to refuse. ▶ Watch it go red: delete the
    /// `raw.len() > MAX_TAKE_CHARS` check and this decodes 24 MiB of zeroes.
    #[test]
    fn a_text_longer_than_any_take_is_refused_before_it_is_sized() {
        let past = "A".repeat(MAX_TAKE_CHARS + 4);
        assert_eq!(
            decode(&past),
            None,
            "⛔⛔ a peer's length reached an allocator"
        );
        // ⚠ **And the bound is reachable rather than theoretical.** A text of
        // exactly [`MAX_TAKE_CHARS`] still decodes, so this is not a check that
        // refuses everything. ▶ It comes back one byte over [`MAX_TAKE_BYTES`]
        // because the ceiling is a whole number of four-character groups and an
        // unpadded one carries three bytes; that last byte is refused by
        // `Session::take_in`, which is where the *decoded* size is bounded.
        let inside = "A".repeat(MAX_TAKE_CHARS);
        let decoded = decode(&inside).map(|bytes| bytes.len());
        assert!(
            decoded.is_some_and(|len| len >= MAX_TAKE_BYTES),
            "⛔ a take at exactly the bound was refused: {decoded:?}"
        );
    }

    /// ⚠ Padding in the middle of a transfer is refused too.
    #[test]
    fn padding_only_ever_ends_the_last_group() {
        let text = format!("{}{}", encode(b"fo"), encode(b"foo"));
        assert_eq!(
            decode(&text),
            None,
            "⛔ a padded group in the middle was accepted, so two takes spliced \
             together would decode as one"
        );
    }
    /// ⛔⛔ **A TAKE NAMED IN ANY SCRIPT KEEPS ITS NAME.**
    ///
    /// ▶ `file_name` tested `is_ascii_alphanumeric`, so every character of a
    /// Japanese, Cyrillic or Greek name was replaced with a space, the stem came
    /// out empty, and the file landed as `take-<uuid>.wav`. Shipped, in a product
    /// with eighteen locales, while `safe_stem` fifty lines away had the right
    /// rule and its own doc listed `file_name` as one of the copies it replaced.
    #[test]
    fn a_take_named_in_another_script_is_not_erased() {
        let id = wavelyne_project::AudioSourceId::new();
        for name in ["テイク", "Дубль", "Λήψη"] {
            let landed = file_name(name, id);
            assert!(
                landed.starts_with(name),
                "a take called {name} landed as {landed} -- its name was scrubbed away"
            );
        }
    }

    /// ⚠ And the ASCII path is unchanged, which is the other half of the claim.
    #[test]
    fn an_ordinary_name_is_untouched() {
        let id = wavelyne_project::AudioSourceId::new();
        assert!(file_name("Vocal 3", id).starts_with("Vocal 3-"));
    }
}
