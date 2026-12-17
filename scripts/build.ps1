<#
.SYNOPSIS
    Builds HexaBit and runs all checks and tests afterwards.
.PARAMETER Screenshots
    Also regenerates the README screenshots in docs/screenshots.
.EXAMPLE
    ./scripts/build.ps1
    ./scripts/build.ps1 -Screenshots
#>
param([switch]$Screenshots)

$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

function Invoke-Step([string]$Name, [scriptblock]$Command) {
    Write-Host "==> $Name" -ForegroundColor Cyan
    & $Command
    if ($LASTEXITCODE -ne 0) {
        Write-Host "FAILED: $Name" -ForegroundColor Red
        exit $LASTEXITCODE
    }
}

Invoke-Step 'Check formatting' { cargo fmt --all -- --check }
Invoke-Step 'Clippy (lints)'      { cargo clippy --all-targets -- -D warnings }
Invoke-Step 'Clippy (web/wasm)'   { cargo clippy --target wasm32-unknown-unknown -- -D warnings }
Invoke-Step 'Release build'       { cargo build --release }
Invoke-Step 'Tests'               { cargo test }
if ($Screenshots) {
    Invoke-Step 'Screenshots'     { cargo test --test screenshots -- --ignored }
}

Write-Host "OK – build and all tests passed: target/release/" -ForegroundColor Green
