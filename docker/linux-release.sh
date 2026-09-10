#!/usr/bin/env bash
#
# Build the Linux bundles, prove the packaged binary starts, and hash what came
# out. ⚠ Runs inside the container from `linux-release.Dockerfile`.
#
# ⛔ **This cannot answer the audio matrix.** There is no sound card in a
# container, so latency, recording, hot-plug and a meter moving all remain
# untested by anything here. What it proves is narrower and still worth having:
# the Linux application builds, packages, and does not die on startup.
set -euo pipefail

BINARY=target/release/freally-wavelyne
OUT=${OUT_DIR:-/out}

echo "▶ Building the Linux bundles"
npm run tauri:build

test -x "$BINARY" || {
  echo "⛔ no release binary at $BINARY"
  exit 1
}

# ⛔ **Does the PACKAGED binary start?** Phase Gate 2 found three defects that
# were green in every debug gate and broken in the shipped application. A
# release binary that launches and stays up is not proof it works — but a
# release binary that dies immediately is proof it does not.
echo "▶ Starting it headlessly"
xvfb-run --auto-servernum "$BINARY" > /tmp/launch.log 2>&1 &
pid=$!

# ⚠ Ten seconds: past the splash and into the shell, and short enough that a
# hang is still a quick answer.
sleep 10

if ! kill -0 "$pid" 2> /dev/null; then
  echo "⛔ the application exited on its own:"
  cat /tmp/launch.log
  exit 1
fi

kill "$pid" 2> /dev/null || true
wait "$pid" 2> /dev/null || true
echo "✅ it launched and stayed up for ten seconds"
if [ -s /tmp/launch.log ]; then
  echo "── what it said ──"
  cat /tmp/launch.log
fi

echo "▶ Hashing the bundles"
mkdir -p "$OUT"
found=0
while IFS= read -r -d '' file; do
  sha256sum "$file" | tee -a "$OUT/bundle-sha256-linux.txt"
  cp "$file" "$OUT/"
  found=$((found + 1))
done < <(find target/release/bundle -type f \( -name '*.AppImage' -o -name '*.deb' \) -print0)

if [ "$found" -eq 0 ]; then
  echo "⛔ no bundles were produced"
  exit 1
fi

echo "✅ $found bundle(s) in $OUT"
