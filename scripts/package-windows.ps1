# Build a clean-room, portable Windows x64 bundle. Requires Rust MSVC and Python 3.
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Packaging requires Windows.' }
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
$stage = $null
try {
    python scripts/check-public-safety.py
    if ($LASTEXITCODE -ne 0) { throw 'Public safety gate failed; no package created.' }
    cargo build --locked --release --package hub-daemon --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Could not resolve Cargo target directory.' }
    $release = Join-Path $metadata.target_directory 'x86_64-pc-windows-msvc/release'
    $binary = Join-Path $release 'hub-daemon.exe'
    # Starts the engine without a console window at sign-in.
    $background = Join-Path $release 'hub-daemon-background.exe'
    foreach ($file in @($binary, $background)) {
        if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw 'Release binary missing.' }
    }

    $dist = [IO.Path]::GetFullPath((Join-Path $root 'dist'))
    New-Item -ItemType Directory -Path $dist -Force | Out-Null
    $stage = Join-Path $dist ('package-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $stage | Out-Null
    Copy-Item -LiteralPath $binary, $background -Destination $stage
    # Use tracked UI files only; never include local profiles, credentials or build outputs.
    $appFiles = @(git ls-files -- app/)
    if ($LASTEXITCODE -ne 0 -or $appFiles.Count -eq 0) { throw 'Tracked app files unavailable.' }
    $files = $appFiles + @('config/quirks.toml', 'scripts/start-masterhub.ps1',
        'README.md', 'docs/USER_GUIDE.md', 'LICENSE-MIT', 'LICENSE-APACHE')
    $files += 'THIRD_PARTY_NOTICES.md'
    foreach ($file in $files) {
        $destination = Join-Path $stage $file
        New-Item -ItemType Directory -Path (Split-Path -Parent $destination) -Force | Out-Null
        Copy-Item -LiteralPath (Join-Path $root $file) -Destination $destination
    }
    $archive = Join-Path $dist 'masterhub-rs-windows-x64.zip'
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $archive -CompressionLevel Optimal -Force
    $hash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText((Join-Path $dist 'SHA256SUMS.txt'),
        "$hash  masterhub-rs-windows-x64.zip`n", [Text.Encoding]::ASCII)
    $bytes = (Get-Item -LiteralPath $binary).Length
    Write-Host ("hub-daemon.exe: {0} bytes ({1:N3} MB / {2:N3} MiB)" -f $bytes, ($bytes / 1000000), ($bytes / 1MB))
    Write-Host "Created $archive and SHA256SUMS.txt"
} finally {
    if ($stage -and (Test-Path -LiteralPath $stage)) {
        # A recursive removal must stay in this repository's dist directory.
        $resolved = (Resolve-Path -LiteralPath $stage).Path
        if ((Split-Path -Parent $resolved) -ne $dist) { throw 'Unsafe staging cleanup path.' }
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
    Pop-Location
}
