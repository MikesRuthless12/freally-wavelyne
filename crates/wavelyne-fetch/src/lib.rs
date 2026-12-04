//! # `wavelyne-fetch`
//!
//! ⛔⛔ **THE ONE DOOR A FILE THE PRODUCER ASKED FOR IS FETCHED THROUGH** — TASK-868 (a
//! headphone's correction curve), and the door TASK-872's Downloads will use.
//!
//! ▶ Charter rule 3 is that nothing phones home. The owner's answer of 2026-11-14 (TASK-800 (j))
//! gave it one opt-in exception for a download the producer asks for: *off until the producer
//! turns it on in Settings; nothing else touches the network*. This crate is that exception's
//! whole surface, kept in one place so it can be read in one sitting.
//!
//! ## ⛔ What bounds it, and where
//!
//! | Rule | Enforced by |
//! |---|---|
//! | **Only the hosts this file names** | [`HOSTS`], checked by [`check`] before a socket exists |
//! | **HTTPS, and nothing but a plain address** | [`check`]: no other scheme, no port, no name or password, no query, no fragment |
//! | **Never somewhere else by a redirect** | no redirect is followed: an answer that points elsewhere is a refusal |
//! | **Never more than was asked for** | the caller's byte cap, held while the body arrives and never above [`MOST_BYTES`] |
//! | **Never for ever** | [`TIMEOUT`] |
//!
//! ⛔ **Whether a fetch may happen at all is NOT decided here.** That is the caller's policy,
//! which reads the stored preference and names the address itself
//! (`wavelyne_app::headphones::may_fetch` and `model_url`): this crate has no opinion a page
//! could talk it out of, and no address it will open that is not on its list.
//!
//! ⚠ Nothing about the machine, the user or the project goes with a request: it is a GET, with
//! no body, no cookie and no query, for a static file.

use std::time::Duration;

/// ⛔ **Every host this door opens**, exactly as written.
///
/// - `raw.githubusercontent.com` — the open AutoEq project's published headphone curves
///   (TASK-868).
pub const HOSTS: &[&str] = &["raw.githubusercontent.com"];

/// ⛔ **The most any fetch may bring back**, whatever a caller asks for: a megabyte.
pub const MOST_BYTES: usize = 1024 * 1024;

/// ⛔ **How long a fetch may take**, from the first byte sent to the last received.
pub const TIMEOUT: Duration = Duration::from_secs(20);

/// Why a fetch did not bring back what was asked for.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum FetchError {
    /// The address is not one this door opens — see [`check`].
    #[error("this address is not one that may be fetched")]
    NotAllowed,
    /// The server answered with something other than the file (a redirect counts: none is
    /// followed).
    #[error("the server answered {0}")]
    Status(u16),
    /// The file is larger than was asked for.
    #[error("the file is larger than expected")]
    TooLarge,
    /// The file is not text.
    #[error("the file is not text")]
    NotText,
    /// It took longer than [`TIMEOUT`].
    #[error("the server took too long to answer")]
    TimedOut,
    /// The connection could not be made, or broke.
    #[error("the connection failed")]
    Connection,
}

/// ⛔⛔ **IS THIS AN ADDRESS THE DOOR OPENS?** — answered from the address alone, before any
/// socket: HTTPS, a host on [`HOSTS`] exactly, and nothing else in it but a path.
///
/// ⚠ Parsed, never matched as text: `https://raw.githubusercontent.com@elsewhere.example/` and
/// `https://raw.githubusercontent.com.elsewhere.example/` both START with an allowed name and
/// neither goes there.
///
/// # Errors
///
/// [`FetchError::NotAllowed`] for anything else.
pub fn check(url: &str) -> Result<reqwest::Url, FetchError> {
    let parsed = reqwest::Url::parse(url).map_err(|_| FetchError::NotAllowed)?;
    let plain = parsed.scheme() == "https"
        && parsed.host_str().is_some_and(|host| HOSTS.contains(&host))
        && parsed.port().is_none()
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.query().is_none()
        && parsed.fragment().is_none();
    if plain {
        Ok(parsed)
    } else {
        Err(FetchError::NotAllowed)
    }
}

/// How a failed request is told to the caller: timed out, or could not connect.
fn failed(error: &reqwest::Error) -> FetchError {
    if error.is_timeout() {
        FetchError::TimedOut
    } else {
        FetchError::Connection
    }
}

