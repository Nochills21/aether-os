# Sample the process tree of the running demo until the root exits.
# Prints every process seen under the root, with its largest working set:
# pid|parent|name|working set MiB.
# Run through scripts/measure-memory.sh; not a benchmark on its own.
param(
    [int]$Root = 0,
    [int]$Seconds = 180,
    [string]$Out = 'tree.txt'
)

function Get-RootId {
    $shells = Get-CimInstance Win32_Process -Filter "Name='aether-shell.exe'"
    if (-not $shells) { return 0 }
    $newest = $shells | Sort-Object CreationDate -Descending | Select-Object -First 1
    return [int]$newest.ProcessId
}

if ($Root -le 0) { $Root = Get-RootId }
$SeenRows = @{}
$Seen = $false
$Deadline = (Get-Date).AddSeconds($Seconds)

while ((Get-Date) -lt $Deadline) {
    $all = @(Get-CimInstance Win32_Process)
    $root = $all | Where-Object { [int]$_.ProcessId -eq $Root } | Select-Object -First 1
    if (-not $root) {
        if ($Seen) { break }
        if ($Root -le 0) { $Root = Get-RootId }
        Start-Sleep -Milliseconds 300
        continue
    }
    $Seen = $true

    # Walk down from the root so the tree includes the shell's children too.
    $ids = New-Object System.Collections.Generic.List[int]
    $ids.Add($Root)
    $index = 0
    while ($index -lt $ids.Count) {
        $parent = $ids[$index]
        foreach ($child in $all) {
            $cid = [int]$child.ProcessId
            if ([int]$child.ParentProcessId -eq $parent -and -not $ids.Contains($cid)) {
                $ids.Add($cid)
            }
        }
        $index++
    }

    foreach ($id in $ids) {
        $entry = $all | Where-Object { [int]$_.ProcessId -eq $id } | Select-Object -First 1
        if (-not $entry) { continue }
        $proc = Get-Process -Id $id -ErrorAction SilentlyContinue
        $ws = if ($proc) { [math]::Round($proc.WorkingSet64 / 1MB, 1) } else { 0 }
        $old = 0
        if ($SeenRows.ContainsKey($id)) { $old = [double](($SeenRows[$id] -split [char]124)[3]) }
        if ($ws -ge $old) {
            $SeenRows[$id] = "$id|$($entry.ParentProcessId)|$($entry.Name)|$ws"
        }
    }
    Start-Sleep -Milliseconds 500
}

$lines = $SeenRows.Values | Sort-Object
[System.IO.File]::WriteAllText($Out, (($lines) -join "`n") + "`n")
