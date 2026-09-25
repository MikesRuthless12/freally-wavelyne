//! ⛔⛔ **WHY A CONNECTION DID NOT FORM — TASK-104, FR-C09.**
//!
//! ▶ **Roadmap TASK-104:** *"⛔ **No spinner-forever state.** Name the actual
//! cause — symmetric NAT, a blocked port, a firewall, a carrier-grade NAT — and
//! offer the TURN credentials field. Say up front that roughly one pair in ten
//! will need it."*
//!
//! # ⛔⛔ THE POINT IS THAT THIS IS A MEASUREMENT, NOT A GUESS
//!
//! ⚠ **"Roughly one pair in ten will fail"** is § F-07's own estimate, and the
//! difference between a product that says *"couldn't connect, try TURN"* and one
//! that says *"your network gives every server a different address, so a relay
//! is the only way"* is whether anybody acts on it. ▶ So each cause here is read
//! off evidence that is actually in the SDP, and [`Cause::SymmetricNat`] in
//! particular is **detected rather than assumed** — see its own note.
//!
//! # ⚠ What the evidence is
//!
//! An ICE candidate line names its type:
//!
//! ```text
//!   a=candidate:1 1 udp 2122260223 192.168.1.9 54321 typ host
//!   a=candidate:2 1 udp 1686052607 203.0.113.7 61002 typ srflx raddr 192.168.1.9 rport 54321
//!   a=candidate:3 1 udp 41885439  198.51.100.4 3478 typ relay raddr 0.0.0.0 rport 0
//! ```
//!
//! | `host` | this machine's own address. Always present, proves nothing about the internet |
//! | `srflx` | ⛔ **a STUN server answered** — the address is what the world sees |
//! | `relay` | a TURN server is willing to forward. ⚠ Only ever the producer's own |
//!
//! ⛔ **`rport` is the LOCAL port behind the NAT** and the mapped port is the
//! candidate's own. That pairing is the whole of the symmetric-NAT test.

/// ⛔ **What is wrong, in the producer's terms.**
///
/// ⚠ **A closed set with one sentence each**, because FR-C09's requirement is
/// specificity: a union with a `Other(String)` arm would become the arm every
/// new case landed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// ⚠ Nothing is wrong. The connection is up.
    Connected,
    /// ⛔ **No candidates at all.** There is no network, or the webview refused
    /// to gather. ⚠ Nothing about a relay would help.
    NoNetwork,
    /// ⛔ **Only this machine's own addresses came back.** No STUN server
    /// answered: UDP is blocked, a firewall ate it, or every server on the list
    /// is unreachable. ⚠ Two peers on the same network still connect.
    NoStun,
    /// ⛔⛔ **SYMMETRIC NAT — the one that cannot be worked around.**
    ///
    /// ⚠ **Detected, not assumed.** Two STUN servers reported two *different*
    /// public ports for the *same* local port, which means this network gives
    /// every destination a different mapping. ▶ There is no address the far side
    /// could send to that would arrive, so a relay is not a workaround here —
    /// it is the only thing that works. Carrier-grade NAT usually looks like
    /// this, which is why mobile tethering so often fails.
    SymmetricNat,
    /// ⚠ Everything looked fine from this side and the connection still did not
    /// form. ⛔ **The far side is the thing to check**, or a port in between.
    Unreachable,
    /// ⚠ A relay candidate came back: the producer's own TURN server is working.
    Relaying,
}

impl Cause {
    /// Every cause, so a sweep and a translation table cannot go stale.
    pub const ALL: [Self; 6] = [
        Self::Connected,
        Self::NoNetwork,
        Self::NoStun,
        Self::SymmetricNat,
        Self::Unreachable,
        Self::Relaying,
    ];

