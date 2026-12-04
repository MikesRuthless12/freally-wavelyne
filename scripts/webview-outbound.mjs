#!/usr/bin/env node
/**
 * ⛔⛔ **WHAT THE WEB VIEW TALKS TO OFF THIS MACHINE** — TASK-679A, charter rule 3,
 * *"Nothing phones home"*.
 *
 * ▶ Found 2026-11-14 by Freally MIDI Master's app leg: WebView2, left to itself, holds HTTPS
 * connections to Microsoft and HTTP to CDNs while the page asks for nothing. Wavelyne's windows
 * now start quiet (`src-tauri/src/quiet_window.rs`); this is how the release window proves it.
 * It lists every TCP connection a set of processes owns and reports each one whose far end is
 * not loopback or unspecified. ⚠ It launches nothing: the CDP probe starts the app and hands
 * this the processes to watch, for the whole drive.
 *
 * The processes, three ways (combinable):
 *
 * - `--pid 1234,5678` — exactly these;
 * - `--tree 4321` — this process and every process under it (the app's own PID: WebView2's
 *   browser process is its child, and the renderers are the browser's);
 * - `--name msedgewebview2.exe` — every process of that image name; with `--tree`, only those
 *   under the tree. ⚠ Alone it also takes every OTHER application's web view on the machine.
 *
 * `--watch <seconds>` samples every `--every <ms>` (500) for that long, or until Ctrl+C, and
 * reports every connection seen in any sample; without it, one sample. `--json` prints the
 * report as JSON. Exit 0: nothing outside loopback; 1: something was; 2: nothing to watch or a
 * bad argument. On anything but Windows it prints SKIPPED, because WebView2 is Windows-only.
 *
 * ⚠ **What it cannot see.**
 * - **UDP**: `netstat` shows no far end for a UDP socket, so QUIC is invisible here.
 * - **A connection opened and closed between two samples.** And Windows hands a closed one's
 *   `TIME_WAIT` row to PID 0, so it cannot be attributed afterwards either.
 */

import { execFile } from 'node:child_process';
import { isIP } from 'node:net';
import { pathToFileURL } from 'node:url';
import { promisify } from 'node:util';

const run = promisify(execFile);

/** The image name of WebView2's processes, for callers that want only those. */
export const WEBVIEW_PROCESS = 'msedgewebview2.exe';

/**
 * Every row of `netstat -ano`, as `{ proto, local, remote, state, pid }`.
 *
 * ⚠ The headers and, on some systems, the states are in the system's language; the protocol
 * and the columns' order are not. So a row is a line whose first word is `TCP` or `UDP`, and
 * the state is whatever stands between the far end and the PID — empty for UDP.
 */
export function parseNetstat(text) {
  const rows = [];
  for (const line of text.split(/\r?\n/)) {
    const words = line.trim().split(/\s+/);
    const proto = words[0]?.toUpperCase();
    if ((proto !== 'TCP' && proto !== 'UDP') || words.length < 4) continue;
    const pid = Number(words[words.length - 1]);
    if (!Number.isInteger(pid)) continue;
    rows.push({
      proto,
      local: words[1],
      remote: words[2],
      state: words.slice(3, -1).join(' '),
      pid,
    });
  }
  return rows;
}

/**
 * The address part of an endpoint as `netstat` prints it: `127.0.0.1:443`, `[::1]:443`,
 * `[fe80::1%12]:443`, `*:*`. ⚠ The zone (`%12`) is dropped; it names an interface, not a host.
 */
export function hostOf(endpoint) {
  if (endpoint.startsWith('[')) {
    const close = endpoint.indexOf(']');
    const inside = close < 0 ? endpoint.slice(1) : endpoint.slice(1, close);
    return inside.split('%')[0].toLowerCase();
  }
  const colon = endpoint.lastIndexOf(':');
  return (colon < 0 ? endpoint : endpoint.slice(0, colon)).toLowerCase();
}

