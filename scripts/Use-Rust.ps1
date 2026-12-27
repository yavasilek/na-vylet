#Requires -Version 7.2
# Подключение переносимых инструментов действует только в текущей сессии.
$navRoot = Split-Path -Parent $PSScriptRoot
$navLocal = Join-Path $navRoot '.local'
if (Test-Path -LiteralPath "$navLocal/cargo/bin/cargo.exe") {
    $env:CARGO_HOME = "$navLocal/cargo"
    $env:RUSTUP_HOME = "$navLocal/rustup"
    $env:PATH = "$env:CARGO_HOME/bin$([IO.Path]::PathSeparator)$env:PATH"
    $env:RUSTUP_TOOLCHAIN = 'stable'
}
if (!(Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Установите Rust по инструкции docs/BUILD_WINDOWS.md.' }
$navVersion = ((Get-Content "$navRoot/rust-toolchain.toml" | Select-String '^channel\s*=') -split '"')[1]
if ((& rustc --version).Split(' ')[1] -ne $navVersion) { throw "Требуется Rust $navVersion. См. rust-toolchain.toml." }
