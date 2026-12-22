# Builds the programs for release and packs them into the Windows installer:
#   .\installer\build.ps1
# Needs Inno Setup 6 (winget install JRSoftware.InnoSetup) and Node.js.
# The installer is written to dist\installer. Nothing is uploaded.
param([switch]$SkipBuild)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$target = Join-Path $root 'target\installer'
$files = Join-Path $target 'release'
$programs = 'real_editor.exe', 'real_player.exe', 'real_mcp.exe'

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
        $env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=home --remap-path-prefix=$root=engine"
        try {
            cargo build --release -p real_editor -p real_runtime -p real_mcp --target-dir $target
            if ($LASTEXITCODE) { throw 'the build failed' }
        } finally { Remove-Item Env:RUSTFLAGS }
    }
    foreach ($program in $programs) {
        $path = Join-Path $files $program
        if (-not (Test-Path $path)) { throw "$program is missing. Run without -SkipBuild." }
        $bytes = [IO.File]::ReadAllBytes($path)
        $plain = [Text.Encoding]::Latin1.GetString($bytes)
        $wide = [Text.Encoding]::Unicode.GetString($bytes)
        foreach ($text in $plain, $wide) {
            if ($text.IndexOf($env:USERNAME, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
                throw "$program contains the user name '$env:USERNAME' and must not be given away."
            }
        }
    }
    # Their licenses ask that the texts come along.
    $licenses = Join-Path $target 'licenses.txt'
    node (Join-Path $PSScriptRoot 'licenses.mjs') $licenses
    if ($LASTEXITCODE) { throw 'the licenses could not be collected' }
    & $compiler /Q "/DVersion=$version" "/DFiles=$files" "/DLicenses=$licenses" (Join-Path $PSScriptRoot 'real-engine.iss')
    if ($LASTEXITCODE) { throw 'Inno Setup failed' }
    $setup = Get-Item (Join-Path $root "dist\installer\a-real-engine-$version-setup.exe")
    '{0}: {1:N1} MB' -f $setup.FullName, ($setup.Length / 1MB)
    # The website offers it under a name that stays the same. The copy is not
    # in the repository: a deploy takes it from here.
    $download = Join-Path $root 'website\download'
    New-Item -ItemType Directory -Force $download | Out-Null
    Copy-Item $setup.FullName (Join-Path $download 'a-real-engine-setup.exe')
    @{ version = $version; bytes = $setup.Length } | ConvertTo-Json | Set-Content (Join-Path $download 'latest.json')
    'Copied to website\download. Run node website/tools/update.mjs so the page names this version.'
} finally { Pop-Location }
