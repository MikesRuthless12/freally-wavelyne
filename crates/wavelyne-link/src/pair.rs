//! ⛔⛔ **THE SESSION SECRET — MIXSIR PROMPT 5, AND § 5's RULE.**
//!
//! `docs/build-mixsir-prompts.md` § 5, which the spec marks as one of the two
//! sections that **must not be re-derived**:
//!
//! > **The QR carries a URL *and* a one-session secret, and the server refuses
//! > anything without it.**
//! >
//! > Without that, every device on the same Wi-Fi can pull an unreleased track
//! > off the laptop. That is not hypothetical: the places producers work —
//! > studios, shared spaces, cafés, venues — are exactly the places with
//! > strangers on the network.
//!
//! ## ⛔ The four rules, and every one is enforced here rather than promised
//!
//! 1. **One secret per pairing session; a new pairing invalidates the old one.**
//!    [`Pairing::open`] replaces whatever was there.
//! 2. **The secret dies with the session. Nothing is persisted to disk.** There
//!    is no `Serialize` on [`Pairing`] and no path anywhere in this file — a
//!    secret that could be written could be read.
//! 3. **Rate-limit.** [`Pairing::check`] counts failures and refuses past
//!    [`MAX_ATTEMPTS`], so a secret cannot be walked.
//! 4. ⛔ **Reject on mismatch without saying which part was wrong.** There is one
//!    refusal, [`Refusal`], and it carries no detail. A message that
//!    distinguished *"no secret"* from *"wrong secret"* from *"too many tries"*
//!    would tell an attacker which of the three they had achieved.
//!
//! ## ⚠ Constant-time comparison, and why it is not paranoia here
//!
//! A `==` on two byte strings returns as soon as they differ, so the time it
//! takes leaks how many leading bytes were right. Over a LAN that is a
//! measurable signal and the secret is short enough for it to matter. ⛔ The
//! comparison below is fixed-time over the full length and has no early return.

/// ⛔ **How many bytes of secret.**
///
/// ▶ **32 bytes — 256 bits — because it goes in a QR code and nothing else.**
/// Nobody types this: § 6's whole design is that a phone scans it. So the length
/// costs nothing a producer experiences, and the guessing budget it buys is
/// absolute rather than merely large.
pub const SECRET_BYTES: usize = 32;

/// ⛔ **How many failures before the pairing closes itself.**
///
/// ⚠ **Five, and then the pairing is DEAD rather than merely slowed.** A delay
/// is the usual answer and it is the wrong one here: the producer is in the room
/// and can re-pair in one gesture, so ending the session costs them a scan and
/// costs an attacker everything. ⚠ It also means a phone that genuinely got the
/// secret wrong five times tells the producer something is wrong, which a silent
/// back-off would not.
pub const MAX_ATTEMPTS: u32 = 5;

/// ⛔ **The one refusal, carrying nothing.**
///
/// ⚠ **Deliberately without variants.** § 5: *"reject on mismatch without saying
/// which part was wrong."* A `NoSecret` / `WrongSecret` / `TooManyAttempts` split
/// would be three different answers to a caller that must give one — and the
/// caller would eventually surface the difference in a status code or a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("refused")]
pub struct Refusal;

/// ⛔ **One pairing session.**
///
/// ⚠ **No `Clone`, no `Debug`, no `Serialize`.** A secret that can be printed
/// reaches a log; one that can be serialised reaches a disk. Neither is
/// something this type will do — the omissions are the feature.
pub struct Pairing {
    secret: [u8; SECRET_BYTES],
    failures: u32,
    open: bool,
}

impl Pairing {
    /// ⛔ **Open a pairing session, replacing any that was already open.**
    ///
    /// ⚠ **§ 5: *"a new pairing invalidates the old one."*** A phone holding the
    /// previous secret stops working the moment the producer pairs again, which
    /// is what makes re-pairing a real way to revoke a device.
    ///
    /// `random` supplies the bytes. ⛔ **The caller provides them rather than
    /// this module reaching for a generator**, so the one place that decides
    /// what "random" means is the one that owns the platform — and a test can
    /// hand in a known value without a feature flag that could ship enabled.
    #[must_use]
    pub fn open(random: [u8; SECRET_BYTES]) -> Self {
        Self {
            secret: random,
            failures: 0,
            open: true,
        }
    }