/** Whether an IPv4 address is loopback (`127.0.0.0/8`) or unspecified (`0.0.0.0`). */
function localV4(address) {
  return address.startsWith('127.') || address === '0.0.0.0';
}

/**
 * ⛔ **Whether an endpoint stays on this machine**: loopback, or unspecified (a listening
 * socket's `0.0.0.0:0`, `[::]:0`, UDP's `*:*`). Everything else — the LAN included — is off
 * the machine, and that is what this script exists to find.
 */
export function isLocal(endpoint) {
  const host = hostOf(endpoint);
  if (host === '*' || host === '') return true;
  if (isIP(host) === 4) return localV4(host);
  if (isIP(host) !== 6) return false;
  // ⚠ Canonical form first, so `0:0:0:0:0:0:0:1` is `::1`, and an IPv4-mapped address is read
  // as the IPv4 address it carries (`::ffff:127.0.0.1` comes back `::ffff:7f00:1`).
  const canonical = new URL(`http://[${host}]/`).hostname.slice(1, -1);
  if (canonical === '::1' || canonical === '::') return true;
  const mapped = /^::ffff:([0-9a-f]{1,4}):([0-9a-f]{1,4})$/.exec(canonical);
  if (!mapped) return false;
  const high = parseInt(mapped[1], 16);
  const low = parseInt(mapped[2], 16);
  return localV4(`${high >> 8}.${high & 255}.${low >> 8}.${low & 255}`);
}

/** The TCP connections `pids` own. */
export function ownedBy(connections, pids) {
  const watched = new Set(pids);
  return connections.filter((row) => row.proto === 'TCP' && watched.has(row.pid));
}

/** ⛔ The TCP connections `pids` own whose far end is off this machine. */
export function outboundOf(connections, pids) {
  return ownedBy(connections, pids).filter((row) => !isLocal(row.remote));
}

/**
 * The process table, as `{ pid, ppid, name }`, from the JSON
 * `Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name | ConvertTo-Json`
 * prints (an array, or one object when there is one process).
 */
export function parseProcesses(json) {
  // ⚠ A byte-order mark, if PowerShell writes one, is not JSON; `trimStart` takes it (U+FEFF
  // is white space to JavaScript, not to `JSON.parse`).
  const parsed = JSON.parse(json.trimStart());
  return (Array.isArray(parsed) ? parsed : [parsed]).map((each) => ({
    pid: Number(each.ProcessId),
    ppid: Number(each.ParentProcessId),
    name: String(each.Name ?? ''),
  }));
}

/**
 * `root` and every process under it.
 *
 * ⚠ Walked down from the root, so a process whose parent has exited (and whose PID Windows
 * may have handed to something else) is only taken if it hangs under the tree today.
 */
export function descendantsOf(processes, root) {
  const children = new Map();
  for (const each of processes) {
    if (each.pid === each.ppid) continue;
    if (!children.has(each.ppid)) children.set(each.ppid, []);
    children.get(each.ppid).push(each.pid);
  }
  const found = new Set([root]);
  const queue = [root];
  while (queue.length > 0) {
    for (const child of children.get(queue.shift()) ?? []) {
      if (found.has(child)) continue;
      found.add(child);
      queue.push(child);
    }
  }
  return [...found].sort((a, b) => a - b);
}

/** The PIDs of every process named `name`, case ignored, as Windows does. */
export function pidsNamed(processes, name) {
  const wanted = name.toLowerCase();
  return processes
    .filter((each) => each.name.toLowerCase() === wanted)
    .map((each) => each.pid)
    .sort((a, b) => a - b);
}

/**
 * ⛔ **The PIDs to watch**, from `{ pids, tree, name }`: the PIDs given, plus the tree (only its
 * processes named `name`, when a name is given), or every process named `name` when there is
 * no tree.
 */
