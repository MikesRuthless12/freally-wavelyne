//! ⛔⛔ **A TAKE, AS TEXT, SO IT CAN CROSS A ROOM.**
//!
//! ▶ **Owner, 2026-09-07:** recordings travel; bought samples do not. A room's
//! transport is text — an envelope is `RONINR1\n<from>\n<to>\n<kind>\n<body>` and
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
}
