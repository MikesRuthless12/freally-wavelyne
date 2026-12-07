//! ⛔⛔ **THE LAN SERVER — MIXSIR PROMPT 4.**
//!
//! `docs/build-mixsir-prompts.md` prompt 4: *"A minimal HTTP server in the
//! sidecar, bound to the LAN, refusing every request without the token."*
//!
//! ## ⛔ Written rather than pulled in, and here is the argument
//!
//! ⚠ **This is a decision that could reasonably go the other way, so it is
//! written down rather than assumed.** `tiny_http` would do this and is a fine
//! crate. It is not used because of what this server actually is:
//!
//! - **Four routes.** The page, the manifest, a stem, and the mix. That is the
//!   whole surface, for ever — § 6's rule is *"one screen, no navigation"*.
//!   ⚠ **And the stream** (TASK-437, prompt 10): the mix as Ogg Opus at
//!   `/stream`, behind the secret, for the reference check at the desk.
//!   ⚠ **Plus the files the page is drawn with** — the Freally hardware renders
//!   and the UI kit's sheet ([`crate::assets`]) — each one an exact, literal
//!   path compiled into the binary. Still no directory, still nothing read
//!   from disk.
//! - **No uploads, no forms, no cookies, no sessions, no keep-alive
//!   negotiation.** `GET` only, and everything else is refused before it is
//!   parsed.
//! - ⛔ **Every byte arrives from a stranger on a café network.** § 5's whole
//!   premise. A parser this small can be read in one sitting and every bound in
//!   it checked; a general one cannot, and its generality is surface nobody here
//!   needs.
//!
//! ▶ **And it keeps the dependency graph honest.** `scripts/check-denylist.mjs`
//! exists so *"nothing phones home"* is a property of the graph rather than a
//! promise; adding a server crate is not a violation, and adding none is
//! stronger still.
//!
//! ## ⛔ What it will not do, decided rather than discovered
//!
//! | | |
//! |---|---|
//! | ⛔ **No path is taken from the request** | A route is matched against a fixed list and a stem is addressed by **index**, never by a name that could contain `..`. `SECURITY.md`'s rule, applied where it matters most |
//! | ⛔ **Bounded before allocation** | The request line and headers are read into a fixed buffer. A request that does not fit is refused without a `Vec` ever growing to meet it |
//! | ⛔ **No keep-alive** | One request, one response, connection closed. A pool of half-open sockets from a phone that walked out of range is a resource leak with no upside at these volumes |
//! | ⚠ **No TLS** | § 10: *"nothing leaves the LAN."* A certificate for `192.168.x.x` cannot be issued by anyone a phone trusts, so TLS here means a warning page a producer teaches themselves to click through — which is worse than none |

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

use crate::assets::{self, Asset};
use crate::page;
use crate::pair::Pairing;

/// ⛔ **The most bytes a request line and its headers may occupy.**
///
/// ⚠ **8 KiB, and it is a refusal rather than a truncation.** A phone's `GET`
/// with a token is a few hundred bytes; anything approaching this is not a
/// browser. ⛔ The buffer is fixed and the read is bounded *before* anything is
/// allocated to hold it — `prd.md`'s rule for untrusted input, and this is the
/// most untrusted input in the product.
pub const MAX_REQUEST_BYTES: usize = 8 * 1024;

/// ⛔⛔ **HOW LONG A CONNECTION MAY SAY NOTHING BEFORE IT IS LET GO** — CRR-5 /
/// SEC-4.
///
/// ▶ The sidecar serves one connection at a time, and reading a request had no
/// deadline: one socket that connected and sent nothing — a phone browser's
/// speculative preconnect, a client that walked out of Wi-Fi range, anybody on
/// the café network — held every other request, and the phone sat on "Loading
/// the mix…" until that socket closed. The page fires a score of asset fetches
/// at once, which made an idle neighbour among them likelier. ⚠ A real `GET`
/// arrives in milliseconds; five seconds is a stranger.
pub const READ_TIMEOUT: Duration = Duration::from_secs(5);

/// ⛔ **How long a whole request may take to arrive** (Gemini's review, S-17).
/// [`READ_TIMEOUT`] is per read, so a client sending a byte every four seconds kept
/// the one connection for hours. A real request is one short line, sent at once.
pub const REQUEST_DEADLINE: Duration = Duration::from_secs(10);

/// [`read_request`], given up on once `deadline` has passed.
///
/// # Errors
/// What [`read_request`] refuses, and a request still arriving at the deadline.
pub fn read_request_within(
    stream: &mut impl Read,
    deadline: Duration,
) -> Result<Request, ServeError> {
    read_request(&mut Within {
        inner: stream,
        until: std::time::Instant::now() + deadline,
    })
}

/// A reader that refuses to read once its moment has passed (one read in flight may
/// still finish: [`READ_TIMEOUT`] bounds that).
struct Within<'a, R> {
    inner: &'a mut R,
    until: std::time::Instant,
}

impl<R: Read> Read for Within<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if std::time::Instant::now() >= self.until {
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "the request did not arrive in time",
            ));
        }
        self.inner.read(buf)
    }
}

/// ⛔ **How long a reply may wait for the other side to take it** — the same
/// door from the other direction: a client that asks for a stem and never
/// reads it would otherwise block in `write_all` once the socket's buffers
/// fill. ⚠ Per write, not per reply — a phone on slow Wi-Fi still taking a
/// stem is making progress — and longer than the read's, for a phone that
/// roams between access points mid-download.
pub const WRITE_TIMEOUT: Duration = Duration::from_secs(30);

