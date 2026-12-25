# Makes two installers to try an update from within the editor, beside a real
# installation and without touching it:
#   .\installer\test-update.ps1 <folder>
# Both hold a build for tests, the second one as version 99.0.0. They have an
# AppKey of their own and put nothing in the Start menu. Then
#   python installer\test_update.py <folder>
# serves the new one and opens the old one.
param([Parameter(Mandatory)][string]$Folder)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$manifest = Join-Path $root 'Cargo.toml'
$old = (Select-String -Path $manifest -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$new = '99.0.0'
# The same as in test_update.py.
$key = '0B6D1B52-7C0E-4E0B-9F0B-5E2A3C7D9A11'
$compiler = @(
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $compiler) { throw 'Inno Setup 6 was not found.' }

New-Item -ItemType Directory -Force $Folder | Out-Null
$Folder = (Resolve-Path $Folder).Path
# The player for browsers and the licenses have no part in this.
$web = Join-Path $Folder 'web_player'
New-Item -ItemType Directory -Force $web | Out-Null
$licenses = Join-Path $Folder 'licenses.txt'
'test' | Set-Content $licenses

$text = [IO.File]::ReadAllText($manifest)
$lock = [IO.File]::ReadAllBytes((Join-Path $root 'Cargo.lock'))
Push-Location $root
try {
    foreach ($version in $old, $new) {
        [IO.File]::WriteAllText($manifest, $text.Replace("version = `"$old`"", "version = `"$version`""))
        foreach ($file in 'game.js', 'game_bg.wasm') { $version | Set-Content (Join-Path $web $file) }
        cargo build --offline -j 6 -p real_editor -p real_runtime -p real_mcp
        if ($LASTEXITCODE) { throw 'the build failed' }
        $output = Join-Path $Folder $version
        & $compiler /Q "/DVersion=$version" "/DFiles=$root\target\debug" "/DLicenses=$licenses" "/DWebPlayer=$web" "/DAppKey=$key" "/DOutput=$output" (Join-Path $PSScriptRoot 'real-engine.iss')
        if ($LASTEXITCODE) { throw 'Inno Setup failed' }
    }
} finally {
    [IO.File]::WriteAllText($manifest, $text)
    [IO.File]::WriteAllBytes((Join-Path $root 'Cargo.lock'), $lock)
    Pop-Location
}
Get-ChildItem $Folder -Recurse -Filter *-setup.exe | ForEach-Object { '{0}: {1:N1} MB' -f $_.FullName, ($_.Length / 1MB) }
