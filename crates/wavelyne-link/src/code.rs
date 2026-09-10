//! ⛔⛔ **A ROOM CODE — THE WHOLE SIGNALLING SERVER, AS A STRING** — TASK-100.
//!
//! ▶ **`build-prompts-guide.md` § F-07:** *"One producer copies a room code into
//! Discord. Everyone else pastes it in. **No account, no login, no signalling
//! server that can go down, nothing to keep running and nothing anybody can
//! switch off.** This is what makes collaboration free forever."*
//!
//! ⚠ **The code IS the offer.** It is not a key that fetches one from somewhere;
//! there is nowhere to fetch it from. The SDP offer and every ICE candidate the
//! browser gathered are compressed and encoded into the string itself, which is
//! why there is no server in this feature and never will be.
//!
//! # ⛔ Gathering must FINISH before a code exists
//!
//! ⚠ **Trickle ICE does not survive copy-paste.** A candidate that arrives after
//! the producer pressed Copy is a candidate the joiner never sees, and the pair
//! that would have connected through it fails with no diagnosis. § F-07 is
//! explicit: gathering runs to completion — one to three seconds — and the UI
//! says *"preparing your code…"* and why. ▶ That waiting happens in the webview,
//! where `RTCPeerConnection` lives; this module never sees a half-gathered
//! offer because it is only ever handed a finished one.
//!
//! # ⛔⛔ WHY THIS IS IN THE SIDECAR AND NOT IN THE APPLICATION
//!
//! ⚠ **A pasted code is the most untrusted input in the product.** It arrives
//! from a stranger in a Discord server, it is *compressed*, and decompression is
//! where a few hundred bytes become a few gigabytes if nothing is looking. A
//! sidecar that dies of it is a reconnect; an application that dies of it is a
//! producer's unsaved session.
//!
//! ⛔ **And the bound is checked BEFORE the allocator sees it.** The plaintext
//! length is carried in the header in the clear, refused against
//! [`MAX_PLAIN_BYTES`] while the payload is still compressed, and the inflater is
//! *also* given the limit — two independent refusals, because the first one is a
//! number a hostile code chooses.
//!
//! # The shape of a code
//!
//! ```text
//!   WAVELYNE1 AbCd1234 EfGh5678 …
//!   ───┬── ────┬───
//!      │       └─ base64url, in groups of EIGHT so a person can read one out
//!      └───────── the format, so a future change is refused rather than misread
//! ```
//!
//! ⚠ **Groups are separated by a SPACE, not a dash.** base64url's own alphabet
//! contains `-`; a dash separator would be ambiguous with the data. The decoder
//! strips every kind of whitespace, so a code that Discord wrapped over three
//! lines still pastes.
//!
//! ⛔ **The code contains the host's public IP address**, which is what an ICE
//! candidate is. Every point in the interface that offers to copy one says
//! *"Treat this like a password"*, in all eighteen locales — § F-07's rule, and
//! it belongs to the panel rather than to this module.

/// ⛔ **The format tag every code carries.**
///
/// ⚠ **A version rather than a bare prefix.** A code from a future Wavelyne whose
/// payload this build cannot read must be *refused with a sentence*, not
/// inflated into nonsense and reported as a corrupt code the producer will try
/// to re-copy.
pub const PREFIX: &str = "WAVELYNE1";

/// The payload format this build writes and reads.
pub const FORMAT: u8 = 1;

/// ⛔ **The largest offer that may be encoded, and the largest that may come
/// back out.**
///
/// ⚠ **64 KiB, and an offer is nothing like it.** A four-peer SDP with every
/// candidate a laptop can gather is a few kilobytes; this is the bound that
/// stops a compressed code claiming to be a gigabyte. ▶ `prd.md`'s rule for
/// untrusted input: bounded **before** anything is allocated to meet it.
pub const MAX_PLAIN_BYTES: usize = 64 * 1024;

/// How many characters go in one readable group.
const GROUP: usize = 8;

/// Bytes of header in front of the compressed payload.
///
/// ⚠ Format, plaintext length, checksum. All three are needed *before* the
/// inflater runs — see the module note on the two independent bounds.
const HEADER_BYTES: usize = 1 + 4 + 4;

