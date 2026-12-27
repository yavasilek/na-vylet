#Requires -Version 7.2
# Native equivalent of both workflows for a signed Android ARM64 release.
# GitHub credentials and the publisher key stay outside this job.
$ErrorActionPreference='Stop'
if ($env:PREPUBLISH_ACTIVE -ne '1') { throw 'Запустите prepublish.ps1 check na-vylet.' }
$root=Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    function Get-NaVyletPayload([string]$File) {
        $zip=[IO.Compression.ZipFile]::OpenRead($File)
        $files=[Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
        try {
            foreach ($entry in $zip.Entries) {
                if ($entry.FullName -cmatch '^META-INF/(MANIFEST\.MF|[^/]+\.(SF|RSA|EC|DSA))$') {continue}
                $stream=$entry.Open()
                try { $files.Add($entry.FullName,(Get-FileHash -InputStream $stream -Algorithm SHA256).Hash) }
                finally { $stream.Dispose() }
            }
            return $files
        } finally { $zip.Dispose() }
    }
    . "$PSScriptRoot/Use-Rust.ps1"
    . "$PSScriptRoot/Android-Environment.ps1"
    $env:CARGO_TARGET_DIR="$root/target"
    $tools=Initialize-NaVyletAndroid
    $version=Get-NaVyletVersion
    $tag='v'+$version.VERSION_NAME
    $head=git rev-parse --verify HEAD
    if ($LASTEXITCODE -or $head -notmatch '^[0-9a-f]{40}$') {throw 'Нет точной ревизии.'}
    $status=git status --porcelain --untracked-files=all
    if ($LASTEXITCODE -or $status) {throw 'Для проверки нужен чистый checkout.'}
    $revision=git rev-parse --verify "refs/tags/$tag^{commit}"
    if ($LASTEXITCODE -or $revision -ne $head) {throw 'Не совпали tag и HEAD.'}
    if ((git branch --show-current) -cne 'main' -or (git rev-parse main) -ne $head) {throw 'Проверяется точный коммит main.'}
    $pin=$env:NAVYLET_SIGNER_SHA256
    $expected=$env:NAVYLET_CANDIDATE_SHA256
    $candidate="$root/dist/candidate/NaVylet-$tag-arm64-v8a.apk"
    if ($pin -cnotmatch '^[a-f0-9]{64}$' -or $expected -cnotmatch '^[a-f0-9]{64}$' -or
        (Get-FileHash -LiteralPath $candidate).Hash.ToLowerInvariant() -cne $expected) {throw 'Нужен точный подписанный APK из профиля выпуска.'}
    & "$PSScriptRoot/Doctor.ps1"
    & "$PSScriptRoot/Verify-Host.ps1"
    & "$PSScriptRoot/Test-ProfileUpgrade.ps1"
    & "$PSScriptRoot/Capture-Desktop.ps1" -Output dist/verification -Sizes '432x960','450x800','600x800','768x768','940x484'
    & "$PSScriptRoot/Capture-Desktop.ps1" -Output dist/verification-eco -Sizes '450x800' -Economy
    $env:CARGO_TARGET_DIR="$root/.local/target-android"
    & "$PSScriptRoot/Test-Jni.ps1"
    & "$PSScriptRoot/Build-Android.ps1" -Variant Debug
    foreach ($v in '0.1.0','0.1.1') {
        & "$PSScriptRoot/Build-Android.ps1" -Variant E2e -TestVersion $v
    }
    # Includes HTTPS 200, conditional 304, Java byte verification and Rust download.
    & "$PSScriptRoot/Start-TestFeed.ps1" -RustCheck
    & "$PSScriptRoot/Build-Android.ps1" -Variant Release
    & $tools.Gradle -p android --no-daemon '-PtestVersion=0.1.1' :app:lintDebug :app:lintE2e :app:lintRelease :app:testDebugUnitTest :app:testE2eUnitTest :app:testReleaseUnitTest
    if ($LASTEXITCODE) {throw 'Ошибка проверки вариантов Gradle.'}
    $unsigned="$root/android/app/build/outputs/apk/release/app-release-unsigned.apk"
    $inputFiles=Get-NaVyletPayload $unsigned
    $outputFiles=Get-NaVyletPayload $candidate
    if ($inputFiles.Count -lt 1 -or $inputFiles.Count -ne $outputFiles.Count) {throw 'Разный состав APK.'}
    foreach($name in $inputFiles.Keys) {
        if ($outputFiles[$name] -cne $inputFiles[$name]) {throw "Файл APK не совпадает с проверенной сборкой. $name"}
    }
    Write-Host "Сверены все $($inputFiles.Count) файлов полезной нагрузки APK."
    & "$PSScriptRoot/Test-Android.ps1" -Variant Release -Apk $candidate -SignerSha256 $pin
    $env:CARGO_TARGET_DIR="$root/target"
    $staging="$root/.local/verification/$([guid]::NewGuid().ToString('N'))"
    & cargo xtask candidate $candidate $staging
    if ($LASTEXITCODE) {throw 'Не прошла проверка комплекта выпуска.'}
    if ((Get-FileHash -LiteralPath $candidate).Hash.ToLowerInvariant() -cne $expected) {throw 'Подмена APK во время проверки.'}
    Write-Host "Проверены $tag, $head, $expected"
} finally { Pop-Location }
