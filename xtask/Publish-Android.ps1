#Requires -Version 7.2
# Run as the payload of prepublish.ps1 publish na-vylet.
[CmdletBinding()]
param([Parameter(Mandatory,Position=0)][string]$Tag,[Parameter(Mandatory,Position=1)][string]$Sha256)
$ErrorActionPreference='Stop'
if ($env:PREPUBLISH_ACTIVE -ne '1' -or $env:GITHUB_ACTIONS) {throw 'Нужен локальный профиль публикации.'}
$root=Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    . "$root/scripts/Use-Rust.ps1"
    . "$root/scripts/Android-Environment.ps1"
    $env:CARGO_TARGET_DIR="$root/target"
    $null=Initialize-NaVyletAndroid
    $version=Get-NaVyletVersion
    $candidate="$root/dist/candidate/NaVylet-$Tag-arm64-v8a.apk"
    $gateFolder="$env:USERPROFILE/.local/share/prepublish/toolsrc"
    $profile=(Get-Content -Raw -LiteralPath "$gateFolder/projects.json" | ConvertFrom-Json -AsHashtable).projects['na-vylet']
    if ((Resolve-Path -LiteralPath $profile.path).Path -ne $root -or
        $Tag -cne "v$($version.VERSION_NAME)" -or $Sha256 -cnotmatch '^[a-f0-9]{64}$' -or
        $Sha256 -cne $profile.test_env.NAVYLET_CANDIDATE_SHA256 -or
        $env:NAVYLET_SIGNER_SHA256 -cne $profile.test_env.NAVYLET_SIGNER_SHA256 -or
        (Get-FileHash -LiteralPath $candidate).Hash.ToLowerInvariant() -cne $Sha256) {
        throw 'Тег, подпись, проект или контрольная сумма расходятся с полным профилем.'
    }
    & "$gateFolder/prepublish.ps1" ensure na-vylet
    $head=git rev-parse --verify HEAD
    if ($LASTEXITCODE -or $head -notmatch '^[0-9a-f]{40}$' -or (git rev-parse "refs/tags/$Tag^{commit}") -ne $head -or
        (git branch --show-current) -ne 'main' -or (git remote get-url --push origin) -cne 'https://github.com/yavasilek/na-vylet.git') {throw 'Проверьте main, тег и origin.'}
    $repo='yavasilek/na-vylet'
    $login=gh api --hostname github.com user --jq .login
    if ($LASTEXITCODE -or $login -cne 'yavasilek') {throw 'Нужна авторизация владельца.'}
    $info=gh api --hostname github.com "repos/$repo" | ConvertFrom-Json
    if ($LASTEXITCODE -or $info.full_name -cne $repo -or $info.fork -or $info.visibility -cne 'public' -or !$info.permissions.push) {throw 'Не подтверждён публичный проект владельца.'}
    $pin=gh variable get NAVYLET_SIGNER_SHA256 --repo $repo
    if ($LASTEXITCODE -or $pin -cne $env:NAVYLET_SIGNER_SHA256) {throw 'Отпечаток в GitHub отличается.'}
    $out="$root/dist/releases/$Tag"
    if ((Test-Path -LiteralPath $out) -and (Get-ChildItem -LiteralPath $out -Force)) {throw 'Комплект уже существует, нужна проверка состояния выпуска.'}
    & cargo xtask history-check
    if ($LASTEXITCODE) {throw 'Проверка истории до отправки не пройдена.'}
    & git push --atomic origin "refs/heads/main:refs/heads/main" "refs/tags/$($Tag):refs/tags/$Tag"
    if ($LASTEXITCODE) {throw 'GitHub не подтвердил одновременную отправку main и тега.'}
    & cargo xtask release-check
    if ($LASTEXITCODE) {throw 'Проверка GitHub и тега не пройдена.'}
    & cargo xtask release-pack $candidate $out
    if ($LASTEXITCODE) {throw 'Комплект не подготовлен.'}
    & cargo xtask release-verify $out
    if ($LASTEXITCODE -or (Get-FileHash -LiteralPath "$out/NaVylet-$Tag-arm64-v8a.apk").Hash.ToLowerInvariant() -cne $Sha256) {throw 'Итоговый APK не совпал с проверенным.'}
    & cargo xtask publish $Tag $out
    if ($LASTEXITCODE) {throw 'Сверьте фактическое состояние выпуска в GitHub перед повтором.'}
} finally { Pop-Location }