export function resolvePids({ pids = [], tree, name } = {}, processes = []) {
  const chosen = new Set(pids);
  let candidates = [];
  if (tree !== undefined) candidates = descendantsOf(processes, tree);
  if (name) {
    const named = new Set(pidsNamed(processes, name));
    candidates = tree !== undefined ? candidates.filter((pid) => named.has(pid)) : [...named];
  }
  for (const pid of candidates) chosen.add(pid);
  return [...chosen].sort((a, b) => a - b);
}

/** ⚠ Windows' own tools: `netstat -ano` (no name lookups) and the CIM process table. */
export const windowsIo = {
  async netstat() {
    const { stdout } = await run('netstat', ['-ano'], {
      encoding: 'utf8',
      maxBuffer: 32 * 1024 * 1024,
      windowsHide: true,
    });
    return stdout;
  },
  async processes() {
    const { stdout } = await run(
      'powershell',
      [
        '-NoProfile',
        '-NonInteractive',
        '-Command',
        '[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false; ' +
          'Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name | ' +
          'ConvertTo-Json -Compress',
      ],
      { encoding: 'utf8', maxBuffer: 32 * 1024 * 1024, windowsHide: true },
    );
    return stdout;
  },
};

function needsWindows(io) {
  if (io === windowsIo && process.platform !== 'win32') {
    throw new Error('webview-outbound reads WebView2 processes, which only Windows has');
  }
}

/** Whether `target` asks for the process table (a tree or a name). */
function needsProcesses(target) {
  return target.tree !== undefined || Boolean(target.name);
}

/**
 * ⛔ **One look**: `{ pids, connections, outbound }` — the PIDs watched, every TCP connection
 * they own, and those whose far end is off this machine.
 */
export async function sample(target, io = windowsIo) {
  needsWindows(io);
  const [table, listing] = await Promise.all([
    needsProcesses(target) ? io.processes() : Promise.resolve('[]'),
    io.netstat(),
  ]);
  const pids = resolvePids(target, parseProcesses(table));
  const connections = parseNetstat(listing);
  return {
    pids,
    connections: ownedBy(connections, pids),
    outbound: outboundOf(connections, pids),
  };
}

const keyOf = (row) => `${row.pid} ${row.local} ${row.remote}`;

/**
 * ⛔ **Looks for as long as the drive lasts.** Samples every `everyMs` (one at a time, never
 * overlapping) and keeps every connection any sample saw; the PIDs are found afresh each time,
 * because WebView2 starts and ends renderers as windows open and close. `stop()` ends it and
 * resolves to `{ samples, pids, connections, outbound }`, each connection once (its last state).
 * ⚠ A sample that fails is counted in `failures` and the watch goes on; `stop()` rejects only
 * if every sample failed, because a watch that saw nothing must never read as a clean one.
 */
export function watch(target, { everyMs = 500, io = windowsIo } = {}) {
  needsWindows(io);
  const pids = new Set();
  const connections = new Map();
  let samples = 0;
  const failures = [];
  let stopped = false;
  let wake = () => {};

  const loop = (async () => {
    while (!stopped) {
      try {
        const look = await sample(target, io);
        samples += 1;
        for (const pid of look.pids) pids.add(pid);
        for (const row of look.connections) connections.set(keyOf(row), row);
      } catch (error) {
        failures.push(String(error?.message ?? error));
      }
      if (stopped) break;
      await new Promise((resolve) => {
        const timer = setTimeout(resolve, everyMs);
        wake = () => {
          clearTimeout(timer);
          resolve();
        };
      });
    }
  })();

  return {
    async stop() {
      stopped = true;
      wake();
      await loop;
      if (samples === 0) {
        throw new Error(`webview-outbound: no sample succeeded (${failures[0] ?? 'none taken'})`);
      }
      const seen = [...connections.values()];
      return {
        samples,
        failures,
        pids: [...pids].sort((a, b) => a - b),
        connections: seen,
        outbound: seen.filter((row) => !isLocal(row.remote)),
      };
    },
  };
}

