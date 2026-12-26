# Build a clean-room, portable Windows x64 bundle. Requires Rust MSVC and Python 3.
[CmdletBinding()]
param(
    # The compiler of Inno Setup 7, ISCC.exe. With it, the installer is built, too.
    [string]$InnoSetup
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Packaging requires Windows.' }
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
$stage = $null
try {
    python scripts/check-public-safety.py
    if ($LASTEXITCODE -ne 0) { throw 'Public safety gate failed; no package created.' }
    python scripts/check-languages.py
    if ($LASTEXITCODE -ne 0) { throw 'A language is incomplete; no package created.' }
    cargo build --locked --release --package hub-daemon --package hub-window --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Could not resolve Cargo target directory.' }
    $release = Join-Path $metadata.target_directory 'x86_64-pc-windows-msvc/release'
    $binaries = @('hub-daemon.exe', 'masterhub-window.exe') | ForEach-Object { Join-Path $release $_ }
    foreach ($binary in $binaries) { if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) { throw 'Release binary missing.' } }

    $dist = [IO.Path]::GetFullPath((Join-Path $root 'dist'))
    New-Item -ItemType Directory -Path $dist -Force | Out-Null
    $stage = Join-Path $dist ('package-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $stage | Out-Null
    Copy-Item -LiteralPath $binaries -Destination $stage
    # Use tracked UI files only; never include local profiles, credentials or build outputs.
    $appFiles = @(git ls-files -- app/)
    if ($LASTEXITCODE -ne 0 -or $appFiles.Count -eq 0) { throw 'Tracked app files unavailable.' }
    $files = $appFiles + @('config/quirks.toml', 'scripts/start-masterhub.ps1', 'scripts/start-native.ps1',
        'scripts/language.ps1',
        'README.md', 'docs/USER_GUIDE.md', 'docs/USER_GUIDE.en.md', 'docs/USER_GUIDE.zh-Hans.md',
        'docs/USER_GUIDE.ja.md', 'docs/USER_GUIDE.de.md', 'LICENSE-MIT', 'LICENSE-APACHE', 'THIRD_PARTY_NOTICES.md')
    foreach ($file in $files) {
        $destination = Join-Path $stage $file
        New-Item -ItemType Directory -Path (Split-Path -Parent $destination) -Force | Out-Null
        Copy-Item -LiteralPath (Join-Path $root $file) -Destination $destination
    }
    # What people double-click lies at the top.
    Copy-Item -Path (Join-Path $root 'packaging/*.cmd') -Destination $stage
    $archive = Join-Path $dist 'masterhub-rs-windows-x64.zip'
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $archive -CompressionLevel Optimal -Force
    $made = @($archive)
    if ($InnoSetup) {
        $version = ($metadata.packages | Where-Object name -eq 'hub-daemon').version
        # Windows wants four numbers: 0.1.0-preview.6 is 0.1.0.6, and 0.1.0 is 0.1.0.65535.
        $numbers = if ($version -match '^(\d+\.\d+\.\d+)-\D*(\d+)$') { "$($Matches[1]).$($Matches[2])" } else { "$version.65535" }
        & $InnoSetup /Qp "/DAppVersion=$version" "/DFileVersion=$numbers" "/DStage=$stage" "/O$dist" (Join-Path $root 'packaging/masterhub.iss')
        if ($LASTEXITCODE -ne 0) { throw 'The installer could not be built.' }
        $made += Join-Path $dist 'MasterHub-Setup-x64.exe'
    }
    $sums = foreach ($file in $made) {
        "$((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant())  $(Split-Path -Leaf $file)"
    }
    [IO.File]::WriteAllText((Join-Path $dist 'SHA256SUMS.txt'), (($sums -join "`n") + "`n"), [Text.Encoding]::ASCII)
    foreach ($file in $binaries + $made) { Write-Host ("{0}: {1:N3} MB" -f (Split-Path -Leaf $file), ((Get-Item -LiteralPath $file).Length / 1000000)) }
    Write-Host "Created $($made -join ', ') and SHA256SUMS.txt"
} finally {
    if ($stage -and (Test-Path -LiteralPath $stage)) {
        # A recursive removal must stay in this repository's dist directory.
        $resolved = (Resolve-Path -LiteralPath $stage).Path
        if ((Split-Path -Parent $resolved) -ne $dist) { throw 'Unsafe staging cleanup path.' }
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
    Pop-Location
}
