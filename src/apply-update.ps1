param([int]$ParentPid,[string]$InstallDir,[string]$WorkDir)
$ErrorActionPreference = 'Stop'
$names = @('bepis-downloader.exe','selenium-manager.exe')
$backup = Join-Path $WorkDir 'backup'
$installed = @()
try {
    $p = Get-Process -Id $ParentPid -ErrorAction SilentlyContinue
    if ($p -and -not $p.WaitForExit(120000)) { throw 'Application did not exit' }
    New-Item -ItemType Directory -Force $backup | Out-Null
    foreach ($name in $names) {
        $target = Join-Path $InstallDir $name
        if (Test-Path -LiteralPath $target) { Copy-Item -LiteralPath $target -Destination (Join-Path $backup $name) }
    }
    foreach ($name in $names) {
        $target = Join-Path $InstallDir $name
        $source = Join-Path (Join-Path $WorkDir 'payload') $name
        $installed += $name
        $done = $false
        for ($i=0; $i -lt 60; $i++) {
            try { Copy-Item -LiteralPath $source -Destination $target -Force -ErrorAction Stop; $done=$true; break }
            catch { Start-Sleep -Seconds 2 }
        }
        if (-not $done) { throw "Could not replace $name" }
    }
    Start-Process -FilePath (Join-Path $InstallDir 'bepis-downloader.exe') -WorkingDirectory $InstallDir
} catch {
    $failure = $_
    foreach ($name in $installed) {
        $old = Join-Path $backup $name
        $target = Join-Path $InstallDir $name
        try {
            if (Test-Path -LiteralPath $old) { Copy-Item -LiteralPath $old -Destination $target -Force }
            else { Remove-Item -LiteralPath $target -ErrorAction SilentlyContinue }
        } catch { Add-Content -LiteralPath (Join-Path $WorkDir 'update-error.txt') -Value $_ }
    }
    Add-Content -LiteralPath (Join-Path $WorkDir 'update-error.txt') -Value $failure
    try { Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.MessageBox]::Show("Update failed. See $WorkDir", "BepisDB Downloader") | Out-Null } catch {}
    exit 1
}
Remove-Item -LiteralPath $WorkDir -Recurse -Force -ErrorAction SilentlyContinue
