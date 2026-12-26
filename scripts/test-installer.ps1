# Installs Starlatch, updates it and removes it again. Only for a computer that is thrown away
# afterwards, such as the one of the release workflow: it works on the real folders of the user.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Setup)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'This would replace the Starlatch of this computer. It runs in the release workflow.' }

$app = Join-Path $env:LOCALAPPDATA 'Programs\MasterHub'
$window = Join-Path $app 'masterhub-window.exe'
$settings = Join-Path $env:LOCALAPPDATA 'masterhub-rs\virtual-17890'
$startup = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{6F0B0B52-5C0E-4B0B-9C53-7A1D2F1C8E41}_is1'
$programs = [Environment]::GetFolderPath('Programs')
$menu = Join-Path $programs 'Starlatch.lnk'
# What the program was called before. The software of the vendor may have an icon of this name, too.
$former = Join-Path $programs 'MasterHub.lnk'
# An early preview had this one. By number, for a PowerShell that reads the file in another code page.
$console = Join-Path $programs "MasterHub $(-join [char[]](0x63A7, 0x5236, 0x53F0)).lnk"
$silent = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'

function Assert([bool]$Right, [string]$What) {
    if (-not $Right) { throw "Wrong: $What" }
    Write-Host "ok: $What"
}
function Wait-Until([scriptblock]$Condition) {
    foreach ($turn in 1..100) { if (& $Condition) { return $true }; Start-Sleep -Milliseconds 300 }
    $false
}
function Test-Engine {
    try { (Invoke-RestMethod 'http://127.0.0.1:17890/api/health' -TimeoutSec 3).mode -eq 'virtual' } catch { $false }
}
function Set-Icon([string]$Path, [string]$Target) {
    # Under a plain name first: WScript.Shell cannot save a Chinese one on a Windows of another language.
    $plain = Join-Path $env:RUNNER_TEMP 'icon.lnk'
    $icon = (New-Object -ComObject WScript.Shell).CreateShortcut($plain)
    $icon.TargetPath = $Target
    $icon.Save()
    Move-Item -Force $plain $Path
}
function Invoke-Program([string]$File, [string[]]$Arguments) {
    $run = Start-Process $File -ArgumentList $Arguments -Wait -PassThru
    Assert ($run.ExitCode -eq 0) "$(Split-Path -Leaf $File) ends without a mistake"
}

$Setup = (Resolve-Path $Setup).Path
Invoke-Program $Setup $silent
Assert ((Test-Path $window) -and (Test-Path (Join-Path $app 'hub-daemon.exe'))) 'both programs are installed'
Assert (Test-Path $menu) 'the start menu has it'
Assert ((Get-ItemProperty $entry).DisplayName -eq 'Starlatch') 'Windows lists it among the apps'

# The virtual modules: there is no device here.
Start-Process $window -ArgumentList '--virtual'
Assert (Wait-Until { Test-Engine }) 'the window starts the engine'
Assert (Wait-Until { @(Get-Process masterhub-window -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0).Count -eq 1 }) 'there is one window'
$named = Wait-Until { @(Get-Process masterhub-window -ErrorAction SilentlyContinue | Where-Object MainWindowTitle -eq 'Starlatch').Count -eq 1 }
if (-not $named) { Get-Process masterhub-window | Format-List Id, MainWindowHandle, MainWindowTitle, StartTime | Out-String | Write-Host }
Assert $named 'the window has its name'
Start-Process $window -ArgumentList '--virtual' -Wait
Assert (@(Get-Process masterhub-window).Count -eq 1) 'opening it again shows the same window'
Invoke-Program $window '--virtual', '--quit'
$closed = Wait-Until { -not (Get-Process masterhub-window -ErrorAction SilentlyContinue) }
if (-not $closed) { Get-Process masterhub-window | Format-List Id, MainWindowHandle, MainWindowTitle, Responding, StartTime | Out-String | Write-Host }
Assert $closed 'quitting closes the window'

# Quitting while the browser part takes its time. It waits a minute for a debugger, in a folder of
# its own, because one that already runs would be used again.
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--wait-for-debugger'
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $env:RUNNER_TEMP 'slow-webview2'
Start-Process $window -ArgumentList '--virtual'
Remove-Item Env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS, Env:WEBVIEW2_USER_DATA_FOLDER
Assert (Wait-Until { @(Get-Process masterhub-window -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0).Count -eq 1 }) 'a window that loads slowly is there'
Invoke-Program $window '--virtual', '--quit'
Assert (-not (Get-Process masterhub-window -ErrorAction SilentlyContinue)) 'quitting closes it while it still loads'

