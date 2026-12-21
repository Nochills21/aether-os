# Host measurement of the compiled shell, not a guest/VM benchmark.
# Starts the real windowed binary, lets it settle, then samples CPU time and
# working set across a fixed window. Run from the repository root:
#   powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/measure-shell-idle.ps1
param(
    [int]$SettleSeconds = 15,
    [int]$WindowSeconds = 60
)
$ErrorActionPreference = 'Stop'
$exe = Join-Path (Split-Path $PSScriptRoot -Parent) 'shell\target\release\aether-shell.exe'
if (-not (Test-Path $exe)) { throw "shell binary not built: $exe" }
$cores = [Environment]::ProcessorCount
# A saved state file skips the first-run wizard so this measures the idle
# desktop, not the welcome screen. The file is temporary and removed below.
$state = Join-Path ([IO.Path]::GetTempPath()) "aether-idle-state-$PID.toml"
New-Item -ItemType File -Path $state -Force | Out-Null
$proc = Start-Process -FilePath $exe -ArgumentList @('--screen', 'desktop', '--size', '1280x800', '--borderless', '--state', $state) -PassThru
try {
    Start-Sleep -Seconds $SettleSeconds
    $proc.Refresh()
    $cpu0 = $proc.TotalProcessorTime.TotalMilliseconds
    $ws0 = $proc.WorkingSet64
    Start-Sleep -Seconds $WindowSeconds
    $proc.Refresh()
    $cpu1 = $proc.TotalProcessorTime.TotalMilliseconds
    $ws1 = $proc.WorkingSet64
    $priv = $proc.PrivateMemorySize64
    $ms = $cpu1 - $cpu0
    $pct = ($ms / 1000.0 / $WindowSeconds) * 100.0 / $cores
    "host: $env:COMPUTERNAME, $cores logical processors, Windows"
    "binary: $exe"
    "state: $state (saved desktop state, first-run wizard skipped)"
    "settle: ${SettleSeconds}s, window: ${WindowSeconds}s"
    ("idle RSS (working set): {0:N1} MB after settle, {1:N1} MB at end" -f ($ws0 / 1MB), ($ws1 / 1MB))
    ("private memory: {0:N1} MB" -f ($priv / 1MB))
    ("CPU time used in window: {0:N1} ms of {1}s wall" -f $ms, $WindowSeconds)
    ("CPU average, one process over {0} cores: {1:N2}%" -f $cores, $pct)
}
finally {
    if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
    Remove-Item -Force -ErrorAction SilentlyContinue $state
}
