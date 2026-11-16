# Every process the app started, as JSON: the app, WebView2's processes, the sandboxes.
#
# The tree is walked by parent process id from the app, so another program's
# WebView2 is never counted. A child must have started after its parent: a
# process id is reused once its owner has gone, and a stale parent id would
# otherwise adopt a stranger.
#
# Answers `{ at, rows }`: `at` is when the CPU times were read (milliseconds
# since the epoch), so two readings give a share whatever the script itself took.
# Each row: pid, ppid, name, commandLine, cpuMs (kernel + user time so far),
# threads, workingBytes (the whole working set, shared pages and all),
# privateBytes (Task Manager's "Memory (active private working set)").

param([Parameter(Mandatory = $true)][int]$ProcessId)

$ErrorActionPreference = 'Stop'

$all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name, CommandLine, KernelModeTime, UserModeTime, ThreadCount, CreationDate, WorkingSetSize
$at = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
$children = @{}
foreach ($process in $all) {
  $parent = [int]$process.ParentProcessId
  if (-not $children.ContainsKey($parent)) { $children[$parent] = New-Object System.Collections.ArrayList }
  [void]$children[$parent].Add($process)
}

$tree = New-Object System.Collections.ArrayList
$queue = New-Object System.Collections.Queue
$root = $all | Where-Object { $_.ProcessId -eq $ProcessId } | Select-Object -First 1
if ($null -ne $root) {
  [void]$tree.Add($root)
  $queue.Enqueue($root)
}
while ($queue.Count -gt 0) {
  $parent = $queue.Dequeue()
  $id = [int]$parent.ProcessId
  if (-not $children.ContainsKey($id)) { continue }
  foreach ($child in $children[$id]) {
    if ([int]$child.ProcessId -eq $id) { continue }
    if ($null -ne $child.CreationDate -and $null -ne $parent.CreationDate -and $child.CreationDate -lt $parent.CreationDate) { continue }
    [void]$tree.Add($child)
    $queue.Enqueue($child)
  }
}

$ids = @($tree | ForEach-Object { [int]$_.ProcessId })
$private = @{}
Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate |
  Where-Object { $ids -contains [int]$_.IDProcess } |
  ForEach-Object { $private[[int]$_.IDProcess] = [double]$_.WorkingSetPrivate }

$rows = @($tree | ForEach-Object {
    [pscustomobject]@{
      pid          = [int]$_.ProcessId
      ppid         = [int]$_.ParentProcessId
      name         = [string]$_.Name
      commandLine  = [string]$_.CommandLine
      cpuMs        = ([double]$_.KernelModeTime + [double]$_.UserModeTime) / 10000
      threads      = [int]$_.ThreadCount
      workingBytes = [double]$_.WorkingSetSize
      privateBytes = if ($private.ContainsKey([int]$_.ProcessId)) { $private[[int]$_.ProcessId] } else { $null }
    }
  })
ConvertTo-Json -InputObject ([pscustomobject]@{ at = $at; rows = $rows }) -Depth 4 -Compress
