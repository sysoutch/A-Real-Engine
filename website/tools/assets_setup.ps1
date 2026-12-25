# Sets up assets.arealengine.com on the server: its settings for nginx and a certificate.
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
$text = (Get-Content (Join-Path $PSScriptRoot 'nginx-assets.conf') -Raw) -replace "`r`n", "`n"
# Travels inside the command, so that one connection is enough.
$packed = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($text))
$available = "/etc/nginx/sites-available/$name"
$enabled = "/etc/nginx/sites-enabled/$name"
# If nginx does not accept the settings, they are taken out again and the server goes on as before.
$install = "echo $packed | base64 -d | sudo tee $available > /dev/null && " +
    "sudo ln -sf $available $enabled && " +
    "{ sudo nginx -t || { sudo rm -f $enabled; false; }; } && " +
    "sudo systemctl reload nginx && " +
    "sudo certbot --nginx --reinstall --redirect --non-interactive -d $name"
if ($Check) {
    $text
    $install
    return
}
ssh -t $Server $install
if ($LASTEXITCODE) { throw 'It did not work; see the messages above. The website is not affected.' }
$answer = curl.exe -s -o NUL -w '%{http_code} %{redirect_url}' "https://$name/"
"https://$name answers: $answer"
