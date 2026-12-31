<#
.SYNOPSIS
    Builds TaskDock Windows release artifacts (NSIS per-user installer, Portable ZIP, and SHA256SUMS.txt).

.DESCRIPTION
    Runs frontend/backend validation (unless -SkipTests is specified), compiles release binaries
    for taskdock-cli and taskdock, builds the NSIS per-user setup executable, packages a portable
    ZIP archive, and writes SHA256SUMS.txt into dist-release\v<Version>\.

.PARAMETER Version
    Semantic release version string (default: "0.4.0").

.PARAMETER SkipTests
    Skip npm typecheck/test/build and cargo test checks (still builds web/dist if missing).

.EXAMPLE
    .\tools\build_release.ps1 -Version "0.4.0"

.EXAMPLE
    .\tools\build_release.ps1 -Version "0.4.0" -SkipTests
#>
[CmdletBinding()]
param(
    [string]$Version = "0.4.0",
    [switch]$SkipTests = $false
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

# Avoid Windows schannel / HTTP2 multiplexing stalls during Cargo builds
$env:CARGO_HTTP_MULTIPLEXING = "false"

$RepoRoot   = Split-Path -Parent $PSScriptRoot
$WebDir     = Join-Path $RepoRoot "web"
$ReleaseDir = Join-Path $RepoRoot "target\release"
$OutDir     = Join-Path $RepoRoot "dist-release\v$Version"
$NsiScript  = Join-Path $RepoRoot "tools\installer.nsi"
$ReadmeFile = Join-Path $RepoRoot "tools\README_INSTALL.txt"
$LicenseFile = Join-Path $RepoRoot "LICENSE"

function Invoke-Checked {
    param(
        [Parameter(Mandatory = $true)][string]$FilePath,
        [string[]]$Arguments = @(),
        [string]$WorkingDirectory = $RepoRoot
    )
    Write-Host "==> $FilePath $($Arguments -join ' ')" -ForegroundColor Cyan
    Push-Location $WorkingDirectory
    try {
        & $FilePath @Arguments
        if ($LASTEXITCODE -ne 0) {
            throw "Command failed with exit code ${LASTEXITCODE}: $FilePath $($Arguments -join ' ')"
        }
    } finally {
        Pop-Location
    }
}

function Resolve-MakeNsis {
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA "tauri\NSIS\makensis.exe"),
        "C:\Program Files (x86)\NSIS\makensis.exe",
        "C:\Program Files\NSIS\makensis.exe"
    )
    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path $candidate)) {
            return $candidate
        }
    }
    $fromPath = Get-Command makensis -ErrorAction SilentlyContinue
    if ($fromPath) {
        return $fromPath.Source
    }
    throw "makensis.exe not found. Install NSIS v3 (or run Tauri bundler once to populate %LOCALAPPDATA%\tauri\NSIS\makensis.exe)."
}

Write-Host "============================================================" -ForegroundColor DarkCyan
Write-Host " TaskDock Release Builder — v$Version" -ForegroundColor Green
Write-Host " Repo: $RepoRoot"
Write-Host "============================================================" -ForegroundColor DarkCyan

if (-not (Test-Path $LicenseFile)) {
    throw "Missing LICENSE file at $LicenseFile"
}
if (-not (Test-Path $ReadmeFile)) {
    throw "Missing README_INSTALL.txt at $ReadmeFile"
}
if (-not (Test-Path $NsiScript)) {
    throw "Missing NSIS script at $NsiScript"
}

$MakeNsis = Resolve-MakeNsis
Write-Host "Using NSIS compiler: $MakeNsis"

# 1. Validation & Frontend build
if (-not $SkipTests) {
    Invoke-Checked -FilePath "npm" -Arguments @("run", "typecheck") -WorkingDirectory $WebDir
    Invoke-Checked -FilePath "npm" -Arguments @("test") -WorkingDirectory $WebDir
    Invoke-Checked -FilePath "npm" -Arguments @("run", "build") -WorkingDirectory $WebDir
    Invoke-Checked -FilePath "cargo" -Arguments @("test", "-p", "taskdock-core", "-p", "taskdock-cli") -WorkingDirectory $RepoRoot
} else {
    Write-Host "Skipping tests (-SkipTests)." -ForegroundColor Yellow
    if (-not (Test-Path (Join-Path $WebDir "dist\index.html"))) {
        Write-Host "web\dist\index.html not found; running npm run build so Tauri can embed frontend assets..." -ForegroundColor Yellow
        Invoke-Checked -FilePath "npm" -Arguments @("run", "build") -WorkingDirectory $WebDir
    }
}

