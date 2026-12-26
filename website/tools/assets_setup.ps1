# Sets up assets.arealengine.com on the server: its settings for nginx, a certificate, and a
# script that brings the library from GitHub now and every hour. Deploy the website first: the
# page of the library is a part of it.
#
#   .\website\tools\assets_setup.ps1            do it (asks for the passwords of the server)
#   .\website\tools\assets_setup.ps1 -Check     only show what would run there
#
# Can be run again at any time. The website itself is not touched. Where the server is comes
# from AREALENGINE_DEPLOY, see deploy.ps1.
param(
    [string]$Server = $env:AREALENGINE_DEPLOY,
    [switch]$Check
)
$ErrorActionPreference = 'Stop'
$name = 'assets.arealengine.com'
if (-not $Server) {
    throw 'Say where to: -Server name@server, or set AREALENGINE_DEPLOY (see the top of deploy.ps1).'
}
# Both files travel inside the command, so that one connection is enough.
function Get-Packed([string]$File) {
    $text = (Get-Content (Join-Path $PSScriptRoot $File) -Raw) -replace "`r`n", "`n"
    [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($text))
}
$settings = Get-Packed 'nginx-assets.conf'
$script = Get-Packed 'fetch_library.sh'
$folder = "/var/www/$name"
$fetch = '/usr/local/bin/fetch-real-library'
$timer = '/etc/cron.d/real-library'
$available = "/etc/nginx/sites-available/$name"
$enabled = "/etc/nginx/sites-enabled/$name"
# The script runs as www-data, which may change nothing but the folder of the library.
$library = "echo $script | base64 -d | sudo tee $fetch > /dev/null && sudo chmod 755 $fetch && " +
    "sudo install -d -o www-data -g www-data $folder && " +
    "echo '17 * * * * www-data $fetch $folder > /dev/null 2>&1' | sudo tee $timer > /dev/null && sudo chmod 644 $timer && " +
    "{ sudo -u www-data $fetch $folder || echo 'The library comes with the next try, within an hour.'; }"
# If nginx does not accept the settings, they are taken out again and the server goes on as before.
$install = "$library && " +
    "echo $settings | base64 -d | sudo tee $available > /dev/null && " +
    "sudo ln -sf $available $enabled && " +
    "{ sudo nginx -t || { sudo rm -f $enabled; false; }; } && " +
    "sudo systemctl reload nginx && " +
    "sudo certbot --nginx --reinstall --redirect --non-interactive -d $name"
if ($Check) {
    $install
    return
}
ssh -t $Server $install
if ($LASTEXITCODE) { throw 'It did not work; see the messages above. The website is not affected.' }
foreach ($page in '', 'index.json') {
    $answer = curl.exe -s -o NUL -w '%{http_code} %{redirect_url}' "https://$name/$page"
    "https://$name/$page answers: $answer"
}
