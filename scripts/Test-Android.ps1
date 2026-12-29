#Requires -Version 7.2
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [ValidateSet('Debug','E2e','Release')] [string]$Variant,
    [Parameter(Mandatory)] [string]$Apk,
    [ValidateSet('0.1.0','0.1.1')] [string]$TestVersion,
    [string]$SignerSha256,
    [switch]$Unsigned
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/Android-Environment.ps1"
$tools = Initialize-NaVyletAndroid
$path = (Get-Item -LiteralPath $Apk).FullName
if ((Get-Item -LiteralPath $path).Length -gt 512MB) { throw 'Размер APK превышает 512 МиБ.' }
if ($Unsigned -and $Variant -ne 'Release') { throw 'Промежуточный пакет разрешён только при сборке Release.' }
if ([bool]$TestVersion -ne ($Variant -eq 'E2e')) { throw 'Проверьте версию и канал E2E.' }
if ($Variant -ne 'Debug' -and ($SignerSha256 -cnotmatch '^[a-f0-9]{64}$' -or $SignerSha256 -match '^(.)\1{63}$')) {
    throw 'Отсутствует ожидаемый SHA-256 сертификата.'
}
$version = Get-NaVyletVersion $TestVersion
$suffix = switch ($Variant) { 'Debug' { '.debug' } 'E2e' { '.e2e' } 'Release' { '' } }
$expectedId = "com.yavasilek.navylet$suffix"
$identity = "package: name='$expectedId' versionCode='$($version.VERSION_CODE)' versionName='$($version.VERSION_NAME)' "
$badging = & $tools.Aapt dump badging $path
if ($LASTEXITCODE -or !$badging[0].StartsWith($identity)) { throw "Неверный пакет. Ожидается $identity" }
if ($badging -cnotcontains "minSdkVersion:'26'" -or $badging -cnotcontains "targetSdkVersion:'36'" -or
        $badging -cnotcontains "native-code: 'arm64-v8a'") { throw 'Несовместимые API или ABI.' }
$actual = @($badging | Where-Object { $_ -match '^uses-permission' } | Sort-Object)
$allowed = @('FOREGROUND_SERVICE','FOREGROUND_SERVICE_DATA_SYNC','INTERNET','POST_NOTIFICATIONS','REQUEST_INSTALL_PACKAGES','VIBRATE') | ForEach-Object { "uses-permission: name='android.permission.$_'" }
if (Compare-Object -ReferenceObject $allowed -DifferenceObject $actual -CaseSensitive) {
    throw "Проверьте разрешения Android. $($actual -join ', ')"
}
$xml = (& $tools.Aapt dump xmltree $path --file AndroidManifest.xml) -join "`n"
if ($LASTEXITCODE) { throw 'Не удалось прочитать манифест из APK.' }
if (($xml -match ':debuggable\(\w+\)=true') -ne ($Variant -eq 'Debug')) { throw 'Неверный debuggable.' }
foreach ($setting in @('allowBackup', 'usesCleartextTraffic', 'fullBackupContent', 'extractNativeLibs')) {
    if ($xml -notmatch (':' + $setting + '\(\w+\)=false')) { throw "Проверьте $setting в APK." }
}
if ($xml -notmatch 'E: receiver [^\n]+\n[^\n]+="com\.yavasilek\.navylet\.InstallReceiver"[^\n]*\n[^\n]+:exported\(\w+\)=false' -or
    $xml -notmatch '"android\.app\.lib_name"[^\n]*\n[^\n]+="game_android"' -or
    $xml -notmatch '"com\.yavasilek\.navylet\.MainActivity"') { throw 'Манифест GameActivity или InstallReceiver не соответствует проекту.' }
$services = [regex]::Matches($xml, '(?m)E: service [^\n]+\n(?:[ \t]+A: [^\n]+\n)+')
if ($services.Count -ne 1 -or $services[0].Value -notmatch '="com\.yavasilek\.navylet\.DownloadService"' -or
    $services[0].Value -notmatch ':exported\(\w+\)=false' -or
    $services[0].Value -notmatch ':foregroundServiceType\(\w+\)=(?:0x0*1|1)\b') {
    throw 'Ожидалась одна приватная служба загрузки с типом dataSync.'
}
& $tools.Align -c -P 16 -v 4 $path | Out-Null
if ($LASTEXITCODE) { throw 'Проверка выравнивания ZIP 16 КиБ не пройдена.' }

$signer = 'UNSIGNED'
if (!$Unsigned) {
    $signature = (& $tools.Sign verify --verbose --print-certs $path) -join "`n"
    if ($LASTEXITCODE -or $signature -notmatch 'Verified using v[23] scheme [^\n]+: true') { throw 'Подпись APK не подтверждена.' }
    $fingerprints = [regex]::Matches($signature, 'Signer #\d+ certificate SHA-256 digest: ([a-fA-F0-9]{64})')
    if ($fingerprints.Count -ne 1) { throw 'Требуется единственный текущий сертификат.' }
    $signer = $fingerprints[0].Groups[1].Value.ToLowerInvariant()
    if ($SignerSha256 -and $signer -cne $SignerSha256) { throw 'Сертификат не совпадает с ожидаемым.' }
    if ($Variant -eq 'Release' -and $signature -match 'Android Debug|NaVylet E2E|Test Only') { throw 'В Release недопустим тестовый сертификат.' }
    if ($Variant -eq 'E2e' -and $signature -notmatch 'NaVylet E2E Test Only') { throw 'Нужна отдельная тестовая подпись E2E.' }
}

