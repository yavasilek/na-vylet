#Requires -Version 7.2
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string]$Keystore,
    [Parameter(Mandatory)] [string]$KeyAlias,
    [Parameter(Mandatory)] [string]$OutputDirectory
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS) { throw 'Подпись выполняется локально.' }
. "$PSScriptRoot/../scripts/Android-Environment.ps1"
$tools = Initialize-NaVyletAndroid
$store = Get-Item -LiteralPath $Keystore
$root = [IO.Path]::GetFullPath($tools.Root) + [IO.Path]::DirectorySeparatorChar
if ($store.PSIsContainer -or $store.FullName.StartsWith($root, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Укажите постоянный ключ издателя вне рабочего дерева.'
}
$destination = [IO.Path]::GetFullPath($OutputDirectory)
$pin = $env:NAVYLET_SIGNER_SHA256
if ($pin -cnotmatch '^[a-f0-9]{64}$') { throw 'Задайте NAVYLET_SIGNER_SHA256.' }
Push-Location $tools.Root
try {
    & cargo xtask release-check
    if ($LASTEXITCODE) { throw 'Предварительная проверка выпуска не пройдена.' }
    # Сборка из проверенного checkout исключает случайную подпись старого APK.
    & "$PSScriptRoot/../scripts/Build-Android.ps1" -Variant Release
    & cargo xtask release-check
    if ($LASTEXITCODE) { throw 'После сборки изменилась проверяемая ревизия.' }
    $unsigned = 'android/app/build/outputs/apk/release/app-release-unsigned.apk'
    $candidate = Join-Path ([IO.Path]::GetTempPath()) ("navylet-" + [Guid]::NewGuid().ToString("N") + ".apk")
    try {
        # apksigner запрашивает пароли в терминале. Ключ не копируется в checkout.
        & $tools.Sign sign --ks $store.FullName --ks-key-alias $KeyAlias --out $candidate $unsigned
        if ($LASTEXITCODE) { throw 'Подпись не получена.' }
        & cargo xtask release-pack $candidate $destination
        if ($LASTEXITCODE) { throw 'Проверка подписанного комплекта не пройдена.' }
    } finally {
        foreach ($path in @($candidate, "$candidate.idsig")) {
            if (Test-Path -LiteralPath $path -PathType Leaf) { Remove-Item -LiteralPath $path }
        }
    }
} finally {
    Pop-Location
}
