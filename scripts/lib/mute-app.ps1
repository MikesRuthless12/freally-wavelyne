<#
.SYNOPSIS
  Mutes every Windows audio session of one application and everything it
  started, for as long as a hold file exists; then puts each back as it was.

.DESCRIPTION
  TASK-679B: the feature videos and promo takes are filmed SILENT, as Freally
  MIDI Master's are (its `--backend dummy`; the owner: "Silent for now"). The
  release build of Wavelyne has no dummy audio backend (Phase MR builds one),
  and the probes open the real device. So the engine runs as it ships - its
  meters, faces and playhead all real - and Windows is asked to mute what it
  plays: each audio session (ISimpleAudioVolume) whose process is the
  application or one of its descendants (WebView2, the plugin host).

  - Windows remembers a session's mute for the executable's path, so every
    session muted here is put back as it was found before the application
    closes (the hold file removed), or when the caller's process is gone.
  - A session already muted when first seen is left muted, and said, only if
    it is one of the application's own programs (beside -Exe). A shared
    program (the WebView2 runtime, one path for every app) is never left
    muted: a mute left behind there silenced every app's pages (2026-11-17).
  - Restore BEFORE the application closes: a session that has ended cannot be
    put back, and Windows keeps its mute.
  - Shared mode only: a device opened exclusively has no session to mute. The
    caller waits for a MUTED line and refuses to film without one.

  Lines on stdout, one each:
    READY                      compiled and looking
    MUTED <pid> <instance id>  a session muted (once per session)
    NOTE <text>                said, not an error
    RESTORED <n>               n sessions unmuted again; the script then ends

.PARAMETER Exe
  The application's full path: its processes are found by their image path.
.PARAMETER Hold
  A file; while it exists the sessions are kept muted.
.PARAMETER Parent
  The caller's process id; if it ends, the sessions are restored and this ends.
.PARAMETER List
  Read only: print the application's process tree (TREE <pids>) and every audio
  session (SESSION <pid> muted|sounding app|other <instance id>), mute nothing,
  and end. `-Hold` and `-Parent` are not needed with it.
.PARAMETER Decide
  For the tests: print `keep` or `unmute`, what the end does with a session of
  -Image found muted (-WasMuted) or not. Touches nothing.
#>
param(
  [Parameter(Mandatory = $true)] [string] $Exe,
  [string] $Hold = '',
  [int] $Parent = 0,
  [switch] $List,
  [switch] $Decide,
  [switch] $DecideMute,
  [string] $Image = '',
  [switch] $WasMuted
)
if (-not $List -and -not $Decide -and -not $DecideMute -and ($Hold -eq '' -or $Parent -eq 0)) {
  throw 'mute-app.ps1: -Hold and -Parent are needed to mute (or -List to look)'
}

$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

namespace FreallyShowcase
{
    [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]
    class MMDeviceEnumeratorComObject { }

