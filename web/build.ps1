# Builds an example for the browser into dist/web.
#   .\web\build.ps1 shaders
#   node web/serve.mjs
param([string]$Example = 'shaders', [string]$Package = 'real_engine', [int]$Jobs = 8)
$root = Split-Path $PSScriptRoot
$target = Join-Path $root 'target\web'
$out = Join-Path $root 'dist\web'
Push-Location $root
try {
    cargo build --release -j $Jobs -p $Package --example $Example --target wasm32-unknown-unknown --target-dir $target
    if ($LASTEXITCODE) { throw 'the build failed' }
    New-Item -ItemType Directory -Force $out | Out-Null
    wasm-bindgen --target web --no-typescript --out-dir $out --out-name game "$target\wasm32-unknown-unknown\release\examples\$Example.wasm"
    if ($LASTEXITCODE) { throw 'wasm-bindgen failed' }
    Copy-Item (Join-Path $PSScriptRoot 'index.html') $out
    '{0:N1} MB' -f ((Get-Item "$out\game_bg.wasm").Length / 1MB)
} finally { Pop-Location }
