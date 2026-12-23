# VibeLint installer for Windows (Windows PowerShell 5.1 and PowerShell 7).
#
# Usage:
#   irm https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.4.0/install.ps1 | iex
#   .\install.ps1 -Version v0.4.0 -InstallDir "$env:LOCALAPPDATA\Programs\VibeLint"
#
# Prefer not to pipe a script into a shell? Download and inspect first:
#   Invoke-WebRequest https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.4.0/install.ps1 -OutFile install.ps1
#   notepad install.ps1
#   powershell -ExecutionPolicy Bypass -File .\install.ps1 -Version v0.4.0
[CmdletBinding()]
param(
    [string]$Version = $env:VIBELINT_VERSION,
    [string]$InstallDir = $(if ($env:VIBELINT_INSTALL_DIR) { $env:VIBELINT_INSTALL_DIR } elseif ($env:LOCALAPPDATA) { Join-Path $env:LOCALAPPDATA 'Programs\VibeLint' } elseif ($HOME) { Join-Path $HOME 'VibeLint' } else { '' }),
    [switch]$AddToPath,
    [switch]$Help
)

$ErrorActionPreference = 'Stop'
$Repo = 'zyron-orion/VibeLint'
$DefaultRelease = "https://github.com/$Repo/releases"

function Show-Usage {
    Write-Host @"
VibeLint installer for Windows

Usage:
  irm https://raw.githubusercontent.com/$Repo/v0.4.0/install.ps1 | iex
  .\install.ps1 [options]

Options:
  -Version TAG        Release tag to install (for example v0.4.0 or 0.3.0).
                      Default: the latest published release.
  -InstallDir DIR     Installation directory.
                      Default: %LOCALAPPDATA%\Programs\VibeLint
  -AddToPath          Add the install directory to your *user* PATH (no admin
                      rights needed). By default the script only prints the
                      PATH instructions and never edits your environment.
  -Help               Show this help.

Environment variables:
  VIBELINT_VERSION, VIBELINT_INSTALL_DIR, VIBELINT_RELEASE_BASE_URL,
  VIBELINT_OS, VIBELINT_ARCH

What it does:
  1. Detects Windows x64 or Windows ARM64 (ARM64 is experimental; see docs/installation.md).
  2. Downloads the matching official binary and SHA256SUMS from GitHub Releases.
  3. Verifies the SHA-256 checksum before touching the installation directory.
  4. Installs vibelint.exe without administrator rights. If an upgrade fails,
     the previous vibelint.exe is kept.

Uninstall:
  Remove-Item -LiteralPath (Join-Path "`$env:LOCALAPPDATA\Programs\VibeLint" 'vibelint.exe')
"@
}

if ($Help) {
    Show-Usage
    return
}

if ([string]::IsNullOrWhiteSpace($InstallDir)) {
    throw 'Installation directory is empty. Pass -InstallDir DIR.'
}

# ---------- OS and CPU detection ----------
$detectedOs = if ($env:VIBELINT_OS) {
    $env:VIBELINT_OS.ToLowerInvariant()
} elseif ($env:OS -eq 'Windows_NT' -or $IsWindows) {
    'windows'
} else {
    'other'
}
if ($detectedOs -ne 'windows' -and $detectedOs -ne 'windows_nt') {
    throw "This installer is for Windows only. On Linux and macOS run install.sh instead: curl -fsSL https://raw.githubusercontent.com/$Repo/v0.4.0/install.sh | sh"
}

