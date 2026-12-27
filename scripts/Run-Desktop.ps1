#Requires -Version 7.2
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    . "$PSScriptRoot/Use-Rust.ps1"
    & cargo run --locked --package desktop
    if ($LASTEXITCODE) { throw 'Ошибка при запуске игры.' }
} finally { Pop-Location }