/// ⛔⛔ **THE LONGEST PASTED CODE THIS WILL EVEN LOOK AT** — and it is derived
/// from [`MAX_PLAIN_BYTES`] rather than chosen beside it.
///
/// ⛔ **The two used to be picked independently, and they disagreed.**
/// `encode` accepted any offer up to 64 KiB and never looked at the length of
/// the code it produced; `decode` refused any paste over a flat 32 KiB. ▶ So an
/// offer that compressed *worse* than the four-to-one this comment assumed — an
/// SDP dominated by the high-entropy `ice-pwd`, `fingerprint` and candidate
/// foundations, which barely compress at all — produced a code Wavelyne itself had
/// just made and **its own decoder called damaged**. Found by `/code-review`.
///
/// ⚠ **So the ceiling is what the encoder can actually emit**, worked out from
/// the format rather than guessed: an incompressible payload is
/// `HEADER_BYTES + MAX_PLAIN_BYTES` of deflate at worst, base64url is four
/// characters per three bytes, and the groups add one space per eight
/// characters. `the_decoder_accepts_anything_the_encoder_can_produce` holds the
/// two together against an offer that does not compress at all.
pub const MAX_CODE_CHARS: usize = {
    // ⚠ Deflate's worst case is a few bytes of overhead per 64 KiB block; a
    // whole extra 1 KiB is more slack than it can ever use.
    let deflated = HEADER_BYTES + MAX_PLAIN_BYTES + 1024;
    let encoded = deflated.div_ceil(3) * 4;
    PREFIX.len() + encoded + encoded.div_ceil(GROUP) + 1
};

/// Why a code could not be made or read, in the producer's terms.
///
/// ⛔ **Every variant is a different sentence, and § F-07 requires it:**
/// *"Never spin forever on a failed connection"* has a twin — never answer a
/// bad paste with *"something went wrong"*. A truncated code and a code from a
/// newer Wavelyne need different things done about them.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CodeError {
    /// Nothing was pasted.
    #[error("there is no code there")]
    Empty,
    /// It does not begin with [`PREFIX`].
    #[error("that is not a Wavelyne room code")]
    NotAOscillateCode,
    /// ⛔ A code from a Wavelyne that writes a format this one does not read.
    #[error("that code was made by a newer version of Wavelyne ({0})")]
    Format(u8),
    /// The base64url did not decode, or the payload is too short to hold a
    /// header.
    #[error("that code is damaged — copy the whole of it and try again")]
    Malformed,
    /// ⛔⛔ **It claims to hold more than [`MAX_PLAIN_BYTES`].**
    #[error(
        "that code claims to hold {declared} bytes, and the most a room code may hold is {max}"
    )]
    TooLarge {
        /// What the header said.
        declared: usize,
        /// What is allowed.
        max: usize,
    },
    /// ⚠ It decoded, and it is not what was encoded — a partial copy.
    #[error("that code is incomplete — copy all of it, including the last group")]
    Truncated,
    /// It decoded to the right length and the checksum disagrees.
    #[error("that code is damaged — ask for a fresh one")]
    Corrupt,
    /// ⚠ The offer handed in was empty, or larger than a room code may carry.
    #[error("that offer cannot be made into a code")]
    Unusable,
}

/// ⛔⛔ **AN OFFER BECOMES A CODE A PERSON CAN PASTE.**
///
/// # Errors
/// [`CodeError::Unusable`] for an empty offer or one over [`MAX_PLAIN_BYTES`].
pub fn encode(offer: &str) -> Result<String, CodeError> {
    let plain = offer.as_bytes();
    if plain.is_empty() || plain.len() > MAX_PLAIN_BYTES {
        return Err(CodeError::Unusable);
    }

    let mut payload = Vec::with_capacity(HEADER_BYTES + plain.len() / 3);
    payload.push(FORMAT);
    #[allow(clippy::cast_possible_truncation)]
    payload.extend_from_slice(&(plain.len() as u32).to_le_bytes());
    payload.extend_from_slice(&crc32(plain).to_le_bytes());
    // ⚠ **Level 9.** A code is compressed once and read by eye afterwards; the
    // milliseconds a lower level would save are worth nothing against a shorter
    // string somebody has to paste into a chat window.
    payload.extend_from_slice(&miniz_oxide::deflate::compress_to_vec(plain, 9));

    Ok(group(&base64url(&payload)))
}

