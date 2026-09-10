#!/usr/bin/env bash
# ⛔⛔ **REGISTER ONCE, THEN LISTEN.**
#
# ⚠ The runner's configuration lives in `/home/runner/actions-runner/.runner`,
# which is inside a **named volume**. So a restarted container finds itself
# already registered and does not burn a registration token — and, more to the
# point, `_work/` still holds a warm `target/` directory. ⛔ That warm directory
# is the entire reason this runner could beat a hosted one; a container that
# re-registered on every start would throw it away each time.
set -euo pipefail

RUNNER_DIR=/home/runner/actions-runner
cd "$RUNNER_DIR"

if [[ ! -f .runner ]]; then
  : "${RUNNER_URL:?set RUNNER_URL to the repository URL}"
  : "${RUNNER_TOKEN:?set RUNNER_TOKEN to a registration token}"

  # ⚠ `--replace` so a re-register after a wiped volume takes the same name back
  # rather than leaving an offline ghost in the repository's runner list.
  ./config.sh \
    --url "$RUNNER_URL" \
    --token "$RUNNER_TOKEN" \
    --name "${RUNNER_NAME:-wavelyne-linux}" \
    --labels "${RUNNER_LABELS:-wavelyne}" \
    --work _work \
    --unattended \
    --replace
fi

# ⛔ **Deregister on the way out.** Without this a `docker stop` leaves a runner
# GitHub still believes is online, and the next job targeting these labels queues
# against a machine that is not there — a job that hangs rather than fails, which
# is the worst of the two.
cleanup() {
  ./config.sh remove --token "${RUNNER_TOKEN:-}" > /dev/null 2>&1 || true
}
trap 'cleanup; exit 130' INT
trap 'cleanup; exit 143' TERM

# ⚠ `exec` so the listener is PID 1 and receives the signals above directly,
# rather than sitting behind a shell that swallows them.
exec ./run.sh "$@"