/** The command line, as `{ target, watchSeconds, everyMs, json }`, or `{ error }`. */
export function parseArgs(argv) {
  const target = { pids: [] };
  const options = { target, watchSeconds: 0, everyMs: 500, json: false };
  for (let at = 0; at < argv.length; at += 1) {
    const [flag, inline] = argv[at].split(/=(.*)/s, 2);
    const value = () => inline ?? argv[++at];
    if (flag === '--json') options.json = true;
    else if (flag === '--pid' || flag === '--pids') {
      for (const each of String(value() ?? '').split(',')) {
        const pid = Number(each.trim());
        if (!Number.isInteger(pid) || pid <= 0) return { error: `not a PID: ${each}` };
        target.pids.push(pid);
      }
    } else if (flag === '--tree') {
      const pid = Number(value());
      if (!Number.isInteger(pid) || pid <= 0) return { error: '--tree takes one PID' };
      target.tree = pid;
    } else if (flag === '--name') {
      const name = value();
      if (!name) return { error: '--name takes an image name' };
      target.name = name;
    } else if (flag === '--watch') {
      const seconds = Number(value());
      if (!(seconds > 0)) return { error: '--watch takes a number of seconds' };
      options.watchSeconds = seconds;
    } else if (flag === '--every') {
      const ms = Number(value());
      if (!(ms >= 50)) return { error: '--every takes milliseconds, 50 or more' };
      options.everyMs = ms;
    } else return { error: `unknown argument: ${argv[at]}` };
  }
  if (target.pids.length === 0 && target.tree === undefined && !target.name) {
    return { error: 'name the processes: --pid, --tree or --name' };
  }
  return options;
}

/** One connection, one line. */
export function describeRow(row) {
  return `pid ${row.pid}  ${row.local} -> ${row.remote}  ${row.state}`.trimEnd();
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  if (options.error) {
    console.error(`webview-outbound: ${options.error}`);
    process.exit(2);
  }
  if (process.platform !== 'win32') {
    console.log('webview-outbound: SKIPPED — WebView2 runs on Windows only, so there is no');
    console.log('msedgewebview2 process here to watch.');
    return;
  }
  let report;
  if (options.watchSeconds > 0) {
    const watching = watch(options.target, { everyMs: options.everyMs });
    await new Promise((resolve) => {
      const timer = setTimeout(resolve, options.watchSeconds * 1000);
      process.once('SIGINT', () => {
        clearTimeout(timer);
        resolve();
      });
    });
    report = await watching.stop();
  } else {
    report = { samples: 1, failures: [], ...(await sample(options.target)) };
  }
  if (options.json) {
    console.log(JSON.stringify(report, null, 2));
  } else {
    console.log(
      `webview-outbound: ${report.pids.length} process(es) watched` +
        ` (${report.pids.join(', ') || 'none'}), ${report.samples} sample(s),` +
        ` ${report.connections.length} TCP connection(s) seen`,
    );
    for (const row of report.connections) {
      console.log(`  ${isLocal(row.remote) ? 'local   ' : 'OUTBOUND'}  ${describeRow(row)}`);
    }
    if (report.failures.length > 0) {
      console.log(`  ⚠ ${report.failures.length} sample(s) failed: ${report.failures[0]}`);
    }
    console.log(
      report.outbound.length === 0
        ? 'webview-outbound: nothing outside loopback'
        : `webview-outbound: ⛔ ${report.outbound.length} connection(s) outside loopback`,
    );
  }
  if (report.pids.length === 0) process.exit(2);
  if (report.outbound.length > 0) process.exit(1);
}

const isMain = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href;
if (isMain) {
  main().catch((error) => {
    console.error(`webview-outbound: ${error?.message ?? error}`);
    process.exit(2);
  });
}