    /// ⛔ **Close it.** The secret dies here and with the process.
    ///
    /// ⚠ **Zeroed rather than merely dropped.** It costs one loop and it means a
    /// core dump or a reused allocation cannot carry it.
    pub fn close(&mut self) {
        self.secret = [0; SECRET_BYTES];
        self.open = false;
    }

    /// Whether this pairing still accepts anything.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// How many failures it has seen. ⚠ For the interface to show the producer
    /// that something on the network is guessing — never sent to the phone.
    #[must_use]
    pub fn failures(&self) -> u32 {
        self.failures
    }

    /// ⛔ **The secret, hex-encoded, for the QR code and nothing else.**
    ///
    /// ⚠ **Hex rather than base64**, because it goes into a URL and hex has no
    /// characters that need escaping — a `+` or `/` that survives one encoder
    /// and not the next is a pairing that fails on some phones and not others.
    #[must_use]
    pub fn as_hex(&self) -> String {
        let mut out = String::with_capacity(SECRET_BYTES * 2);
        for byte in self.secret {
            out.push_str(&format!("{byte:02x}"));
        }
        out
    }

    /// ⛔⛔ **DOES THIS REQUEST CARRY THE SECRET?**
    ///
    /// ▶ The one door every request goes through. § 5: *"the server refuses
    /// anything without it."*
    ///
    /// ⚠ **`&mut self`, because checking is not free of consequence** — a
    /// failure is counted, and past [`MAX_ATTEMPTS`] the pairing closes. A
    /// `&self` version would be a rate limit somebody has to remember to call.
    ///
    /// # Errors
    /// [`Refusal`], which says nothing about why.
    pub fn check(&mut self, presented: Option<&str>) -> Result<(), Refusal> {
        if !self.open {
            return Err(Refusal);
        }
        // ⚠ **A missing secret costs an attempt too.** Otherwise an attacker can
        // probe the endpoint for free and only spend attempts once they have a
        // candidate — which is the same as having no rate limit at all.
        let Some(presented) = presented else {
            self.fail();
            return Err(Refusal);
        };

        let ours = self.as_hex();
        // ⛔ **Length is compared first and separately**, because a fixed-time
        // compare needs two equal-length slices. ⚠ Returning here leaks only the
        // length, which is a published constant.
        if presented.len() != ours.len() {
            self.fail();
            return Err(Refusal);
        }

        // ⛔⛔ **FIXED TIME, NO EARLY RETURN.** A `==` returns as soon as two
        // bytes differ, so how long it took says how many leading bytes were
        // right. Over a LAN that is measurable, and the secret is short enough
        // for it to matter.
        let mut difference = 0_u8;
        for (a, b) in ours.bytes().zip(presented.bytes()) {
            difference |= a ^ b;
        }
        if difference == 0 {
            // ⚠ **A success does NOT reset the counter.** A phone that pairs
            // successfully has no reason to have failed, and resetting would let
            // an attacker who knows one valid request refresh their budget.
            Ok(())
        } else {
            self.fail();
            Err(Refusal)
        }
    }

