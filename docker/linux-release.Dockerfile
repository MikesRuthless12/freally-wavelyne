# syntax=docker/dockerfile:1
# Freally Wavelyne — the Linux release build, reproducibly, on a Windows machine.
#
# ⚠ The line above is a parser directive, and it has to be the first line: the
# shared crates' fetch below needs a named build context and `RUN --mount`,
# which are BuildKit's (Dockerfile 1.4 and later).
#
# ⛔ WHY THIS EXISTS. Only Windows is available on the development machine, so
# the Linux half of REL-0.1.0 — AppImage and deb, built, launched and hashed —
# had no way to be verified before a push. GitHub CI can do it, but a push-and-
# wait cycle is a bad way to iterate on packaging, which fails in small,
# fiddly, platform-specific ways.
#
# ⛔ WHAT IT CANNOT DO, said plainly: **there is no sound card in a container.**
# Nothing here can answer a single row of the audio matrix in `Live-To-Do.md` —
# not latency, not recording, not hot-plug, not a meter moving. What it CAN
# answer is whether the packaged Linux application builds and starts at all,
# which is the class of defect Phase Gate 2 found three of.
#
# ⚠ The toolchain versions are read from `rust-toolchain.toml` and `.nvmrc`, so
# this image cannot drift from CI by having its own opinion.
#
# Build and run:  npm run release:linux
#
# ⛔ Not a plain `docker build`: `scripts/release-linux.mjs` checks out the
# shared crates on the host first and hands them in as the `mm` context (see the
# fetch below). The bundles and their hashes land in `out/`.

# ⚠ **What the fetch mounts when no `mm` context was given.** A
# `--build-context mm=…` replaces this stage outright, so with one it never
# builds; without one it is what the mount reads, and it stops the build with
# the command to use, not a `pull access denied for mm` from Docker Hub.
FROM ubuntu:22.04 AS mm
RUN echo "⛔ the shared crates come from a host checkout: build this image with npm run release:linux" >&2; exit 1

FROM ubuntu:22.04

ENV DEBIAN_FRONTEND=noninteractive \
    CARGO_TERM_COLOR=always \
    RUST_BACKTRACE=1

# ⚠ The same list the `ubuntu-latest` CI job installs, plus xvfb so the built
# binary can be started without a display. Keeping the two lists identical is
# why a failure here predicts a failure there.
RUN apt-get update && apt-get install -y --no-install-recommends \
      build-essential curl ca-certificates git file \
      libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf \
      libasound2-dev libgtk-3-dev \
      libssl-dev pkg-config \
      xvfb fuse libfuse2 desktop-file-utils \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /src

# ⛔ The toolchain files are copied FIRST and on their own, so changing a source
# file does not invalidate the layer that installed a compiler.
COPY rust-toolchain.toml .nvmrc ./

# ⚠ rustup reads `rust-toolchain.toml` itself — the version is not repeated
# here, because a second opinion about which compiler this project uses is
# exactly what that file exists to prevent.
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --no-modify-path --default-toolchain none
ENV PATH="/root/.cargo/bin:${PATH}"
RUN rustup show active-toolchain && rustc --version

# ⚠ Likewise `.nvmrc` — the Node version is read, not restated.
RUN NODE_VERSION="$(tr -d 'v \n\r' < .nvmrc)" \
    && curl --proto '=https' --tlsv1.2 -sSfL \
         "https://nodejs.org/dist/v${NODE_VERSION}/node-v${NODE_VERSION}-linux-x64.tar.xz" \
         -o /tmp/node.tar.xz \
    && mkdir -p /opt/node \
    && tar -xJf /tmp/node.tar.xz -C /opt/node --strip-components=1 \
    && rm /tmp/node.tar.xz
ENV PATH="/opt/node/bin:${PATH}"
RUN node --version && npm --version

