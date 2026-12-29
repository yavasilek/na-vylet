#Requires -Version 7.2
[CmdletBinding()]
param(
    [ValidateSet('Debug','E2e','Release')] [string]$Variant = 'Debug',
    [ValidateSet('0.1.0','0.1.1')] [string]$TestVersion
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/Android-Environment.ps1"
$tools = Initialize-NaVyletAndroid
$variantName = $Variant.ToLowerInvariant()
if ($TestVersion -and $variantName -ne 'e2e') { throw 'Контрольная версия разрешена только для E2E.' }
if (!$TestVersion -and $variantName -eq 'e2e') { throw 'Для E2E укажите -TestVersion 0.1.0 или 0.1.1.' }
$version = Get-NaVyletVersion $TestVersion
$task = switch ($variantName) {
    'debug' { ':app:assembleDebug' }
    'release' { ':app:assembleRelease' }
    'e2e' { ':app:assembleE2e' }
}
$native = @('ndk', '-t', 'arm64-v8a', '-P', '26', '-o', "android/app/src/$variantName/jniLibs",
            'build', '--locked', '-p', 'game_android', '--lib')
$gradleArgs = @('-p', 'android', '--no-daemon', $task)
# A changing native library can otherwise leave a full-size hole in an incremental debug ZIP.
if ($variantName -eq 'debug') { $gradleArgs += @(':app:packageDebug', '--rerun') }
$checkArgs = @{ Variant = $Variant }
$testEnv = @{}
Push-Location $tools.Root
try {
    Test-NaVyletWrapper
    foreach ($key in @('NAVYLET_E2E_ORIGIN','NAVYLET_E2E_CA_PEM','NAVYLET_E2E_SIGNER_SHA256','NAVYLET_TEST_VERSION','NAVYLET_SIGNER_SHA256')) {
        $testEnv[$key] = [Environment]::GetEnvironmentVariable($key)
        [Environment]::SetEnvironmentVariable($key, $null)
    }
    switch ($variantName) {
        'debug' { $native += @('--features', 'dev') }
        'e2e' {
            . "$PSScriptRoot/E2e-Certificates.ps1"
            $certs = Initialize-NaVyletTestCertificates
            $env:NAVYLET_E2E_SIGNER_SHA256 = [IO.File]::ReadAllText($certs.Pin)
            $env:NAVYLET_E2E_CA_PEM = [IO.File]::ReadAllText($certs.Ca)
            $env:NAVYLET_E2E_ORIGIN = 'https://localhost:8443'
            $env:NAVYLET_TEST_VERSION = $TestVersion
            $native += @('--features', 'e2e')
            $gradleArgs += "-PtestVersion=$TestVersion"
            $checkArgs.TestVersion = $TestVersion
            $checkArgs.SignerSha256 = $env:NAVYLET_E2E_SIGNER_SHA256
        }
        'release' {
            $pin = $testEnv['NAVYLET_SIGNER_SHA256']
            if ($pin -cnotmatch '^[0-9a-f]{64}$' -or $pin -match '^(.)\1{63}$') {
                throw 'Нужен открытый SHA-256 сертификата издателя в NAVYLET_SIGNER_SHA256.'
            }
            $testPin = '.local/android-home/keys/e2e-app.sha256'
            if ((Test-Path -LiteralPath $testPin) -and $pin -eq (Get-Content -LiteralPath $testPin -Raw).Trim()) {
                throw 'Тестовый сертификат недопустим в основной сборке.'
            }
            $env:NAVYLET_SIGNER_SHA256 = $pin
            $native += '--release'
            $checkArgs.SignerSha256 = $pin
            $checkArgs.Unsigned = $true
        }
    }
    # Cargo-ndk panic diagnostics can dump the environment. Never forward that part of a report.
    $panic = $false
    & cargo @native 2>&1 | ForEach-Object {
        if ($_ -match '^error: cargo-ndk panicked|^env:$') { $panic = $true }
        if (!$panic) { Write-Host $_ }
    }
    if ($LASTEXITCODE -or $panic) { throw 'Сборка Rust для Android не удалась.' }
    $library = "android/app/src/$variantName/jniLibs/arm64-v8a/libgame_android.so"
    if (!(Test-Path -LiteralPath $library -PathType Leaf)) { throw "Нет $library" }
    if ($IsWindows) { & $tools.Gradle @gradleArgs } else { & sh $tools.Gradle @gradleArgs }
    if ($LASTEXITCODE) { throw 'Ошибка Gradle.' }
    $base = "android/app/build/outputs/apk/$variantName/app-$variantName"
    $apk = "$base.apk"
    if ($variantName -eq 'e2e') {
        Invoke-NaVyletWithTestPassword $certs.Password {
            & $tools.Sign sign --ks $certs.Application --ks-pass env:NAVYLET_TEST_PASSWORD --key-pass env:NAVYLET_TEST_PASSWORD --out $apk "$base-unsigned.apk"
            if ($LASTEXITCODE) { throw 'Не удалось подписать тестовую сборку.' }
        }
    }
    if ($variantName -eq 'release') { $apk = "$base-unsigned.apk" }
    & "$PSScriptRoot/Test-Android.ps1" -Apk $apk @checkArgs
    if ($variantName -eq 'release') {
        Write-Host "НЕ ПОДПИСАН. Нужны подпись издателя и повторная проверка. $apk"
    } else {
        New-Item -ItemType Directory -Force -Path 'dist' | Out-Null
        $artifact = "dist/NaVylet-v$($version.VERSION_NAME)-$variantName-arm64-v8a.apk"
        Copy-Item -LiteralPath $apk -Destination $artifact -Force
        Write-Host "APK  $((Resolve-Path -LiteralPath $artifact).Path)"
    }
} finally {
    foreach ($key in $testEnv.Keys) { [Environment]::SetEnvironmentVariable($key, $testEnv[$key]) }
    Pop-Location
}
