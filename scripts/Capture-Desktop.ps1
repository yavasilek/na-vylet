#Requires -Version 7.2
[CmdletBinding()]
param([string]$Output='dist/screens', [string[]]$Sizes=@('432x960','768x768','940x484'),[string]$Binary,[switch]$Economy)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
Push-Location $root
$previous = @{}
try {
    if (!$Binary) {
        . "$PSScriptRoot/Use-Rust.ps1"
        & cargo build --locked -p desktop
        if ($LASTEXITCODE) {throw 'Ошибка сборки desktop.'}
        $target=if ($env:CARGO_TARGET_DIR){$env:CARGO_TARGET_DIR}else{"$root/target"}
        $Binary="$target/debug/desktop.exe"
    }
    $exe=(Get-Item -LiteralPath $Binary).FullName
    foreach($key in @('NAVYLET_CAPTURE','NAVYLET_SIZE','NAVYLET_CARDS','NAVYLET_CAPTURE_ECO','RUST_LOG')){
        $previous[$key]=[Environment]::GetEnvironmentVariable($key)
    }
    $env:NAVYLET_CARDS=$null
    $env:NAVYLET_CAPTURE_ECO=if ($Economy) {'1'} else {$null}
    $env:RUST_LOG='warn,bevy_render::renderer=info'
    foreach ($size in $Sizes) {
        if ($size -notmatch '^\d{3,4}x\d{3,4}$') { throw "Неизвестный размер $size" }
        $env:NAVYLET_SIZE=$size
        $folder=Join-Path $Output $size
        $env:NAVYLET_CAPTURE=(New-Item -ItemType Directory -Path $folder -Force).FullName
        $started=Get-Date
        $process=Start-Process -FilePath $exe -WorkingDirectory $root -WindowStyle Hidden -PassThru -RedirectStandardError "$folder/stderr.log" -RedirectStandardOutput "$folder/render.log"
        $peak = [long]0
        while (!$process.WaitForExit(200)) {
            if (((Get-Date)-$started).TotalSeconds -gt 180) { throw "За три минуты не завершился рендер $size." }
            $process.Refresh()
            if (!$process.HasExited) {
                $peak=[Math]::Max($peak,[long]$process.PeakWorkingSet64)
            }
        }
        if ($process.ExitCode) { throw "Ошибка рендера $size" }
        foreach ($shot in @('menu','ready','lava','bridge','final','result','parents','select','settings','pause','defeat','slots','scroll','closet','bridge-show','bridge-choose','maze','bridge-ready','palette','final-jump','floor','floor-pair','floor-sequence','records','penta-wall','penta-choice','penta-jump','penta-stop','signal-go','signal-release','signal-stop','rope-high','rope-jump','rope-boost','stars','toss','new-maps','star-portal','toss-flight','slalom','slalom-moving','keeper','keeper-bounce','keeper-save','slalom-crowd','keeper-curl','tower','tower-counter','tower-swing','balloons','balloon-wave','balloon-pop','lander','lander-mars','lander-comet','circuit','circuit-spiral','circuit-help','treasure','treasure-current','treasure-reef','pairs','pairs-diamond','pairs-help','records-more','fire','fire-double','fire-line','penguin','penguin-strait','penguin-help','boat','boat-wind','boat-parcel','cream','cream-three','cream-help','records-last','golf','golf-bank','golf-help','traffic','traffic-blocked','traffic-help','trail','trail-stream','trail-help','fruit','fruit-duo','fruit-cones','beacon','beacon-rocks','beacon-help','crystal','crystal-armor','crystal-bounce')){
            $file=Get-Item -LiteralPath "$folder/$shot.png"
            if ($file.LastWriteTime -lt $started -or $file.Length -lt 10000){throw "Не подтверждён кадр $shot для $size."}
        }
        $states=@(Get-Content "$folder/states.txt" | Where-Object {$_ -like 'attempt *'})
        if (($states | Where-Object {$_ -match ' Ready total \d+ sound 0 meshes \d+$'}).Count -ne 21){throw "Состояние повторов не подтверждено для $size. См. states.txt"}
        if (!(Select-String -LiteralPath "$folder/states.txt" -SimpleMatch 'foreground stall: still running, no catch-up' -Quiet)) { throw "Не подтверждена обработка задержки кадра для $size." }
        $metrics=Get-Content "$folder/metrics.txt"
        $counts=[regex]::Matches($metrics[1],'\d+') | ForEach-Object { [int]$_.Value }
        if ($counts.Count -ne 21 -or ($counts | Sort-Object -Unique).Count -gt 1) { throw "Число сущностей меняется на повторах $size. $($metrics[1])" }
        $detail="Peak working set $peak B"
        $detail | Add-Content -LiteralPath "$folder/metrics.txt"
        Write-Host "$size $($metrics[0]) $detail"
    }
} finally {
    foreach($key in $previous.Keys){[Environment]::SetEnvironmentVariable($key,$previous[$key])}
    Pop-Location
}
