# Security Policy

## Reporting a vulnerability

Email **freallyproducts@gmail.com** with `[SECURITY]` in the subject. Please do not
open a public issue for a vulnerability.

Include what you can: what you did, what happened, the build you were running,
your operating system, and a proof of concept if you have one. You will get an
acknowledgement within 72 hours and an assessment within seven days.

## What is in scope

Freally Ronin parses untrusted input in seven places, and all seven are in
scope:

| Surface | Why it matters |
|---|---|
| **`.ronin` project files** | Arrive by download, by message, from a collaborator. ⚠ **Built and in scope from `v0.2.0`.** The reader never allocates from a length that came out of the file — it parses into slices of the bytes it was given — and every span is checked with `checked_add` against the real file length before anything reads it |
| **The crash-recovery journal** | A sidecar on disk beside your projects, so it is untrusted for the same reasons. ⚠ A journal that ends mid-record is *expected* rather than corrupt: that is what a crash looks like |
| **Audio files you import** | ⚠ **In scope from `v0.2.0`.** A `.wav` dragged in or picked from a folder was written by somebody else's software, and every length in its header is their number. ⛔ The reader never allocates from one: it walks the file in a fixed buffer, refuses a chunk that claims more bytes than the file holds, and errors rather than panicking on every shape a corrupt file can take. A `data` chunk that runs past the end is **clamped** rather than refused, because that is what an interrupted recording looks like and the audio that is there is still worth having |
| **Plugin state blobs** | Written by third-party plugins, restored by us |
| **Recipe strings** | Pasted from Discord by design |
| **Room codes** | Pasted from anywhere |
| **Peer messages** | Sent by another person over the internet, in real time |
| **The command line** | ⚠ **In scope from `v0.2.0`.** Double-clicking a `.ronin` hands Ronin a path, and so does anything else that can launch a process. ⛔ It is accepted the same way a picker's result is — the operating system launching Ronin with a path *is* somebody choosing that file — and the path is then recorded, so the rule below about paths from the interface still holds. Anything that is not an existing file with the right extension is ignored rather than guessed at |

Also in scope: the shared File Explorer's path handling, the plugin sandbox
boundary, the auto-updater's signature verification, and anything that causes
Ronin to make a network request the user did not initiate.

⚠ **The webview is a boundary too, and it is treated as one.** Ronin's interface
runs in a WebView with a strict CSP and no remote content, but a command it can
call is a command that must not be persuaded to do something the person at the
keyboard did not ask for. ⛔ **So a file path that arrives from the interface is
only ever accepted if Ronin already has a record of it** — the open project, a
row in the recent list, or the one just chosen in a native dialog. Anything else
has to come through the file picker, because a page can pass any string and
cannot pick a file for somebody.

⚠ **A save writes beside your project, never through something already there.**
The temporary file carries a random name and is created with `O_EXCL`, so a
symbolic link planted where it would go is refused rather than followed — which
matters when projects live on a shared drive, a synced folder, or any directory
somebody else can write to.

## What is not a vulnerability

- **A room code reveals the host's public IP address.** This is inherent — the
  code *is* the connection offer, and that is what makes the feature serverless.
  It is why the UI labels a code as a secret at every copy point.
- **Roughly one peer pair in ten cannot connect.** No TURN relay is shipped. This
  is a documented limitation, not a defect.
- **Binaries may be unsigned**, so Windows SmartScreen and macOS Gatekeeper will
  warn. ⚠ Open question — a certificate costs money and Ronin has a $0 running
  cost by design. Every rung's release notes carry the exact click-through
  steps, and the decision is recorded rather than deferred silently.
- **A third-party plugin misbehaving inside its sandbox.** Report it to us anyway
  if it escapes the sandbox — that part *is* in scope.

## Our commitments

- **No telemetry, no analytics, no automatic crash reporting.** A crash report is
  written locally, shown to you in full, and leaves your machine only if you
  choose to send it. ⚠ Implemented since the shell, not merely promised: reports
  live in your own application-data folder, the newest twenty are kept, and
  **every absolute path and every IP address is removed before the file is
  written** — so a report never carries your user name, a project name or a
  peer's address. *Open a pre-filled issue* hands a URL to **your browser**;
  Ronin itself makes no request. `docs/runbooks/crash.md` says exactly what a
  report contains.
- **No part of Ronin can reach an HTTP client except the collaboration crate**,
  and a build gate enforces it by walking the dependency graph rather than by
  searching for names. ⚠ Said precisely, because it is checkable: the Tauri
  application framework links an HTTP library into every application built with
  it, for its own internal asset handling. Nothing in Ronin can reach it and it
  is not used to contact anything — and `scripts/check-denylist.mjs` cuts
  exactly that one edge and then fails if **any other** client is reachable, so
  the exemption cannot quietly widen.
- **No AI or ML runtime, model file or inference crate is in the dependency
  graph**, and a build gate enforces that too.
- **No GPL or LGPL dependency** — `cargo deny` fails the build rather than
  warning.
- **Every length prefix is bounds-checked before it reaches an allocator.** A
  hostile file must error; it must never abort the process.
- **Every downloaded executable in CI is pinned to a release *and* checked
  against a SHA256.** A tag can be moved and a release asset can be replaced in
  place; a checksum cannot.
- ⚠ **One thing that claim does *not* cover, said here rather than left to be
  discovered:** the Windows installer uses Tauri's `downloadBootstrapper` mode,
  so on a machine without the Edge WebView2 runtime it downloads Microsoft's
  bootstrapper over HTTPS from `go.microsoft.com` at install time. That is
  Microsoft's own installer, on Microsoft's own transport, and it is Tauri's
  default — but it is not pinned by us, and "every downloaded executable" would
  be an overstatement if this paragraph were not here. The alternatives are a
  ~150 MB offline installer or an embedded bootstrapper, and neither is worth it
  before `v1.0.0`.

## Supported versions

Until `v1.0.0`, only the tip of `main` is supported. After `v1.0.0`, the latest
release is supported.
