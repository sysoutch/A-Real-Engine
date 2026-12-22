# Builds examples for the browser, each into its own folder in dist/web.
#   .\web\build.ps1 platformer, knockdown -Package real_demos
#   node web/serve.mjs, then open http://localhost:8080/platformer/
param([string[]]$Example = 'shaders', [string]$Package = 'real_engine', [int]$Jobs = 8)
$root = Split-Path $PSScriptRoot
$target = Join-Path $root 'target\web'
Push-Location $root
try {
    $examples = $Example | ForEach-Object { '--example', $_ }
    cargo build --release -j $Jobs -p $Package @examples --target wasm32-unknown-unknown --target-dir $target
    if ($LASTEXITCODE) { throw 'the build failed' }
    foreach ($name in $Example) {
        $out = Join-Path $root "dist\web\$name"
        New-Item -ItemType Directory -Force $out | Out-Null
        wasm-bindgen --target web --no-typescript --out-dir $out --out-name game "$target\wasm32-unknown-unknown\release\examples\$name.wasm"
        if ($LASTEXITCODE) { throw 'wasm-bindgen failed' }
        Copy-Item (Join-Path $PSScriptRoot 'index.html') $out
        '{0}: {1:N1} MB' -f $name, ((Get-Item "$out\game_bg.wasm").Length / 1MB)
    }
} finally { Pop-Location }
