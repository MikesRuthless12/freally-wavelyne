/**
 * ⛔⛔ **`webview-outbound.mjs` READS WHAT `netstat` PRINTS, AND FINDS WHAT LEAVES THE MACHINE**
 * — TASK-679A. Over fixtures of `netstat -ano` and the CIM process table, so it runs anywhere:
 * the rows it keeps, the far ends it calls local, the processes it watches, and a watch that
 * keeps a connection a later sample no longer shows.
 */

import { describe, expect, it } from 'vitest';

import {
  descendantsOf,
  hostOf,
  isLocal,
  outboundOf,
  ownedBy,
  parseArgs,
  parseNetstat,
  parseProcesses,
  pidsNamed,
  resolvePids,
  sample,
  watch,
} from './webview-outbound.mjs';

/** `netstat -ano`, trimmed: the app (4100), its web view (4200 browser, 4210 renderer), others. */
const NETSTAT = [
  '',
  'Active Connections',
  '',
  '  Proto  Local Address          Foreign Address        State           PID',
  '  TCP    0.0.0.0:135            0.0.0.0:0              LISTENING       1188',
  '  TCP    127.0.0.1:9222         0.0.0.0:0              LISTENING       4200',
  '  TCP    127.0.0.1:9222         127.0.0.1:50110        ESTABLISHED     4200',
  '  TCP    127.0.0.1:50110        127.0.0.1:9222         ESTABLISHED     9000',
  '  TCP    192.168.1.20:50200     13.107.42.14:443       ESTABLISHED     4200',
  '  TCP    192.168.1.20:50201     23.55.12.9:80          SYN_SENT        4210',
  '  TCP    192.168.1.20:50300     52.96.1.1:443          ESTABLISHED     7777',
  '  TCP    192.168.1.20:50400     40.1.2.3:443           TIME_WAIT       0',
  '  TCP    [::]:135               [::]:0                 LISTENING       1188',
  '  TCP    [::1]:1420             [::]:0                 LISTENING       4100',
  '  TCP    [2001:db8::5]:50500    [2603:1061:13f1::1]:443  ESTABLISHED   4200',
  '  TCP    [fe80::1%12]:50600     [fe80::2%12]:7680      ESTABLISHED     4210',
  '  TCP    [::1]:50700            [0:0:0:0:0:0:0:1]:1420 ESTABLISHED     4210',
  '  UDP    0.0.0.0:5353           *:*                                    4200',
  '  UDP    [::]:5353              *:*                                    4200',
  '',
].join('\r\n');

/** `Get-CimInstance Win32_Process | Select-Object … | ConvertTo-Json`, trimmed. */
const PROCESSES = JSON.stringify([
  { ProcessId: 0, ParentProcessId: 0, Name: 'System Idle Process' },
  { ProcessId: 4100, ParentProcessId: 3000, Name: 'freally-wavelyne.exe' },
  { ProcessId: 4200, ParentProcessId: 4100, Name: 'msedgewebview2.exe' },
  { ProcessId: 4210, ParentProcessId: 4200, Name: 'msedgewebview2.exe' },
  { ProcessId: 4220, ParentProcessId: 4200, Name: 'MSEDGEWEBVIEW2.EXE' },
  { ProcessId: 4300, ParentProcessId: 4100, Name: 'wavelyne-hostproc.exe' },
  { ProcessId: 7777, ParentProcessId: 6000, Name: 'msedgewebview2.exe' },
  { ProcessId: 9000, ParentProcessId: 3000, Name: 'node.exe' },
]);

describe('parseNetstat', () => {
  it('keeps every TCP and UDP row and nothing else', () => {
    const rows = parseNetstat(NETSTAT);
    expect(rows).toHaveLength(15);
    expect(rows.filter((row) => row.proto === 'UDP')).toHaveLength(2);
    expect(rows[4]).toEqual({
      proto: 'TCP',
      local: '192.168.1.20:50200',
      remote: '13.107.42.14:443',
      state: 'ESTABLISHED',
      pid: 4200,
    });
  });

  it('reads a UDP row with no state, and a localised state of two words', () => {
    const rows = parseNetstat(
      '  UDP    0.0.0.0:5353   *:*      4200\n  TCP    1.2.3.4:5  6.7.8.9:443  EN ATTENTE  31\n',
    );
    expect(rows[0]).toMatchObject({ proto: 'UDP', remote: '*:*', state: '', pid: 4200 });
    expect(rows[1]).toMatchObject({ remote: '6.7.8.9:443', state: 'EN ATTENTE', pid: 31 });
  });
});

describe('isLocal', () => {
  it('takes loopback and unspecified, in every spelling netstat prints', () => {
    for (const endpoint of [
      '127.0.0.1:9222',
      '127.45.6.7:80',
      '0.0.0.0:0',
      '[::1]:1420',
      '[::]:0',
      '[0:0:0:0:0:0:0:1]:1420',
      '[::ffff:127.0.0.1]:443',
      '*:*',
    ]) {
      expect(isLocal(endpoint), endpoint).toBe(true);
    }
  });

  it('calls everything else off the machine, the LAN and link-local included', () => {
    for (const endpoint of [
      '13.107.42.14:443',
      '192.168.1.1:80',
      '10.0.0.8:443',
      '128.0.0.1:443',
      '[2603:1061:13f1::1]:443',
      '[fe80::2%12]:7680',
      '[::ffff:52.96.1.1]:443',
    ]) {
      expect(isLocal(endpoint), endpoint).toBe(false);
    }
  });

  it('reads the host out of a bracketed address with a zone', () => {
    expect(hostOf('[FE80::2%12]:7680')).toBe('fe80::2');
    expect(hostOf('13.107.42.14:443')).toBe('13.107.42.14');
  });
});