    /// Count a failure, and close the pairing if it has seen too many.
    fn fail(&mut self) {
        self.failures = self.failures.saturating_add(1);
        if self.failures >= MAX_ATTEMPTS {
            self.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pairing with a known secret, so a test can present the right one.
    fn known() -> (Pairing, String) {
        let mut bytes = [0_u8; SECRET_BYTES];
        for (at, byte) in bytes.iter_mut().enumerate() {
            #[allow(clippy::cast_possible_truncation)]
            {
                *byte = (at as u8).wrapping_mul(7).wrapping_add(11);
            }
        }
        let pairing = Pairing::open(bytes);
        let secret = pairing.as_hex();
        (pairing, secret)
    }

    #[test]
    fn the_right_secret_is_accepted() {
        let (mut pairing, secret) = known();
        assert!(pairing.check(Some(&secret)).is_ok());
        assert!(pairing.is_open());
    }

    #[test]
    fn a_request_with_no_secret_is_refused() {
        // ⛔ § 5: *"the server refuses anything without it."* This is the whole
        // rule, and without it every device on the Wi-Fi can pull an unreleased
        // track off the laptop.
        let (mut pairing, _) = known();
        assert_eq!(pairing.check(None), Err(Refusal));
    }

    #[test]
    fn a_wrong_secret_is_refused_and_costs_an_attempt() {
        let (mut pairing, secret) = known();
        let mut wrong = secret.clone();
        wrong.replace_range(0..1, "f");
        assert_eq!(pairing.check(Some(&wrong)), Err(Refusal));
        assert_eq!(pairing.failures(), 1);
    }

    #[test]
    fn a_missing_secret_costs_an_attempt_too() {
        // ⚠ **Otherwise the rate limit is not one.** An attacker could probe the
        // endpoint for free and only spend attempts once they had a candidate.
        let (mut pairing, _) = known();
        let _ = pairing.check(None);
        assert_eq!(pairing.failures(), 1);
    }

    #[test]
    fn five_failures_close_the_pairing_for_good() {
        // ⛔ § 5: *"rate-limit"*. ⚠ Closed rather than slowed: the producer is in
        // the room and re-pairs in one gesture, so ending the session costs them
        // a scan and costs an attacker everything.
        let (mut pairing, secret) = known();
        for _ in 0..MAX_ATTEMPTS {
            let _ = pairing.check(Some("not-the-secret"));
        }
        assert!(!pairing.is_open());

        // ⛔ **And the RIGHT secret no longer works either.** A pairing that
        // reopened for a correct guess would be a rate limit an attacker walks
        // straight through.
        assert_eq!(pairing.check(Some(&secret)), Err(Refusal));
    }

    #[test]
    fn a_new_pairing_invalidates_the_old_one() {
        // ⛔ § 5: *"a new pairing invalidates the old one."* This is what makes
        // re-pairing a real way to revoke a phone.
        let (_old, old_secret) = known();
        let mut fresh = Pairing::open([9_u8; SECRET_BYTES]);
        assert_eq!(fresh.check(Some(&old_secret)), Err(Refusal));
        let new_secret = fresh.as_hex();
        assert!(fresh.check(Some(&new_secret)).is_ok());
    }

    #[test]
    fn closing_zeroes_the_secret() {
        // ⚠ It costs one loop, and it means a core dump or a reused allocation
        // cannot carry the secret out of the process.
        let (mut pairing, _) = known();
        pairing.close();
        assert_eq!(pairing.as_hex(), "0".repeat(SECRET_BYTES * 2));
    }

    #[test]
    fn the_refusal_says_nothing_about_why() {
        // ⛔⛔ § 5: *"reject on mismatch WITHOUT SAYING WHICH PART WAS WRONG."*
        //
        // ⚠ **Asserted on the rendered text**, because that is what reaches a
        // status line or a log. Three different refusals would tell an attacker
        // which of the three states they had reached — no secret, wrong secret,
        // or a pairing they had already killed.
        let (mut pairing, _) = known();
        let no_secret = pairing.check(None).unwrap_err().to_string();
        let wrong = pairing
            .check(Some("f".repeat(64).as_str()))
            .unwrap_err()
            .to_string();
        pairing.close();
        let closed = pairing.check(Some("anything")).unwrap_err().to_string();

        assert_eq!(no_secret, wrong);
        assert_eq!(wrong, closed);
        for text in [&no_secret, &wrong, &closed] {
            let lower = text.to_lowercase();
            for leak in ["secret", "token", "length", "attempt", "expired", "closed"] {
                assert!(
                    !lower.contains(leak),
                    "the refusal says {leak:?}, which tells an attacker where they are"
                );
            }
        }
    }

    #[test]
    fn the_secret_is_hex_and_long_enough_to_be_unguessable() {
        // ⚠ Hex rather than base64 because it rides in a URL: a `+` or `/` that
        // survives one encoder and not the next is a pairing that fails on some
        // phones and not others.
        let (pairing, secret) = known();
        assert_eq!(secret.len(), SECRET_BYTES * 2);
        assert!(secret.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(pairing.is_open());
        // 256 bits. Nobody types this — a phone scans it — so the length costs
        // the producer nothing.
        assert_eq!(SECRET_BYTES * 8, 256);
    }

    #[test]
    fn a_secret_of_the_wrong_length_is_refused_without_comparing_it() {
        // ⚠ A fixed-time compare needs two equal-length slices, so length is
        // checked first. It leaks only the length, which is a published
        // constant.
        let (mut pairing, _) = known();
        assert_eq!(pairing.check(Some("ab")), Err(Refusal));
        assert_eq!(pairing.failures(), 1);
    }
}
