# Puts the website online: copies website/ to the server, without tools/.
#
#   .\website\tools\deploy.ps1                  upload
#   .\website\tools\deploy.ps1 -Check           only show what would be sent
#   .\website\tools\deploy.ps1 -Setup           also install the nginx site (asks for sudo there)
#
# Where it goes is not in the repository. Set it once for your user:
#   [Environment]::SetEnvironmentVariable('AREALENGINE_DEPLOY', 'name@server', 'User')
# and sign in with an SSH key, never a password in a file.
param(
    [string]$Server = $env:AREALENGINE_DEPLOY,
    [string]$Folder = '/var/www/html/arealengine.com',
    [switch]$Check,
    [switch]$Setup
)
$ErrorActionPreference = 'Stop'
$site = Split-Path $PSScriptRoot
# Files that are only needed to make the website, not to show it.
$leftOut = @('tools')

if (-not $Server) {
    throw 'Say where to: -Server name@server, or set AREALENGINE_DEPLOY (see the top of this file).'
}

# Builds contain the name of whoever made them unless it was removed.
$files = Get-ChildItem $site -Recurse -File |
    Where-Object { $leftOut -notcontains $_.FullName.Substring($site.Length + 1).Split('\')[0] }
$named = $files | Where-Object { Select-String -Path $_.FullName -Pattern $env:USERNAME -SimpleMatch -Quiet }
if ($named) {
    throw "These files contain the user name '$env:USERNAME' and must not go online:`n$($named.FullName -join "`n")"
}
$size = ($files | Measure-Object Length -Sum).Sum / 1MB
'{0} files, {1:N1} MB, to {2}:{3}' -f $files.Count, $size, $Server, $Folder
if ($Check) { return }

# Sent to a folder next to the real one, which is swapped in at the end. A
# visitor never sees a half-copied site, and the last version stays as .old.
# Always a list: a single text would be handed to tar letter by letter.
[string[]]$excludes = @($leftOut | ForEach-Object { "--exclude=./$_" })
$unpack = "set -e; rm -rf '$Folder.new'; mkdir -p '$Folder.new'; tar -xzf - -C '$Folder.new'; " +
    "rm -rf '$Folder.old'; if [ -d '$Folder' ]; then mv '$Folder' '$Folder.old'; fi; mv '$Folder.new' '$Folder'"
$archive = Join-Path ([IO.Path]::GetTempPath()) 'arealengine-site.tgz'
# Windows' own tar, by its full path: Git brings another one that reads the
# "C:" of a path as the name of a computer.
$tar = Join-Path $env:SystemRoot 'System32\tar.exe'
& $tar -czf $archive -C $site $excludes .
if ($LASTEXITCODE) { throw 'could not pack the website' }
try {
    # cmd passes the bytes on unchanged, which PowerShell's own pipe may not.
    cmd /c "ssh $Server `"$unpack`" < `"$archive`""
    if ($LASTEXITCODE) { throw 'the upload failed' }
} finally {
    Remove-Item $archive -ErrorAction SilentlyContinue
}
'Uploaded.'

if ($Setup) {
    # The site's settings for nginx, then a certificate, which HTTPS needs.
    scp (Join-Path $PSScriptRoot 'nginx.conf') "${Server}:/tmp/arealengine.com.conf"
    if ($LASTEXITCODE) { throw 'could not send the nginx settings' }
    $install = "sudo mv /tmp/arealengine.com.conf /etc/nginx/sites-available/arealengine.com && " +
        "sudo ln -sf /etc/nginx/sites-available/arealengine.com /etc/nginx/sites-enabled/arealengine.com && " +
        "sudo nginx -t && sudo systemctl reload nginx && " +
        "sudo certbot --nginx -d arealengine.com -d www.arealengine.com"
    ssh -t $Server $install
    if ($LASTEXITCODE) { throw 'setting up nginx failed; see the messages above' }
    'nginx is set up.'
}
