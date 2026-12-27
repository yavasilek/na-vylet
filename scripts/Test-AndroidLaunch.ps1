#Requires -Version 7.2
# Use a dedicated Android 15 AVD with the release already installed, the
# first full-screen prompt dismissed, and a 720x1280 portrait display.
[CmdletBinding()]
param([Parameter(Mandatory)][ValidatePattern('^emulator-[0-9]+$')][string]$Serial)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/Android-Environment.ps1"
$tools = Initialize-NaVyletAndroid
$pkg = 'com.yavasilek.navylet'
$activity = "$pkg/.MainActivity"
$expectedVersion = (Get-NaVyletVersion).VERSION_CODE

function Invoke-LaunchShell([string]$Command) {
    $lines = & $tools.Adb -s $Serial shell $Command
    if ($LASTEXITCODE) { throw "Не выполнена команда эмулятора $Command" }
    $lines
}

function Assert-GameFocus {
    $focus = Invoke-LaunchShell 'dumpsys activity activities' | Select-String 'mCurrentFocus='
    if (!$focus -or !$focus.ToString().Contains("$pkg/$pkg.MainActivity")) {
        throw 'Игра потеряла фокус. Проверьте, что полноэкранная подсказка Android закрыта.'
    }
}

function Get-LastPresentedFrame {
    $surface = Invoke-LaunchShell 'dumpsys SurfaceFlinger --list' |
        Select-String 'SurfaceView\[com\.yavasilek\.navylet/com\.yavasilek\.navylet\.MainActivity\]\(BLAST\)#\d+'
    if (@($surface).Count -ne 1) { throw 'У игры нет единственной активной поверхности.' }
    $name = $surface.Matches[0].Value
    $frames = Invoke-LaunchShell "dumpsys SurfaceFlinger --latency '$name'" |
        ForEach-Object {
            if ($_ -match '^\s*\d+\s+(\d+)\s+\d+$') {
                $time = [long]$Matches[1]
                if ($time -gt 0 -and $time -lt [long]::MaxValue) { $time }
            }
        }
    if (!$frames) { throw 'SurfaceFlinger не показал ни одного кадра игры.' }
    ($frames | Measure-Object -Maximum).Maximum
}

function Open-Game {
    $launch = Invoke-LaunchShell "am start -W -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n $activity"
    if (!($launch -match '^Status: ok')) { throw 'Android не открыл игру.' }
    Start-Sleep -Seconds 5
    Assert-GameFocus
    $gameProcess = Invoke-LaunchShell "pidof $pkg"
    if ($gameProcess -notmatch '^\d+$') { throw 'Не определён процесс игры.' }
    $before = Get-LastPresentedFrame
    Start-Sleep -Seconds 2
    if ((Get-LastPresentedFrame) -le $before) { throw 'Игра перестала выдавать кадры.' }
    Assert-GameFocus
    $errors = Invoke-LaunchShell "logcat -d -v brief --pid=$gameProcess" |
        Select-String 'panicked at|RustPanic|RecreationAttempt|FATAL EXCEPTION|Fatal signal|Caught rendering error'
    if ($errors) { throw ($errors -join [Environment]::NewLine) }
    Write-Host "PID $gameProcess. Игра в фокусе, новые кадры подтверждены."
    $gameProcess
}

if ((Invoke-LaunchShell 'getprop ro.kernel.qemu') -ne '1' -or
    (Invoke-LaunchShell 'getprop ro.build.version.sdk') -ne '35' -or
    (Invoke-LaunchShell 'wm size') -ne 'Physical size: 720x1280' -or
    (Invoke-LaunchShell 'wm density') -ne 'Physical density: 320') {
    throw 'Требуется отдельный эмулятор Android 15 с экраном 720×1280, 320 dpi.'
}
if (!((Invoke-LaunchShell "dumpsys package $pkg") -match "versionCode=$expectedVersion ")) {
    throw "Сначала установите основной APK с кодом $expectedVersion в эмулятор."
}
Invoke-LaunchShell "am force-stop $pkg"
$initial = Open-Game
Invoke-LaunchShell 'input keyevent KEYCODE_HOME'
Start-Sleep 2
if ((Open-Game) -ne $initial) { throw 'При сворачивании процесс завершился.' }

# No force-stop or removal from Recents between Exit and the next launch.
Assert-GameFocus
Invoke-LaunchShell 'input keyevent KEYCODE_BACK'
Start-Sleep 1
Assert-GameFocus
Invoke-LaunchShell 'input tap 360 810'
Start-Sleep 3
if ((Invoke-LaunchShell "pidof $pkg || true")) { throw 'Процесс остался после нажатия «Выйти».' }
if ((Open-Game) -eq $initial) { throw 'Повторно использован завершённый процесс.' }
Write-Host 'Проверены запуск, сворачивание, возврат, выход из игры и повторный запуск с ярлыка.'