1..5 | ForEach-Object { Start-Process $window -ArgumentList '--virtual' }
Assert (Wait-Until { @(Get-Process masterhub-window -ErrorAction SilentlyContinue).Count -eq 1 -and (Test-Engine) }) 'five impatient clicks open one window'

# Without WebView2 the console opens in the browser. The empty folder hides it.
Stop-Process -Name masterhub-window
$env:WEBVIEW2_BROWSER_EXECUTABLE_FOLDER = (New-Item -ItemType Directory -Force (Join-Path $env:RUNNER_TEMP 'no-webview2')).FullName
$browsers = { @(Get-Process msedge, chrome, firefox -ErrorAction SilentlyContinue).Count }
$before = & $browsers
Start-Process $window -ArgumentList '--virtual'
Assert (Wait-Until { (& $browsers) -gt $before }) 'without WebView2 the browser opens'
Assert (Wait-Until { -not (Get-Process masterhub-window -ErrorAction SilentlyContinue) }) 'and no empty window stays'
Remove-Item Env:WEBVIEW2_BROWSER_EXECUTABLE_FOLDER
Start-Process $window -ArgumentList '--virtual'
Assert (Wait-Until { @(Get-Process masterhub-window -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0).Count -eq 1 }) 'the window is back'

# An update, over a version that left other files behind, while the program runs.
New-Item -ItemType Directory -Force (Join-Path $app 'app\device') | Out-Null
$old = (Join-Path $app 'app\device\dial-0.webp'), (Join-Path $app 'Start MasterHub.cmd')
$own = (Join-Path $app 'app\my-notes.txt'), (Join-Path $app 'my.cmd')
$old + $own | ForEach-Object { Set-Content $_ 'old' }
if (-not (Test-Path $startup)) { New-Item $startup | Out-Null }
$arguments = '--serve --mode native --tray --config "C:\My settings\profiles.json"'
Set-ItemProperty $startup 'masterhub-rs' "`"C:\Old place\hub-daemon.exe`" $arguments"
Set-Content (Join-Path $settings 'kept.txt') 'mine'
# It was called MasterHub then.
Move-Item $menu $former
Set-Icon $former $window
Set-Icon $console (Join-Path $app 'Start MasterHub.cmd')
Invoke-Program $Setup $silent
Assert ((Test-Path $menu) -and -not (Test-Path $former)) 'the start menu has it once, under the new name'
Assert (-not (Test-Path $console)) 'the icon of an early preview is gone'
Assert (-not (Test-Engine)) 'the update ended the engine'
Assert (-not (Get-Process masterhub-window, hub-daemon -ErrorAction SilentlyContinue)) 'nothing of the old version runs'
Assert (-not ($old | Where-Object { Test-Path $_ })) 'files of the old version are gone'
Assert (-not ($own | Where-Object { -not (Test-Path $_) })) 'files of the user are kept'
Assert ((Get-ItemProperty $startup).'masterhub-rs' -eq "`"$(Join-Path $app 'hub-daemon.exe')`" $arguments") 'Windows starts the new version'
Assert (@((Get-Item $startup).GetValueNames() | Where-Object { $_ -match 'masterhub|starlatch' }).Count -eq 1) 'and starts it once'

# The icon of another program with the former name stays.
$former, $console | ForEach-Object { Set-Icon $_ (Join-Path $env:SystemRoot 'notepad.exe') }
Invoke-Program $Setup $silent
Assert ((Test-Path $former) -and (Test-Path $console)) 'icons of somebody else are kept'

# Removing it while it runs and starts with Windows.
Start-Process $window -ArgumentList '--virtual'
Assert (Wait-Until { Test-Engine }) 'the updated program runs'
Invoke-Program (Join-Path $app 'unins000.exe') $silent
Assert (Wait-Until { -not (Test-Path $window) }) 'the programs are gone'
Assert (-not (Test-Engine)) 'removing it ended the engine'
Assert (-not (Test-Path $entry)) 'Windows does not list it any more'
Assert (-not (Test-Path $menu)) 'the start menu does not have it any more'
Assert ($null -eq (Get-ItemProperty $startup).PSObject.Properties['masterhub-rs']) 'it does not start with Windows any more'
Assert (Test-Path (Join-Path $settings 'kept.txt')) 'the settings are kept'
