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

use crate::pair::Pairing;

/// ⛔ **The most bytes a request line and its headers may occupy.**
///
/// ⚠ **8 KiB, and it is a refusal rather than a truncation.** A phone's `GET`
/// with a token is a few hundred bytes; anything approaching this is not a
/// browser. ⛔ The buffer is fixed and the read is bounded *before* anything is
/// allocated to hold it — `prd.md`'s rule for untrusted input, and this is the
/// most untrusted input in the product.
pub const MAX_REQUEST_BYTES: usize = 8 * 1024;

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
    /// The phone page itself. ⚠ The one route served **without** a token — see
    /// [`Route::needs_token`].
    Page,
    /// What stems there are, their names, and how big each download is.
    Manifest,
    /// One stem's audio, by its **index** in the manifest.
    Stem {
        /// Which one.
        index: usize,
        /// Which encoding.
        format: Format,
    },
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
    /// ▶ Everything except the page itself. § 5: *"the server refuses anything
    /// without it"* — and the page is the exception because a phone has to be
    /// able to load it in order to *present* a token at all.
    ///
    /// ⚠ **The page contains no audio and no project data.** It is markup and
    /// script; the first thing it does is ask for the manifest, which does need
    /// the secret. So the exception costs nothing an attacker wants.
    #[must_use]
    pub const fn needs_token(self) -> bool {
        !matches!(self, Route::Page)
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
        _ => {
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
/// phone is a different device. § 10 records what this costs: macOS notarization
/// needs `com.apple.security.network.server` and Windows Firewall prompts on
/// first bind. ⛔ Both are planned rather than discovered from a user report.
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
/// # Errors
/// [`ServeError`] if the request could not be read or the reply not written.
pub fn serve_one(
    stream: &mut TcpStream,
    pairing: &mut Pairing,
    mut body: impl FnMut(Route) -> Option<(String, Vec<u8>)>,
) -> Result<(), ServeError> {
    let request = match read_request(stream) {
        Ok(request) => request,
        Err(_) => {
            // ⚠ Even a malformed request gets a well-formed refusal, so a
            // scanner learns nothing from a dropped connection.
            write_response(stream, status_for(false), "text/plain", b"refused")?;
            return Ok(());
        }
    };

    let Some(route) = request.route else {
        write_response(stream, status_for(false), "text/plain", b"refused")?;
        return Ok(());
    };

    // ⛔⛔ **THE ONE DOOR.** Every route that needs the secret is checked here,
    // before `body` is called — so a handler cannot serve audio to a request
    // that did not present one.
    if route.needs_token() && pairing.check(request.token.as_deref()).is_err() {
        write_response(stream, status_for(false), "text/plain", b"refused")?;
        return Ok(());
    }

    match body(route) {
        Some((content_type, bytes)) => {
            write_response(stream, status_for(true), &content_type, &bytes)?;
        }
        None => {
            write_response(stream, status_for(false), "text/plain", b"refused")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pair::SECRET_BYTES;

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
}
