# Builds examples for the browser, each into its own folder in dist/web.
#   .\web\build.ps1 platformer, knockdown -Package real_demos
#   node web/serve.mjs, then open http://localhost:8080/platformer/
# The player that shows a project in a browser, for File > Export:
#   .\web\build.ps1 -Player
# It goes to dist\web_player, without the name of the Windows user in it.
param([string[]]$Example = 'shaders', [string]$Package = 'real_engine', [int]$Jobs = 8, [switch]$Player)
$root = Split-Path $PSScriptRoot
$target = Join-Path $root 'target\web'
Push-Location $root
if ($Player) {
    try {
        # Other flags mean other program files, so it has a folder of its own.
        $target = Join-Path $root 'target\web_player'
        $out = Join-Path $root 'dist\web_player'
        $env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=home --remap-path-prefix=$root=engine"
        try {
            cargo build --release -j $Jobs -p real_runtime --bin real_player --target wasm32-unknown-unknown --target-dir $target
            if ($LASTEXITCODE) { throw 'the build failed' }
        } finally { Remove-Item Env:RUSTFLAGS }
        New-Item -ItemType Directory -Force $out | Out-Null
        wasm-bindgen --target web --no-typescript --remove-name-section --remove-producers-section --out-dir $out --out-name game "$target\wasm32-unknown-unknown\release\real_player.wasm"
        if ($LASTEXITCODE) { throw 'wasm-bindgen failed' }
        # .NET for browsers, for games with C# scripts, as Microsoft made it.
        dotnet restore (Join-Path $PSScriptRoot 'dotnet\dotnet.csproj') --verbosity quiet
        if ($LASTEXITCODE) { throw '.NET for browsers could not be fetched' }
        $package = 'microsoft.netcore.app.runtime.mono.browser-wasm'
        $version = [regex]::Match((Get-Content -Raw (Join-Path $PSScriptRoot 'dotnet\dotnet.csproj')), 'Version="\[([^\]]+)\]"').Groups[1].Value
        $packages = if ($env:NUGET_PACKAGES) { $env:NUGET_PACKAGES } else { Join-Path $env:USERPROFILE '.nuget\packages' }
        $from = Join-Path $packages "$package\$version"
        $csharp = Join-Path $out 'csharp'
        $libraries = Join-Path $csharp 'libraries'
        New-Item -ItemType Directory -Force $libraries | Out-Null
        Copy-Item "$from\LICENSE.TXT", "$from\THIRD-PARTY-NOTICES.TXT" $csharp
        foreach ($name in 'dotnet.js', 'dotnet.runtime.js', 'dotnet.native.js', 'dotnet.native.wasm') {
            Copy-Item "$from\runtimes\browser-wasm\native\$name" $csharp
        }
        Copy-Item "$from\runtimes\browser-wasm\native\System.Private.CoreLib.dll" $libraries
        Copy-Item "$from\runtimes\browser-wasm\lib\net10.0\*.dll" $libraries -Exclude 'Microsoft.VisualBasic*'
        # At the start of a word only, as in every path: other words may hold a name too.
        $name = '(?i)(?<![a-z])' + [regex]::Escape($env:USERNAME)
        foreach ($file in Get-ChildItem $out -File) {
            $text = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($file))
            if ([regex]::IsMatch($text, $name)) {
                throw "$file contains the user name '$env:USERNAME' and must not be given away."
            }
            '{0}: {1:N1} MB' -f $file.FullName, ($file.Length / 1MB)
        }
    } finally { Pop-Location }
    return
}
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
