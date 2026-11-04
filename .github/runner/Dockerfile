# ⛔⛔ **THE SELF-HOSTED LINUX RUNNER, AS AN IMAGE.**
#
# ▶ Owner instruction, 2026-09-02: *"i want to ensure that i can keep my CI Local
# and ensure that we test the CI Local with Linux and if i can do them serially
# ... to see if my machine can keep up with it"*.
#
# ⚠ **This exists to be MEASURED, not assumed.** `gates · linux` runs on a hosted
# runner today for ~20 billed minutes a push. Whether it should move here is a
# question about one machine's 16 GB, and the only honest way to answer it is to
# build the thing and time it.
#
# ## ⛔ WHY AN IMAGE RATHER THAN A WSL DISTRO
#
# ⚠ Docker Desktop is already installed with the WSL2 backend, so the VM exists
# either way. What an image buys is **the environment being a file** — the same
# argument `rust-toolchain.toml` makes for the compiler. ⛔ A hand-installed
# Ubuntu accumulates whatever its owner apt-got at 2am, which is precisely the
# `externalBin` failure mode this project has already been bitten by: a gate that
# passes because of something a previous command left behind.
#
# ## ⚠ THE MEMORY CEILING IS THE WHOLE PROBLEM, AND IT HAS NOW BEEN MEASURED
#
# The host has **16 GB** and WSL2 takes half by default. ⛔ `nproc` reports **32**
# in here regardless, and a Rust build that believes it will run 32 codegen units
# in 8 GB gets OOM-killed at link time — a job that dies with no error message,
# which is the most expensive kind of failure to read.
#
# ▶ **Measured on the owner's sibling project, 2026-09-02**, same machine, same
# image shape, `--memory=7g --cpus=12`:
#
# | | |
# |---|---|
# | Peak memory, full Linux build | **5.03 GiB** of the 7 GiB cap |
# | Headroom | 1.97 GiB |
# | CPU | 765% average, 1207% peak of 12 allocated |
#
# ⚠ **So 7 GB is well-sized and serial is comfortable** — one build at ~5 GB on a
# 16 GB host leaves ~11 GB for Windows, an editor and a DAW, with no swapping.
# ⛔ **Parallel is what does not fit**: 5 GB Linux + 5–6 GB Windows + 3–4 GB for
# Windows itself lands at 14–15 of 16, leaving the owner nothing. Run them
# **serially** — `npm run ci:all` does.
#
# ⚠⚠ **That 5.03 GiB is the SIBLING project's number, not this one's.** Wavelyne's
# workspace is larger — twelve crates, two tools and MIDI Master's shared crates
# by tag (the vendored `synth/` and `factory/` left with TASK-312) — so treat 7 GB as
# a validated starting point rather than a proven ceiling *here*, and re-measure
# on the first full run. `CARGO_BUILD_JOBS` below is the knob if it OOMs.

FROM ubuntu:24.04

# ⛔ Pinned, and the checksum is verified before anything is executed — the same
# rule `ci.yml` applies to `cargo-deny`. A release asset can be replaced in
# place; a checksum cannot.
ARG RUNNER_VERSION=2.337.0
ARG RUNNER_SHA256=70920811a4f8ad4328818682bca5c6469c1c942fab52448868071d0063816613
# ⚠ Must match `.nvmrc` and `rust-toolchain.toml`. A runner that disagrees with
# the repository about which compiler this project uses is a second opinion, and
# the two would diverge on the day one of them moved.
ARG NODE_VERSION=22.12.0
ARG RUST_VERSION=1.97.1

ENV DEBIAN_FRONTEND=noninteractive

