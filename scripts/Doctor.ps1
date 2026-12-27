#Requires -Version 7.2
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/Android-Environment.ps1"
$tools = Initialize-NaVyletAndroid
$issues = [Collections.Generic.List[string]]::new()

function Test-NaVyletCommand {
    param([string]$Name, [string]$Command, [string[]]$Arguments, [string]$Expected)
    try {
        $text = (& $Command @Arguments 2>&1 | Out-String).Trim()
        if ($LASTEXITCODE -or ($Expected -and $text -notmatch $Expected)) { throw $Name }
        $first = ($text -split '\r?\n')[0]
        Write-Host "OK  $Name  $first"
    } catch {
        $issues.Add($Name)
        Write-Host "Нет или несовместим  $Name"
    }
}

Push-Location $tools.Root
try {
    $channel = ((Select-String -Path rust-toolchain.toml -Pattern '^channel\s*=\s*"([^"]+)"').Matches.Groups[1]).Value
    Test-NaVyletCommand 'Rust' rustc @('-V') ("rustc " + [regex]::Escape($channel) + ' ')
    Test-NaVyletCommand 'Cargo' cargo @('-V')
    Test-NaVyletCommand 'cargo-ndk' cargo @('ndk','--version') 'cargo-ndk 4\.'
    Test-NaVyletCommand 'Цель ARM64' rustup @('target','list','--installed') 'aarch64-linux-android'
    Test-NaVyletCommand 'JDK 21' $tools.Java @('-version') 'version "21\.'
    Test-NaVyletCommand 'Android Build Tools' $tools.Aapt @('version')
    Test-NaVyletCommand 'Подпись APK' $tools.Sign @('version')
    Test-NaVyletCommand 'ADB' $tools.Adb @('version')
    Test-NaVyletCommand 'NDK r28c' $tools.Elf @('--version')
    foreach ($file in @("$($tools.Sdk)/platforms/android-36/android.jar", $tools.Align,
            "$($tools.Ndk)/source.properties", $tools.Gradle, 'Cargo.lock', 'version.properties')) {
        if (!(Test-Path -LiteralPath $file -PathType Leaf)) { $issues.Add($file) }
    }
    try { Test-NaVyletWrapper; Write-Host 'OK  Gradle Wrapper 8.13 и SHA-256 дистрибутива' }
    catch { $issues.Add($_.Exception.Message) }
    if ($issues.Count) { throw ("Требуется настройка. " + ($issues -join ', ')) }
    Write-Host 'Среда Android готова. Подключение телефона и ключ издателя проверяются отдельно.'
} finally { Pop-Location }