/// ⛔⛔ **FETCH A TEXT FILE** from an address [`check`] allows, of at most `most` bytes.
///
/// ⚠ One GET. No redirect is followed, no cookie is kept, and the client is built for this one
/// request and dropped with it. The body is counted as it arrives, so a server that says it is
/// small and is not is cut off at `most`, never read to its end.
///
/// # Errors
///
/// A [`FetchError`]: the address is not allowed, the answer was not `200`, the file was too
/// large or not text, or the connection failed or timed out.
pub async fn get_text(url: &str, most: usize) -> Result<String, FetchError> {
    let address = check(url)?;
    let most = most.min(MOST_BYTES);
    // ⚠ The same TLS the updater uses, set up the same way: `reqwest` is linked without a
    // crypto provider, and `ring` is installed once for the process if nothing has been.
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    let client = reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(TIMEOUT)
        .user_agent("Wavelyne")
        .build()
        .map_err(|_| FetchError::Connection)?;
    let mut response = client
        .get(address)
        .send()
        .await
        .map_err(|error| failed(&error))?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(FetchError::Status(status));
    }
    let most_said = u64::try_from(most).unwrap_or(u64::MAX);
    if response
        .content_length()
        .is_some_and(|length| length > most_said)
    {
        return Err(FetchError::TooLarge);
    }
    let mut body: Vec<u8> = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| failed(&error))? {
        if body.len() + chunk.len() > most {
            return Err(FetchError::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    String::from_utf8(body).map_err(|_| FetchError::NotText)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ **The hosts, pinned**: adding one is a decision, and this is where it is seen.
    #[test]
    fn the_door_opens_one_host() {
        assert_eq!(HOSTS, &["raw.githubusercontent.com"]);
        assert_eq!(MOST_BYTES, 1024 * 1024);
        assert_eq!(TIMEOUT, Duration::from_secs(20));
    }

    #[test]
    fn a_plain_https_address_on_the_list_is_allowed() {
        for url in [
            "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/0123abcd/results/a/b.txt",
            "https://raw.githubusercontent.com/a/b/c/Some%20Model%20%28earpads%29/x%20y.txt",
            "HTTPS://RAW.GITHUBUSERCONTENT.COM/a/b.txt",
        ] {
            let address = check(url).expect("allowed");
            assert_eq!(address.host_str(), Some("raw.githubusercontent.com"));
            assert_eq!(address.scheme(), "https");
        }
    }

    /// ⛔⛔ **EVERYTHING ELSE IS REFUSED, BEFORE A SOCKET EXISTS** — another scheme, another
    /// host however it is dressed, a port, a name, a query, a fragment, and what is not an
    /// address at all.
    #[test]
    fn everything_else_is_refused() {
        for url in [
            "http://raw.githubusercontent.com/a/b.txt",
            "ftp://raw.githubusercontent.com/a/b.txt",
            "file:///C:/Windows/win.ini",
            "https://example.com/a/b.txt",
            "https://github.com/jaakkopasanen/AutoEq",
            "https://api.github.com/repos/x/y",
            "https://raw.githubusercontent.com.example.com/a/b.txt",
            "https://raw.githubusercontent.com@example.com/a/b.txt",
            "https://user:secret@raw.githubusercontent.com/a/b.txt",
            "https://user@raw.githubusercontent.com/a/b.txt",
            "https://example.com/raw.githubusercontent.com/a.txt",
            "https://raw.githubusercontent.com:8443/a/b.txt",
            "https://raw.githubusercontent.com/a/b.txt?token=1",
            "https://raw.githubusercontent.com/a/b.txt#top",
            "https://127.0.0.1/a.txt",
            "https://localhost/a.txt",
            "https://[::1]/a.txt",
            "//raw.githubusercontent.com/a/b.txt",
            "raw.githubusercontent.com/a/b.txt",
            "",
            "not an address",
        ] {
            assert_eq!(check(url), Err(FetchError::NotAllowed), "{url}");
        }
    }

    /// A future polled once: enough for a refusal, which is answered before anything is
    /// awaited.
    fn once<F: core::future::Future>(future: F) -> core::task::Poll<F::Output> {
        let mut future = core::pin::pin!(future);
        future.as_mut().poll(&mut core::task::Context::from_waker(
            std::task::Waker::noop(),
        ))
    }

    /// ⛔ **A refused address never reaches the network**: the answer is there at the first
    /// poll, with no runtime and no socket.
    #[test]
    fn a_refused_address_is_answered_without_a_socket() {
        for url in [
            "http://raw.githubusercontent.com/a.txt",
            "https://example.com/a.txt",
        ] {
            assert_eq!(
                once(get_text(url, 1_000)),
                core::task::Poll::Ready(Err(FetchError::NotAllowed)),
                "{url}"
            );
        }
    }
}
