# Runs as the current user. No installation, elevation or machine-wide policy change.
[CmdletBinding()]
param(
    [ValidateSet('virtual', 'native')]
    [string]$Mode = 'virtual',
    [ValidateRange(1, 65535)]
    [int]$Port = 17890,
    [switch]$Tray
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'This launcher requires Windows.' }
$root = Split-Path -Parent $PSScriptRoot
$binary = Join-Path $root 'hub-daemon.exe'
if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) {
    throw 'Extract the complete portable ZIP first, then run scripts/start-masterhub.ps1.'
}
# Refuse an occupied port rather than opening an unrelated local service.
$probe = [Net.Sockets.TcpClient]::new()
try {
    $pending = $probe.ConnectAsync('127.0.0.1', $Port)
    try { $null = $pending.Wait(500) } catch { }
    if ($probe.Connected) { throw "Port $Port is already in use. Stop the previous instance or choose -Port 17891." }
} finally { $probe.Dispose() }

$data = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) "masterhub-rs/$Mode-$Port"
New-Item -ItemType Directory -Path $data -Force | Out-Null
$config = Join-Path $data 'profiles.json'
$daemonArgs = @('--serve', '--mode', $Mode, '--port', "$Port", '--config', ('"' + $config + '"'))
if ($Tray) { $daemonArgs += '--tray' }
$daemon = Start-Process -FilePath $binary -ArgumentList $daemonArgs -WorkingDirectory $root -WindowStyle Hidden -PassThru
$url = "http://127.0.0.1:$Port"
$ready = $false
try {
    $deadline = [DateTime]::UtcNow.AddSeconds(30)
    while ([DateTime]::UtcNow -lt $deadline) {
        if ($daemon.HasExited) { throw "Engine exited with code $($daemon.ExitCode)." }
        try {
            $health = Invoke-RestMethod -Uri "$url/api/health" -TimeoutSec 1
            if ($health.mode -eq $Mode -and $health.version -and -not $daemon.HasExited) {
                $ready = $true
                break
            }
        } catch { }
        Start-Sleep -Milliseconds 200
    }
    if (-not $ready) { throw 'Engine did not become ready within 30 seconds.' }
} catch {
    if (-not $daemon.HasExited) { $daemon.Kill() }
    throw
}
Write-Host "MasterHub ready: $url (PID $($daemon.Id), mode $Mode)"
Write-Host "Settings: $data"
Write-Host "To stop: use the tray Exit command, or run Stop-Process -Id $($daemon.Id)"
Start-Process $url
