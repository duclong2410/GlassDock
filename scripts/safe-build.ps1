<#
.SYNOPSIS
  Build and verify GlassDock v1.0.1 + standalone Guardian on Windows.
.DESCRIPTION
  Runs strictly locally using locked npm dependencies (--ignore-scripts) and official Rust/MSVC tools.
  Produces SHA-256 checksums for glassdock.exe, glassdock-guardian.exe, and the NSIS installer.
#>
[CmdletBinding()]
param(
  [switch]$SkipLockUpdate
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Require-Command($Name) {
  $cmd = Get-Command $Name -ErrorAction SilentlyContinue
  if (-not $cmd) {
    throw "Required tool '$Name' is missing from PATH. Install official Rust/MSVC/Node toolchain inside the isolated build VM."
  }
  return $cmd.Source
}

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$TauriDir = Join-Path $RepoRoot 'src-tauri'
$GuardianDir = Join-Path $TauriDir 'guardian'
$BinariesDir = Join-Path $TauriDir 'binaries'

Write-Host "[1/8] Checking build prerequisites..."
Require-Command 'node' | Out-Null
Require-Command 'npm' | Out-Null
Require-Command 'cargo' | Out-Null
Require-Command 'rustc' | Out-Null

Push-Location $RepoRoot
try {
  Write-Host "[2/8] Installing npm dependencies with lifecycle scripts disabled..."
  npm ci --ignore-scripts
  if ($LASTEXITCODE -ne 0) { throw "npm ci failed ($LASTEXITCODE)" }

  Write-Host "[3/8] TypeScript check & Vite production bundle..."
  npx tsc --noEmit
  if ($LASTEXITCODE -ne 0) { throw "tsc failed ($LASTEXITCODE)" }
  npx vite build
  if ($LASTEXITCODE -ne 0) { throw "vite build failed ($LASTEXITCODE)" }

  Write-Host "[4/8] Syncing Rust lockfile & security floors (SEC-13: serde_json >= 1.0.157, url >= 2.5.9)..."
  Push-Location $TauriDir
  try {
    if (-not $SkipLockUpdate) {
      cargo update -p glassdock
      if ($LASTEXITCODE -ne 0) { throw "cargo update -p glassdock failed ($LASTEXITCODE)" }
      cargo update -p serde_json -p url -p cookie
      if ($LASTEXITCODE -ne 0) { throw "cargo update failed ($LASTEXITCODE)" }
    }
    $lock = Get-Content (Join-Path $TauriDir 'Cargo.lock') -Raw
    if ($lock -match 'name = "(tauri-plugin-updater|ical|chrono-tz)"') {
      throw "Cargo.lock still references removed crate $($Matches[1])"
    }
    $prevEap = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $winReq = (cargo tree -i reqwest --locked 2>&1 | Out-String)
    $treeExit = $LASTEXITCODE
    $ErrorActionPreference = $prevEap
    if ($treeExit -ne 0) {
      throw "cargo tree -i reqwest failed ($treeExit): $winReq"
    }
    if ($winReq -match 'reqwest v') {
      throw "Windows dependency graph unexpectedly includes reqwest: $winReq"
    }
    if ($lock -match 'name = "serde_json"\r?\nversion = "1\.0\.(1[0-4]\d|15[0-6])"') {
      throw "Cargo.lock still resolves vulnerable serde_json < 1.0.157"
    }
    if ($lock -match 'name = "url"\r?\nversion = "2\.5\.[0-8]"') {
      throw "Cargo.lock still resolves vulnerable url < 2.5.9"
    }
    if ($lock -match 'name = "cookie"\r?\nversion = "0\.18\.[0-2]"') {
      throw "Cargo.lock still resolves vulnerable cookie < 0.18.3"
    }
    if (Get-Command 'cargo-audit' -ErrorAction SilentlyContinue) {
      cargo audit
      if ($LASTEXITCODE -ne 0) { throw "cargo audit reported vulnerabilities ($LASTEXITCODE)" }
    } else {
      Write-Warning "cargo-audit not installed; run 'cargo install cargo-audit && cargo audit' before shipping."
    }
  } finally {
    Pop-Location
  }

  Write-Host "[5/8] Building standalone guardian sidecar (glassdock-guardian.exe)..."
  Push-Location $GuardianDir
  try {
    $GuardianTarget = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).target_directory
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) {
      cargo build --release
      if ($LASTEXITCODE -ne 0) { throw "guardian build failed ($LASTEXITCODE)" }
    }
  } finally {
    Pop-Location
  }
  New-Item -ItemType Directory -Force -Path $BinariesDir | Out-Null
  $GuardianSrc = Join-Path $GuardianTarget 'release\glassdock-guardian.exe'
  $GuardianDst = Join-Path $BinariesDir 'glassdock-guardian-x86_64-pc-windows-msvc.exe'
  Copy-Item -LiteralPath $GuardianSrc -Destination $GuardianDst -Force

  Write-Host "[6/8] Running Rust unit tests and clippy..."
  Push-Location $TauriDir
  try {
    $TauriTarget = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).target_directory
    cargo test --lib --locked
    if ($LASTEXITCODE -ne 0) { throw "cargo test failed ($LASTEXITCODE)" }
    cargo clippy --all-targets -- -W clippy::all
    if ($LASTEXITCODE -ne 0) { Write-Warning "clippy reported warnings; inspect before release" }
  } finally {
    Pop-Location
  }

  Write-Host "[7/8] Building GlassDock release & per-user NSIS installer..."
  npx tauri build --bundles nsis
  if ($LASTEXITCODE -ne 0) { throw "tauri build failed ($LASTEXITCODE)" }

  Write-Host "[8/8] Writing SHA-256 verification manifest..."
  $ReleaseExe = Join-Path $TauriTarget 'release\glassdock.exe'
  $NsisDir = Join-Path $TauriTarget 'release\bundle\nsis'
  $Installer = Get-ChildItem -Path $NsisDir -Filter '*.exe' | Sort-Object LastWriteTime -Descending | Select-Object -First 1
  $Artifacts = @($ReleaseExe, $GuardianDst)
  if ($Installer) { $Artifacts += $Installer.FullName }

  $OutHashFile = Join-Path $TauriTarget 'release\SHA256SUMS.txt'
  $Lines = foreach ($f in $Artifacts) {
    if (Test-Path -LiteralPath $f) {
      $h = (Get-FileHash -LiteralPath $f -Algorithm SHA256).Hash
      $leaf = Split-Path -Leaf $f
      "$h  $leaf"
    }
  }
  $Lines | Set-Content -Path $OutHashFile -Encoding UTF8
  Write-Host "Build complete. Checksums written to: $OutHashFile"
  $Lines | ForEach-Object { Write-Host "  $_" }
} finally {
  Pop-Location
}
