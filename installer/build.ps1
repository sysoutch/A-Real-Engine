# Builds the programs for release and packs them into the Windows installer:
#   .\installer\build.ps1
# Needs Inno Setup 6 (winget install JRSoftware.InnoSetup), Node.js, and what
# browser builds need (see README.md), for the player that exports to the web use.
# The installer is written to dist\installer. Nothing is uploaded.
# The players for browsers and with fast JavaScript are not in it: the editor downloads
# them when somebody exports with them. They are packed into dist\players, and belong into
# the release beside the installer.
# On GitHub the parts are built on several computers at once (.github/workflows/build.yml):
# -OnlyPrograms builds the programs and stops, -SkipBuild packs what is there.
param([switch]$SkipBuild, [switch]$OnlyPrograms)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$target = Join-Path $root 'target\installer'
$files = Join-Path $target 'release'
$programs = 'real_editor.exe', 'real_player.exe', 'real_player_fast.exe', 'real_mcp.exe'

$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value

$compiler = @(
    (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $compiler) { throw 'Inno Setup 6 was not found. Install it: winget install JRSoftware.InnoSetup' }

Push-Location $root
try {
    if (-not $SkipBuild) {
        # Programs remember where their source files were, and libraries are
        # kept in the user's folder. The installer is for everyone, so the
        # folder's name is replaced. Other flags mean other program files, so
        # this build has a folder of its own.
        # Windows does not have Microsoft's runtime library (VCRUNTIME140.dll)
        # unless some other program brought it, so it goes into the programs.
        $env:RUSTFLAGS = "-C target-feature=+crt-static --remap-path-prefix=$env:USERPROFILE=home --remap-path-prefix=$root=engine"
        # The same for libraries in C, whose compiler has a switch of its own for it.
        $env:CC_SHELL_ESCAPED_FLAGS = '1'
        $env:CFLAGS_x86_64_pc_windows_msvc = "'/d1trimfile:$env:USERPROFILE\'"
        try {
            cargo build --release -p real_editor -p real_runtime -p real_mcp --target-dir $target
            if ($LASTEXITCODE) { throw 'the build failed' }
            # The larger player that compiles JavaScript, with V8. On its own, because a
            # build has one kind of JavaScript for all its programs.
            cargo build --release -p real_runtime --bin real_player_fast --features real_runtime/v8 --target-dir $target
            if ($LASTEXITCODE) { throw 'the build of the player with V8 failed' }
        } finally { Remove-Item Env:RUSTFLAGS, Env:CC_SHELL_ESCAPED_FLAGS, Env:CFLAGS_x86_64_pc_windows_msvc }
        if ($OnlyPrograms) { return }
        # The player for browsers. It checks for the user name itself.
        & (Join-Path $root 'web\build.ps1') -Player
    }
    foreach ($program in $programs) {
        $path = Join-Path $files $program
        if (-not (Test-Path $path)) { throw "$program is missing. Run without -SkipBuild." }
        $bytes = [IO.File]::ReadAllBytes($path)
        $plain = [Text.Encoding]::Latin1.GetString($bytes)
        if ($plain -match '(?i)(vcruntime|msvcp|api-ms-win-crt)[\w-]*\.dll') {
            throw "$program needs $($Matches[0]), which Windows may not have."
        }
        # What only builds for tests may have: another place to get updates from.
        if ($plain -match 'REAL_TEST_') {
            throw "$program accepts updates from a test server and must not be given away."
        }
        $wide = [Text.Encoding]::Unicode.GetString($bytes)
        foreach ($text in $plain, $wide) {
            # At the start of a word only, as in every path: other words may hold a name too.
            if ([regex]::IsMatch($text, '(?i)(?<![a-z])' + [regex]::Escape($env:USERNAME))) {
                throw "$program contains the user name '$env:USERNAME' and must not be given away."
            }
        }
    }
    # Their licenses ask that the texts come along.
    $licenses = Join-Path $target 'licenses.txt'
    node (Join-Path $PSScriptRoot 'licenses.mjs') $licenses
    if ($LASTEXITCODE) { throw 'the licenses could not be collected' }
    # On GitHub they are packed already, because the package for Linux needs the same ones.
    $players = Join-Path $root 'dist\players'
    if (-not $SkipBuild) {
        $web = Join-Path $root 'dist\web_player'
        foreach ($file in 'game.js', 'game_bg.wasm', 'csharp\dotnet.native.wasm', 'csharp\libraries\System.Private.CoreLib.dll') {
            if (-not (Test-Path (Join-Path $web $file))) { throw "$file is missing." }
        }
        if (Test-Path $players) { Remove-Item -Recurse $players }
        node (Join-Path $PSScriptRoot 'pack_players.mjs') $players "web=$web" "windows-fast=$(Join-Path $files 'real_player_fast.exe')"
        # Those for Linux can only be built there, with installer/players.sh.
        $linux = Join-Path $root 'dist\linux_player'
        if (Test-Path (Join-Path $linux 'real_player_fast')) {
            node (Join-Path $PSScriptRoot 'pack_players.mjs') $players "linux=$linux\real_player" "linux-fast=$linux\real_player_fast"
        }
        if ($LASTEXITCODE) { throw 'the players could not be packed' }
    }
    $list = Join-Path $players 'players.json'
    if (-not (Test-Path $list)) { throw "$list is missing. Run without -SkipBuild." }
    $known = (Get-Content $list -Raw | ConvertFrom-Json).path
    foreach ($player in 'web', 'windows-fast') {
        if ($player -notin $known) { throw "$list has no $player." }
    }
    if ('linux' -notin $known) { Write-Warning 'This editor cannot export for Linux, because the players for it are not in dist\linux_player.' }
    & $compiler /Q "/DVersion=$version" "/DFiles=$files" "/DLicenses=$licenses" "/DPlayers=$list" (Join-Path $PSScriptRoot 'real-engine.iss')
    if ($LASTEXITCODE) { throw 'Inno Setup failed' }
    $setup = Get-Item (Join-Path $root "dist\installer\a-real-engine-$version-setup.exe")
    '{0}: {1:N1} MB' -f $setup.FullName, ($setup.Length / 1MB)
} finally { Pop-Location }
