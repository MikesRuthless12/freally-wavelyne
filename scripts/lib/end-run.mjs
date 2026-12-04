/**
 * ⛔ **How `cargo-test-parallel.mjs` ends**: with its exit code, once its report is written.
 *
 * ⚠ Never `process.exit` after the report. On Linux a write to a pipe is asynchronous: a pipe
 * takes 64 KB, the rest waits in Node's queue, and `process.exit` throws the queue away. On 676's
 * ci:linux (2026-11-22) a failing binary's output stopped at 64 KB and the second failure's
 * never appeared: *2 FAILED*, and neither cause shown. Setting the code lets Node write the rest
 * and leave on its own (`end-run.test.mjs`).
 *
 * @param {number} code
 */
export function endRun(code) {
  process.exitCode = code;
}
