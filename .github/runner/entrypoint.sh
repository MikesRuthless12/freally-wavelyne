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

# ⛔⛔ **THE RUNNER STAYS REGISTERED WHEN THE CONTAINER STOPS, AND THAT IS THE
# DESIGN — NOT A MISSING CLEANUP.**
#
# ▶ There used to be a `trap` here that ran `config.sh remove` on INT and TERM.
# It never ran: `exec` below REPLACES this shell with `run.sh`, and a trap does
# not survive the process that set it (CRH15, 2026-09-24). And had it worked it
# would have been wrong — deregistering on every `docker stop` means the next
# start finds no `.runner`, needs a fresh `RUNNER_TOKEN` (they expire after an
# hour), and re-registers from scratch, which is exactly what "register once"
# above exists to avoid.
#
# ⚠ **What that costs, stated plainly:** while the container is stopped GitHub
# shows the runner OFFLINE, and a job targeting its labels QUEUES rather than
# failing until it returns. That is the accepted trade. To retire the runner for
# good, remove it deliberately: `./config.sh remove --token <removal token>`
# inside the container, or from the repository's Settings → Actions → Runners.
#
# ⚠ `exec` so the listener is PID 1 and receives `docker stop`'s SIGTERM
# directly, rather than sitting behind a shell that swallows it.
exec ./run.sh "$@"
