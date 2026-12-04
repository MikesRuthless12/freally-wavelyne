# Brings a process's main window back from minimised, as a click on its
# taskbar button does. The app has a command to minimise and none to restore
# (a producer restores from the taskbar), so the measuring run asks Windows.

param([Parameter(Mandatory = $true)][int]$ProcessId)

$ErrorActionPreference = 'Stop'

Add-Type -Namespace Freally -Name PerfWindow -MemberDefinition @'
[DllImport("user32.dll")]
public static extern bool ShowWindowAsync(IntPtr window, int command);
'@

$window = (Get-Process -Id $ProcessId).MainWindowHandle
if ($window -eq [IntPtr]::Zero) { throw "process $ProcessId has no main window" }
# SW_RESTORE
[void][Freally.PerfWindow]::ShowWindowAsync($window, 9)
