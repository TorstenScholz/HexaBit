# Trunk post-build hook (Windows): same as stamp-sw.sh.
$ErrorActionPreference = 'Stop'
$source = $env:TRUNK_SOURCE_DIR
$staging = $env:TRUNK_STAGING_DIR
$version = (Select-String -LiteralPath (Join-Path $source 'Cargo.toml') -Pattern '^version = "(.*)"$' |
    Select-Object -First 1).Matches[0].Groups[1].Value
$sha = [System.Security.Cryptography.SHA256]::Create()
$stream = New-Object System.IO.MemoryStream
foreach ($name in 'index.html', 'hexabit.js', 'hexabit_bg.wasm', 'manifest.json') {
    $bytes = [System.IO.File]::ReadAllBytes((Join-Path $staging $name))
    $stream.Write($bytes, 0, $bytes.Length)
}
$hash = -join ($sha.ComputeHash($stream.ToArray()) | ForEach-Object { $_.ToString('x2') })
$build = "$version-$($hash.Substring(0, 12))"
$sw = Join-Path $staging 'sw.js'
$text = [System.IO.File]::ReadAllText($sw).Replace('__HEXABIT_BUILD__', $build)
[System.IO.File]::WriteAllText($sw, $text)
Write-Output "sw.js: build $build"
