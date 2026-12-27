#Requires -Version 7.2
$ErrorActionPreference='Stop'
function Invoke-NaVyletCheck {
    param([string]$Executable, [string[]]$Options)
    Write-Host ">> $Executable $($Options -join ' ')"
    & $Executable @Options
    if ($LASTEXITCODE) { throw "Ошибка проверки $Executable ($LASTEXITCODE)." }
}
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    . "$PSScriptRoot/Use-Rust.ps1"
    Invoke-NaVyletCheck cargo @('fmt','--all','--','--check')
    Invoke-NaVyletCheck cargo @('test','--locked','-p','rules','-p','updater')
    Invoke-NaVyletCheck cargo @('test','--locked','-p','game','-p','xtask')
    Invoke-NaVyletCheck cargo @('clippy','--locked','--workspace','--all-targets','--','-D','warnings')
    Invoke-NaVyletCheck cargo @('xtask','config')
    Invoke-NaVyletCheck cargo @('tree','--locked','-d')
    foreach ($platform in @('aarch64-linux-android','x86_64-pc-windows-msvc')) {
        $list = & cargo tree --locked -p game_android -p desktop --target $platform --prefix none
        if ($LASTEXITCODE) { throw "Ошибка cargo tree для $platform." }
        foreach ($name in @('bevy','android-activity')){
            $versions = @($list | ForEach-Object { if ($_ -match "^$name v([^ ]+)") { $Matches[1] } } | Sort-Object -Unique)
            if ($versions.Count -gt 1 -or (($name -eq 'bevy' -or $platform -eq 'aarch64-linux-android') -and $versions.Count -ne 1)) {
                throw "Недопустимый набор зависимостей $name для $platform."
            }
            if ($versions) { Write-Host "$platform $name $versions" }
        }
    }
    Invoke-NaVyletCheck py @('-3','tools/check_lava.py')
    Invoke-NaVyletCheck cargo @('run','--locked','-p','rules','--example','balance')
    Invoke-NaVyletCheck cargo @('build','--locked','-p','desktop')
    Write-Host 'Проверка ПК завершена. Проверка Android и допуск публикации выполняются отдельно.'
} finally { Pop-Location }