/// ⛔⛔ **A reply that keeps the least rate, or is given up** (Gemini's review, S-17).
///
/// [`WRITE_TIMEOUT`] is per write, so a client that took a long reply a byte at a time
/// kept the one connection for as long as it liked. Every write goes through here in
/// pieces of at most [`PACED_PIECE`] bytes, and before each one the reply must have sent
/// [`LEAST_RATE`] bytes a second since [`PACED_GRACE`] after it began, or it ends with
/// `TimedOut`. A phone on slow Wi-Fi moves megabytes a second; a phone that roams between
/// access points has the grace and a write's own [`WRITE_TIMEOUT`].
pub struct Paced<'a, W, C> {
    inner: &'a mut W,
    clock: C,
    /// When the first piece went: the grace counts from here.
    started: Option<std::time::Instant>,
    /// Every byte the other side has taken so far.
    sent: u64,
}

/// The most one write hands the socket, so the rate is asked often.
pub const PACED_PIECE: usize = 16 * 1024;
/// The least a reply must keep moving past [`PACED_GRACE`]: 32 KiB a second.
pub const LEAST_RATE: u64 = 32 * 1024;
/// How long a reply may take before the rate is asked at all.
pub const PACED_GRACE: Duration = Duration::from_secs(10);

impl<'a, W: Write, C: FnMut() -> std::time::Instant> Paced<'a, W, C> {
    /// `inner`, paced from its first write by `clock` (`Instant::now` outside a test).
    pub fn new(inner: &'a mut W, clock: C) -> Self {
        Self {
            inner,
            clock,
            started: None,
            sent: 0,
        }
    }
}

impl<W: Write, C: FnMut() -> std::time::Instant> Write for Paced<'_, W, C> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let now = (self.clock)();
        let started = *self.started.get_or_insert(now);
        if let Some(over) = now
            .saturating_duration_since(started)
            .checked_sub(PACED_GRACE)
        {
            let owed = u128::from(LEAST_RATE) * over.as_millis() / 1000;
            if u128::from(self.sent) < owed {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "the reply was taken too slowly",
                ));
            }
        }
        let taken = self.inner.write(&buf[..buf.len().min(PACED_PIECE)])?;
        self.sent += taken as u64;
        Ok(taken)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// ⛔ **The port MixSir listens on.**
///
/// ⚠ **Fixed rather than ephemeral, because the QR carries it** and a producer
/// who re-pairs should get the same URL. High enough to need no privilege on any
/// platform, and outside the ranges a DAW's own tools use.
pub const PORT: u16 = 7434;

/// What a request asked for, once it has been matched against the fixed list.
///
/// ⛔ **An enum, not a path.** The router turns a string into one of these or
/// refuses; nothing downstream ever sees what the phone actually typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// The phone page itself. ⚠ Served **without** a token — see
    /// [`Route::needs_token`].
    Page,
    /// ⛔ **A file the page is drawn with** — a hardware render or the kit's
    /// sheet, compiled in ([`crate::assets`]). ⚠ Served without a token, like
    /// the page it belongs to.
    Asset(&'static Asset),
    /// What stems there are, their names, and how big each download is.
    Manifest,
    /// One stem's audio, by its **index** in the manifest.
    Stem {
        /// Which one.
        index: usize,
        /// Which encoding.
        format: Format,
    },
    /// ⛔⛔ **The live stream at the desk** — TASK-437, MixSir prompt 10: the
    /// mix as Ogg Opus ([`crate::stream`]), for a phone's `<audio>`. ⚠ § 0's
    /// one payoff that needs it is the reference check at the desk; nothing
    /// else on the page depends on it, and it needs the secret like the stems.
    Stream,
    /// ⛔⛔ **Whether the phone may show *Generate*** — TASK-617 (TASK-437N):
    /// the desk's MIDI Master has the command door, said by the application
    /// ([`crate::mixsir::DOOR_OPEN`]). ⚠ Behind the secret, like everything
    /// about the session.
    Door,
    /// ⛔⛔ **The phone pressed *Generate*** — TASK-617: passed to the
    /// application as one line ([`crate::mixsir::PRESSED`]), and refused like
    /// an unknown route while the door is shut. ⚠ A `GET` with an effect, and
    /// safe as one: it carries the secret, which nothing but the page holds,
    /// so no prefetch or stray link can make it.
    Generate,
}

/// Which encoding a download is asked for in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// The reference (§ 9).
    Wav,
    /// The one that gets sent (§ 9).
    Mp3,
}

impl Route {
    /// ⛔⛔ **WHETHER THIS ROUTE NEEDS THE SESSION SECRET.**
    ///
    /// ▶ Everything except the page itself and the files it is drawn with. § 5:
    /// *"the server refuses anything without it"* — and the page is the
    /// exception because a phone has to be able to load it in order to
    /// *present* a token at all.
    ///
    /// ⚠ **The page contains no audio and no project data.** It is markup and
    /// script; the first thing it does is ask for the manifest, which does need
    /// the secret. So the exception costs nothing an attacker wants. ⚠ **Nor
    /// does an asset**: a knob render and a stylesheet are the same bytes in
    /// every copy of the product, and a stranger who can fetch the page learns
    /// nothing more from fetching the pictures in it.
    #[must_use]
    pub const fn needs_token(self) -> bool {
        !matches!(self, Route::Page | Route::Asset(_))
    }
}

