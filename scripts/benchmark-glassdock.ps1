<#
.SYNOPSIS
  Reproducible resource, startup, network, and 60s stability benchmark for GlassDock.
.DESCRIPTION
  Runs strictly in taskbarMode="native" and launchAtLogin=false against a temporary profile
  copy so live Windows taskbar state and HKCU Run entries are never modified.
  Outputs raw JSON/CSV samples to the specified -OutDir.
#>
$repoRoot = Split-Path -Parent $PSScriptRoot
$defaultTargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repoRoot 'src-tauri\target' }

[CmdletBinding()]
param(
  [string]$ExePath = (Join-Path $defaultTargetDir 'release\glassdock.exe'),
  [string]$SeedDbPath = (Join-Path $env:APPDATA 'lucent-safe\lucent-safe.db'),
  [string]$OutDir = (Join-Path $repoRoot 'benchmarks-out')
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$dataDir = Join-Path $env:APPDATA 'glassdock'
$dbPath = Join-Path $dataDir 'glassdock.db'

# Ensure guardian sibling exists when benchmarking directly from target/release
$exeDir = Split-Path -Parent $ExePath
$guardSibling = Join-Path $exeDir 'glassdock-guardian.exe'
$guardRepoBin = Join-Path $repoRoot 'src-tauri\binaries\glassdock-guardian-x86_64-pc-windows-msvc.exe'
if (-not (Test-Path -LiteralPath $guardSibling) -and (Test-Path -LiteralPath $guardRepoBin)) {
  Copy-Item -LiteralPath $guardRepoBin -Destination $guardSibling -Force
}

function Stop-GlassDockClean {
  $running = Get-Process -Name 'glassdock' -ErrorAction SilentlyContinue
  if ($running) {
    cmd /c "taskkill /IM glassdock.exe >nul 2>nul" | Out-Null
    Start-Sleep -Milliseconds 600
    if (Get-Process -Name 'glassdock' -ErrorAction SilentlyContinue) {
      cmd /c "taskkill /IM glassdock.exe >nul 2>nul" | Out-Null
    }
    for ($i = 0; $i -lt 15; $i++) {
      Start-Sleep -Milliseconds 300
      if (-not (Get-Process -Name 'glassdock','glassdock-guardian' -ErrorAction SilentlyContinue)) { return }
    }
    Get-Process -Name 'glassdock','glassdock-guardian' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  }
  Get-Process -Name 'glassdock-guardian' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  Start-Sleep -Milliseconds 300
}

function Prepare-Profile($Theme, $EcoMode, $MinimalLayout) {
  New-Item -ItemType Directory -Force -Path $dataDir | Out-Null
  if (Test-Path -LiteralPath $SeedDbPath) {
    Copy-Item -LiteralPath $SeedDbPath -Destination $dbPath -Force
    foreach ($suf in @('-wal', '-shm')) {
      $dstExtra = "$dbPath$suf"
      if (Test-Path -LiteralPath $dstExtra) { Remove-Item -LiteralPath $dstExtra -Force }
    }
  }
  $env:DB_PATH = $dbPath
  $env:BM_THEME = $Theme
  $env:BM_ECO = if ($EcoMode) { '1' } else { '0' }
  $env:BM_MIN = if ($MinimalLayout) { '1' } else { '0' }
  @'
const { DatabaseSync } = require('node:sqlite');
const db = new DatabaseSync(process.env.DB_PATH);
const now = Math.floor(Date.now() / 1000);
const row = db.prepare("SELECT value FROM kv WHERE key='settings'").get();
const s = row ? JSON.parse(row.value) : {};
s.theme = process.env.BM_THEME;
s.ecoMode = process.env.BM_ECO === '1';
s.taskbarMode = 'native';
s.launchAtLogin = false;
s.autoHideDock = false;
s.hasCompletedSetup = true;
s.windowAnimationEnabled = true;
s.windowAnimationStyle = 'genie';
s.hideOnFullscreen = true;
db.prepare("INSERT INTO kv(key, value, updated_at) VALUES ('settings', ?, ?) ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at").run(JSON.stringify(s), now);
if (process.env.BM_MIN === '1') {
  const minLayout = JSON.stringify([
    { instanceId: 'apps-default', widgetId: 'apps', span: 'auto' },
    { instanceId: 'clock-default', widgetId: 'clock', span: '1x1' }
  ]);
  db.prepare("INSERT INTO kv(key, value, updated_at) VALUES ('layout', ?, ?) ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at").run(minLayout, now);
}
db.prepare('PRAGMA wal_checkpoint(TRUNCATE)').get();
db.close();
'@ | node -
  if ($LASTEXITCODE -ne 0) { throw "Failed preparing benchmark DB" }
}

function Sample-TreeSnapshot {
  $app = @(Get-Process -Name 'glassdock','glassdock-guardian' -ErrorAction SilentlyContinue)
  $wv = @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" -ErrorAction SilentlyContinue | Where-Object { $_.CommandLine -like '*com.glassdock.app*' })
  $wvProcs = @()
  foreach ($w in $wv) {
    $gp = Get-Process -Id $w.ProcessId -ErrorAction SilentlyContinue
    if ($gp) { $wvProcs += $gp }
  }
  $all = @($app) + @($wvProcs)
  $appWs = [math]::Round((($app | Measure-Object WorkingSet64 -Sum).Sum) / 1MB, 2)
  $appPm = [math]::Round((($app | Measure-Object PrivateMemorySize64 -Sum).Sum) / 1MB, 2)
  $wvWs = [math]::Round((($wvProcs | Measure-Object WorkingSet64 -Sum).Sum) / 1MB, 2)
  $wvPm = [math]::Round((($wvProcs | Measure-Object PrivateMemorySize64 -Sum).Sum) / 1MB, 2)
  $cpuSec = ($all | Measure-Object CPU -Sum).Sum
  $pids = @($all | ForEach-Object { $_.Id })

  # Best-effort PDH GPU utilization across PIDs
  $gpuPct = $null
  try {
    $counters = (Get-Counter '\GPU Engine(*)\Utilization Percentage' -ErrorAction SilentlyContinue).CounterSamples
    if ($counters) {
      $matched = $counters | Where-Object {
        $inst = $_.InstanceName
        foreach ($id in $pids) { if ($inst -like "pid_${id}_*") { return $true } }
        return $false
      }
      if ($matched) {
        $gpuPct = [math]::Round((($matched | Measure-Object CookedValue -Sum).Sum), 3)
      } else {
        $gpuPct = 0.0
      }
    }
  } catch { $gpuPct = $null }

  [pscustomobject]@{
    timestamp = (Get-Date).ToString('o')
    appCount = $app.Count
    wvCount = $wvProcs.Count
    totalProcs = $all.Count
    appWsMb = $appWs
    appPmMb = $appPm
    wvWsMb = $wvWs
    wvPmMb = $wvPm
    totalWsMb = [math]::Round($appWs + $wvWs, 2)
    totalPmMb = [math]::Round($appPm + $wvPm, 2)
    cpuSeconds = [math]::Round([double]$cpuSec, 4)
    gpuPct = $gpuPct
    pids = $pids
    appPids = @($app | ForEach-Object { $_.Id })
    wvPids = @($wvProcs | ForEach-Object { $_.Id })
  }
}

$logicalCpus = [int](Get-CimInstance Win32_Processor | Measure-Object -Property NumberOfLogicalProcessors -Sum).Sum

function Measure-Profile($Name, $Theme, $EcoMode, $MinimalLayout, [int]$WarmupSec = 8, [int]$Samples = 10, [int]$IntervalSec = 1) {
  Stop-GlassDockClean
  Prepare-Profile -Theme $Theme -EcoMode $EcoMode -MinimalLayout $MinimalLayout
  $sw = [System.Diagnostics.Stopwatch]::StartNew()
  Start-Process -FilePath $ExePath | Out-Null
  $readyMs = $null
  while ($sw.ElapsedMilliseconds -lt 15000) {
    $hasMain = Get-Process -Name 'glassdock' -ErrorAction SilentlyContinue
    $hasGuard = Get-Process -Name 'glassdock-guardian' -ErrorAction SilentlyContinue
    $wvReady = @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" -ErrorAction SilentlyContinue | Where-Object { $_.CommandLine -like '*com.glassdock.app*' }).Count
    if ($hasMain -and $hasGuard -and $wvReady -ge 5) {
      $readyMs = $sw.ElapsedMilliseconds
      break
    }
    Start-Sleep -Milliseconds 100
  }
  Start-Sleep -Seconds $WarmupSec

  $rows = @()
  for ($i = 0; $i -lt $Samples; $i++) {
    $rows += Sample-TreeSnapshot
    if ($i -lt ($Samples - 1)) { Start-Sleep -Seconds $IntervalSec }
  }

  $first = $rows[0]
  $last = $rows[-1]
  $wallSec = ([datetime]::Parse($last.timestamp) - [datetime]::Parse($first.timestamp)).TotalSeconds
  $cpuPct = if ($wallSec -gt 0) { [math]::Round((($last.cpuSeconds - $first.cpuSeconds) / ($wallSec * $logicalCpus)) * 100, 3) } else { 0.0 }
  $appSockets = @(Get-NetTCPConnection -ErrorAction SilentlyContinue | Where-Object { $last.appPids -contains $_.OwningProcess }).Count
  $wvRemote = @(Get-NetTCPConnection -ErrorAction SilentlyContinue | Where-Object { $last.wvPids -contains $_.OwningProcess -and $_.RemoteAddress -ne '0.0.0.0' -and $_.RemoteAddress -ne '::' } | ForEach-Object { "$($_.RemoteAddress):$($_.RemotePort)" })

  Stop-GlassDockClean

  $gpuVals = @($rows | Where-Object { $null -ne $_.gpuPct } | ForEach-Object { $_.gpuPct })
  [pscustomobject]@{
    profile = $Name
    theme = $Theme
    ecoMode = $EcoMode
    minimalLayout = $MinimalLayout
    startupReadyMs = $readyMs
    avgTotalWsMb = [math]::Round((($rows | Measure-Object totalWsMb -Average).Average), 2)
    peakTotalWsMb = [math]::Round((($rows | Measure-Object totalWsMb -Maximum).Maximum), 2)
    avgTotalPmMb = [math]::Round((($rows | Measure-Object totalPmMb -Average).Average), 2)
    peakTotalPmMb = [math]::Round((($rows | Measure-Object totalPmMb -Maximum).Maximum), 2)
    avgAppWsMb = [math]::Round((($rows | Measure-Object appWsMb -Average).Average), 2)
    avgAppPmMb = [math]::Round((($rows | Measure-Object appPmMb -Average).Average), 2)
    avgWvWsMb = [math]::Round((($rows | Measure-Object wvWsMb -Average).Average), 2)
    avgWvPmMb = [math]::Round((($rows | Measure-Object wvPmMb -Average).Average), 2)
    avgProcCount = [math]::Round((($rows | Measure-Object totalProcs -Average).Average), 1)
    idleCpuPct = $cpuPct
    avgGpuPct = if ($gpuVals.Count -gt 0) { [math]::Round((($gpuVals | Measure-Object -Average).Average), 3) } else { $null }
    peakGpuPct = if ($gpuVals.Count -gt 0) { [math]::Round((($gpuVals | Measure-Object -Maximum).Maximum), 3) } else { $null }
    appTcpSockets = $appSockets
    wvRemoteTcp = $wvRemote
    samples = $rows
  }
}

Write-Host "=== Measuring Startup Time (3 runs) ==="
$startupRuns = @()
for ($r = 1; $r -le 3; $r++) {
  Stop-GlassDockClean
  Prepare-Profile -Theme 'liquid-glass' -EcoMode $true -MinimalLayout $false
  $sw = [System.Diagnostics.Stopwatch]::StartNew()
  Start-Process -FilePath $ExePath | Out-Null
  $ready = $null
  while ($sw.ElapsedMilliseconds -lt 15000) {
    $m = Get-Process -Name 'glassdock' -ErrorAction SilentlyContinue
    $g = Get-Process -Name 'glassdock-guardian' -ErrorAction SilentlyContinue
    $w = @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" -ErrorAction SilentlyContinue | Where-Object { $_.CommandLine -like '*com.glassdock.app*' }).Count
    if ($m -and $g -and $w -ge 5) {
      $ready = $sw.ElapsedMilliseconds
      break
    }
    Start-Sleep -Milliseconds 50
  }
  $startupRuns += $ready
  "  Run ${r}: ${ready} ms"
  Start-Sleep -Seconds 2
  Stop-GlassDockClean
}

$p1 = Measure-Profile -Name 'LiquidGlass_EcoON_Daily' -Theme 'liquid-glass' -EcoMode $true -MinimalLayout $false -WarmupSec 8 -Samples 10 -IntervalSec 1
$p2 = Measure-Profile -Name 'Frosted_EcoON_Daily' -Theme 'frosted' -EcoMode $true -MinimalLayout $false -WarmupSec 8 -Samples 10 -IntervalSec 1
$p3 = Measure-Profile -Name 'LiquidGlass_EcoOFF_Daily' -Theme 'liquid-glass' -EcoMode $false -MinimalLayout $false -WarmupSec 8 -Samples 10 -IntervalSec 1
$p4 = Measure-Profile -Name 'LiquidGlass_EcoON_Minimal' -Theme 'liquid-glass' -EcoMode $true -MinimalLayout $true -WarmupSec 8 -Samples 8 -IntervalSec 1
$p60 = Measure-Profile -Name 'Stability_60s_LiquidGlass_EcoON' -Theme 'liquid-glass' -EcoMode $true -MinimalLayout $false -WarmupSec 6 -Samples 13 -IntervalSec 5

$summary = [pscustomobject]@{
  generatedAt = (Get-Date).ToString('o')
  logicalCpus = $logicalCpus
  startupRunsMs = $startupRuns
  startupAvgMs = [math]::Round((($startupRuns | Measure-Object -Average).Average), 1)
  profiles = @($p1, $p2, $p3, $p4)
  stability60s = $p60
}

$jsonPath = Join-Path $OutDir 'benchmark_results.json'
$csvPath = Join-Path $OutDir 'benchmark_summary.csv'
$summary | ConvertTo-Json -Depth 6 | Set-Content -Path $jsonPath -Encoding UTF8
@($p1, $p2, $p3, $p4, $p60) | Select-Object profile, theme, ecoMode, minimalLayout, avgTotalWsMb, peakTotalWsMb, avgTotalPmMb, peakTotalPmMb, avgProcCount, idleCpuPct, avgGpuPct, peakGpuPct, appTcpSockets | Export-Csv -Path $csvPath -NoTypeInformation -Encoding UTF8

# Clean temporary benchmark APPDATA so clean migration can be verified separately
if (Test-Path -LiteralPath $dataDir) {
  Remove-Item -LiteralPath $dataDir -Recurse -Force
}

Write-Host "=== Benchmark Complete ==="
@($p1, $p2, $p3, $p4, $p60) | Select-Object profile, avgTotalWsMb, peakTotalWsMb, avgTotalPmMb, idleCpuPct, avgGpuPct, appTcpSockets | Format-Table -AutoSize
"Startup ms: $($startupRuns -join ', ') (avg $($summary.startupAvgMs) ms)"
"Saved raw data to: $jsonPath and $csvPath"