# ⛔⛔ **THE RECIPE'S OWN FINGERPRINT, SO A STALE IMAGE CANNOT BE USED SILENTLY.**
#
# ▶ `ci-linux.mjs` hashes this file and `entrypoint.sh`, passes the digest in
# here, and refuses to run an image whose label does not match. ⚠ **This exists
# because the absence of it already cost a run**: on 2026-09-02 `rsync` was added
# to the `apt-get` line above, the image was two hours old, and the script only
# checked whether an image *existed* — so the Linux gates ran against an
# environment that predated the change and died with `rsync: command not found`.
#
# ⛔ That is the `externalBin` defect wearing a different hat: **a build that
# depends on what some earlier command left behind is not this build.**
ARG RECIPE_SHA=unknown
LABEL wavelyne.recipe="${RECIPE_SHA}"

# ⛔ The Tauri Linux build inputs, identical to the `apt-get` line in `ci.yml`'s
# `gates · linux`. ⚠ If one list changes the other must, and the drift shows up
# as a link error rather than a diff — so they are commented as a pair.
RUN apt-get update && apt-get install -y --no-install-recommends \
      libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf \
      libasound2-dev libgtk-3-dev \
      build-essential curl git ca-certificates xz-utils sudo jq \
      `# ⚠ rsync: how the working tree crosses into the volume. See ci-linux.mjs` \
      rsync \
    && rm -rf /var/lib/apt/lists/*

# ⛔ **The runner refuses to execute as root** unless RUNNER_ALLOW_RUNASROOT is
# set, and setting it would be defeating a safety check rather than satisfying
# one. ⚠ `ubuntu` already exists as uid 1000 on this base image, so it is renamed
# rather than created.
RUN usermod -l runner -d /home/runner -m ubuntu \
    && groupmod -n runner ubuntu \
    && echo 'runner ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/runner

USER runner
WORKDIR /home/runner

# ── Node ──────────────────────────────────────────────────────────────────────
# ⚠ The official tarball rather than a distribution package: Ubuntu's `nodejs` is
# a different version on every release, and `.nvmrc` names one.
RUN curl -fsSL "https://nodejs.org/dist/v${NODE_VERSION}/node-v${NODE_VERSION}-linux-x64.tar.xz" -o /tmp/node.tar.xz \
    && sudo tar -xJf /tmp/node.tar.xz -C /usr/local --strip-components=1 \
    && rm /tmp/node.tar.xz \
    && node --version && npm --version

# ── Rust ──────────────────────────────────────────────────────────────────────
# ⚠ Pre-installed so the first job does not pay for it. `rust-toolchain.toml`
# still governs: if it names something else, cargo fetches that instead and this
# layer was only a warm start.
ENV PATH=/home/runner/.cargo/bin:$PATH
#
# ⚠ `--component` takes ONE argument and must be repeated. `--component rustfmt
# clippy` makes rustup-init reject `clippy` as a stray positional:
#     error: unexpected argument 'clippy' found
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --no-modify-path --profile minimal \
        --default-toolchain "${RUST_VERSION}" \
        --component rustfmt --component clippy \
    && rustc --version && cargo --version

# ── The runner ────────────────────────────────────────────────────────────────
RUN curl -fsSL -o /tmp/runner.tar.gz \
      "https://github.com/actions/runner/releases/download/v${RUNNER_VERSION}/actions-runner-linux-x64-${RUNNER_VERSION}.tar.gz" \
    && echo "${RUNNER_SHA256}  /tmp/runner.tar.gz" | sha256sum --check --status \
    && mkdir -p /home/runner/actions-runner \
    && tar -xzf /tmp/runner.tar.gz -C /home/runner/actions-runner \
    && rm /tmp/runner.tar.gz \
    && sudo /home/runner/actions-runner/bin/installdependencies.sh

# ⛔⛔ **THE KNOB, AND THE ONE TO TURN DOWN FIRST IF THIS OOMs.**
#
# ⚠ Eight, against the **12 CPUs** the run recipe allocates — not the 32 `nproc`
# reports, which is the WSL2 VM's view of the host and has nothing to do with
# this container's cgroup. ▶ Sized from the sibling project's 5.03 GiB peak in a
# 7 GB cap (see the header); more jobs means more concurrent codegen units means
# more resident memory, and the link step is the hungriest moment in the build.
#
# ⛔ **An OOM kill here looks like a job that failed with no error at all.** If
# that happens, lower this before doubting anything else.
ENV CARGO_BUILD_JOBS=8
# ⚠ Same reasoning as `ci.yml`: incremental state on a CI runner is written,
# cached and never read.
ENV CARGO_INCREMENTAL=0
ENV CARGO_PROFILE_DEV_DEBUG=0
# ⚠ TASK-400C gave `[profile.test]` its own `debug = "line-tables-only"`, which
# beats the dev profile's setting above; CI's test builds carry no debug info
# either (425.2 HR5, with `ci.yml`'s `CARGO_PROFILE_TEST_DEBUG`).
ENV CARGO_PROFILE_TEST_DEBUG=0
ENV CARGO_TERM_COLOR=always
ENV RUST_BACKTRACE=1

# ⛔⛔ **`/work` MUST EXIST HERE, OWNED BY `runner`, BEFORE ANYTHING MOUNTS ON IT.**
#
# ▶ Docker seeds a **new, empty** named volume from whatever the image has at the
# mount point — including its ownership. ⚠ If the directory does not exist in the
# image, Docker creates it **root-owned**, and a container running as `runner`
# then cannot write a single file into its own work tree:
#
#     rsync: [receiver] mkstemp "/work/.package.json.QN41ZH" failed: Permission denied (13)
#
# ⛔ That is what happened on 2026-09-02, first run. ⚠ This line fixes it only for
# volumes created *after* it — an existing root-owned volume stays broken, which
# is why `ci-linux.mjs`'s recipe also chowns the mount point on the way in.
RUN sudo mkdir -p /work && sudo chown runner:runner /work

# ⛔⛔ **PLAYWRIGHT'S BROWSER CACHE, FOR THE SAME REASON AS `/work` ABOVE.**
#
# ▶ The `e2e` and `sweep` gates launch Chromium. ⚠ **The container had no browser
# on the first Linux run** and both gates failed with *"Executable doesn't exist
# at /home/runner/.cache/ms-playwright/…"* — 17 of 19 green and two red for a
# missing download.
#
# ⛔ **The browser is NOT baked into this image, deliberately.** Its version is
# decided by `@playwright/test` in `package.json`, and an image that pinned one
# would silently disagree the day that dependency moved — testing against a
# browser the project no longer uses. ⚠ So the *directory* is declared here (so a
# named volume mounted on it is owned by `runner`) and `ci-linux.mjs` runs
# `playwright install` after `npm ci`, where the version is knowable. It is a
# no-op once the volume is warm.
RUN mkdir -p /home/runner/.cache/ms-playwright

# ⛔⛔ **CARGO'S REGISTRY, WHICH `target/` IN THE WORK VOLUME DOES *NOT* COVER.**
#
# ▶ `/work` holds `target/` and `node_modules/`, so a second run compiles nothing
# it already compiled. ⚠ But the **downloaded crate index and sources** live in
# `$CARGO_HOME`, which is in this image's own filesystem — thrown away with the
# container every single run. Every log said `Downloading crates ...` again.
#
# ⚠ Declared here so a named volume mounted on it is owned by `runner` rather
# than root — **the same lesson as `/work`**, which has already cost one run.
#
# ⛔ Kept as a **separate volume** from `/work` on purpose: wiping the build tree
# to force a genuinely cold checkout must not also discard a crate registry that
# has nothing to do with this project's own code.
RUN mkdir -p /home/runner/.cargo/registry /home/runner/.cargo/git

COPY --chown=runner:runner entrypoint.sh /home/runner/entrypoint.sh
RUN chmod +x /home/runner/entrypoint.sh

ENTRYPOINT ["/home/runner/entrypoint.sh"]
