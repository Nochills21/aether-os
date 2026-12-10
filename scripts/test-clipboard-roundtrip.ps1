# Save the person's clipboard, run the shell's real clipboard self-test, then
# put the clipboard back exactly as it was and check the result.
#
#   powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/test-clipboard-roundtrip.ps1
#
# The script refuses to run when the clipboard holds a format it cannot save and
# restore byte for byte, so nothing of the person's is lost.

param(
    [string]$Shell = "shell\target\release\aether-shell.exe"
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Windows.Forms

if (-not (Test-Path $Shell)) {
    Write-Output "missing shell binary: $Shell (build it first with cargo build --release)"
    exit 6
}

$data = [System.Windows.Forms.Clipboard]::GetDataObject()
if ($null -eq $data) {
    Write-Output "refused: the clipboard is empty, nothing to save; the probe was not run"
    exit 3
}

$saved = @()
foreach ($format in $data.GetFormats()) {
    $value = $data.GetData($format)
    if ($value -is [System.IO.MemoryStream]) {
        $saved += [pscustomobject]@{ f = $format; kind = "bytes"; b64 = [Convert]::ToBase64String($value.ToArray()) }
    }
    elseif ($value -is [string]) {
        $saved += [pscustomobject]@{ f = $format; kind = "text"; text = $value }
    }
    else {
        Write-Output ("refused: cannot save and restore format {0} ({1}); the probe was not run" -f $format, $value.GetType().FullName)
        exit 2
    }
}

$save = Join-Path $env:TEMP ("aether-clipboard-" + [guid]::NewGuid().ToString("N") + ".json")
$saved | ConvertTo-Json -Depth 4 -Compress | Set-Content -Path $save -Encoding UTF8
Write-Output ("saved {0} format(s) to {1}" -f $saved.Count, $save)

& $Shell --test-clipboard
$code = $LASTEXITCODE

$restored = Get-Content -Path $save -Raw | ConvertFrom-Json
$object = New-Object System.Windows.Forms.DataObject
foreach ($item in $restored) {
    if ($item.kind -eq "text") {
        $object.SetData($item.f, [string]$item.text)
    }
    else {
        $object.SetData($item.f, (New-Object System.IO.MemoryStream(, [Convert]::FromBase64String($item.b64))))
    }
}
[System.Windows.Forms.Clipboard]::SetDataObject($object, $true)
Start-Sleep -Milliseconds 400

$after = [System.Windows.Forms.Clipboard]::GetDataObject()
$names = @($after.GetFormats())
$missing = @($saved | Where-Object { $names -notcontains $_.f })
if ($missing.Count -gt 0) {
    Write-Output ("FAIL restore: missing " + (($missing | ForEach-Object { $_.f }) -join ", ") + "; the saved data is at " + $save)
    exit 4
}

$mismatch = @()
foreach ($item in $saved) {
    $value = $after.GetData($item.f)
    if ($item.kind -eq "text") {
        if ([string]$value -ne [string]$item.text) { $mismatch += $item.f }
    }
    else {
        if ($value -is [System.IO.MemoryStream]) {
            $again = [Convert]::ToBase64String($value.ToArray())
        }
        else {
            $again = [Convert]::ToBase64String([byte[]]$value)
        }
        if ($again -ne $item.b64) { $mismatch += $item.f }
    }
}
if ($mismatch.Count -gt 0) {
    Write-Output ("FAIL restore: content differs for " + ($mismatch -join ", ") + "; the saved data is at " + $save)
    exit 5
}

Write-Output ("restored {0} format(s); the clipboard is back to what it was" -f $saved.Count)
Remove-Item $save -Force
exit $code
