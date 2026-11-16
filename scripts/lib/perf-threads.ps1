# One process's threads, as JSON: each thread's name, how often it has been
# switched in so far, and the CPU time it has used.
#
# A thread that wakes is switched in, so the count's growth over a window is
# how often it woke. The name is the one the program gave it
# (`SetThreadDescription`, which Rust's `thread::Builder::name` calls); a
# thread with none reads as an empty name.
#
# Answers `{ at, rows }`: `at` is when the counts were read (milliseconds since
# the epoch). Each row: id, name, switches (so far), cpuMs (so far).

param([Parameter(Mandatory = $true)][int]$ProcessId)

$ErrorActionPreference = 'Stop'

Add-Type -Namespace Freally -Name PerfThreads -MemberDefinition @'
[DllImport("kernel32.dll", SetLastError = true)]
public static extern IntPtr OpenThread(uint access, bool inherit, uint id);
[DllImport("kernel32.dll")]
public static extern bool CloseHandle(IntPtr handle);
[DllImport("kernel32.dll")]
public static extern int GetThreadDescription(IntPtr thread, out IntPtr description);
[DllImport("kernel32.dll")]
public static extern IntPtr LocalFree(IntPtr memory);
'@

function Get-ThreadName([uint32]$id) {
  # THREAD_QUERY_LIMITED_INFORMATION
  $handle = [Freally.PerfThreads]::OpenThread(0x0800, $false, $id)
  if ($handle -eq [IntPtr]::Zero) { return '' }
  try {
    $text = [IntPtr]::Zero
    if ([Freally.PerfThreads]::GetThreadDescription($handle, [ref]$text) -lt 0 -or $text -eq [IntPtr]::Zero) { return '' }
    try { return [System.Runtime.InteropServices.Marshal]::PtrToStringUni($text) }
    finally { [void][Freally.PerfThreads]::LocalFree($text) }
  }
  finally { [void][Freally.PerfThreads]::CloseHandle($handle) }
}

$threads = @(Get-CimInstance Win32_PerfRawData_PerfProc_Thread -Filter "IDProcess=$ProcessId" -Property IDThread, ContextSwitchesPersec, PercentProcessorTime)
$at = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
$rows = @($threads |
    Where-Object { [int]$_.IDThread -ne 0 } |
    ForEach-Object {
      [pscustomobject]@{
        id       = [int]$_.IDThread
        name     = [string](Get-ThreadName ([uint32]$_.IDThread))
        switches = [double]$_.ContextSwitchesPersec
        cpuMs    = [double]$_.PercentProcessorTime / 10000
      }
    })
ConvertTo-Json -InputObject ([pscustomobject]@{ at = $at; rows = $rows }) -Depth 4 -Compress
