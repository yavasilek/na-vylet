#Requires -Version 7.2
$ErrorActionPreference='Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    . "$PSScriptRoot/Use-Rust.ps1"
    $items = @{}
    foreach ($platform in @('x86_64-pc-windows-msvc','aarch64-linux-android')) {
        $json = & cargo metadata --locked --format-version 1 --filter-platform $platform
        if ($LASTEXITCODE) {throw 'Ошибка чтения версий пакетов.'}
        $tree = $json | ConvertFrom-Json -Depth 100 -AsHashtable
        foreach ($item in $tree.packages) {
            if (!$item.source) {continue}
            $key = "$($item.name) $($item.version)"
            $license = if ($item.license) {$item.license} else {'LICENSE in source package'}
            $registry = "https://crates.io/crates/$($item.name)/$($item.version)"
            $authors = ($item.authors | ForEach-Object { ($_ -replace '\s*<[^>]+>','').Trim() }) -join ', '
            $items[$key] = "$key  |  $license  |  $authors  |  $registry"
        }
    }
    New-Item -ItemType Directory -Path dist -Force | Out-Null
    $items.GetEnumerator() | Sort-Object Name | ForEach-Object Value | Set-Content -Encoding utf8NoBOM -LiteralPath 'dist/Rust-Licenses.txt'
} finally {Pop-Location}
