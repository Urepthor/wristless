# Checks a Windows build the way a user meets it: built for this PC's processor, installs, shows a
# clock on screen, uninstalls cleanly. Runs in the release workflow on x64 and ARM64 runners.
#
#   -Setup  Wristless-Setup.exe to install (only on a throwaway machine: it replaces any installed copy)
#   -Exe    or a program to run straight from where it is, with its own settings in a temporary folder
#   -Shots  folder for before/after screenshots of the clock
param([string]$Setup, [string]$Exe, [string]$Shots = "smoke")
$ErrorActionPreference = "Stop"
if (-not ($Setup -or $Exe)) { throw "pass -Setup or -Exe" }

Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public class Win {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, System.Text.StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
  public static string Describe(IntPtr h) {
    var c = new System.Text.StringBuilder(256); var t = new System.Text.StringBuilder(256); RECT r; uint p;
    GetClassName(h, c, 256); GetWindowText(h, t, 256); GetWindowRect(h, out r); GetWindowThreadProcessId(h, out p);
    string name = ""; try { name = System.Diagnostics.Process.GetProcessById((int)p).ProcessName; } catch {}
    return String.Format("class={0} title='{1}' process={2} rect={3},{4},{5},{6}", c, t, name, r.L, r.T, r.R, r.B);
  }
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  // The biggest visible window of a process. A clock that hasn't drawn yet is 1x1.
  public static RECT Biggest(uint pid) {
    RECT best = new RECT();
    EnumWindows((h, l) => { uint p; RECT r; GetWindowThreadProcessId(h, out p);
      if (p == pid && IsWindowVisible(h) && GetWindowRect(h, out r) && (r.R - r.L) * (r.B - r.T) > (best.R - best.L) * (best.B - best.T)) best = r;
      return true; }, IntPtr.Zero);
    return best;
  }
}
"@
[Win]::SetProcessDPIAware() | Out-Null
New-Item -ItemType Directory -Force $Shots | Out-Null

function Fail($msg) { Write-Host "::error::$msg"; exit 1 }

function Wait-For($what, $seconds, [scriptblock]$test) {
  $until = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $until) { $v = & $test; if ($v) { return $v }; Start-Sleep -Milliseconds 500 }
  Fail "timed out after $seconds s waiting for: $what"
}

# Built for this processor, not one Windows would emulate.
function Assert-Native($file) {
  $bytes = [IO.File]::ReadAllBytes($file)
  $machine = [BitConverter]::ToUInt16($bytes, [BitConverter]::ToInt32($bytes, 0x3C) + 4)
  $want = @{ AMD64 = 0x8664; ARM64 = 0xAA64 }[$env:PROCESSOR_ARCHITECTURE]
  "{0}: built for 0x{1:X4}, this PC is {2}" -f (Split-Path $file -Leaf), $machine, $env:PROCESSOR_ARCHITECTURE
  if ($machine -ne $want) { Fail "$file is not built for $env:PROCESSOR_ARCHITECTURE" }
}

function Shot($r, $name) {
  $bmp = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($r.L, $r.T, 0, 0, $bmp.Size)
  $path = Join-Path $Shots $name
  $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
  $pixels = for ($x = 0; $x -lt $bmp.Width; $x += 2) { for ($y = 0; $y -lt $bmp.Height; $y += 2) { $bmp.GetPixel($x, $y).ToArgb() } }
  $g.Dispose(); $bmp.Dispose()
  , $pixels
}

# GitHub's ARM64 machine starts with Windows' fullscreen first-run screens ("Choose privacy settings")
# on top of everything, and sometimes a Search popup, which would hide the clock. Close them.
if ($env:GITHUB_ACTIONS -eq "true") {
  Get-Process WWAHost, SearchHost -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep -Seconds 2
}

$program = if ($Setup) { $Setup } else { $Exe }
Assert-Native $program

$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Wristless'
if ($Setup) {
  $installed = Join-Path $env:LOCALAPPDATA 'Programs\Wristless\Wristless.exe'
  # Not -Wait: the installer starts the clock, and -Wait would wait for that too.
  Start-Process -FilePath $Setup -ArgumentList '/VERYSILENT'
  Wait-For "the installed program" 60 { Test-Path $installed } | Out-Null
  Assert-Native $installed
  Wait-For "the uninstall entry" 30 { Test-Path $uninstallKey } | Out-Null
  $clock = Wait-For "the clock to start" 30 { Get-Process wristless -ErrorAction SilentlyContinue | Where-Object Path -eq $installed | Select-Object -First 1 }
  # Default settings start with Windows: the installed copy registers itself.
  Wait-For "autostart" 30 { (Get-ItemProperty $run -ErrorAction SilentlyContinue).Wristless -like "*$installed*" } | Out-Null
  # Only for this user, even though the runner is an administrator.
  if ((Get-ItemProperty ($run -replace '^HKCU', 'HKLM') -ErrorAction SilentlyContinue).Wristless) { Fail "autostart was set for every user" }
} else {
  $env:WRISTLESS_CONFIG_DIR = Join-Path ([IO.Path]::GetTempPath()) "wristless-smoke-$PID"
  $clock = Start-Process -FilePath $Exe -PassThru
}

$r = Wait-For "the clock to draw" 30 { $w = [Win]::Biggest($clock.Id); if ($w.R - $w.L -gt 20 -and $w.B - $w.T -gt 20) { $w } }
"clock drawn at $($r.L),$($r.T), $($r.R - $r.L)x$($r.B - $r.T)"
Start-Sleep -Seconds 2 # let it settle on the next second's frame
# For when it fails: what's in front, and the whole screen.
"foreground window: $([Win]::Describe([Win]::GetForegroundWindow()))"
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
"screen: $($screen.Width)x$($screen.Height)"
Shot ([Win+RECT]@{ L = 0; T = 0; R = $screen.Width; B = $screen.Height }) "screen.png" | Out-Null
$with = Shot $r "with-clock.png"

if ($Setup) {
  Start-Process -FilePath $installed -ArgumentList '--uninstall', '--quiet'
  Wait-For "the clock to close" 30 { -not (Get-Process -Id $clock.Id -ErrorAction SilentlyContinue) } | Out-Null
  Wait-For "the uninstall entry to go" 30 { -not (Test-Path $uninstallKey) } | Out-Null
  Wait-For "the program to be deleted" 30 { -not (Test-Path $installed) } | Out-Null
  if ((Get-ItemProperty $run -ErrorAction SilentlyContinue).Wristless) { Fail "autostart is still set after uninstalling" }
} else {
  Stop-Process -Id $clock.Id
  Wait-For "the clock to close" 30 { -not (Get-Process -Id $clock.Id -ErrorAction SilentlyContinue) } | Out-Null
}
Start-Sleep -Seconds 1
$without = Shot $r "without-clock.png"

$changed = 0
for ($i = 0; $i -lt $with.Count; $i++) { if ($with[$i] -ne $without[$i]) { $changed++ } }
"{0} of {1} sampled pixels changed when the clock went away" -f $changed, $with.Count
if ($changed -lt $with.Count / 20) { Fail "the clock window was there but nothing visible was drawn" }
"ok"
