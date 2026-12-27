#Requires -Version 7.2
# Tool paths are scoped to the calling process. No system variables or licenses are changed.
function Initialize-NaVyletAndroid {
    $rootPath = Split-Path -Parent $PSScriptRoot
    $localPath = Join-Path $rootPath '.local'
    if (Test-Path "$localPath/jdk/bin/java.exe") {
        $env:JAVA_HOME = "$localPath/jdk"
    }
    if ($env:JAVA_HOME) { $env:PATH = "$env:JAVA_HOME/bin$([IO.Path]::PathSeparator)$env:PATH" }
    if (Test-Path "$localPath/sdk/platforms/android-36/android.jar") {
        $env:ANDROID_HOME = "$localPath/sdk"
        $env:ANDROID_USER_HOME = "$localPath/android-home"
        $env:GRADLE_USER_HOME = "$localPath/gradle"
    }
    if (!$env:ANDROID_HOME) { $env:ANDROID_HOME = $env:ANDROID_SDK_ROOT }
    if (!$env:ANDROID_HOME -and $env:LOCALAPPDATA) {
        $env:ANDROID_HOME = "$env:LOCALAPPDATA/Android/Sdk"
    }
    if ($env:ANDROID_HOME) {
        $env:ANDROID_HOME = [IO.Path]::GetFullPath($env:ANDROID_HOME)
        $env:ANDROID_SDK_ROOT = $env:ANDROID_HOME
        $env:ANDROID_NDK_HOME = [IO.Path]::Combine($env:ANDROID_HOME, 'ndk', '28.2.13676358')
        $env:ANDROID_NDK_ROOT = $env:ANDROID_NDK_HOME
    }
    if (Test-Path "$localPath/cargo/bin/cargo.exe") {
        $env:CARGO_HOME = "$localPath/cargo"
        $env:RUSTUP_HOME = "$localPath/rustup"
        $env:RUSTUP_TOOLCHAIN = 'stable'
        $env:PATH = "$env:CARGO_HOME/bin$([IO.Path]::PathSeparator)$env:PATH"
    }
    if (!$env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = "$localPath/target-android" }
    if (!$env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = '6' }
    $hostPlatform = if ($IsWindows) { 'windows-x86_64' } elseif ($IsLinux) { 'linux-x86_64' } else { 'darwin-x86_64' }
    $toolsPath = "$env:ANDROID_HOME/build-tools/36.0.0"
    $exe = if ($IsWindows) { '.exe' } else { '' }
    $batch = if ($IsWindows) { '.bat' } else { '' }
    [PSCustomObject]@{
        Root = $rootPath
        Sdk = $env:ANDROID_HOME
        Ndk = $env:ANDROID_NDK_HOME
        Java = "$env:JAVA_HOME/bin/java$exe"
        Keytool = "$env:JAVA_HOME/bin/keytool$exe"
        Aapt = "$toolsPath/aapt2$exe"
        Adb = "$env:ANDROID_HOME/platform-tools/adb$exe"
        Align = "$toolsPath/zipalign$exe"
        Sign = "$toolsPath/apksigner$batch"
        Elf = "$env:ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$hostPlatform/bin/llvm-readelf$exe"
        Gradle = "$rootPath/android/gradlew$batch"
    }
}

function Get-NaVyletVersion {
    param([string]$TestVersion)
    switch -Exact ($TestVersion) {
        '0.1.0' { return @{ VERSION_NAME = '0.1.0'; VERSION_CODE = '1' } }
        '0.1.1' { return @{ VERSION_NAME = '0.1.1'; VERSION_CODE = '2' } }
        '' { return (Get-Content "$PSScriptRoot/../version.properties" -Raw | ConvertFrom-StringData) }
        default { throw 'Неизвестная контрольная версия.' }
    }
}

function Test-NaVyletWrapper {
    $wrapper = "$PSScriptRoot/../android/gradle/wrapper"
    if ((Get-FileHash "$wrapper/gradle-wrapper.jar").Hash -ne '81a82aaea5abcc8ff68b3dfcb58b3c3c429378efd98e7433460610fecd7ae45f') {
        throw 'Не совпадает SHA-256 Gradle Wrapper 8.13.'
    }
    if (!(Select-String -Path "$wrapper/gradle-wrapper.properties" -Pattern '^distributionSha256Sum=20f1b1176237254a6fc204d8434196fa11a4cfb387567519c61556e8710aed78$' -Quiet)) {
        throw 'Не задан точный SHA-256 Gradle 8.13.'
    }
}
