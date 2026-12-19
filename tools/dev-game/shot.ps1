<#
.SYNOPSIS
    Captura a janela do jogo (PrintWindow), sem trazê-la para a frente nem mexer no mouse.

.DESCRIPTION
    Acha a janela visível 'UnrealWindow' do processo -ProcId e copia a área cliente para um PNG
    com PrintWindow(PW_CLIENTONLY | PW_RENDERFULLCONTENT). Funciona com o jogo atrás de outras
    janelas; minimizado, sai preto. Confere que o PID é mesmo o HogwartsLegacy.exe do jogo.

.EXAMPLE
    $p = python tools/dev-game/hl.py pid
    powershell -NoProfile -ExecutionPolicy Bypass -File tools/dev-game/shot.ps1 -ProcId $p -Out "$env:TEMP\hl-1.png"
#>
param(
    [Parameter(Mandatory = $true)][int]$ProcId,
    [Parameter(Mandatory = $true)][string]$Out
)
$ErrorActionPreference = 'Stop'

$proc = Get-Process -Id $ProcId -ErrorAction SilentlyContinue
if ($null -eq $proc -or $null -eq $proc.Path -or $proc.Path -notmatch '\\Phoenix\\Binaries\\.*HogwartsLegacy\.exe$') {
    Write-Error "O PID $ProcId não é o HogwartsLegacy.exe do jogo."
    exit 1
}

Add-Type -AssemblyName System.Drawing
if (-not ('ArcantiaShot' -as [type])) {
    Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class ArcantiaShot {
    public delegate bool EnumProc(IntPtr hwnd, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    public struct RECT { public int Left, Top, Right, Bottom; }
}
'@
}
[void][ArcantiaShot]::SetProcessDPIAware()

$script:window = [IntPtr]::Zero
$callback = [ArcantiaShot+EnumProc] {
    param($h, $l)
    $owner = [uint32]0
    [void][ArcantiaShot]::GetWindowThreadProcessId($h, [ref]$owner)
    if ($owner -eq $ProcId -and [ArcantiaShot]::IsWindowVisible($h)) {
        $name = New-Object System.Text.StringBuilder 256
        [void][ArcantiaShot]::GetClassName($h, $name, 256)
        if ($name.ToString() -eq 'UnrealWindow') { $script:window = $h }
    }
    return $true
}
[void][ArcantiaShot]::EnumWindows($callback, [IntPtr]::Zero)
if ($script:window -eq [IntPtr]::Zero) {
    Write-Error "Janela UnrealWindow do PID $ProcId não encontrada."
    exit 1
}

$rect = New-Object ArcantiaShot+RECT
[void][ArcantiaShot]::GetClientRect($script:window, [ref]$rect)
$width = $rect.Right - $rect.Left
$height = $rect.Bottom - $rect.Top
if ($width -le 0 -or $height -le 0) {
    Write-Error "Janela sem área visível (minimizada?)."
    exit 1
}

$bitmap = New-Object System.Drawing.Bitmap $width, $height
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$dc = $graphics.GetHdc()
try {
    # 1 = PW_CLIENTONLY, 2 = PW_RENDERFULLCONTENT (necessário para janelas DirectX).
    [void][ArcantiaShot]::PrintWindow($script:window, $dc, 3)
}
finally {
    $graphics.ReleaseHdc($dc)
}
$target = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)
$folder = Split-Path -Parent $target
if (-not (Test-Path -LiteralPath $folder)) { New-Item -ItemType Directory -Force -Path $folder | Out-Null }
$bitmap.Save($target, [System.Drawing.Imaging.ImageFormat]::Png)
$graphics.Dispose()
$bitmap.Dispose()
"$width x $height -> $target"
