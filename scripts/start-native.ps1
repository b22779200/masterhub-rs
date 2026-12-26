# Starts MasterHub for the real modules. Behind "開始使用.cmd".
# Keep the UTF-8 mark at the start of this file: Windows PowerShell 5.1 needs it.
[CmdletBinding()]
param(
    [ValidateRange(1, 65535)]
    [int]$Port = 17890,
    # Does not ask before the first start.
    [switch]$Yes,
    [switch]$NoBrowser
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'language.ps1')
try {
    $base = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'masterhub-rs'
    $own = Join-Path $base "native-$Port"
    Set-Language $own
    $exe = Join-Path (Split-Path -Parent $PSScriptRoot) 'hub-daemon.exe'
    $native = @(Get-CimInstance Win32_Process -Filter "Name = 'hub-daemon.exe'" |
        Where-Object { $_.CommandLine -match '--mode\s+native' -and $_.ExecutablePath -ne $exe })
    if ($native.Count) {
        throw (T '另一個資料夾裡的 MasterHub 還開著。請從右下角圖示選「完全結束」，再執行一次。')
    }

    if (-not (Test-Path -LiteralPath $own)) {
        Write-Host ''
        Write-Host (T '第一次使用。MasterHub 會把 15 鍵螢幕和螢幕旋鈕切到由電腦控制，並送出圖示、燈光和亮度。')
        Write-Host (T '畫面會先黑一下，這是正常的。不會更新韌體，也不會永久改寫裝置；結束時會還給裝置自己。')
        Write-Host (T '請先關掉原廠軟體。') -ForegroundColor Yellow
        if (-not $Yes) {
            $answer = Read-Host (T '按 Enter 開始，輸入 n 取消')
            if ("$answer".Trim() -ne '') { Write-Host (T '已取消，沒有送出任何東西。'); exit 0 }
        }
        # A test version kept its settings in a folder of its own port. The latest ones are copied, never moved.
        $before = @(Get-ChildItem -LiteralPath $base -Directory -Filter 'native-*' -ErrorAction SilentlyContinue |
            ForEach-Object { Get-Item -LiteralPath (Join-Path $_.FullName 'profiles.json') -ErrorAction SilentlyContinue } |
            Sort-Object LastWriteTime -Descending)
        if ($before.Count) {
            $part = "$own.copying"
            Copy-Item -LiteralPath $before[0].DirectoryName -Destination $part -Recurse
            Rename-Item -LiteralPath $part -NewName (Split-Path -Leaf $own)
            Write-Host (T '已複製上一版的設定（{0}），原來的沒有動。' $before[0].Directory.Name)
        }
    }
    & (Join-Path $PSScriptRoot 'start-masterhub.ps1') -Mode native -Port $Port -Tray -NoBrowser:$NoBrowser
    exit 0
} catch {
    Write-Host ''
    Write-Host $_.Exception.Message -ForegroundColor Red
    exit 1
}
