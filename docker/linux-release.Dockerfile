# Freally Wavelyne — the Linux release build, reproducibly, on a Windows machine.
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
# Build:  docker build -f docker/linux-release.Dockerfile -t wavelyne-linux .
# Run:    docker run --rm -v "$PWD/out:/out" wavelyne-linux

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
# ⚠ **The list below is `[workspace] members` in `Cargo.toml`**, less the ones
# that arrive with `COPY . .` further down. Adding a member means adding a line
# here, and there is no gate that can notice — which is why this comment names
# the file to check.
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY src-tauri ./src-tauri
COPY synth ./synth
COPY factory ./factory
RUN cargo fetch

COPY . .

COPY docker/linux-release.sh /usr/local/bin/linux-release
RUN chmod +x /usr/local/bin/linux-release

CMD ["/usr/local/bin/linux-release"]
