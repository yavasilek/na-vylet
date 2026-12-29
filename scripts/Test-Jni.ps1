#Requires -Version 7.2
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/Android-Environment.ps1"
$tools = Initialize-NaVyletAndroid
Push-Location $tools.Root
try {
    $classes = "$($tools.Root)/android/app/build/reports/jni-classes"
    & cargo build --locked -p game_android --example jni_probe
    if ($LASTEXITCODE) { throw 'Не удалось собрать тестовый модуль JNI.' }
    $lib = if ($IsWindows) { 'jni_probe.dll' } elseif ($IsLinux) { 'libjni_probe.so' } else { 'libjni_probe.dylib' }
    $library = (Resolve-Path -LiteralPath "$env:CARGO_TARGET_DIR/debug/examples/$lib").Path
    & javac -encoding UTF-8 -d $classes 'crates/android/tests/jvm/MainActivity.java' 'crates/android/tests/jvm/SessionGuardTest.java' 'android/app/src/main/java/com/yavasilek/navylet/SessionGuard.java' 'android/app/src/main/java/com/yavasilek/navylet/DownloadState.java' 'crates/android/tests/jvm/DownloadStateTest.java'
    if ($LASTEXITCODE) { throw 'Не удалось собрать тест JDK.' }
    & $tools.Java -classpath $classes com.yavasilek.navylet.SessionGuardTest
    if ($LASTEXITCODE) { throw 'Ошибка проверки сессии.' }
    & $tools.Java -classpath $classes com.yavasilek.navylet.DownloadStateTest
    if ($LASTEXITCODE) { throw 'Ошибка проверки фоновой загрузки.' }
    & $tools.Java -Xcheck:jni -classpath $classes com.yavasilek.navylet.MainActivity $library
    if ($LASTEXITCODE) { throw 'Ошибка двустороннего вызова JNI.' }
} finally { Pop-Location }