/// ⛔⛔ **A PASTED CODE BECOMES THE OFFER IT CARRIES.**
///
/// # Errors
/// [`CodeError`], one variant per reason — see that type.
pub fn decode(code: &str) -> Result<String, CodeError> {
    if code.len() > MAX_CODE_CHARS {
        // ⚠ Refused on the RAW paste, before whitespace is even stripped: the
        // cheapest possible rejection of something that is not a room code.
        return Err(CodeError::Malformed);
    }
    // ⚠ **Every kind of whitespace**, so a code Discord wrapped over three lines
    // still pastes. See the module note on why the separator is a space.
    let tight: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    if tight.is_empty() {
        return Err(CodeError::Empty);
    }
    let Some(body) = tight.strip_prefix(PREFIX) else {
        return Err(CodeError::NotAOscillateCode);
    };
    if body.is_empty() {
        return Err(CodeError::Truncated);
    }

    let payload = unbase64url(body).ok_or(CodeError::Malformed)?;
    if payload.len() < HEADER_BYTES {
        return Err(CodeError::Malformed);
    }
    let format = payload[0];
    if format != FORMAT {
        return Err(CodeError::Format(format));
    }

    let declared = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]) as usize;
    // ⛔⛔ **THE FIRST OF TWO BOUNDS, AND IT RUNS WHILE THE DATA IS STILL
    // COMPRESSED.** See the module note: this number is chosen by whoever wrote
    // the code, so it is refused here and enforced again by the inflater.
    if declared == 0 || declared > MAX_PLAIN_BYTES {
        return Err(CodeError::TooLarge {
            declared,
            max: MAX_PLAIN_BYTES,
        });
    }
    let checksum = u32::from_le_bytes([payload[5], payload[6], payload[7], payload[8]]);

    // ⛔ **The second bound.** A header claiming 1 KiB in front of a gigabyte of
    // deflate stops here, having allocated 1 KiB.
    let plain =
        miniz_oxide::inflate::decompress_to_vec_with_limit(&payload[HEADER_BYTES..], declared)
            .map_err(|_| CodeError::Truncated)?;

    if plain.len() != declared {
        return Err(CodeError::Truncated);
    }
    if crc32(&plain) != checksum {
        return Err(CodeError::Corrupt);
    }
    // ⚠ **The offer is TEXT and must arrive as text.** An SDP that is not UTF-8
    // was not written by a browser, and handing the rest of the product a lossy
    // conversion would put a replacement character in the middle of a candidate.
    String::from_utf8(plain).map_err(|_| CodeError::Corrupt)
}

/// ⛔ **Splits a code into readable groups, after the prefix.**
///
/// ⚠ **Eight characters**, which is about what a person can hold in their head
/// while reading one out over a call — the reason a code is grouped at all.
fn group(body: &str) -> String {
    let mut out = String::with_capacity(PREFIX.len() + body.len() + body.len() / GROUP + 2);
    out.push_str(PREFIX);
    for (index, character) in body.chars().enumerate() {
        if index % GROUP == 0 {
            out.push(' ');
        }
        out.push(character);
    }
    out
}

/// The base64url alphabet, unpadded. ⚠ RFC 4648 § 5.
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// ⛔ **base64url, written here rather than pulled in.**
///
/// ⚠ **Thirty lines against a dependency in the one crate that is allowed a
/// network stack.** This crate's dependency list is the argument that *"nothing
/// phones home"* is a property of the graph — `scripts/check-denylist.mjs`
/// checks it — and every entry in it is one more thing that has to stay true.
/// ▶ The same reasoning `serve.rs` gives for writing its own four-route HTTP
/// server, and it is the reasoning, not the line count, that decides.
fn base64url(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let a = u32::from(chunk[0]);
        let b = chunk.get(1).map_or(0, |byte| u32::from(*byte));
        let c = chunk.get(2).map_or(0, |byte| u32::from(*byte));
        let packed = (a << 16) | (b << 8) | c;

        // ⚠ **Unpadded.** `=` is not in the alphabet a person retypes, it is
        // what a chat client escapes, and the length says how many bytes the
        // last group holds without it.
        let take = chunk.len() + 1;
        for slot in 0..take {
            let index = (packed >> (18 - slot * 6)) & 0x3f;
            out.push(char::from(ALPHABET[index as usize]));
        }
    }
    out
}