    /// ⛔ Its name on the pipe, and the suffix the panel translates.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Connected => "connected",
            Self::NoNetwork => "noNetwork",
            Self::NoStun => "noStun",
            Self::SymmetricNat => "symmetricNat",
            Self::Unreachable => "unreachable",
            Self::Relaying => "relaying",
        }
    }

    /// ⛔⛔ **WHETHER A TURN SERVER WOULD ACTUALLY FIX THIS.**
    ///
    /// ⚠ **Not every failure is a TURN failure, and offering the field for all
    /// of them is how a diagnosis becomes a shrug.** A producer with no network
    /// who is told to enter relay credentials has been given a task that cannot
    /// work, and will conclude the advice is noise the next time it is right.
    #[must_use]
    pub const fn turn_would_help(self) -> bool {
        matches!(self, Self::SymmetricNat | Self::Unreachable)
    }
}

/// One candidate line, reduced to the three things that matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Candidate<'a> {
    kind: &'a str,
    /// The port the world sees.
    mapped: &'a str,
    /// ⚠ The port behind the NAT, from `rport`, or `""` for a `host`.
    local: &'a str,
    /// ⛔ **The address behind the NAT, from `raddr`.**
    ///
    /// ⚠ **The port alone is not a socket, and pairing on it alone was wrong.**
    /// Two reflexive candidates from *different local interfaces* — Wi-Fi and
    /// Ethernet, or a VPN adapter — can share an ephemeral port number and have
    /// different mapped ports, which is completely ordinary. ▶ Reported as
    /// symmetric NAT, that told a multi-homed producer the one thing that cannot
    /// be worked around, and offered them a relay they did not need. Found by
    /// the Phase 9 security review.
    base: &'a str,
}

/// ⛔ **What an SDP's candidate lines say.** ⚠ Anything that is not a candidate
/// line, and any line too short to be one, is ignored rather than guessed at.
fn candidates(sdp: &str) -> Vec<Candidate<'_>> {
    let mut found = Vec::new();
    for line in sdp.split(['\r', '\n']) {
        let Some(rest) = line.strip_prefix("a=candidate:") else {
            continue;
        };
        let fields: Vec<&str> = rest.split_whitespace().collect();
        // `foundation component transport priority address port typ <kind> …`
        let (Some(mapped), Some(marker), Some(kind)) =
            (fields.get(5), fields.get(6), fields.get(7))
        else {
            continue;
        };
        if *marker != "typ" {
            continue;
        }
        let after = |name: &str| -> &str {
            fields
                .iter()
                .position(|field| *field == name)
                .and_then(|at| fields.get(at + 1))
                .copied()
                .unwrap_or("")
        };
        found.push(Candidate {
            kind,
            mapped,
            local: after("rport"),
            base: after("raddr"),
        });
    }
    found
}

/// ⛔⛔ **NAME THE CAUSE.**
///
/// `connected` is whether a data channel actually opened; everything else is
/// read off the local description that was handed out.
#[must_use]
pub fn diagnose(sdp: &str, connected: bool) -> Cause {
    if connected {
        return Cause::Connected;
    }
    let found = candidates(sdp);
    if found.is_empty() {
        return Cause::NoNetwork;
    }
    if found.iter().any(|candidate| candidate.kind == "relay") {
        return Cause::Relaying;
    }

    let reflexive: Vec<&Candidate<'_>> = found
        .iter()
        .filter(|candidate| candidate.kind == "srflx")
        .collect();
    if reflexive.is_empty() {
        return Cause::NoStun;
    }

    // ⛔⛔ **THE SYMMETRIC-NAT TEST.** ⚠ The same local port reported with two
    // different public ports means the mapping depends on where the packet was
    // going, which is what "symmetric" means and why nothing but a relay works.
    for left in &reflexive {
        for right in &reflexive {
            // ⛔ **The same local SOCKET, which is an address and a port.** See
            // `Candidate::base` for what pairing on the port alone got wrong.
            if left.local.is_empty() || left.base.is_empty() {
                continue;
            }
            // ⛔⛔ **A HIDDEN LOCAL ADDRESS IS NOT A SOCKET** — CRAPP19, RC review
            // of 2026-09-24. ▶ With mDNS host candidates — every current
            // webview's default — the browser does not disclose where a
            // reflexive candidate came from, and writes `raddr 0.0.0.0 rport 0`
            // (or `::`) on every one. ⚠ Paired on that, two candidates from two
            // different sockets read as one socket mapped two ways, and an
            // ordinary home network was told it sat behind the one NAT that
            // cannot be worked around. No evidence is not evidence.
            if undisclosed(left.base) {
                continue;
            }
            if left.local != right.local || left.base != right.base {
                continue;
            }
            if left.mapped != right.mapped {
                return Cause::SymmetricNat;
            }
        }
    }

    Cause::Unreachable
}