    // Only the leading methods each table needs are declared; their order is the vtable's.
    [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IMMDeviceEnumerator
    {
        [PreserveSig] int EnumAudioEndpoints(int dataFlow, int stateMask, out IMMDeviceCollection devices);
    }

    [ComImport, Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IMMDeviceCollection
    {
        [PreserveSig] int GetCount(out int count);
        [PreserveSig] int Item(int index, out IMMDevice device);
    }

    [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IMMDevice
    {
        [PreserveSig] int Activate(ref Guid iid, int clsCtx, IntPtr activationParams,
            [MarshalAs(UnmanagedType.IUnknown)] out object iface);
    }

    [ComImport, Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioSessionManager2
    {
        [PreserveSig] int GetAudioSessionControl();     // IAudioSessionManager, never called
        [PreserveSig] int GetSimpleAudioVolume();       // IAudioSessionManager, never called
        [PreserveSig] int GetSessionEnumerator(out IAudioSessionEnumerator sessions);
    }

    [ComImport, Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioSessionEnumerator
    {
        [PreserveSig] int GetCount(out int count);
        [PreserveSig] int GetSession(int index, out IAudioSessionControl2 session);
    }

    [ComImport, Guid("BFB7FF88-7239-4FC9-8FA2-07C950BE9C6D"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioSessionControl2
    {
        // IAudioSessionControl's nine, never called
        [PreserveSig] int GetState();
        [PreserveSig] int GetDisplayName();
        [PreserveSig] int SetDisplayName();
        [PreserveSig] int GetIconPath();
        [PreserveSig] int SetIconPath();
        [PreserveSig] int GetGroupingParam();
        [PreserveSig] int SetGroupingParam();
        [PreserveSig] int RegisterAudioSessionNotification();
        [PreserveSig] int UnregisterAudioSessionNotification();
        // IAudioSessionControl2
        [PreserveSig] int GetSessionIdentifier([MarshalAs(UnmanagedType.LPWStr)] out string id);
        [PreserveSig] int GetSessionInstanceIdentifier([MarshalAs(UnmanagedType.LPWStr)] out string id);
        [PreserveSig] int GetProcessId(out uint pid);
    }

    [ComImport, Guid("87CE5498-68D6-44E5-9215-6DA47EF883D8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface ISimpleAudioVolume
    {
        [PreserveSig] int SetMasterVolume(float level, ref Guid context);
        [PreserveSig] int GetMasterVolume(out float level);
        [PreserveSig] int SetMute([MarshalAs(UnmanagedType.Bool)] bool mute, ref Guid context);
        [PreserveSig] int GetMute([MarshalAs(UnmanagedType.Bool)] out bool mute);
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct ProcessEntry
    {
        public uint dwSize;
        public uint cntUsage;
        public uint th32ProcessID;
        public IntPtr th32DefaultHeapID;
        public uint th32ModuleID;
        public uint cntThreads;
        public uint th32ParentProcessID;
        public int pcPriClassBase;
        public uint dwFlags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string szExeFile;
    }

    public static class Quiet
    {
        const int Render = 0;
        const int Active = 1;
        const int ClsctxAll = 23;
        const uint SnapProcess = 2;
        const uint QueryLimited = 0x1000;

        [DllImport("kernel32.dll", SetLastError = true)]
        static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint pid);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
        static extern bool Process32FirstW(IntPtr snapshot, ref ProcessEntry entry);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
        static extern bool Process32NextW(IntPtr snapshot, ref ProcessEntry entry);
        [DllImport("kernel32.dll")]
        static extern bool CloseHandle(IntPtr handle);
        [DllImport("kernel32.dll")]
        static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
        static extern bool QueryFullProcessImageNameW(IntPtr process, uint flags, StringBuilder name, ref uint size);

        // Each session muted here, by its instance identifier: whether it keeps its mute at the end.
        static readonly Dictionary<string, bool> Seen = new Dictionary<string, bool>();
        // Each shared program's session seen and left alone (said once).
        static readonly HashSet<string> Shared = new HashSet<string>();

        static string ImagePath(uint pid)
        {
            IntPtr process = OpenProcess(QueryLimited, false, pid);
            if (process == IntPtr.Zero) return null;
            try
            {
                StringBuilder name = new StringBuilder(1024);
                uint size = (uint)name.Capacity;
                return QueryFullProcessImageNameW(process, 0, name, ref size) ? name.ToString() : null;
            }
            finally { CloseHandle(process); }
        }

        // The application's processes, found by their image path, and every descendant.
        public static HashSet<uint> Tree(string exe)
        {
            List<ProcessEntry> all = new List<ProcessEntry>();
            IntPtr snapshot = CreateToolhelp32Snapshot(SnapProcess, 0);
            if (snapshot == IntPtr.Zero || snapshot == new IntPtr(-1)) return new HashSet<uint>();
            try
            {
                ProcessEntry entry = new ProcessEntry();
                entry.dwSize = (uint)Marshal.SizeOf(typeof(ProcessEntry));
                if (Process32FirstW(snapshot, ref entry))
                {
                    do { all.Add(entry); } while (Process32NextW(snapshot, ref entry));
                }
            }
            finally { CloseHandle(snapshot); }

            HashSet<uint> tree = new HashSet<uint>();
            string name = System.IO.Path.GetFileName(exe);
            foreach (ProcessEntry e in all)
            {
                if (!string.Equals(e.szExeFile, name, StringComparison.OrdinalIgnoreCase)) continue;
                string path = ImagePath(e.th32ProcessID);
                if (path != null && string.Equals(path, exe, StringComparison.OrdinalIgnoreCase))
                    tree.Add(e.th32ProcessID);
            }
            bool grew = tree.Count > 0;
            while (grew)
            {
                grew = false;
                foreach (ProcessEntry e in all)
                {
                    if (e.th32ProcessID != 0 && tree.Contains(e.th32ParentProcessID) && tree.Add(e.th32ProcessID))
                        grew = true;
                }
            }
            return tree;
        }

        // Calls `visit` with every audio session on every active output: its process, id and volume.
        static void EachSession(Action<uint, string, ISimpleAudioVolume> visit)
        {
            IMMDeviceEnumerator devices = (IMMDeviceEnumerator)new MMDeviceEnumeratorComObject();
            IMMDeviceCollection outputs;
            if (devices.EnumAudioEndpoints(Render, Active, out outputs) != 0) return;
            int count;
            outputs.GetCount(out count);
            Guid managerId = typeof(IAudioSessionManager2).GUID;
            for (int d = 0; d < count; d++)
            {
                try
                {
                    IMMDevice device;
                    if (outputs.Item(d, out device) != 0) continue;
                    object activated;
                    if (device.Activate(ref managerId, ClsctxAll, IntPtr.Zero, out activated) != 0) continue;
                    IAudioSessionEnumerator sessions;
                    if (((IAudioSessionManager2)activated).GetSessionEnumerator(out sessions) != 0) continue;
                    int n;
                    sessions.GetCount(out n);
                    for (int s = 0; s < n; s++)
                    {
                        try
                        {
                            IAudioSessionControl2 session;
                            if (sessions.GetSession(s, out session) != 0) continue;
                            uint pid;
                            session.GetProcessId(out pid);
                            string id;
                            if (session.GetSessionInstanceIdentifier(out id) != 0 || id == null) continue;
                            visit(pid, id, (ISimpleAudioVolume)session);
                        }
                        catch (Exception) { /* a session ending under us */ }
                    }
                }
                catch (Exception) { /* a device going away under us */ }
            }
        }

        // Whether a session found muted keeps its mute when this ends. Only the application's own
        // programs (beside `exe`) do: a mute the producer chose for them. A shared program, the
        // WebView2 runtime above all (one path for every app on the machine), is never left muted:
        // Windows remembers the mute against that path, and a mute left behind by a run that could
        // not put it back silenced every app's pages (2026-11-17, every Freally intro).
        public static bool KeepsItsMute(bool wasMuted, string image, string exe)
        {
            if (!wasMuted || image == null) return false;
            string own = System.IO.Path.GetDirectoryName(exe);
            string its = System.IO.Path.GetDirectoryName(image);
            return own != null && its != null && string.Equals(
                its.TrimEnd('\\'), own.TrimEnd('\\'), StringComparison.OrdinalIgnoreCase);
        }

        // Whether a session is muted at all: only the application's own programs (beside `exe`).
        // A shared program (the WebView2 runtime) is left alone: its mute is every app's, and a
        // run whose app closed before the restore left it muted (2026-11-17, twice). A page is
        // silenced by the browser's own --mute-audio switch instead, which nothing remembers.
        public static bool Mutes(string image, string exe)
        {
            return KeepsItsMute(true, image, exe);
        }

        // Mutes every session of `exe`'s own programs; answers a line for each session newly seen.
        public static string[] MuteTree(string exe)
        {
            HashSet<uint> tree = Tree(exe);
            List<string> said = new List<string>();
            if (tree.Count == 0) return said.ToArray();
            Guid context = Guid.Empty;
            EachSession((pid, id, volume) =>
            {
                if (!tree.Contains(pid)) return;
                string image = ImagePath(pid);
                if (!Mutes(image, exe))
                {
                    if (!Shared.Contains(id))
                    {
                        Shared.Add(id);
                        said.Add("NOTE a shared program's session (" + System.IO.Path.GetFileName(image ?? "?") +
                            ") is left alone: silence the page with --mute-audio");
                    }
                    return;
                }
                bool was;
                if (volume.GetMute(out was) != 0) return;
                if (!Seen.ContainsKey(id))
                {
                    bool keeps = KeepsItsMute(was, image, exe);
                    // Seen holds whether the session stays muted at the end.
                    Seen[id] = keeps;
                    said.Add("MUTED " + pid + " " + id);
                    if (keeps) said.Add("NOTE session " + id + " was already muted, and is left muted");
                    else if (was) said.Add("NOTE session " + id + " was already muted, by a shared program: unmuted at the end");
                }
                if (!was) volume.SetMute(true, ref context);
            });
            return said.ToArray();
        }

        // Every session on every active output, read only: "<pid> <muted> <in tree> <instance id>".
        public static string[] List(string exe)
        {
            HashSet<uint> tree = Tree(exe);
            List<string> said = new List<string>();
            EachSession((pid, id, volume) =>
            {
                bool muted;
                if (volume.GetMute(out muted) != 0) return;
                said.Add("SESSION " + pid + " " + (muted ? "muted" : "sounding") + " " +
                    (tree.Contains(pid) ? "app" : "other") + " " + id);
            });
            return said.ToArray();
        }

        // Unmutes each session seen here that does not keep its mute; answers how many.
        public static int Restore()
        {
            int restored = 0;
            Guid context = Guid.Empty;
            EachSession((pid, id, volume) =>
            {
                bool keeps;
                if (!Seen.TryGetValue(id, out keeps) || keeps) return;
                if (volume.SetMute(false, ref context) == 0) restored++;
            });
            return restored;
        }
    }
}
'@

function Say([string] $line) {
  [Console]::Out.WriteLine($line)
  [Console]::Out.Flush()
}

if ($Decide) {
  # For the tests: what the end does with a session of -Image found muted (-WasMuted) or not.
  if ([FreallyShowcase.Quiet]::KeepsItsMute($WasMuted.IsPresent, $Image, $Exe)) { Say 'keep' } else { Say 'unmute' }
  return
}
if ($DecideMute) {
  # For the tests: whether a session of -Image is muted at all.
  if ([FreallyShowcase.Quiet]::Mutes($Image, $Exe)) { Say 'mute' } else { Say 'leave' }
  return
}

if ($List) {
  # Read only: what is sounding, and which of it is the application's. Nothing is muted.
  Say ('TREE ' + (([FreallyShowcase.Quiet]::Tree($Exe) | Sort-Object) -join ' '))
  foreach ($line in [FreallyShowcase.Quiet]::List($Exe)) { Say $line }
  return
}

Say 'READY'
try {
  while ((Test-Path -LiteralPath $Hold) -and (Get-Process -Id $Parent -ErrorAction SilentlyContinue)) {
    foreach ($line in [FreallyShowcase.Quiet]::MuteTree($Exe)) { Say $line }
    Start-Sleep -Milliseconds 200
  }
} finally {
  Say ('RESTORED ' + [FreallyShowcase.Quiet]::Restore())
}
