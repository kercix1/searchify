<#
.SYNOPSIS
  Standalone backdrop & rounded-corner artifact verification harness for Searchify.

.DESCRIPTION
  Displays a full-screen high-contrast magenta/cyan checkerboard backdrop, launches
  Searchify across a state matrix (Classic/LiquidGlass x blur 0/50/100% x DesktopOnly),
  captures screenshots of the widget bounding region (including outer glow padding),
  and asserts that corner regions strictly outside the rounded pill show the true
  high-contrast backdrop instead of black/gray rectangular artifacts.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File .\tools\verify_backdrop.ps1
  powershell -ExecutionPolicy Bypass -File .\tools\verify_backdrop.ps1 -SearchifyExe .\target\release\searchify.exe -KeepArtifacts
#>

[CmdletBinding()]
param(
    [string]$SearchifyExe = ".\target\release\searchify.exe",
    [string]$OutputDir = ".\tools\verify_output",
    [switch]$KeepArtifacts,
    [int]$SettleMs = 900,
    [int]$ColorTolerance = 55
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class Win32Verify {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }

    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetClassName(IntPtr hWnd, StringBuilder lpClassName, int nMaxCount);

    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);

    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);

    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern uint GetDpiForWindow(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern bool SetProcessDPIAware();

    public static IntPtr FindWindowByClassAndPid(string className, uint targetPid) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((hWnd, lParam) => {
            uint pid;
            GetWindowThreadProcessId(hWnd, out pid);
            if (pid != targetPid || !IsWindowVisible(hWnd)) {
                return true;
            }
            var sb = new StringBuilder(128);
            GetClassName(hWnd, sb, sb.Capacity);
            if (sb.ToString() == className) {
                found = hWnd;
                return false;
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }
}
"@

[Win32Verify]::SetProcessDPIAware() | Out-Null

$resolvedExe = (Resolve-Path $SearchifyExe).Path
if (-not (Test-Path $resolvedExe)) {
    throw "Searchify executable not found: $resolvedExe"
}
$exeDir = Split-Path -Parent $resolvedExe
$cfgPath = Join-Path $exeDir "searchify.cfg"
$bakCfgPath = Join-Path $exeDir "searchify.cfg.verify_bak"
$outPath = New-Item -ItemType Directory -Force -Path $OutputDir | Select-Object -ExpandProperty FullName

# High-contrast magenta/cyan checkerboard colors (far from black/dark gray artifacts)
$tileSize = 24
$colorA = [System.Drawing.Color]::FromArgb(255, 255, 0, 255) # Magenta
$colorB = [System.Drawing.Color]::FromArgb(255, 0, 255, 255) # Cyan

function Get-ExpectedBackdropColor([int]$screenX, [int]$screenY, [int]$originX, [int]$originY) {
    $lx = [Math]::Max(0, $screenX - $originX)
    $ly = [Math]::Max(0, $screenY - $originY)
    $tx = [Math]::Floor($lx / $tileSize)
    $ty = [Math]::Floor($ly / $tileSize)
    if ((($tx + $ty) % 2) -eq 0) {
        return $colorA
    }
    return $colorB
}

function Color-Distance([System.Drawing.Color]$a, [System.Drawing.Color]$b) {
    $dr = [int]$a.R - [int]$b.R
    $dg = [int]$a.G - [int]$b.G
    $db = [int]$a.B - [int]$b.B
    return [Math]::Sqrt($dr * $dr + $dg * $dg + $db * $db)
}

function Stop-SearchifyProcesses {
    Get-Process -Name "searchify" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 250
}

function New-CheckerboardForm {
    $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $form = New-Object System.Windows.Forms.Form
    $form.FormBorderStyle = [System.Windows.Forms.FormBorderStyle]::None
    $form.StartPosition = [System.Windows.Forms.FormStartPosition]::Manual
    $form.Bounds = $screen
    $form.ShowInTaskbar = $false
    $form.TopMost = $false
    $form.Text = "SearchifyBackdropVerifier"

    $bmp = New-Object System.Drawing.Bitmap($screen.Width, $screen.Height)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $brushA = New-Object System.Drawing.SolidBrush($colorA)
    $brushB = New-Object System.Drawing.SolidBrush($colorB)
    for ($y = 0; $y -lt $screen.Height; $y += $tileSize) {
        for ($x = 0; $x -lt $screen.Width; $x += $tileSize) {
            $isA = ((([int]($x / $tileSize)) + ([int]($y / $tileSize))) % 2) -eq 0
            $g.FillRectangle($(if ($isA) { $brushA } else { $brushB }), $x, $y, $tileSize, $tileSize)
        }
    }
    $brushA.Dispose()
    $brushB.Dispose()
    $g.Dispose()
    $form.BackgroundImage = $bmp
    $form.BackgroundImageLayout = [System.Windows.Forms.ImageLayout]::None
    return $form
}

function Capture-ScreenRect([int]$x, [int]$y, [int]$w, [int]$h) {
    $bmp = New-Object System.Drawing.Bitmap($w, $h)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($x, $y, 0, 0, (New-Object System.Drawing.Size($w, $h)), [System.Drawing.CopyPixelOperation]::SourceCopy)
    $g.Dispose()
    return $bmp
}

function Test-OuterCorners(
    [System.Drawing.Bitmap]$bmp,
    [int]$captureLeft,
    [int]$captureTop,
    [int]$pad,
    [int]$pillW,
    [int]$pillH,
    [double]$radius,
    [int]$originX,
    [int]$originY
) {
    # Sample strictly inside the transparent glow padding corner triangles (never on pill border)
    $inset = [Math]::Max(2, [int]($pad * 0.35))
    $cx = $pad + ($pillW / 2.0)
    $cy = $pad + ($pillH / 2.0)
    $pts = @(
        @($inset, $inset),
        @($bmp.Width - 1 - $inset, $inset),
        @($inset, $bmp.Height - 1 - $inset),
        @($bmp.Width - 1 - $inset, $bmp.Height - 1 - $inset),
        @([Math]::Max(1, $pad + 2), [Math]::Max(1, $pad + 2)),
        @($pad + $pillW - 3, [Math]::Max(1, $pad + 2)),
        @([Math]::Max(1, $pad + 2), $pad + $pillH - 3),
        @($pad + $pillW - 3, $pad + $pillH - 3)
    )

    $failures = @()
    $checked = 0
    foreach ($p in $pts) {
        $px = [int]$p[0]
        $py = [int]$p[1]
        if ($px -lt 0 -or $py -lt 0 -or $px -ge $bmp.Width -or $py -ge $bmp.Height) {
            continue
        }
        # Only evaluate points mathematically outside the rounded pill silhouette + 2px AA safety band
        $dx = [Math]::Abs(($px + 0.5) - $cx) - ($pillW / 2.0 - $radius)
        $dy = [Math]::Abs(($py + 0.5) - $cy) - ($pillH / 2.0 - $radius)
        $qx = [Math]::Max($dx, 0.0)
        $qy = [Math]::Max($dy, 0.0)
        $dist = [Math]::Sqrt($qx * $qx + $qy * $qy) + [Math]::Min([Math]::Max($dx, $dy), 0.0) - $radius
        if ($dist -lt 2.0) {
            continue
        }
        $checked++
        $actual = $bmp.GetPixel($px, $py)
        $expected = Get-ExpectedBackdropColor ($captureLeft + $px) ($captureTop + $py) $originX $originY
        $d = Color-Distance $actual $expected
        $isDarkBox = ($actual.R -lt 70 -and $actual.G -lt 70 -and $actual.B -lt 70)
        $isGrayBox = ([Math]::Abs([int]$actual.R - [int]$actual.G) -lt 20 -and [Math]::Abs([int]$actual.G - [int]$actual.B) -lt 20)
        if ($d -gt $ColorTolerance -or $isDarkBox -or $isGrayBox) {
            $failures += "pt=($px,$py) dist=$([Math]::Round($d, 1)) actual=#$($actual.R.ToString('X2'))$($actual.G.ToString('X2'))$($actual.B.ToString('X2')) expected=#$($expected.R.ToString('X2'))$($expected.G.ToString('X2'))$($expected.B.ToString('X2'))"
        }
    }
    return [PSCustomObject]@{
        Checked  = $checked
        Failures = $failures
    }
}

# Build matrix: Classic / LiquidGlass x blur 0% / 50% / 100% x DesktopOnly
$cases = @(
    @{ Name = "classic_blur0_desktop";    Style = "classic";      BlurOn = "0"; Intensity = "0.00" },
    @{ Name = "classic_blur50_desktop";   Style = "classic";      BlurOn = "1"; Intensity = "0.50" },
    @{ Name = "classic_blur100_desktop";  Style = "classic";      BlurOn = "1"; Intensity = "1.00" },
    @{ Name = "classic_on_0pct_desktop";  Style = "classic";      BlurOn = "1"; Intensity = "0.00" },
    @{ Name = "glass_blur0_desktop";      Style = "liquid_glass"; BlurOn = "0"; Intensity = "0.00" },
    @{ Name = "glass_blur50_desktop";     Style = "liquid_glass"; BlurOn = "1"; Intensity = "0.50" },
    @{ Name = "glass_blur100_desktop";    Style = "liquid_glass"; BlurOn = "1"; Intensity = "1.00" },
    @{ Name = "glass_on_0pct_desktop";    Style = "liquid_glass"; BlurOn = "1"; Intensity = "0.00" }
)

$hadCfg = Test-Path $cfgPath
$backdropForm = $null
$proc = $null
$totalFailures = 0

try {
    Stop-SearchifyProcesses
    if ($hadCfg) {
        Copy-Item -Path $cfgPath -Destination $bakCfgPath -Force
    }

    $backdropForm = New-CheckerboardForm
    $backdropForm.Show()
    [System.Windows.Forms.Application]::DoEvents()
    $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds

    # Place widget in top-center area of primary screen
    $pillW = 420
    $pillH = 48
    $radius = 24.0
    $posX = [int](($screen.Width - $pillW) / 2)
    $posY = [int]($screen.Height * 0.25)

    foreach ($c in $cases) {
        $cfg = @"
appearance_style=$($c.Style)
blur_enabled=$($c.BlurOn)
blur_intensity=$($c.Intensity)
theme_preset=midnight_oled
opacity=245
corner_radius=24.0
width=$pillW
height=$pillH
window_layer=desktop_only
keep_visible_win_d=1
remember_position=1
pos_x=$posX
pos_y=$posY
pos_dpi_scale=1.000
animations_enabled=0
hover_glow=0
focus_glow=0
auto_update=0
search_results_enabled=0
"@
        Set-Content -Path $cfgPath -Value $cfg -Encoding Ascii

        if ($null -eq $proc -or $proc.HasExited) {
            $proc = Start-Process -FilePath $resolvedExe -PassThru
            Start-Sleep -Milliseconds 1100
        } else {
            # Give hot-reload timer (1.2s) time to pick up the new searchify.cfg
            Start-Sleep -Milliseconds ($SettleMs + 700)
        }
        [System.Windows.Forms.Application]::DoEvents()

        $widgetHwnd = [Win32Verify]::FindWindowByClassAndPid("SearchifyWidgetClass", [uint32]$proc.Id)
        if ($widgetHwnd -eq [IntPtr]::Zero) {
            Write-Host "[FAIL] $($c.Name): SearchifyWidgetClass window not found" -ForegroundColor Red
            $totalFailures++
            continue
        }

        $blurHwnd = [Win32Verify]::FindWindowByClassAndPid("SearchifyBlurClass", [uint32]$proc.Id)
        $expectBlurHwnd = ($c.BlurOn -eq "1" -and [double]$c.Intensity -gt 0.01)
        if ($expectBlurHwnd -and $blurHwnd -eq [IntPtr]::Zero) {
            Write-Host "[WARN] $($c.Name): SearchifyBlurClass backdrop HWND not found (check DWM composition)" -ForegroundColor Yellow
        }
        if (-not $expectBlurHwnd -and $blurHwnd -ne [IntPtr]::Zero) {
            Write-Host "[FAIL] $($c.Name): SearchifyBlurClass leaked while eff_blur is FALSE" -ForegroundColor Red
            $totalFailures++
        }

        $rect = New-Object Win32Verify+RECT
        [Win32Verify]::GetWindowRect($widgetHwnd, [ref]$rect) | Out-Null
        $w = [Math]::Max(1, $rect.Right - $rect.Left)
        $h = [Math]::Max(1, $rect.Bottom - $rect.Top)
        $dpiRaw = [Win32Verify]::GetDpiForWindow($widgetHwnd)
        $dpi = if ($dpiRaw -gt 0) { $dpiRaw / 96.0 } else { 1.0 }
        $pad = [int][Math]::Ceiling(14.0 * $dpi)
        $actualPillW = [int][Math]::Round($pillW * $dpi)
        $actualPillH = [int][Math]::Round($pillH * $dpi)
        $actualRadius = [Math]::Min($radius * $dpi, $actualPillH / 2.0)

        $bmp = Capture-ScreenRect $rect.Left $rect.Top $w $h
        $pngPath = Join-Path $outPath "$($c.Name).png"
        $bmp.Save($pngPath, [System.Drawing.Imaging.ImageFormat]::Png)

        $res = Test-OuterCorners $bmp $rect.Left $rect.Top $pad $actualPillW $actualPillH $actualRadius $screen.X $screen.Y
        $bmp.Dispose()

        if ($res.Checked -eq 0 -or $res.Failures.Count -gt 0) {
            Write-Host "[FAIL] $($c.Name): checked=$($res.Checked), artifacts=$($res.Failures.Count)" -ForegroundColor Red
            foreach ($f in $res.Failures) {
                Write-Host "       $f" -ForegroundColor DarkRed
            }
            $totalFailures++
        } else {
            Write-Host "[PASS] $($c.Name): checked=$($res.Checked) corner pts, blur_hwnd=$($blurHwnd -ne [IntPtr]::Zero)" -ForegroundColor Green
        }
    }
}
finally {
    Stop-SearchifyProcesses
    if ($null -ne $backdropForm) {
        $backdropForm.Close()
        if ($null -ne $backdropForm.BackgroundImage) {
            $backdropForm.BackgroundImage.Dispose()
        }
        $backdropForm.Dispose()
    }
    if ($hadCfg -and (Test-Path $bakCfgPath)) {
        Move-Item -Path $bakCfgPath -Destination $cfgPath -Force
    } elseif (-not $hadCfg -and (Test-Path $cfgPath)) {
        Remove-Item -Path $cfgPath -Force
    }
    if (-not $KeepArtifacts -and $totalFailures -eq 0 -and (Test-Path $outPath)) {
        Remove-Item -Path $outPath -Recurse -Force -ErrorAction SilentlyContinue
    }
}

if ($totalFailures -gt 0) {
    Write-Host "`nBackdrop verification FAILED ($totalFailures failing case(s)). Screenshots kept in $outPath" -ForegroundColor Red
    exit 1
}

Write-Host "`nBackdrop verification PASSED all $($cases.Count) states." -ForegroundColor Green
exit 0
