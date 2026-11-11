/**
 * ⛔ **A PANEL WINDOW MOVED AND SIZED AS A PRODUCER DOES IT: BY THE PLATFORM, NOT BY THE APP**
 * — for `probe-m7.mjs`' windows that reopen (TASK-430A). ▶ The app has no command that places a
 * panel window (its placing is Rust's own, `place_panel_window`), and a producer moves one with
 * the pointer: the platform's `SetWindowPos`, which is what this asks for. Rust stores the place
 * at the quit (`panelWindows.<region>` in `preferences.json`), never on a move.
 *
 * ⚠ **Windows only**, through PowerShell and `user32` — the probe's CDP leg is WebView2's alone.
 * Every reading is in physical pixels, the thread made per-monitor DPI aware first, so a 150 %
 * display is never read through the platform's scaling.
 */

import { execFileSync } from 'node:child_process';

/** The C# the two calls share: list a process's visible top-level windows, and place one. */
const SOURCE = String.raw`
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class ProbeWindows {
  public delegate bool EnumProc(IntPtr hwnd, IntPtr lParam);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc proc, IntPtr lParam);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr hwnd, out RECT rect);
  [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr hwnd, ref POINT point);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int max);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
  [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
  public static string List(uint want) {
    SetThreadDpiAwarenessContext(new IntPtr(-4));
    StringBuilder lines = new StringBuilder();
    EnumWindows(delegate (IntPtr h, IntPtr l) {
      uint pid;
      GetWindowThreadProcessId(h, out pid);
      if (pid != want || !IsWindowVisible(h)) return true;
      RECT w; GetWindowRect(h, out w);
      RECT c; GetClientRect(h, out c);
      POINT p = new POINT(); ClientToScreen(h, ref p);
      StringBuilder title = new StringBuilder(512); GetWindowText(h, title, 512);
      lines.AppendLine(string.Join("|", new string[] {
        h.ToInt64().ToString(), p.X.ToString(), p.Y.ToString(), (c.Right - c.Left).ToString(), (c.Bottom - c.Top).ToString(),
        w.Left.ToString(), w.Top.ToString(), (w.Right - w.Left).ToString(), (w.Bottom - w.Top).ToString(),
        title.ToString().Replace("|", "/") }));
      return true;
    }, IntPtr.Zero);
    return lines.ToString();
  }
  public static bool Place(long handle, int x, int y, int width, int height) {
    SetThreadDpiAwarenessContext(new IntPtr(-4));
    // SWP_NOZORDER | SWP_NOACTIVATE
    return SetWindowPos(new IntPtr(handle), IntPtr.Zero, x, y, width, height, 0x0004 | 0x0010);
  }
}
`;

/**
 * One PowerShell call with the C# loaded. ⚠ As `-EncodedCommand` (UTF-16LE, base64): the C#'s
 * quotes never meet the platform's argument quoting.
 */
function powershell(tail) {
  const script = `$ProgressPreference = 'SilentlyContinue'\nAdd-Type -TypeDefinition @'\n${SOURCE}\n'@\n${tail}`;
  const encoded = Buffer.from(script, 'utf16le').toString('base64');
  return execFileSync(
    'powershell',
    ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-EncodedCommand', encoded],
    { encoding: 'utf8', timeout: 60_000, stdio: ['ignore', 'pipe', 'pipe'] },
  );
}

/**
 * The windows `ProbeWindows.List` printed, one a line: `{ handle, client, frame, title }`,
 * `client` the client area on the screen and `frame` the whole window (both physical
 * `{ x, y, width, height }`). ⚠ A line that does not read is left out.
 */
export function parseWindowList(text) {
  const out = [];
  for (const line of String(text ?? '').split(/\r?\n/)) {
    const parts = line.split('|');
    if (parts.length < 10) continue;
    const numbers = parts.slice(0, 9).map(Number);
    if (!numbers.every(Number.isFinite)) continue;
    const [handle, cx, cy, cw, ch, wx, wy, ww, wh] = numbers;
    out.push({
      handle,
      client: { x: cx, y: cy, width: cw, height: ch },
      frame: { x: wx, y: wy, width: ww, height: wh },
      title: parts.slice(9).join('|'),
    });
  }
  return out;
}

/**
 * ⚠ The `SetWindowPos` rectangle that puts a window's CLIENT area at `client` (physical), from
 * its present `frame` and `client`: the frame keeps its borders around the new client area.
 */
export function frameFor(window, client) {
  const left = window.client.x - window.frame.x;
  const top = window.client.y - window.frame.y;
  const extraWidth = window.frame.width - window.client.width;
  const extraHeight = window.frame.height - window.client.height;
  return {
    x: client.x - left,
    y: client.y - top,
    width: client.width + extraWidth,
    height: client.height + extraHeight,
  };
}

/** The visible top-level windows of process `pid`, as [`parseWindowList`] reads them. */
export function osWindows(pid) {
  if (process.platform !== 'win32') return [];
  return parseWindowList(powershell(`[ProbeWindows]::List(${Number(pid)})`));
}

/** ⛔ Places window `handle` at `frame` (physical); answers whether the platform took it. */
export function placeOsWindow(handle, frame) {
  if (process.platform !== 'win32') return false;
  const args = [handle, frame.x, frame.y, frame.width, frame.height].map((n) => Math.round(n));
  return /True/i.test(powershell(`[ProbeWindows]::Place(${args.join(', ')})`));
}
