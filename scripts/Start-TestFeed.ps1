#Requires -Version 7.2
[CmdletBinding(DefaultParameterSetName='Serve')]
param(
    [Parameter(ParameterSetName='SelfTest')] [switch]$SelfTest,
    [Parameter(ParameterSetName='RustCheck')] [switch]$RustCheck,
    [Parameter(ParameterSetName='Serve')] [switch]$ExerciseDownload
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/Android-Environment.ps1"
. "$PSScriptRoot/E2e-Certificates.ps1"
$tools = Initialize-NaVyletAndroid
$keys = Initialize-NaVyletTestCertificates
$oldPin = $env:NAVYLET_E2E_SIGNER_SHA256
$oldOrigin = $env:NAVYLET_E2E_ORIGIN
$oldCa = $env:NAVYLET_E2E_CA_PEM
$oldTarget = $env:CARGO_TARGET_DIR
Push-Location $tools.Root
try {
    $apk = 'dist/NaVylet-v0.1.1-e2e-arm64-v8a.apk'
    if (!(Test-Path $apk)) { throw 'Сначала соберите E2E 0.1.1.' }
    $env:NAVYLET_E2E_SIGNER_SHA256 = [IO.File]::ReadAllText($keys.Pin)
    $payload = ".local/feed/$([guid]::NewGuid().ToString('N'))"
    $env:CARGO_TARGET_DIR = "$($tools.Root)/target"
    & cargo xtask e2e-bundle $apk $payload
    if ($LASTEXITCODE) { throw 'Сборка локальной тестовой ленты не удалась.' }
    $port = if ($SelfTest) { 0 } elseif ($RustCheck) { 443 } else { 8443 }
    $mode = if ($SelfTest) { 'check' } elseif ($RustCheck) { 'rust' } elseif ($ExerciseDownload) { 'interrupt' } else { 'serve' }
    if ($RustCheck) {
        $env:NAVYLET_E2E_ORIGIN = 'https://localhost'
        $env:NAVYLET_E2E_CA_PEM = [IO.File]::ReadAllText($keys.Ca)
    }
    Invoke-NaVyletWithTestPassword $keys.Password {
        & $tools.Java "$PSScriptRoot/TestFeed.java" $payload $keys.Server $keys.Ca $port $mode
        if ($LASTEXITCODE) { throw 'Ошибка тестовой ленты HTTPS.' }
    }
} finally {
    $env:NAVYLET_E2E_SIGNER_SHA256 = $oldPin
    $env:NAVYLET_E2E_ORIGIN = $oldOrigin
    $env:NAVYLET_E2E_CA_PEM = $oldCa
    $env:CARGO_TARGET_DIR = $oldTarget
    Pop-Location
}