/// The reverse. ⚠ `None` for a character outside the alphabet or a length that
/// cannot be a base64url encoding of anything.
fn unbase64url(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3 + 3);
    let bytes = text.as_bytes();
    for chunk in bytes.chunks(4) {
        // ⚠ A trailing group of one is impossible: six bits cannot be a byte.
        if chunk.len() < 2 {
            return None;
        }
        let mut packed = 0_u32;
        for (slot, byte) in chunk.iter().enumerate() {
            let index = value_of(*byte)?;
            packed |= u32::from(index) << (18 - slot * 6);
        }
        for slot in 0..chunk.len() - 1 {
            #[allow(clippy::cast_possible_truncation)]
            out.push(((packed >> (16 - slot * 8)) & 0xff) as u8);
        }
    }
    Some(out)
}

/// Which six bits a base64url character stands for.
fn value_of(byte: u8) -> Option<u8> {
    #[allow(clippy::cast_possible_truncation)]
    ALPHABET
        .iter()
        .position(|candidate| *candidate == byte)
        .map(|index| index as u8)
}

/// ⛔ **CRC-32, so a half-copied code says *incomplete* rather than *damaged*.**
///
/// ⚠ **A checksum, never a signature.** It catches a paste that lost its last
/// group or picked up a stray character; it proves nothing about who wrote the
/// code, and nothing in this product should ever treat it as if it did.
///
/// ⚠ The IEEE polynomial, reflected — the one every other tool calls CRC-32.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let carry = crc & 1;
            crc >>= 1;
            if carry != 0 {
                crc ^= 0xedb8_8320;
            }
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A realistic SDP offer with candidates on it.
    fn an_offer() -> String {
        let mut offer = String::from(
            "v=0\r\no=- 4611731400430051336 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\n\
             a=group:BUNDLE 0\r\nm=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n\
             c=IN IP4 0.0.0.0\r\na=ice-ufrag:F7gI\r\na=ice-pwd:x9cml/YzichV2+XlhiMu8g\r\n\
             a=fingerprint:sha-256 \
             AB:CD:EF:01:23:45:67:89:AB:CD:EF:01:23:45:67:89:AB:CD:EF:01:23:45:67:89:AB:CD:EF:01:23:45:67:89\r\n\
             a=setup:actpass\r\na=mid:0\r\na=sctp-port:5000\r\n",
        );
        for index in 0..12 {
            offer.push_str(&format!(
                "a=candidate:{index} 1 udp 2122260223 192.168.1.{index} 5{index:04} typ host \
                 generation 0 ufrag F7gI network-id 1\r\n"
            ));
        }
        offer
    }

    #[test]
    fn a_code_carries_the_offer_back_out_unchanged() {
        let offer = an_offer();
        let code = encode(&offer).expect("an offer encodes");
        assert_eq!(decode(&code).expect("it decodes"), offer);
    }

    /// ⛔ **The point of compressing at all.** An SDP is extremely redundant
    /// text, and a code nobody will paste is a feature nobody will use.
    #[test]
    fn a_code_is_far_shorter_than_the_offer_it_carries() {
        let offer = an_offer();
        let code = encode(&offer).expect("encodes");
        assert!(
            code.len() < offer.len() / 2,
            "a {}-byte offer made a {}-byte code",
            offer.len(),
            code.len()
        );
    }

    /// ⛔ **It survives a chat client.** Wrapped over lines, with the tab and
    /// the non-breaking space a paste picks up.
    #[test]
    fn a_code_that_was_wrapped_by_a_chat_window_still_pastes() {
        let offer = an_offer();
        let code = encode(&offer).expect("encodes");
        let mangled: String = code
            .chars()
            .enumerate()
            .flat_map(|(index, character)| {
                // ⚠ **Whitespace is INSERTED, never substituted.** A mangling
                // that replaced a character would be testing the corruption
                // path instead — which is what the first draft did, and it
                // went red for the right reason.
                let wrap = if index % 40 == 39 { Some('\n') } else { None };
                let kept = if character == ' ' { '\t' } else { character };
                wrap.into_iter().chain(std::iter::once(kept))
            })
            .collect();
        assert_eq!(decode(&mangled).expect("it still decodes"), offer);
    }

    /// ⚠ Every group is readable, and the prefix is on the front.
    #[test]
    fn a_code_is_grouped_so_a_person_can_read_it_out() {
        let code = encode("v=0\r\n").expect("encodes");
        assert!(code.starts_with(PREFIX));
        for piece in code[PREFIX.len()..].split_whitespace() {
            assert!(
                piece.len() <= GROUP,
                "a group of {} is unreadable",
                piece.len()
            );
        }
    }

    /// ⛔⛔ **THE DECODER ACCEPTS ANYTHING THE ENCODER CAN PRODUCE.**
    ///
    /// ▶ **Found by `/code-review`.** The two bounds were picked independently
    /// — 64 KiB of plaintext in, a flat 32 KiB of code refused on the way back —
    /// so an offer that compressed badly round-tripped to *"that code is
    /// damaged"* on a code Wavelyne had just made intact.
    ///
    /// ⚠ **Incompressible on purpose.** A deterministic pseudo-random payload
    /// is deflate's worst case, which is the only case where the two limits can
    /// disagree; a realistic SDP would pass either way and prove nothing.
    #[test]
    fn the_decoder_accepts_anything_the_encoder_can_produce() {
        let mut state = 0x2545_F491_4F6C_DD1D_u64;
        let worst: String = (0..MAX_PLAIN_BYTES)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                // ⚠ Printable ASCII, so it is a `String` the way an offer is.
                char::from(33 + (state % 94) as u8)
            })
            .collect();
        assert_eq!(worst.len(), MAX_PLAIN_BYTES);

        let code = encode(&worst).expect("the largest offer encodes");
        assert!(
            code.len() <= MAX_CODE_CHARS,
            "the encoder made a {}-character code and the decoder refuses over {}",
            code.len(),
            MAX_CODE_CHARS
        );
        assert_eq!(decode(&code).expect("it decodes"), worst);
    }

    #[test]
    fn an_empty_offer_is_refused_rather_than_encoded() {
        assert_eq!(encode(""), Err(CodeError::Unusable));
    }

    #[test]
    fn an_offer_larger_than_a_room_code_may_carry_is_refused() {
        let huge = "a".repeat(MAX_PLAIN_BYTES + 1);
        assert_eq!(encode(&huge), Err(CodeError::Unusable));
    }

    /// ⛔⛔ **EVERY HOSTILE SHAPE ERRORS, AND NONE OF THEM PANICS.**
    ///
    /// ▶ § F-07: *"a malformed, truncated or oversized code errors safely."*
    #[test]
    fn a_hostile_paste_errors_rather_than_panicking() {
        assert_eq!(decode(""), Err(CodeError::Empty));
        assert_eq!(decode("   \n\t "), Err(CodeError::Empty));
        assert_eq!(decode("hello"), Err(CodeError::NotAOscillateCode));
        assert_eq!(decode(PREFIX), Err(CodeError::Truncated));
        // ⚠ A character outside the alphabet.
        assert_eq!(decode("WAVELYNE1 ****"), Err(CodeError::Malformed));
        // ⚠ Valid base64url, far too short to hold a header.
        assert_eq!(decode("WAVELYNE1 AAAA"), Err(CodeError::Malformed));
        // ⚠ Longer than any code may be, refused before it is even stripped.
        assert_eq!(
            decode(&"A".repeat(MAX_CODE_CHARS + 1)),
            Err(CodeError::Malformed)
        );
    }

    /// ⛔ **A code that lost its last group says so.**
    #[test]
    fn a_half_copied_code_says_it_is_incomplete() {
        let code = encode(&an_offer()).expect("encodes");
        let short = &code[..code.len() - GROUP * 3];
        assert_eq!(decode(short), Err(CodeError::Truncated));
    }

    /// ⛔ **A code from a newer Wavelyne is refused with a sentence about that**,
    /// not inflated into nonsense.
    #[test]
    fn a_code_from_a_newer_wavelyne_says_which() {
        let mut payload = vec![9_u8];
        payload.extend_from_slice(&64_u32.to_le_bytes());
        payload.extend_from_slice(&0_u32.to_le_bytes());
        payload.extend_from_slice(&[0; 16]);
        let code = format!("{PREFIX} {}", base64url(&payload));
        assert_eq!(decode(&code), Err(CodeError::Format(9)));
    }

    /// ⛔⛔ **THE DECOMPRESSION BOMB, WHICH IS THE REASON THIS IS IN A SIDECAR.**
    ///
    /// ⚠ A few hundred bytes of deflate expand to a gigabyte of zeroes. The
    /// header's own claim is refused first, and the inflater is bounded as well
    /// — see the module note on the two independent bounds.
    #[test]
    fn a_code_that_claims_a_gigabyte_is_refused_before_it_is_inflated() {
        let bomb = miniz_oxide::deflate::compress_to_vec(&vec![0_u8; 1 << 20], 9);
        let mut payload = vec![FORMAT];
        payload.extend_from_slice(&(1_u32 << 30).to_le_bytes());
        payload.extend_from_slice(&0_u32.to_le_bytes());
        payload.extend_from_slice(&bomb);
        let code = format!("{PREFIX} {}", base64url(&payload));

        assert_eq!(
            decode(&code),
            Err(CodeError::TooLarge {
                declared: 1 << 30,
                max: MAX_PLAIN_BYTES,
            })
        );
    }

    /// ⚠ **And a header that UNDER-claims is caught by the inflater's limit**,
    /// which is the second bound and the one a hostile code cannot choose.
    #[test]
    fn a_header_that_under_claims_is_caught_by_the_inflaters_own_limit() {
        let real = vec![0_u8; 4_096];
        let mut payload = vec![FORMAT];
        payload.extend_from_slice(&16_u32.to_le_bytes());
        payload.extend_from_slice(&crc32(&real).to_le_bytes());
        payload.extend_from_slice(&miniz_oxide::deflate::compress_to_vec(&real, 9));
        let code = format!("{PREFIX} {}", base64url(&payload));

        assert_eq!(decode(&code), Err(CodeError::Truncated));
    }

    /// ⛔ **One flipped character is CORRUPT, not silently accepted.**
    #[test]
    fn a_code_with_a_character_changed_is_refused() {
        let offer = an_offer();
        let code = encode(&offer).expect("encodes");
        let mut broken: Vec<char> = code.chars().collect();
        // ⚠ Well inside the compressed payload rather than in the header.
        let at = broken.len() / 2;
        broken[at] = if broken[at] == 'A' { 'B' } else { 'A' };
        let broken: String = broken.into_iter().collect();

        // ⚠ **Either answer is correct and neither is a panic.** A flipped bit
        // in a deflate stream usually breaks the stream itself; when it does
        // not, the checksum catches it.
        assert!(matches!(
            decode(&broken),
            Err(CodeError::Corrupt | CodeError::Truncated | CodeError::Malformed)
        ));
    }

    /// ⚠ base64url round-trips at every length, including the two partial ones.
    #[test]
    fn the_encoder_round_trips_at_every_remainder() {
        for length in 0..=32_usize {
            let bytes: Vec<u8> = (0..length).map(|index| (index * 37 + 11) as u8).collect();
            let text = base64url(&bytes);
            assert!(
                !text.contains('='),
                "the encoding is unpadded: {text} at {length}"
            );
            assert_eq!(unbase64url(&text), Some(bytes), "at length {length}");
        }
    }

    /// ⚠ The checksum is the standard one, so a person can verify a code by hand.
    #[test]
    fn the_checksum_is_the_crc32_everything_else_calls_crc32() {
        // ⛔ The published check value for "123456789".
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(b""), 0);
    }

    /// ⚠ **Every error says something different.** A producer who is told
    /// "something went wrong" cannot tell a half-copied code from a stale one.
    #[test]
    fn every_refusal_has_its_own_sentence() {
        let all = [
            CodeError::Empty,
            CodeError::NotAOscillateCode,
            CodeError::Format(9),
            CodeError::Malformed,
            CodeError::TooLarge {
                declared: 1,
                max: 2,
            },
            CodeError::Truncated,
            CodeError::Corrupt,
            CodeError::Unusable,
        ];
        let mut seen: Vec<String> = Vec::new();
        for refusal in all {
            let said = refusal.to_string();
            assert!(!said.is_empty());
            assert!(!seen.contains(&said), "two refusals say {said}");
            seen.push(said);
        }
    }
}