# ⚠ Dependencies before sources, so an edit to a component does not re-run
# `npm ci` or re-download the crate index.
COPY package.json package-lock.json ./
RUN npm ci

# ⚠ **Every workspace member, or none of them.** `cargo fetch` reads the whole
# workspace manifest, so copying a subset fails on the first member that is
# missing — the first version of this file copied only `crates/` and
# `src-tauri/` and died on exactly that.
#
# ⛔⛔ **AND THE LIST DRIFTED ANYWAY, WHICH IS THE FAILURE THE COMMENT ABOVE
# WAS WRITTEN ABOUT.** ▶ It copied `engine/`, which was removed from the tree,
# and did **not** copy `factory/`, which is a member — so the documented Linux
# release path could not build at all. It failed at `COPY engine`, before
# `cargo fetch` could reach the missing member and say something useful.
#
# ⚠ **The list below covers every folder `[workspace] members` in `Cargo.toml`
# names.** `COPY . .` further down comes after the fetch, so it carries nothing
# the fetch can read. ⛔ Adding a member under a new top-level folder means
# adding a line here, and `scripts/release-linux.test.mjs` fails until it is
# (code review, 2026-10-28): it maps every member to its folder, and every
# folder copied here to the tree, so neither drift above can happen silently.
#
# ⚠ **2026-10-28 (TASK-312): `synth/` and `factory/` are gone** — the synth and
# the factory library are Freally MIDI Master's, fetched by tag like the other
# shared crates — **and `tools/` is new**: `tools/drumsynth` and
# `tools/listensynth` became members in Phase M1 (TASK-318) and were never
# added here, so `cargo fetch` would have died on them.
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY src-tauri ./src-tauri
COPY tools ./tools

# ⛔⛔ **THE SHARED CRATES COME FROM THE HOST'S CHECKOUT, NEVER FROM GITHUB**
# (code review, 2026-10-28). `freally-extract`, `engine`, `freally-library`,
# `synth` and, since M2's TASK-367, `freally-drag` are git dependencies on
# Freally MIDI Master's private repository, and
# a clone from inside a build fails to authenticate. That is right: nothing in
# an image may hold a credential, and a layer keeps whatever a step was given.
# ▶ So it is `ci-linux.mjs`'s way: `scripts/release-linux.mjs` clones the
# pinned tag on the host (`sharedCheckout`, `scripts/lib/shared-crates.mjs`)
# and passes its `.git` as the `mm` context; this step alone mounts it,
# read-only, and git's `insteadOf` sends cargo's fetch of the repository's URL
# there. ⚠ The git CLI does the fetch (`CARGO_NET_GIT_FETCH_WITH_CLI`), because
# it is the one that applies `insteadOf`. ⚠ `Cargo.lock` is untouched: the
# commit it pins is the commit cargo checks out, and the build at run time
# finds it already fetched. ⚠ `freally-drag` brings three PUBLIC git sources of
# its own on Windows' side of the graph (the owner's nih-plug fork,
# RustAudio/baseview, micahrj/clap-sys; `deny.toml`, owner 2026-10-30), and
# those are fetched from GitHub like any crate, with no credential to hold.
# ▶ Since TASK-1340.9 (2026-12-04) the crates are in the tree, the URL is empty and
# there is nothing to redirect: ⛔ an empty `insteadOf` would match EVERY url, so it
# is written only when there is one.
ARG WAVELYNE_MM_GIT
RUN --mount=type=bind,from=mm,target=/mm \
    if [ -n "$WAVELYNE_MM_GIT" ]; then \
      git config --global --add safe.directory /mm \
      && git config --global url."file:///mm".insteadOf "$WAVELYNE_MM_GIT"; \
    fi \
    && CARGO_NET_GIT_FETCH_WITH_CLI=true cargo fetch

COPY . .

COPY docker/linux-release.sh /usr/local/bin/linux-release
RUN chmod +x /usr/local/bin/linux-release

CMD ["/usr/local/bin/linux-release"]
