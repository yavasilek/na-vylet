#Requires -Version 7.2
# Save migration probe on the build machine. This script never installs an APK.
$ErrorActionPreference='Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
$oldVersion=$env:NAVYLET_TEST_VERSION
$oldProbe=$env:NAVYLET_PROFILE_PROBE
try {
    . "$PSScriptRoot/Use-Rust.ps1"
    $dir=New-Item -Path ".local/probe-saves/$([guid]::NewGuid().ToString('N'))" -ItemType Directory -Force
    $env:NAVYLET_PROFILE_PROBE=Join-Path $dir.FullName 'from-0.1.0.json'
    foreach ($version in '0.1.0','0.1.1') {
        $env:NAVYLET_TEST_VERSION=$version
        $result=& cargo test --locked -p game --features e2e --lib -- --nocapture
        $code=$LASTEXITCODE
        $result | Write-Output
        if ($code -or !($result -like "*Game $version schema * profiles 2 active 2 ticks * cups 0/0") -or
                !(Test-Path -LiteralPath $env:NAVYLET_PROFILE_PROBE -PathType Leaf)) {
            throw "Не подтверждены оба профиля в $version"
        }
    }
    Write-Host 'Два профиля перенесены на ПК. PackageInstaller не запускался.'
} finally {
    $env:NAVYLET_TEST_VERSION=$oldVersion
    $env:NAVYLET_PROFILE_PROBE=$oldProbe
    Pop-Location
}