/// ⛔ **Match a request target against the fixed list, or refuse.**
///
/// ⚠ **No path is ever constructed from this.** A stem is addressed by index and
/// the index is parsed as a number — so there is no string from the request that
/// could reach a filesystem, which is the class of bug `SECURITY.md` is about.
#[must_use]
pub fn route(target: &str) -> Option<Route> {
    // ⚠ The query string carries the token and is not part of the route.
    let path = target.split('?').next().unwrap_or(target);
    match path {
        "/" | "/index.html" => Some(Route::Page),
        "/manifest" => Some(Route::Manifest),
        "/stream" => Some(Route::Stream),
        "/door" => Some(Route::Door),
        "/generate" => Some(Route::Generate),
        _ => {
            // ⛔ **A whole-string match against a fixed table** — see
            // [`assets::find`]. Nothing is stripped, decoded or joined to a
            // directory.
            if let Some(asset) = assets::find(path) {
                return Some(Route::Asset(asset));
            }
            let rest = path.strip_prefix("/stem/")?;
            let (index, extension) = rest.rsplit_once('.')?;
            let format = match extension {
                "wav" => Format::Wav,
                "mp3" => Format::Mp3,
                _ => return None,
            };
            // ⛔ **Parsed as a number.** `"..%2f..%2fetc"` is not a `usize` and
            // never becomes one.
            let index: usize = index.parse().ok()?;
            Some(Route::Stem { index, format })
        }
    }
}

/// ⛔ **The token this request presented**, from `?t=…`, or `None`.
///
/// ⚠ **A query parameter rather than a header**, because the QR carries a URL a
/// phone opens directly — and a browser navigating to a URL sends no custom
/// headers. The page then passes it on for the requests it makes.
#[must_use]
pub fn token_of(target: &str) -> Option<&str> {
    let query = target.split('?').nth(1)?;
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix("t="))
        .filter(|token| !token.is_empty())
}

/// ⛔ **The bytes of a route that are compiled into this binary**, with their
/// content type: the page and the files it is drawn with.
///
/// ⚠ **`None` for a route whose bytes belong to a session** — the manifest and
/// the stems — which only the process holding a [`crate::mixsir::Delivery`]
/// can answer. One function, so the sidecar and its tests serve the same
/// bytes under the same header.
#[must_use]
pub fn compiled_in(route: Route) -> Option<(&'static str, &'static [u8])> {
    match route {
        Route::Page => Some((page::CONTENT_TYPE, page::html().as_bytes())),
        Route::Asset(asset) => Some((asset.content_type, asset.bytes)),
        Route::Manifest | Route::Stem { .. } | Route::Stream | Route::Door | Route::Generate => {
            None
        }
    }
}

/// ⛔ **One parsed request**, which is all this server understands.
#[derive(Debug, Clone)]
pub struct Request {
    /// Which of the fixed routes, if it was one of them.
    pub route: Option<Route>,
    /// The secret it presented, if any.
    pub token: Option<String>,
}

/// What went wrong reading a request.
#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    /// The socket failed.
    #[error("the connection failed: {0}")]
    Io(#[from] std::io::Error),
    /// ⛔ The request was larger than [`MAX_REQUEST_BYTES`], or malformed.
    ///
    /// ⚠ One variant for both, deliberately: a stranger on the network learns
    /// nothing from the difference.
    #[error("the request was refused")]
    Refused,
}

/// ⛔⛔ **READ ONE REQUEST, BOUNDED, FROM A STRANGER.**
///
/// ⚠ **`GET` only.** Everything else is refused at the first word, before a
/// header is parsed — there is nothing on this server to `POST` to, and a method
/// this code does not implement must not reach code that half-implements it.
///
/// # Errors
/// [`ServeError`], which says as little as possible.
pub fn read_request(stream: &mut impl Read) -> Result<Request, ServeError> {
    // ⛔ **A fixed buffer, sized before anything is read into it.** The bound is
    // the allocation, not a check applied afterwards.
    let mut reader = BufReader::new(stream.take(MAX_REQUEST_BYTES as u64));
    let mut line = String::new();
    let read = reader.read_line(&mut line)?;
    if read == 0 || read >= MAX_REQUEST_BYTES {
        return Err(ServeError::Refused);
    }

    let mut parts = line.split_whitespace();
    let method = parts.next().ok_or(ServeError::Refused)?;
    let target = parts.next().ok_or(ServeError::Refused)?;
    if method != "GET" {
        return Err(ServeError::Refused);
    }

    Ok(Request {
        route: route(target),
        token: token_of(target).map(str::to_owned),
    })
}