$archive = [IO.Compression.ZipFile]::OpenRead($path)
try {
    $names = $archive.Entries.FullName
    if ($names -match '(^|/)(\.git|docs|fixtures|tests|\.local|__pycache__)(/|$)|[.](pem|p12|jks|keystore|ps1|py|blend|zip|apk)$') {
        throw 'В APK обнаружен недопустимый файл.'
    }
    foreach ($required in @('levels/lava_rise_01.json','fonts/Exo2-ExtraBold.ttf','shaders/lava.wesl',
            'audio/start.wav','audio/warn.wav','audio/step.wav','audio/swoosh.wav','audio/tile.wav',
            'audio/pass.wav','audio/win.wav','audio/drop.wav')) {
        if ($names -cnotcontains "assets/$required") { throw "В APK отсутствует $required." }
    }
    foreach ($asset in Get-ChildItem -LiteralPath "$($tools.Root)/assets" -Recurse -File) {
        $name = [IO.Path]::GetRelativePath($tools.Root, $asset.FullName).Replace('\', '/')
        $entry = $archive.GetEntry($name)
        if (!$entry -or $entry.Length -ne $asset.Length -or !$entry.Length) { throw "Ошибка ресурса $name." }
        $inputStream = $entry.Open()
        try {
            if ((Get-FileHash -InputStream $inputStream).Hash -ne (Get-FileHash -LiteralPath $asset.FullName).Hash) {
                throw "Ресурс в архиве изменён. $name"
            }
        } finally { $inputStream.Dispose() }
    }
    $libs = @($archive.Entries | Where-Object { $_.FullName -match '\.so$' })
    if ($libs.Count -ne 1 -or $libs[0].FullName -cne 'lib/arm64-v8a/libgame_android.so') {
        throw 'Проверьте набор библиотек APK.'
    }
    $out = "$($tools.Root)/android/app/build/reports/elf/$Variant"
    [IO.Directory]::CreateDirectory($out) | Out-Null
    $library = Join-Path $out 'libgame_android.so'
    [IO.Compression.ZipFileExtensions]::ExtractToFile($libs[0], $library, $true)
} finally { $archive.Dispose() }

$elf = & $tools.Elf -h -l -d --dyn-syms -W $library
if ($LASTEXITCODE -or !($elf -match 'Machine:\s+AArch64')) { throw 'Неверный ELF ARM64.' }
$segments = @($elf | Where-Object { $_ -match '^\s*LOAD\s+' })
if (!$segments.Count) { throw 'Отсутствуют сегменты ELF LOAD.' }
foreach ($segment in $segments) {
    if ($segment -notmatch '0x([0-9a-fA-F]+)\s*$' -or [Convert]::ToInt64($Matches[1], 16) -lt 16384) {
        throw "Выравнивание ELF меньше 16 КиБ. $segment"
    }
}
foreach ($symbol in @('android_main','Java_com_google_androidgamesdk_GameActivity_initializeNativeCode',
        'Java_com_yavasilek_navylet_MainActivity_nativeBind', 'Java_com_yavasilek_navylet_MainActivity_nativeInsets',
        'Java_com_yavasilek_navylet_MainActivity_nativeBack')) {
    if (!($elf -cmatch ("\s" + $symbol + '$'))) { throw "Отсутствует экспорт JNI $symbol." }
}
if ($elf -match 'NEEDED.*libc\+\+_shared') { throw 'Отсутствует требуемая разделяемая библиотека C++.' }
if ($elf -match 'Java_com_yavasilek_navylet_MainActivity_nativeProbe') { throw 'Тестовый модуль JDK попал в APK.' }
if ($Variant -ne 'Debug') {
    $stream = [IO.File]::OpenRead($library)
    try {
        $pinFound = $false
        $testFound = $false
        $buffer = [byte[]]::new(1048576)
        $tail = ''
        while (($n = $stream.Read($buffer, 0, $buffer.Length)) -gt 0) {
            $ascii = $tail + [Text.Encoding]::ASCII.GetString($buffer, 0, $n)
            if ($ascii.Contains($SignerSha256)) { $pinFound = $true }
            if ($ascii.Contains('com.yavasilek.navylet.e2e')) { $testFound = $true }
            $tail = $ascii.Substring([Math]::Max(0, $ascii.Length - 96))
        }
        if (!$pinFound -or $testFound -ne ($Variant -eq 'E2e')) {
            throw 'Неверная привязка сертификата или канала внутри Rust.'
        }
    } finally { $stream.Dispose() }
}

Write-Output 'MIN_SDK=26'
Write-Output "VERSION_NAME=$($version.VERSION_NAME)"
Write-Output "VERSION_CODE=$($version.VERSION_CODE)"
Write-Output "APPLICATION_ID=$expectedId"
Write-Output "SIGNER_SHA256=$signer"
Write-Output "APK_SHA256=$((Get-FileHash -LiteralPath $path).Hash.ToLowerInvariant())"
