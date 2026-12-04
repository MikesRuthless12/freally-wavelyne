/**
 * ⛔ **WHAT WINDOWS SHOWS AT THE SCREEN'S CENTRE, AND A PICTURE OF THE SCREEN** — for
 * `scripts/idle-probe.mjs`' intro check (TASK-679P, the owner, 2026-11-22: *"ensure that the
 * mouse cursor doesn't change to the circle with the dot during the intro and that I can still
 * click on other apps while the intro is going"*).
 *
 * ▶ A page cannot answer either question: CDP's screenshot is the page's own frame, drawn
 * whether or not the window shows on the screen, and the page cannot see what is under it. So
 * the platform is asked: `WindowFromPoint` at the primary screen's centre (the window a click
 * there reaches, which skips a window that ignores the cursor) and the screen itself, copied.
 * ⚠ **Windows only**, through PowerShell and `user32`, the thread per-monitor DPI aware, as
 * `probe-os-window.mjs` does.
 */

import { execFileSync } from 'node:child_process';

/** The C#: the window at the primary screen's centre, and a copy of that screen. */
const SOURCE = String.raw`
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;
public static class ProbeScreen {
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
  [DllImport("user32.dll")] static extern int GetSystemMetrics(int index);
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT point);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint flags);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
  [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")] static extern IntPtr GetWindowLongPtr(IntPtr hwnd, int index);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd, StringBuilder name, int max);
  public static string AtCentre(string png) {
    SetThreadDpiAwarenessContext(new IntPtr(-4));
    int width = GetSystemMetrics(0), height = GetSystemMetrics(1);
    POINT centre = new POINT(); centre.X = width / 2; centre.Y = height / 2;
    IntPtr hit = WindowFromPoint(centre);
    IntPtr root = GetAncestor(hit, 2);
    uint pid; GetWindowThreadProcessId(root, out pid);
    long ex = GetWindowLongPtr(root, -20).ToInt64();
    StringBuilder cls = new StringBuilder(256); GetClassName(root, cls, 256);
    if (png.Length > 0) {
      using (Bitmap shot = new Bitmap(width, height)) {
        using (Graphics g = Graphics.FromImage(shot)) { g.CopyFromScreen(0, 0, 0, 0, shot.Size); }
        shot.Save(png, ImageFormat.Png);
      }
    }
    return string.Join("|", new string[] {
      root.ToInt64().ToString(), pid.ToString(), ex.ToString(), width.ToString(), height.ToString(),
      cls.ToString().Replace("|", "/") });
  }
  public static string Style(long handle) {
    return GetWindowLongPtr(new IntPtr(handle), -20).ToInt64().ToString();
  }
}
`;

/** One PowerShell call with the C# loaded (`-EncodedCommand`, as `probe-os-window.mjs`). */
function powershell(tail) {
  const script =
    `$ProgressPreference = 'SilentlyContinue'\n` +
    `Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'\n${SOURCE}\n'@\n${tail}`;
  const encoded = Buffer.from(script, 'utf16le').toString('base64');
  return execFileSync(
    'powershell',
    ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-EncodedCommand', encoded],
    { encoding: 'utf8', timeout: 60_000, stdio: ['ignore', 'pipe', 'pipe'] },
  );
}

/** `WS_EX_TRANSPARENT`: hit-testing passes the window by (with `WS_EX_LAYERED`, to other apps). */
export const WS_EX_TRANSPARENT = 0x20;
/** `WS_EX_LAYERED`. */
export const WS_EX_LAYERED = 0x80000;

/**
 * What `ProbeScreen.AtCentre` printed: `{ handle, pid, exStyle, width, height, className }`, or
 * `null` when the line does not read.
 *
 * @param {string} text
 */
export function parseAtCentre(text) {
  const line = String(text ?? '')
    .split(/\r?\n/)
    .find((each) => each.split('|').length >= 6);
  if (line === undefined) return null;
  const parts = line.split('|');
  const numbers = parts.slice(0, 5).map(Number);
  if (!numbers.every(Number.isFinite)) return null;
  const [handle, pid, exStyle, width, height] = numbers;
  return { handle, pid, exStyle, width, height, className: parts.slice(5).join('|').trim() };
}

/** Whether an extended style lets every click through to the windows beneath. */
export function passesClicks(exStyle) {
  const both = WS_EX_TRANSPARENT | WS_EX_LAYERED;
  return (Number(exStyle) & both) === both;
}

/**
 * The top-level window a click at the primary screen's centre reaches, and (when `png` is given)
 * a picture of that screen saved there. `null` off Windows.
 *
 * @param {string} [png] where to save the picture, or nothing
 */
export function windowAtCentre(png = '') {
  if (process.platform !== 'win32') return null;
  const path = String(png).replace(/'/g, "''");
  return parseAtCentre(powershell(`[ProbeScreen]::AtCentre('${path}')`));
}

/** The extended style of window `handle`, or `null` off Windows. */
export function extendedStyle(handle) {
  if (process.platform !== 'win32') return null;
  const value = Number(powershell(`[ProbeScreen]::Style(${Number(handle)})`).trim());
  return Number.isFinite(value) ? value : null;
}