$detectedArch = if ($env:VIBELINT_ARCH) {
    $env:VIBELINT_ARCH.ToLowerInvariant()
} else {
    try {
        [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString().ToLowerInvariant()
    } catch {
        if ($env:PROCESSOR_ARCHITECTURE) { $env:PROCESSOR_ARCHITECTURE.ToLowerInvariant() } else { 'unknown' }
    }
}
switch ($detectedArch) {
    'x64' { $asset = 'vibelint-Windows-X64.exe' }
    'amd64' { $asset = 'vibelint-Windows-X64.exe' }
    'arm64' { $asset = 'vibelint-Windows-ARM64.exe'; $experimental = $true }
    'aarch64' { $asset = 'vibelint-Windows-ARM64.exe'; $experimental = $true }
    default {
        throw "Unsupported CPU architecture '$detectedArch' on Windows. Supported: x64 (and experimentally arm64). Build from source with: cargo install --git https://github.com/$Repo --tag v0.4.0 --locked"
    }
}
if ($experimental) {
    Write-Host 'Note: Windows ARM64 binaries are experimental; see docs/installation.md.'
}

# ---------- Release location ----------
if ($env:VIBELINT_RELEASE_BASE_URL) {
    $baseUrl = $env:VIBELINT_RELEASE_BASE_URL.TrimEnd('/')
} elseif ($Version) {
    $tag = if ($Version.StartsWith('v')) { $Version } else { "v$Version" }
    $baseUrl = "$DefaultRelease/download/$tag"
} else {
    $baseUrl = "$DefaultRelease/latest/download"
}

$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("vibelint-install-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp -Force | Out-Null

function Get-RemoteFile {
    param([string]$Uri, [string]$Destination)
    if ($Uri.StartsWith('file://', [System.StringComparison]::OrdinalIgnoreCase)) {
        $local = ([System.Uri]$Uri).LocalPath
        Copy-Item -LiteralPath $local -Destination $Destination -Force
        return
    }
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    } catch { }
    Invoke-WebRequest -Uri $Uri -OutFile $Destination -UseBasicParsing
}

try {
    $sumsUrl = "$baseUrl/SHA256SUMS"
    $sumsPath = Join-Path $tmp 'SHA256SUMS'
    Write-Host "Downloading SHA256SUMS from $sumsUrl"
    try {
        Get-RemoteFile -Uri $sumsUrl -Destination $sumsPath
    } catch {
        throw "Could not download SHA256SUMS from $sumsUrl. The release may not exist or the network is unavailable. Pass -Version with a published release tag. Details: $($_.Exception.Message)"
    }

    $pattern = '\s\*?' + [regex]::Escape($asset) + '\s*$'
    $entry = Get-Content -LiteralPath $sumsPath | Where-Object { $_ -match $pattern } | Select-Object -First 1
    if (-not $entry) {
        if ($experimental) {
            throw "No official $asset binary is listed in SHA256SUMS for this release. Windows ARM64 is experimental and may not be published for every release; use Windows x64 or build from source."
        }
        throw "No official $asset binary is listed in SHA256SUMS for this release. Check https://github.com/$Repo/releases or build from source: cargo install --git https://github.com/$Repo --tag v0.4.0 --locked"
    }
    $expected = (($entry.Trim() -split '\s+')[0]).ToLowerInvariant()
    if ($expected -notmatch '^[0-9a-f]{64}$') {
        throw "The checksum entry for $asset in SHA256SUMS is malformed. Refusing to install."
    }

    $download = Join-Path $tmp $asset
    Write-Host "Downloading $asset"
    try {
        Get-RemoteFile -Uri "$baseUrl/$asset" -Destination $download
    } catch {
        throw "Could not download ${asset} from ${baseUrl}. Details: $($_.Exception.Message)"
    }

    $actual = (Get-FileHash -LiteralPath $download -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $expected) {
        throw "Checksum mismatch for ${asset}: expected $expected, got $actual. Nothing was installed."
    }
    Write-Host "Checksum verified ($expected)"

    # Smoke check the staged copy before replacing an existing installation.
    try {
        New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    } catch {
        throw "Could not create installation directory '$InstallDir'. Choose another directory with -InstallDir DIR. Details: $($_.Exception.Message)"
    }
    $InstallDir = (Get-Item -LiteralPath $InstallDir).FullName
    $target = Join-Path $InstallDir 'vibelint.exe'
    if (Test-Path -LiteralPath $target -PathType Container) { throw "Installation target '$target' is a directory." }
    $stage = Join-Path $InstallDir ('.vibelint.new.' + [Guid]::NewGuid().ToString('N') + '.exe')
    try {
        Copy-Item -LiteralPath $download -Destination $stage -ErrorAction Stop
        $probe = & $stage --version 2>$null
        if ($LASTEXITCODE -ne 0 -or -not $probe) {
            throw 'the downloaded binary could not start on this system'
        }
        if ([IO.File]::Exists($target)) {
            $backup = "$stage.bak"
            [IO.File]::Replace($stage, $target, $backup)
            Remove-Item -LiteralPath $backup -Force -ErrorAction SilentlyContinue
        } else {
            [IO.File]::Move($stage, $target)
        }
    } catch {
        Remove-Item -LiteralPath $stage -Force -ErrorAction SilentlyContinue
        throw "Could not replace '$target'. Any existing installation was kept unchanged. Details: $($_.Exception.Message)"
    }

    $installed = & $target --version 2>$null
    if (-not $installed) { $installed = 'vibelint' }
    Write-Host "Installed $installed to $target"

    # PATH guidance: only modify the user PATH when -AddToPath is given explicitly.
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (-not $userPath) { $userPath = '' }
    $onPath = @($userPath -split ';' | Where-Object { $_ -and ($_.TrimEnd('\') -ieq $InstallDir.TrimEnd('\')) }).Count -gt 0
    $inCurrent = @($env:Path -split ';' | Where-Object { $_ -and ($_.TrimEnd('\') -ieq $InstallDir.TrimEnd('\')) }).Count -gt 0
    if (-not $inCurrent) {
        if ($AddToPath) {
            if (-not $onPath) {
                $newPath = if ($userPath.TrimEnd(';')) { $userPath.TrimEnd(';') + ';' + $InstallDir } else { $InstallDir }
                [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
            }
            Write-Host 'Added the install directory to your user PATH. Open a new terminal, then run: vibelint --version'
        } else {
            Write-Host ''
            Write-Host "$InstallDir is not on your PATH. Add it for your user account (no admin needed):"
            Write-Host "  [Environment]::SetEnvironmentVariable('Path', [Environment]::GetEnvironmentVariable('Path','User') + ';$InstallDir', 'User')"
            Write-Host 'Or rerun this installer with -AddToPath. Open a new terminal afterwards, then run: vibelint --version'
        }
    }
    Write-Host "To upgrade later, run this installer again. To uninstall, delete: $target"
} finally {
    if ($tmp -and (Test-Path -LiteralPath $tmp)) {
        Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
}
