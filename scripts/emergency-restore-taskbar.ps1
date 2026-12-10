<#
.SYNOPSIS
  Independent Emergency Windows Taskbar Restore script (no Administrator privileges required).
.DESCRIPTION
  Stops GlassDock (or Lucent Safe Edition) processes gracefully (or forcefully with -ForceStop), resets the
  Windows Taskbar AppBar state to ABS_ALWAYSONTOP (removes ABS_AUTOHIDE), reveals Shell_TrayWnd
  and Shell_SecondaryTrayWnd, and cleans up GlassDock recovery state files under
  %APPDATA%\glassdock (and %APPDATA%\lucent-safe). Optionally restarts explorer.exe if -RestartExplorer is passed.
#>
[CmdletBinding()]
param(
  [switch]$ForceStop,
  [switch]$RestartExplorer
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

Write-Host "[1/4] Stopping GlassDock / lucent-safe processes if running..."
Get-Process -Name 'glassdock','lucent-safe' -ErrorAction SilentlyContinue | ForEach-Object {
  try {
    $null = $_.CloseMainWindow()
    Start-Sleep -Milliseconds 500
    if (-not $_.HasExited -and $ForceStop) {
      $_ | Stop-Process -Force
    }
  } catch {}
}

Write-Host "[2/4] Restoring Windows Taskbar visibility and non-autohide state..."
Add-Type @"
using System;
using System.Runtime.InteropServices;

public static class SafeTaskbarRestore {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int left, top, right, bottom; }

    [StructLayout(LayoutKind.Sequential)]
    public struct APPBARDATA {
        public uint cbSize;
        public IntPtr hWnd;
        public uint uCallbackMessage;
        public uint uEdge;
        public RECT rc;
        public IntPtr lParam;
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindowW(string lpClassName, string lpWindowName);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindowExW(IntPtr hwndParent, IntPtr hwndChildAfter, string lpszClass, string lpszWindow);

    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);

    [DllImport("shell32.dll")]
    public static extern UIntPtr SHAppBarMessage(uint dwMessage, ref APPBARDATA pData);

    public static void Restore() {
        const uint ABM_SETSTATE = 0x0000000A;
        const int ABS_ALWAYSONTOP = 0x00000002;
        const int SW_SHOWNA = 8;

        IntPtr primary = FindWindowW("Shell_TrayWnd", null);
        if (primary != IntPtr.Zero) {
            ShowWindow(primary, SW_SHOWNA);
            var abd = new APPBARDATA();
            abd.cbSize = (uint)Marshal.SizeOf(typeof(APPBARDATA));
            abd.hWnd = primary;
            abd.lParam = (IntPtr)ABS_ALWAYSONTOP;
            SHAppBarMessage(ABM_SETSTATE, ref abd);
        }

        IntPtr after = IntPtr.Zero;
        for (int i = 0; i < 64; i++) {
            IntPtr sec = FindWindowExW(IntPtr.Zero, after, "Shell_SecondaryTrayWnd", null);
            if (sec == IntPtr.Zero) break;
            ShowWindow(sec, SW_SHOWNA);
            after = sec;
        }
    }
}
"@

[SafeTaskbarRestore]::Restore()

Write-Host "[3/4] Cleaning GlassDock / Lucent Safe recovery state files..."
foreach ($dirName in @('glassdock', 'lucent-safe')) {
  $dir = Join-Path $env:APPDATA $dirName
  foreach ($f in @('taskbar_state.json', 'appbars.json')) {
    $p = Join-Path $dir $f
    if (Test-Path -LiteralPath $p) {
      Remove-Item -LiteralPath $p -Force
      Write-Host "  Removed $p"
    }
  }
}

Write-Host "[4/4] Finalizing..."
if ($RestartExplorer) {
  Write-Host "  Restarting explorer.exe as requested..."
  Stop-Process -Name explorer -Force -ErrorAction SilentlyContinue
  Start-Process "$env:SystemRoot\explorer.exe"
}

Write-Host "Taskbar restoration complete."