# 2. Stop any running TaskDock.exe cleanly so Cargo can overwrite target\release\TaskDock.exe
$runningProcs = Get-Process -Name "TaskDock" -ErrorAction SilentlyContinue
if ($runningProcs) {
    Write-Host "Stopping running TaskDock.exe process(es)..." -ForegroundColor Yellow
    $runningProcs | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 600
}

# 3. Compile Release binaries
Invoke-Checked -FilePath "cargo" -Arguments @("build", "--release", "-p", "taskdock-cli", "-p", "taskdock") -WorkingDirectory $RepoRoot

$AppExe = Join-Path $ReleaseDir "TaskDock.exe"
$CliExe = Join-Path $ReleaseDir "taskdock-cli.exe"
if (-not (Test-Path $AppExe)) { throw "Expected release binary not found: $AppExe" }
if (-not (Test-Path $CliExe)) { throw "Expected release binary not found: $CliExe" }

# 4. Prepare output directory
New-Item -ItemType Directory -Path $OutDir -Force | Out-Null

$InstallerName = "TaskDock_${Version}_x64-setup.exe"
$InstallerPath = Join-Path $OutDir $InstallerName
$ZipName       = "TaskDock-v${Version}-win-x64-portable.zip"
$ZipPath       = Join-Path $OutDir $ZipName
$ShaFile       = Join-Path $OutDir "SHA256SUMS.txt"

# 5. Build NSIS Installer
if (Test-Path $InstallerPath) {
    Remove-Item -Path $InstallerPath -Force
}
Invoke-Checked -FilePath $MakeNsis -Arguments @(
    "/V2",
    "-DAPP_VERSION=$Version",
    "-DOUT_FILE=$InstallerPath",
    "-DREPO_ROOT=$RepoRoot",
    "-DBIN_DIR=$ReleaseDir",
    $NsiScript
) -WorkingDirectory (Split-Path -Parent $NsiScript)

if (-not (Test-Path $InstallerPath)) {
    throw "NSIS build succeeded but installer was not created at $InstallerPath"
}

# 6. Build Portable ZIP
$StageDir = Join-Path $OutDir "_portable_stage"
if (Test-Path $StageDir) {
    Remove-Item -Path $StageDir -Recurse -Force
}
New-Item -ItemType Directory -Path $StageDir -Force | Out-Null

try {
    Copy-Item -Path $AppExe -Destination (Join-Path $StageDir "TaskDock.exe") -Force
    Copy-Item -Path $CliExe -Destination (Join-Path $StageDir "taskdock-cli.exe") -Force
    Copy-Item -Path $ReadmeFile -Destination (Join-Path $StageDir "README_INSTALL.txt") -Force
    Copy-Item -Path $LicenseFile -Destination (Join-Path $StageDir "LICENSE") -Force

    if (Test-Path $ZipPath) {
        Remove-Item -Path $ZipPath -Force
    }
    Write-Host "==> Packaging Portable ZIP: $ZipName" -ForegroundColor Cyan
    Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $ZipPath -CompressionLevel Optimal -Force
} finally {
    if (Test-Path $StageDir) {
        Remove-Item -Path $StageDir -Recurse -Force
    }
}

if (-not (Test-Path $ZipPath)) {
    throw "Portable ZIP was not created at $ZipPath"
}

# 7. Write SHA256SUMS.txt (<sha256>  <filename>, UTF-8 LF, no BOM)
$Artifacts = @($InstallerPath, $ZipPath)
$ShaLines = foreach ($artifact in $Artifacts) {
    $hash = (Get-FileHash -Path $artifact -Algorithm SHA256).Hash.ToLowerInvariant()
    $name = Split-Path -Leaf $artifact
    "$hash  $name"
}
$ShaContent = ($ShaLines -join "`n") + "`n"
$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText($ShaFile, $ShaContent, $Utf8NoBom)

Write-Host ""
Write-Host "Release artifacts ready in: $OutDir" -ForegroundColor Green
foreach ($artifact in $Artifacts) {
    $info = Get-Item $artifact
    $sizeMb = [Math]::Round($info.Length / 1MB, 2)
    Write-Host ("  - {0} ({1} MB)" -f $info.Name, $sizeMb)
}
Write-Host "  - SHA256SUMS.txt"
Write-Host ""
Get-Content -Path $ShaFile
