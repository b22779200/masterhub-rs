# Runs as the current user. No installation, elevation or machine-wide policy change.
# Keep the UTF-8 mark at the start of this file: Windows PowerShell 5.1 needs it.
[CmdletBinding()]
param(
    [ValidateSet('virtual', 'native')]
    [string]$Mode = 'virtual',
    [ValidateRange(1, 65535)]
    [int]$Port = 17890,
    [switch]$Tray,
    # Starts another copy next to a running one. Two native copies react to every key twice.
    [switch]$AllowMultipleInstances,
    [switch]$NoBrowser
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$data = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) "masterhub-rs/$Mode-$Port"
. (Join-Path $PSScriptRoot 'language.ps1')
Set-Language $data
if ($env:OS -ne 'Windows_NT') { throw (T '這個啟動腳本只能在 Windows 使用。') }
$root = Split-Path -Parent $PSScriptRoot
$binary = Join-Path $root 'hub-daemon.exe'
if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) {
    throw (T '找不到 hub-daemon.exe。請先將 ZIP 完整解壓，再執行 scripts/start-masterhub.ps1。')
}

function Open-Console([string]$Url) {
    if ($NoBrowser) { return }
    # The window of MasterHub, or the browser in a folder without it.
    $window = Join-Path $root 'masterhub-window.exe'
    if (Test-Path -LiteralPath $window -PathType Leaf) {
        $windowArgs = @('--port', ([Uri]$Url).Port)
        if ($Mode -eq 'virtual') { $windowArgs += '--virtual' }
        Start-Process -FilePath $window -ArgumentList $windowArgs
    }
    else { Start-Process $Url }
}

# The engines of this sign-in session, whatever port they use. Only one may run in it.
function Get-Engine {
    $session = (Get-Process -Id $PID).SessionId
    @(Get-Process -Name 'hub-daemon' -ErrorAction SilentlyContinue |
        Where-Object { $_.SessionId -eq $session })
}

function Find-Console {
    foreach ($engine in Get-Engine) {
        $listening = @(Get-NetTCPConnection -State Listen -OwningProcess $engine.Id -ErrorAction SilentlyContinue)
        foreach ($entry in $listening) {
            $address = "http://127.0.0.1:$($entry.LocalPort)"
            try {
                $health = Invoke-RestMethod -Uri "$address/api/health" -TimeoutSec 2
                if ($health.version -and $health.mode) {
                    return [pscustomobject]@{ Url = $address; Mode = $health.mode; Id = $engine.Id }
                }
            } catch { }
        }
    }
}

$modeNames = @{ virtual = (T '虛擬體驗'); native = (T '實機控制') }
if (-not $AllowMultipleInstances -and @(Get-Engine).Count -gt 0) {
    # It may have been started a moment ago.
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do {
        $console = Find-Console
        if ($console) { break }
        Start-Sleep -Milliseconds 300
    } while (@(Get-Engine).Count -gt 0 -and [DateTime]::UtcNow -lt $deadline)
    if ($console) {
        Write-Host (T 'MasterHub 已經在執行，直接開啟原本的控制台：{0}' $console.Url)
        if ($console.Mode -ne $Mode) {
            Write-Host (T '目前是「{0}」。要改用「{1}」，請先結束它，再執行一次。' $modeNames[$console.Mode] $modeNames[$Mode])
        }
        Write-Host (T '結束方式：系統匣圖示選「完全結束」；沒有圖示時執行 taskkill /PID {0}' $console.Id)
        Open-Console $console.Url
        exit 0
    }
    if (@(Get-Engine).Count -gt 0) {
        throw (T 'MasterHub 已經在執行，但控制台沒有回應。請從系統匣圖示選「完全結束」，或重新登入電腦後再試。')
    }
}

# Refuse an occupied port rather than opening an unrelated local service.
$probe = [Net.Sockets.TcpClient]::new()
try {
    $pending = $probe.ConnectAsync('127.0.0.1', $Port)
    try { $null = $pending.Wait(500) } catch { }
    if ($probe.Connected) {
        $other = if ($Port -eq 17891) { 17892 } else { 17891 }
        throw (T '連接埠 {0} 已被另一個程式使用，請換一個連接埠，例如加上 -Port {1}。' $Port $other)
    }
} finally { $probe.Dispose() }

New-Item -ItemType Directory -Path $data -Force | Out-Null
$config = Join-Path $data 'profiles.json'
$daemonArgs = @('--serve', '--mode', $Mode, '--port', "$Port", '--config', ('"' + $config + '"'))
if ($Tray) { $daemonArgs += '--tray' }
if ($AllowMultipleInstances) { $daemonArgs += '--allow-multiple-instances' }
# Hidden, so there is no black window that somebody could close by mistake.
$daemon = Start-Process -FilePath $binary -ArgumentList $daemonArgs -WorkingDirectory $root -WindowStyle Hidden -PassThru
$url = "http://127.0.0.1:$Port"
$ready = $false
try {
    $deadline = [DateTime]::UtcNow.AddSeconds(30)
    while ([DateTime]::UtcNow -lt $deadline) {
        if ($daemon.HasExited) {
            throw (T '引擎沒有啟動成功（代碼 {0}）。請在終端機執行 hub-daemon.exe --serve --console 查看原因。' $daemon.ExitCode)
        }
        try {
            $health = Invoke-RestMethod -Uri "$url/api/health" -TimeoutSec 1
            if ($health.mode -eq $Mode -and $health.version -and -not $daemon.HasExited) {
                $ready = $true
                break
            }
        } catch { }
        Start-Sleep -Milliseconds 200
    }
    if (-not $ready) { throw (T '引擎在 30 秒內沒有準備好。') }
} catch {
    if (-not $daemon.HasExited) { $daemon.Kill() }
    throw
}
Write-Host (T 'MasterHub 已準備好：{0}（{1}，PID {2}）' $url $modeNames[$Mode] $daemon.Id)
Write-Host (T '設定資料夾：{0}' $data)
Write-Host (T '結束方式：系統匣圖示選「完全結束」；沒有圖示時執行 taskkill /PID {0}' $daemon.Id)
Open-Console $url