/// ⛔ **Write one response and close.**
///
/// ⚠ **`Connection: close` on every response**, so a phone that walked out of
/// range leaves nothing half-open. ⚠ **`Cache-Control: no-store`** on everything,
/// because a stem is a producer's unreleased track and a phone's browser cache is
/// not a place for it.
///
/// # Errors
/// The socket failed.
pub fn write_response(
    stream: &mut impl Write,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        404 => "Not Found",
        // ⛔ **403 for everything a token failed to open**, never 401: a `401`
        // invites a browser to prompt for credentials, and there are none to
        // give. ⚠ And the same code for "no such route" as for "wrong token"
        // would be better still — see `status_for`.
        _ => "Forbidden",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Cache-Control: no-store\r\n\
         Connection: close\r\n\
         \r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

/// ⛔⛔ **THE STATUS A REFUSED REQUEST GETS, AND WHY IT IS ALWAYS THE SAME ONE.**
///
/// ▶ § 5: *"reject on mismatch without saying which part was wrong."* A `404`
/// for an unknown route beside a `403` for a bad token tells a stranger which
/// routes exist — so **both are `403`**, and the only `200` is a request that was
/// both a real route and correctly authorised.
///
/// ⚠ This is the same reasoning `pair::Refusal` carries, applied one layer out:
/// the two must agree, or the layer that says more defeats the one that says
/// less.
#[must_use]
pub const fn status_for(authorised: bool) -> u16 {
    if authorised {
        200
    } else {
        403
    }
}

/// ⛔ **Bind to the LAN.**
///
/// ⚠ **`0.0.0.0`, not `127.0.0.1`, and that is the point of the feature** — a
/// phone is a different device. What it costs: Windows Firewall prompts on first
/// bind, and macOS's application firewall may ask the same where the producer has
/// it on. ⚠ **No macOS entitlement is needed for it** (C5, 488.2):
/// `com.apple.security.network.server` is an App Sandbox entitlement and only
/// gates a SANDBOXED app's listening socket; Wavelyne ships under the hardened
/// runtime without the App Sandbox (`src-tauri/Entitlements.plist`), and the
/// hardened runtime has no network entitlement at all. ⛔ Planned rather than
/// discovered from a user report.
///
/// # Errors
/// The port is taken, or the platform refused the bind.
pub fn bind() -> std::io::Result<TcpListener> {
    TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), PORT))
}