/// ⚠ **An address that says nothing about which interface a mapping came
/// from** — the unspecified address a browser writes when it hides the real
/// one. See the CRAPP19 note in [`diagnose`].
fn undisclosed(base: &str) -> bool {
    base.trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<std::net::IpAddr>()
        .is_ok_and(|address| address.is_unspecified())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(port: &str) -> String {
        format!("a=candidate:1 1 udp 2122260223 192.168.1.9 {port} typ host\r\n")
    }

    fn srflx(mapped: &str, local: &str) -> String {
        from_iface("192.168.1.9", mapped, local)
    }

    /// ⚠ A reflexive candidate naming **which local interface** it came from —
    /// `raddr`, which is half of the socket the mapping belongs to.
    fn from_iface(base: &str, mapped: &str, local: &str) -> String {
        format!(
            "a=candidate:2 1 udp 1686052607 203.0.113.7 {mapped} typ srflx raddr {base} rport {local}\r\n"
        )
    }

    #[test]
    fn a_connection_that_worked_is_not_diagnosed() {
        assert_eq!(diagnose("", true), Cause::Connected);
    }

    #[test]
    fn no_candidates_at_all_is_no_network() {
        assert_eq!(diagnose("v=0\r\ns=-\r\n", false), Cause::NoNetwork);
    }

    /// ⛔ Host candidates only: no STUN server answered.
    #[test]
    fn only_local_addresses_means_no_stun_answered() {
        assert_eq!(diagnose(&host("54321"), false), Cause::NoStun);
    }

    /// ⛔⛔ **THE ONE THAT MUST BE MEASURED.** Two servers, one local port, two
    /// different public ports.
    #[test]
    fn two_mappings_for_one_local_port_is_symmetric_nat() {
        let sdp = format!(
            "{}{}{}",
            host("54321"),
            srflx("61002", "54321"),
            srflx("61118", "54321")
        );
        assert_eq!(diagnose(&sdp, false), Cause::SymmetricNat);
    }

    /// ⚠ And the same two servers agreeing is **not** symmetric NAT — the case a
    /// test that only checked "two srflx candidates" would get wrong.
    #[test]
    fn two_servers_agreeing_is_not_symmetric_nat() {
        let sdp = format!(
            "{}{}{}",
            host("54321"),
            srflx("61002", "54321"),
            srflx("61002", "54321")
        );
        assert_eq!(diagnose(&sdp, false), Cause::Unreachable);
    }

    /// ⚠ Different local ports mapping differently is ordinary, not symmetric.
    #[test]
    fn different_local_ports_mapping_differently_is_ordinary() {
        let sdp = format!("{}{}", srflx("61002", "54321"), srflx("61003", "54322"));
        assert_eq!(diagnose(&sdp, false), Cause::Unreachable);
    }

    /// ⛔⛔ **A MULTI-HOMED MACHINE IS NOT BEHIND A SYMMETRIC NAT.**
    ///
    /// ▶ The Phase 9 security review's fourteenth finding. ⚠ Two interfaces —
    /// Wi-Fi and Ethernet, or a VPN adapter — can hand out the same ephemeral
    /// port number and get different public ports, which is completely ordinary.
    /// Pairing on the port alone told that producer the one thing that **cannot
    /// be worked around**, and offered them a relay they do not need.
    #[test]
    fn two_interfaces_sharing_a_port_number_is_not_symmetric_nat() {
        let sdp = format!(
            "{}{}{}",
            host("54321"),
            from_iface("192.168.1.9", "61002", "54321"),
            from_iface("10.8.0.2", "61118", "54321"),
        );
        assert_eq!(diagnose(&sdp, false), Cause::Unreachable);
    }

    /// ⚠ And the real case still fires: **one** interface, two mappings.
    #[test]
    fn one_interface_with_two_mappings_is_still_symmetric_nat() {
        let sdp = format!(
            "{}{}{}",
            host("54321"),
            from_iface("192.168.1.9", "61002", "54321"),
            from_iface("192.168.1.9", "61118", "54321"),
        );
        assert_eq!(diagnose(&sdp, false), Cause::SymmetricNat);
    }

    /// ⛔⛔ **CRAPP19 — A HIDDEN LOCAL ADDRESS IS NOT A SOCKET.**
    ///
    /// ▶ With mDNS host candidates — the default in every current webview — a
    /// browser does not disclose the local address, and every reflexive
    /// candidate reads `raddr 0.0.0.0 rport 0`. ⚠ Paired on that, two
    /// candidates from two different sockets looked like one socket mapped two
    /// ways, and an ordinary home network was told it sat behind the one NAT
    /// that cannot be worked around.
    #[test]
    fn an_undisclosed_local_address_is_not_evidence_of_symmetric_nat() {
        for (base, local) in [("0.0.0.0", "0"), ("::", "0"), ("0.0.0.0", "54321")] {
            let sdp = format!(
                "a=candidate:1 1 udp 2122260223 4f1e2d3c.local 54321 typ host\r\n{}{}",
                from_iface(base, "61002", local),
                from_iface(base, "61118", local),
            );
            assert_eq!(
                diagnose(&sdp, false),
                Cause::Unreachable,
                "⛔ raddr {base} rport {local} was read as one socket"
            );
        }
    }

    #[test]
    fn a_relay_candidate_says_the_relay_is_working() {
        let sdp = format!(
            "{}a=candidate:3 1 udp 41885439 198.51.100.4 3478 typ relay raddr 0.0.0.0 rport 0\r\n",
            host("54321")
        );
        assert_eq!(diagnose(&sdp, false), Cause::Relaying);
    }

    /// ⛔ TURN is offered for the two it would fix and not for the others.
    #[test]
    fn a_relay_is_offered_only_where_it_would_help() {
        assert!(Cause::SymmetricNat.turn_would_help());
        assert!(Cause::Unreachable.turn_would_help());
        for cause in [
            Cause::Connected,
            Cause::NoNetwork,
            Cause::NoStun,
            Cause::Relaying,
        ] {
            assert!(!cause.turn_would_help(), "{cause:?} was offered a relay");
        }
    }

    #[test]
    fn every_cause_has_its_own_name() {
        let mut seen: Vec<&str> = Vec::new();
        for cause in Cause::ALL {
            let name = cause.as_str();
            assert!(!seen.contains(&name), "{cause:?} shares a name");
            seen.push(name);
        }
    }

    /// ⚠ A malformed candidate line is ignored, never guessed at or panicked on.
    #[test]
    fn rubbish_in_the_sdp_does_not_panic_or_mislead() {
        for line in [
            "a=candidate:",
            "a=candidate:1",
            "a=candidate:1 1 udp",
            "a=candidate:1 1 udp 1 2 3 nottyp host",
            "a=candidate:1 1 udp 1 2 3 typ",
            "a=candidate:\u{1F600} \u{1F600}",
        ] {
            let _ = diagnose(line, false);
        }
        // ⛔ And a line that is not a candidate cannot create evidence.
        assert_eq!(
            diagnose("a=candidatex:1 1 udp 1 2 3 typ srflx", false),
            Cause::NoNetwork
        );
    }
}