describe('outboundOf', () => {
  it('reports only the watched processes’ TCP connections that leave the machine', () => {
    const rows = parseNetstat(NETSTAT);
    const outbound = outboundOf(rows, [4200, 4210]);
    expect(outbound.map((row) => row.remote)).toEqual([
      '13.107.42.14:443',
      '23.55.12.9:80',
      '[2603:1061:13f1::1]:443',
      '[fe80::2%12]:7680',
    ]);
    // ⚠ Another application's web view (7777) and a closed connection's PID 0 are not ours.
    expect(outbound.some((row) => row.pid === 7777 || row.pid === 0)).toBe(false);
    // ⚠ Owned: those four, and three that stay local (the CDP listener, its socket, and a
    // loopback connection) — the UDP rows and the app's own listener are not counted.
    expect(ownedBy(rows, [4200, 4210])).toHaveLength(7);
  });

  it('is empty for a quiet web view', () => {
    const quiet = parseNetstat(
      [
        '  TCP    127.0.0.1:9222   0.0.0.0:0        LISTENING     4200',
        '  TCP    127.0.0.1:9222   127.0.0.1:50110  ESTABLISHED   4200',
        '  UDP    0.0.0.0:5353     *:*                            4200',
      ].join('\n'),
    );
    expect(outboundOf(quiet, [4200])).toEqual([]);
  });
});

describe('the processes to watch', () => {
  const table = parseProcesses(PROCESSES);

  it('walks the tree down from the app', () => {
    expect(descendantsOf(table, 4100)).toEqual([4100, 4200, 4210, 4220, 4300]);
  });

  it('finds an image name with its case ignored', () => {
    expect(pidsNamed(table, 'msedgewebview2.exe')).toEqual([4200, 4210, 4220, 7777]);
  });

  it('narrows a tree to a name, and adds the PIDs given', () => {
    expect(resolvePids({ tree: 4100, name: 'msedgewebview2.exe' }, table)).toEqual([
      4200, 4210, 4220,
    ]);
    expect(resolvePids({ pids: [9000], tree: 4200 }, table)).toEqual([4200, 4210, 4220, 9000]);
    expect(resolvePids({ name: 'msedgewebview2.exe' }, table)).toEqual([4200, 4210, 4220, 7777]);
  });

  it('reads one process as well as many, and a byte-order mark', () => {
    const one = JSON.stringify({ ProcessId: 5, ParentProcessId: 4, Name: 'a.exe' });
    expect(parseProcesses(String.fromCharCode(0xfeff) + one)).toEqual([
      { pid: 5, ppid: 4, name: 'a.exe' },
    ]);
  });
});

describe('sample and watch', () => {
  const io = (listings) => {
    let at = 0;
    return {
      processes: async () => PROCESSES,
      netstat: async () => listings[Math.min(at++, listings.length - 1)],
    };
  };

  it('samples the app’s web view and finds what left the machine', async () => {
    const look = await sample({ tree: 4100, name: 'msedgewebview2.exe' }, io([NETSTAT]));
    expect(look.pids).toEqual([4200, 4210, 4220]);
    expect(look.outbound).toHaveLength(4);
  });

  it('keeps a connection a later sample no longer shows', async () => {
    const first = '  TCP    10.0.0.2:50200   13.107.42.14:443  ESTABLISHED   4200\n';
    const later = '  TCP    127.0.0.1:9222   127.0.0.1:50110   ESTABLISHED   4200\n';
    const watching = watch({ pids: [4200] }, { everyMs: 5, io: io([first, later]) });
    await new Promise((resolve) => setTimeout(resolve, 40));
    const report = await watching.stop();
    expect(report.samples).toBeGreaterThan(1);
    expect(report.connections).toHaveLength(2);
    expect(report.outbound.map((row) => row.remote)).toEqual(['13.107.42.14:443']);
  });

  it('never reads a watch that saw nothing as a clean one', async () => {
    const broken = {
      processes: async () => PROCESSES,
      netstat: async () => {
        throw new Error('netstat is not here');
      },
    };
    const watching = watch({ pids: [4200] }, { everyMs: 5, io: broken });
    await new Promise((resolve) => setTimeout(resolve, 20));
    await expect(watching.stop()).rejects.toThrow(/no sample succeeded/);
  });
});

describe('parseArgs', () => {
  it('takes PIDs, a tree, a name and a watch, either spelling', () => {
    expect(
      parseArgs(['--pid', '1,2', '--tree=40', '--name', 'msedgewebview2.exe', '--watch=3']),
    ).toEqual({
      target: { pids: [1, 2], tree: 40, name: 'msedgewebview2.exe' },
      watchSeconds: 3,
      everyMs: 500,
      json: false,
    });
  });

  it('refuses nothing to watch, a bad PID and an unknown flag', () => {
    expect(parseArgs([]).error).toMatch(/name the processes/);
    expect(parseArgs(['--pid', '12x']).error).toMatch(/not a PID/);
    expect(parseArgs(['--pid', '1', '--loud']).error).toMatch(/unknown argument/);
  });
});