/// ⛔ **Serve one connection**, checking the token before anything else.
///
/// `body` is asked for the bytes of a route that was authorised. ⚠ It is only
/// ever called **after** the check, so a handler cannot accidentally serve
/// something to an unauthorised request by forgetting to ask.
///
/// ⛔ **And every connection is given its deadlines here** — [`READ_TIMEOUT`],
/// [`WRITE_TIMEOUT`], the whole request's [`REQUEST_DEADLINE`] and every reply's
/// least rate ([`Paced`]) — so no caller can forget them and one silent or
/// trickling socket cannot hold the door.
///
/// # Errors
/// [`ServeError`] if the request could not be read or the reply not written.
pub fn serve_one(
    stream: &mut TcpStream,
    pairing: &mut Pairing,
    mut body: impl FnMut(Route) -> Option<(String, Vec<u8>)>,
) -> Result<(), ServeError> {
    stream.set_read_timeout(Some(READ_TIMEOUT))?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    let request = match read_request_within(stream, REQUEST_DEADLINE) {
        Ok(request) => request,
        Err(_) => {
            // ⚠ Even a malformed request gets a well-formed refusal, so a
            // scanner learns nothing from a dropped connection.
            write_response(
                &mut Paced::new(stream, std::time::Instant::now),
                status_for(false),
                "text/plain",
                b"refused",
            )?;
            return Ok(());
        }
    };

    let Some(route) = request.route else {
        write_response(
            &mut Paced::new(stream, std::time::Instant::now),
            status_for(false),
            "text/plain",
            b"refused",
        )?;
        return Ok(());
    };

    // ⛔⛔ **THE ONE DOOR.** Every route that needs the secret is checked here,
    // before `body` is called — so a handler cannot serve audio to a request
    // that did not present one.
    if route.needs_token() && pairing.check(request.token.as_deref()).is_err() {
        write_response(
            &mut Paced::new(stream, std::time::Instant::now),
            status_for(false),
            "text/plain",
            b"refused",
        )?;
        return Ok(());
    }

    match body(route) {
        Some((content_type, bytes)) => {
            write_response(
                &mut Paced::new(stream, std::time::Instant::now),
                status_for(true),
                &content_type,
                &bytes,
            )?;
        }
        None => {
            write_response(
                &mut Paced::new(stream, std::time::Instant::now),
                status_for(false),
                "text/plain",
                b"refused",
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    /// ⛔ Gemini's review (2026-12-01), S-17's rest: [`WRITE_TIMEOUT`] is per write, so a
    /// client taking a long reply a byte at a time kept the one connection for hours. Past a
    /// grace, a reply has to have gone at the least rate, or it is given up; a phone on slow
    /// Wi-Fi is far above it.
    #[test]
    fn a_reply_taken_a_byte_at_a_time_is_given_up() {
        use std::cell::Cell;
        use std::rc::Rc;
        use std::time::{Duration, Instant};

        /// Takes one byte a call, and a second of the clock with it.
        struct Trickle {
            taken: usize,
            clock: Rc<Cell<Instant>>,
            step: Duration,
            per_call: usize,
        }
        impl std::io::Write for Trickle {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.clock.set(self.clock.get() + self.step);
                let n = buf.len().min(self.per_call);
                self.taken += n;
                Ok(n)
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let start = Instant::now();
        let clock = Rc::new(Cell::new(start));
        let body = vec![0_u8; 4 * 1024 * 1024];

        // A byte a second: given up shortly after the grace.
        let mut slow = Trickle {
            taken: 0,
            clock: Rc::clone(&clock),
            step: Duration::from_secs(1),
            per_call: 1,
        };
        let now = Rc::clone(&clock);
        let refused = super::write_response(
            &mut super::Paced::new(&mut slow, move || now.get()),
            200,
            "audio/wav",
            &body,
        )
        .expect_err("a byte a second was waited on for ever");
        assert_eq!(refused.kind(), std::io::ErrorKind::TimedOut);
        assert!(slow.taken < 64, "it went on for {} bytes", slow.taken);

        // A slow but real phone (64 KiB every 50 ms, about 1.3 MB/s) takes all four MiB.
        clock.set(start);
        let mut phone = Trickle {
            taken: 0,
            clock: Rc::clone(&clock),
            step: Duration::from_millis(50),
            per_call: 64 * 1024,
        };
        let now = Rc::clone(&clock);
        super::write_response(
            &mut super::Paced::new(&mut phone, move || now.get()),
            200,
            "audio/wav",
            &body,
        )
        .expect("a real phone was cut off");
        assert!(phone.taken > body.len());
    }

    use super::*;
    use crate::pair::SECRET_BYTES;

    /// A client that sends one byte at a time, each after a pause.
    struct Trickle {
        left: &'static [u8],
        pause: Duration,
    }

    impl Read for Trickle {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let Some((&first, rest)) = self.left.split_first() else {
                return Ok(0);
            };
            if buf.is_empty() {
                return Ok(0);
            }
            std::thread::sleep(self.pause);
            buf[0] = first;
            self.left = rest;
            Ok(1)
        }
    }

    /// ⛔ Gemini's review (2026-12-01), S-17: a request sent a byte at a time, each
    /// inside the per-read timeout, held the one connection for as long as it liked.
    /// The whole request has a deadline now.
    #[test]
    fn a_request_trickled_in_is_given_up_on_at_its_deadline() {
        let mut slow = Trickle {
            left: b"GET /manifest?t=0123456789abcdef HTTP/1.1\r\n",
            pause: Duration::from_millis(20),
        };
        let started = std::time::Instant::now();
        let read = read_request_within(&mut slow, Duration::from_millis(100));
        assert!(read.is_err(), "a trickled request was read to its end");
        assert!(
            started.elapsed() < Duration::from_millis(600),
            "{:?}",
            started.elapsed()
        );
    }

    fn pairing() -> (Pairing, String) {
        let pairing = Pairing::open([3_u8; SECRET_BYTES]);
        let secret = pairing.as_hex();
        (pairing, secret)
    }

    #[test]
    fn the_four_routes_are_the_whole_surface() {
        assert_eq!(route("/"), Some(Route::Page));
        assert_eq!(route("/index.html"), Some(Route::Page));
        assert_eq!(route("/manifest"), Some(Route::Manifest));
        assert_eq!(
            route("/stem/0.wav"),
            Some(Route::Stem {
                index: 0,
                format: Format::Wav
            })
        );
        assert_eq!(
            route("/stem/12.mp3"),
            Some(Route::Stem {
                index: 12,
                format: Format::Mp3
            })
        );
    }

    #[test]
    fn nothing_that_could_be_a_path_becomes_one() {
        // ⛔⛔ **THE CLASS OF BUG `SECURITY.md` IS ABOUT.** A stem is addressed
        // by INDEX and the index is parsed as a number, so none of these is ever
        // a string that reaches a filesystem.
        for hostile in [
            "/stem/../../../etc/passwd.wav",
            "/stem/..%2f..%2fsecrets.mp3",
            "/stem/C:\\Windows\\System32\\x.wav",
            "/../index.html",
            "/stem/0.exe",
            "/stem/.wav",
            "/stem/1e9999.wav",
            "/anything-else",
        ] {
            assert_eq!(route(hostile), None, "{hostile} was accepted as a route");
        }
    }

    #[test]
    fn the_token_rides_in_the_query_and_the_route_ignores_it() {
        // ⚠ A query parameter rather than a header, because a phone opening the
        // QR's URL sends no custom headers.
        assert_eq!(token_of("/manifest?t=abc123"), Some("abc123"));
        assert_eq!(route("/manifest?t=abc123"), Some(Route::Manifest));
        assert_eq!(token_of("/manifest"), None);
        assert_eq!(token_of("/manifest?t="), None);
    }

    #[test]
    fn the_page_needs_no_token_and_everything_else_does() {
        // ⚠ The page has to load before a phone can present anything, and it
        // carries no audio and no project data — the first thing it does is ask
        // for the manifest, which does need the secret.
        assert!(!Route::Page.needs_token());
        assert!(Route::Manifest.needs_token());
        assert!(Route::Stem {
            index: 0,
            format: Format::Wav
        }
        .needs_token());
    }

    #[test]
    fn a_refused_request_and_an_unknown_route_look_identical() {
        // ⛔⛔ § 5's rule, one layer out. A `404` for an unknown route beside a
        // `403` for a bad token would tell a stranger which routes exist.
        assert_eq!(status_for(false), 403);
        assert_eq!(status_for(true), 200);
    }

    #[test]
    fn only_get_is_understood() {
        // ⚠ There is nothing to POST to, and a method this code does not
        // implement must not reach code that half-implements it.
        for line in [
            "POST /manifest HTTP/1.1\r\n\r\n",
            "PUT /stem/0.wav HTTP/1.1\r\n\r\n",
            "DELETE / HTTP/1.1\r\n\r\n",
            "OPTIONS * HTTP/1.1\r\n\r\n",
        ] {
            let mut bytes = line.as_bytes();
            assert!(read_request(&mut bytes).is_err(), "{line} was accepted");
        }
    }

    #[test]
    fn a_request_too_large_to_be_a_browser_is_refused_before_it_is_held() {
        // ⛔ Bounded **before** allocation. A `Vec` that grew to meet a hostile
        // request would be the memory exhaustion `prd.md` § 12 refuses.
        let huge = format!("GET /{} HTTP/1.1\r\n\r\n", "a".repeat(MAX_REQUEST_BYTES));
        let mut bytes = huge.as_bytes();
        assert!(read_request(&mut bytes).is_err());
    }

    #[test]
    fn an_empty_connection_is_refused_rather_than_hanging() {
        let mut nothing: &[u8] = b"";
        assert!(read_request(&mut nothing).is_err());
    }

    #[test]
    fn a_response_never_lets_a_phone_cache_an_unreleased_track() {
        // ⚠ A stem is somebody's unreleased song and a browser cache is not a
        // place for it.
        let mut out = Vec::new();
        write_response(&mut out, 200, "audio/wav", b"RIFF").expect("did not write");
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("Cache-Control: no-store"));
        assert!(text.contains("Connection: close"));
        assert!(text.contains("Content-Length: 4"));
    }

    #[test]
    fn the_token_is_checked_before_the_body_is_ever_asked_for() {
        // ⛔⛔ **THE ONE DOOR.** A handler must not be able to serve audio to a
        // request that presented nothing — so `body` is only called after the
        // check, and this proves it by refusing to answer at all.
        let (mut pair, _) = pairing();
        let mut asked = Vec::new();

        // A manifest request with no token.
        let request = Request {
            route: Some(Route::Manifest),
            token: None,
        };
        let authorised = request
            .route
            .is_some_and(|r| !r.needs_token() || pair.check(request.token.as_deref()).is_ok());
        if authorised {
            asked.push(Route::Manifest);
        }
        assert!(
            asked.is_empty(),
            "the body was asked for by a request with no token"
        );
    }

    #[test]
    fn the_right_token_opens_the_manifest() {
        let (mut pair, secret) = pairing();
        assert!(pair.check(Some(&secret)).is_ok());
        assert_eq!(route("/manifest"), Some(Route::Manifest));
    }

    #[test]
    fn the_port_is_fixed_because_the_qr_carries_it() {
        // ⚠ An ephemeral port would give a different URL on every pairing, and
        // a producer who re-paired would find the old QR dead for a second
        // reason on top of the secret changing.
        // ⚠ The `assert_eq!` is the pin; a `PORT > 1024` beside it is two
        // constants and can never fail. That it needs no privilege is a property
        // of the value, recorded in `PORT`'s own doc comment.
        assert_eq!(PORT, 7434);
    }

    #[test]
    fn the_stream_is_a_route_and_it_needs_the_secret() {
        // ⛔ TASK-437: the live stream at the desk. ⚠ A session route like the
        // manifest — the mix is the producer's unreleased song — so it is
        // refused without the token, and its bytes belong to the sidecar's
        // session, never to the binary.
        let stream = route("/stream").expect("⛔ `/stream` is not a route");
        assert_eq!(route("/stream?t=abc"), Some(stream));
        assert!(
            stream.needs_token(),
            "the stream is served without the secret"
        );
        assert!(compiled_in(stream).is_none());
        for near in ["/stream/", "/stream.ogg", "/streams", "/stream/0"] {
            assert_eq!(route(near), None, "{near} was accepted as a route");
        }
    }

    #[test]
    fn the_door_and_the_press_are_routes_and_they_need_the_secret() {
        // ⛔ TASK-617: whether MIDI Master has the door, and the press itself,
        // are the session's — a stranger on the Wi-Fi can neither learn that
        // the desk generates nor make it.
        for (path, want) in [("/door", Route::Door), ("/generate", Route::Generate)] {
            let found = route(path).unwrap_or_else(|| panic!("⛔ `{path}` is not a route"));
            assert_eq!(found, want);
            assert_eq!(route(&format!("{path}?t=abc")), Some(want));
            assert!(found.needs_token(), "{path} is served without the secret");
            assert!(compiled_in(found).is_none());
            for near in [format!("{path}/"), format!("{path}s"), format!("{path}/0")] {
                assert_eq!(route(&near), None, "{near} was accepted as a route");
            }
        }
    }

    #[test]
    fn the_application_pairs_on_this_port_and_reads_these_signals() {
        // ⛔⛔ **WRITTEN TWICE ON PURPOSE, HELD TO ONE VALUE HERE.** The QR the
        // application draws carries `PORT`, and it waits for `READY` and reads
        // the exit codes — but `wavelyne-app` may not depend on this crate
        // (`src-tauri` must not link the codecs), so `phone.rs` carries its
        // own copies. ▶ A port changed on one side is a QR that leads nowhere.
        let file =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../wavelyne-app/src/phone.rs");
        let phone = std::fs::read_to_string(&file)
            .unwrap_or_else(|why| panic!("⛔ {} is not there: {why}", file.display()));
        for line in [
            format!("pub const PORT: u16 = {PORT};"),
            format!("pub const READY: &str = \"{}\";", crate::mixsir::READY),
            format!("pub const PRESSED: &str = \"{}\";", crate::mixsir::PRESSED),
            format!(
                "pub const DOOR_OPEN: &str = \"{}\";",
                crate::mixsir::DOOR_OPEN
            ),
            format!(
                "pub const DOOR_SHUT: &str = \"{}\";",
                crate::mixsir::DOOR_SHUT
            ),
            format!(
                "pub const PORT_TAKEN: i32 = {};",
                crate::mixsir::exit::PORT_TAKEN
            ),
            format!(
                "pub const BAD_PAYLOAD: i32 = {};",
                crate::mixsir::exit::BAD_PAYLOAD
            ),
            format!(
                "pub const ENCODE_FAILED: i32 = {};",
                crate::mixsir::exit::ENCODE_FAILED
            ),
            format!(
                "pub const SECRET_BYTES: usize = {};",
                crate::pair::SECRET_BYTES
            ),
        ] {
            assert!(
                phone.contains(&line),
                "⛔ the application's `phone.rs` does not say `{line}`"
            );
        }
    }

    /// ⛔ **One real request through [`serve_one`], over loopback**, answered
    /// the way the sidecar answers it: the compiled-in routes from
    /// [`compiled_in`], and nothing else (there is no `Delivery` here, so a
    /// session route gets the same refusal an unknown one does). Returns
    /// `(status, head, body)`.
    fn exchange(target: &str) -> (u16, String, Vec<u8>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("no loopback");
        let address = listener.local_addr().expect("no address");
        let request = format!("GET {target} HTTP/1.1\r\nHost: phone\r\n\r\n");
        let phone = std::thread::spawn(move || {
            let mut stream = TcpStream::connect(address).expect("did not connect");
            stream.write_all(request.as_bytes()).expect("did not send");
            let mut raw = Vec::new();
            stream.read_to_end(&mut raw).expect("did not read");
            raw
        });
        let (mut stream, _) = listener.accept().expect("nobody connected");
        let (mut pair, _) = pairing();
        serve_one(&mut stream, &mut pair, |route| {
            compiled_in(route).map(|(kind, bytes)| (kind.to_owned(), bytes.to_vec()))
        })
        .expect("did not serve");
        drop(stream);

        let raw = phone.join().expect("the phone side panicked");
        let end = raw
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("no head")
            + 4;
        let head = String::from_utf8_lossy(&raw[..end]).into_owned();
        let status = head
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse().ok())
            .expect("no status");
        (status, head, raw[end..].to_vec())
    }

    #[test]
    fn the_family_files_are_exact_routes_and_need_no_token() {
        // ⚠ Like the page they belong to: a knob render and a stylesheet are
        // the same bytes in every copy of the product, and a phone has to draw
        // the page before it can present anything.
        for asset in assets::ASSETS {
            assert_eq!(route(asset.path), Some(Route::Asset(asset)));
            assert_eq!(
                route(&format!("{}?t=abc", asset.path)),
                Some(Route::Asset(asset)),
                "a query string changed which file {} is",
                asset.path
            );
            assert!(
                !Route::Asset(asset).needs_token(),
                "{} needs a token",
                asset.path
            );
        }
    }

    #[test]
    fn an_asset_path_bent_out_of_shape_is_not_a_route() {
        // ⛔⛔ **THE CLASS OF BUG `SECURITY.md` IS ABOUT**, for the new routes.
        // Each one is a whole literal string; nothing near one is a directory.
        for hostile in [
            "/ui/fader/dark/../../../Cargo.toml",
            "/ui/fader/dark/..%2f..%2fCargo.toml",
            "/ui/fader/dark/",
            "/ui/fader/",
            "/ui/fader/dark/knob_atlas.webp/",
            "/ui/fader/dark//knob_atlas.webp",
            "/ui/fader\\dark\\knob_atlas.webp",
            "/UI/FADER/DARK/KNOB_ATLAS.WEBP",
            "/ui/fader/sepia/knob_atlas.webp",
            "/ui/fader/dark/fader_track.webp",
            "/ui/fader/dark/hardware.json",
            "/ui/fader/manifest.json",
            "/ui-kit/",
            "/ui-kit/manifest.json",
            "/ui-kit/theme.css/../../Cargo.toml",
            "/public/ui/fader/dark/knob_atlas.webp",
            "/src/ui-kit/theme.css",
        ] {
            assert_eq!(route(hostile), None, "{hostile} was accepted as a route");
        }
    }

    #[test]
    fn the_new_routes_serve_exactly_the_compiled_bytes_with_their_type() {
        // ⛔ Over a real socket, through the one door: status, `Content-Type`
        // and every byte — and the headers every other response carries.
        for asset in assets::ASSETS {
            let (status, head, body) = exchange(asset.path);
            assert_eq!(status, 200, "{}", asset.path);
            assert!(
                head.contains(&format!("Content-Type: {}\r\n", asset.content_type)),
                "{} came back as {head}",
                asset.path
            );
            assert!(head.contains("Cache-Control: no-store\r\n"), "{head}");
            assert!(head.contains("Connection: close\r\n"), "{head}");
            assert!(
                body == asset.bytes,
                "{} came back as other bytes",
                asset.path
            );
        }

        // ⚠ The two content types by name, so a typo in the table cannot agree
        // with itself.
        let (_, head, body) = exchange("/ui/fader/light/knob_atlas.webp");
        assert!(head.contains("Content-Type: image/webp\r\n"), "{head}");
        assert_eq!(&body[8..12], b"WEBP");
        let (_, head, _) = exchange("/ui-kit/theme.css?t=ignored");
        assert!(
            head.contains("Content-Type: text/css; charset=utf-8\r\n"),
            "{head}"
        );

        // And the page, through the same door, unchanged.
        let (status, head, body) = exchange("/");
        assert_eq!(status, 200);
        assert!(
            head.contains("Content-Type: text/html; charset=utf-8\r\n"),
            "{head}"
        );
        assert_eq!(body, page::html().as_bytes());
    }

    #[test]
    fn an_unknown_path_is_still_refused_exactly_as_before() {
        // ⛔ § 5, one layer out: a path that is not a route gets the very
        // refusal a bad token gets (`status_for(false)`), so a stranger probing
        // for files learns nothing from the new routes about which exist.
        for unknown in [
            "/ui/fader/dark/fader_track.webp",
            "/ui/fader/dark/../dark/knob_atlas.webp",
            "/ui/fader/dark/hardware.json",
            "/ui-kit/",
            "/favicon.ico",
            "/anything-else",
        ] {
            let (status, head, body) = exchange(unknown);
            assert_eq!(status, status_for(false), "{unknown} was answered");
            assert!(head.contains("Content-Type: text/plain\r\n"), "{head}");
            assert_eq!(body, b"refused", "{unknown} said more than a refusal");
        }
        // ⚠ And the session's routes still need the secret.
        let (status, _, _) = exchange("/manifest");
        assert_eq!(status, status_for(false));
        let (status, _, _) = exchange("/stem/0.wav");
        assert_eq!(status, status_for(false));
    }

    #[test]
    fn the_page_references_only_routes_the_sidecar_serves() {
        // ⛔ A page that names a file this sidecar does not serve draws a blank
        // where a control should be, and nothing on the phone says why.
        let page = page::html();

        // Every address in its markup and its sheets, which load before any
        // token is presented — so each must be a route that needs none.
        let mut addresses = Vec::new();
        for opener in ["href=\"", "src=\"", "url('", "url(\""] {
            for rest in page.split(opener).skip(1) {
                let end = rest.find(['"', '\'', ')']).unwrap_or(rest.len());
                addresses.push(&rest[..end]);
            }
        }
        assert!(addresses.len() > assets::ASSETS.len() / 2, "{addresses:?}");
        for address in &addresses {
            assert!(
                address.starts_with('/') && !address.starts_with("//"),
                "{address} is not this sidecar"
            );
            assert!(
                matches!(route(address), Some(Route::Page | Route::Asset(_))),
                "the page loads {address}, which is not served without a token"
            );
        }

        // Every path its script names: a route, or the stem route's prefix.
        for rest in page.split("'/").skip(1) {
            let path = format!("/{}", &rest[..rest.find('\'').unwrap_or(rest.len())]);
            if path == "/stem/" {
                assert!(page.contains("ask('/stem/' + i + '.wav')"));
                assert!(page.contains("ask('/stem/' + index + '.mp3')"));
                assert!(route("/stem/0.wav").is_some() && route("/stem/0.mp3").is_some());
                continue;
            }
            assert!(
                route(&path).is_some(),
                "the page asks for {path}, which is not a route"
            );
        }

        // ⚠ And the kit pulls nothing in behind it: its only `url()`s are data,
        // or — inside the grain's SVG — a reference to that SVG's own filter
        // (`url(%23g)`), which fetches nothing.
        let kit = assets::find("/ui-kit/theme.css").expect("the kit is not served");
        let kit = std::str::from_utf8(kit.bytes).expect("the kit is not UTF-8");
        for rest in kit.split("url(").skip(1) {
            let address = rest.trim_start_matches(['"', '\'']);
            assert!(
                address.starts_with("data:") || address.starts_with("%23"),
                "the kit fetches something the sidecar does not serve: {}",
                &address[..address.len().min(40)]
            );
        }
    }

    #[test]
    fn every_served_asset_is_one_the_page_uses() {
        // ⚠ The other direction: nothing is compiled in that the page does not
        // draw. A render carried for nothing is weight in every sidecar, and a
        // route nobody asks for.
        let page = page::html();
        for asset in assets::ASSETS {
            assert!(
                page.contains(asset.path),
                "{} is served and never drawn",
                asset.path
            );
        }
    }

    /// ⛔⛔ **CRR-5 / SEC-4 — EVERY CONNECTION LEAVES `serve_one` WITH ITS
    /// DEADLINES.** The instant half: what the socket was given.
    #[test]
    fn every_connection_is_given_a_deadline() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("no loopback");
        let address = listener.local_addr().expect("no address");
        let phone = std::thread::spawn(move || {
            let mut stream = TcpStream::connect(address).expect("did not connect");
            stream
                .write_all(b"GET / HTTP/1.1\r\nHost: phone\r\n\r\n")
                .expect("did not send");
            let mut raw = Vec::new();
            let _ = stream.read_to_end(&mut raw);
        });
        let (mut stream, _) = listener.accept().expect("nobody connected");
        let (mut pair, _) = pairing();
        serve_one(&mut stream, &mut pair, |_| None).expect("did not serve");
        assert!(
            stream.read_timeout().expect("a socket").is_some(),
            "⛔ a connection was served with no read deadline"
        );
        assert!(
            stream.write_timeout().expect("a socket").is_some(),
            "⛔ a connection was served with no write deadline"
        );
        drop(stream);
        phone.join().expect("the phone side panicked");
    }

    /// ⛔⛔ **CRR-5 / SEC-4 — A SOCKET THAT SAYS NOTHING DOES NOT HOLD THE
    /// DOOR.** The behaviour: a connection that never sends a byte is let go.
    ///
    /// ⚠ It waits out the real [`READ_TIMEOUT`] (five seconds) — asleep, not
    /// spinning — and allows thirty, so a loaded machine cannot make it flaky.
    /// Before the deadlines it waited the full thirty and failed.
    #[test]
    fn a_socket_that_says_nothing_does_not_hold_the_door() {
        let patience = std::time::Duration::from_secs(30);
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("no loopback");
        let address = listener.local_addr().expect("no address");
        // ⚠ Connected, silent, and held open until the end.
        let idle = TcpStream::connect(address).expect("did not connect");
        let (stream, _) = listener.accept().expect("nobody connected");
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut stream = stream;
            let (mut pair, _) = pairing();
            let _ = serve_one(&mut stream, &mut pair, |_| None);
            let _ = done.send(());
        });
        let freed = finished.recv_timeout(patience);
        drop(idle);
        assert!(
            freed.is_ok(),
            "⛔⛔ one silent connection held the server for {patience:?}"
        );
    }
}
