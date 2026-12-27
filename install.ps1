# KernDeck verified one-line Windows installer (windows-x86_64).
# Usage:
#   irm https://raw.githubusercontent.com/bary-lab/kerndeck/main/install.ps1 | iex
# Environment overrides:
#   $env:KERNDECK_VERSION = "v6.4.0"
#   $env:KERNDECK_INSTALL_DIR = "$env:USERPROFILE\.local\bin"

$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Repo = "bary-lab/kerndeck"
$Version = if ($env:KERNDECK_VERSION) { $env:KERNDECK_VERSION } else { "latest" }
$InstallDir = if ($env:KERNDECK_INSTALL_DIR) { $env:KERNDECK_INSTALL_DIR } else { Join-Path $env:USERPROFILE ".local\bin" }

$Arch = $env:PROCESSOR_ARCHITECTURE
if ($Arch -and $Arch -ne "AMD64" -and $Arch -ne "x86_64") {
    throw "Unsupported Windows architecture '$Arch' (prebuilt binary targets windows-x86_64)."
}

$Archive = "kerndeck-windows-x86_64.zip"
$BaseUrl = if ($Version -eq "latest") {
    "https://github.com/$Repo/releases/latest/download"
} else {
    "https://github.com/$Repo/releases/download/$Version"
}

$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("kerndeck-install-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null

try {
    $ZipPath = Join-Path $TmpDir $Archive
    $SumsPath = Join-Path $TmpDir "SHA256SUMS.txt"

    Write-Host "Downloading $Archive ($Version)..."
    Invoke-WebRequest -Uri "$BaseUrl/$Archive" -OutFile $ZipPath
    Invoke-WebRequest -Uri "$BaseUrl/SHA256SUMS.txt" -OutFile $SumsPath

    $ExpectedHash = $null
    foreach ($line in (Get-Content -Path $SumsPath)) {
        if ($line -match '^\s*([0-9a-fA-F]{64})\s+\*?(.+?)\s*$') {
            if ($Matches[2] -eq $Archive) {
                $ExpectedHash = $Matches[1].ToLowerInvariant()
                break
            }
        }
    }
    if (-not $ExpectedHash) {
        throw "Checksum entry for $Archive not found in SHA256SUMS.txt"
    }

    $ActualHash = (Get-FileHash -Algorithm SHA256 -Path $ZipPath).Hash.ToLowerInvariant()
    if ($ActualHash -ne $ExpectedHash) {
        throw "SHA-256 mismatch for $Archive (expected $ExpectedHash, got $ActualHash)"
    }
    Write-Host "Verified SHA-256: $ActualHash"

    $ExtractDir = Join-Path $TmpDir "extract"
    Expand-Archive -Path $ZipPath -DestinationPath $ExtractDir -Force

    $BinSrc = Join-Path $ExtractDir "kerndeck.exe"
    if (-not (Test-Path $BinSrc)) {
        throw "kerndeck.exe missing inside $Archive"
    }

    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    $BinDst = Join-Path $InstallDir "kerndeck.exe"
    Copy-Item -Path $BinSrc -Destination $BinDst -Force

    Write-Host "Installed: $BinDst"
    & $BinDst --version

    $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $Entries = if ($UserPath) { $UserPath -split ';' } else { @() }
    if ($Entries -notcontains $InstallDir) {
        Write-Host ""
        Write-Host "Add $InstallDir to your PATH:"
        Write-Host "  [Environment]::SetEnvironmentVariable('Path', `$env:Path + ';$InstallDir', 'User')"
    }
} finally {
    Remove-Item -Path $TmpDir -Recurse -Force -ErrorAction SilentlyContinue
}
