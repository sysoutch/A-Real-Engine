; The installer of A Real Engine, for Inno Setup 6.
; Built by installer\build.ps1, which passes Version, Files, Licenses and WebPlayer.

#ifndef Version
  #error Run installer\build.ps1 instead of compiling this file directly.
#endif

[Setup]
; Stays the same for every version, so that a new one replaces the old one.
AppId={{994E010A-CE74-4763-9A1A-8320861F4D9A}
AppName=A Real Engine
AppVersion={#Version}
AppVerName=A Real Engine {#Version}
AppPublisher=URage
AppPublisherURL=https://arealengine.com
AppSupportURL=https://arealengine.com/docs/
VersionInfoVersion={#Version}
VersionInfoDescription=Setup of A Real Engine
; For this user only, so nobody is asked for an administrator's password.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\A Real Engine
DisableProgramGroupPage=yes
LicenseFile=..\LICENSE
SetupIconFile=icon.ico
UninstallDisplayIcon={app}\real_editor.exe
UninstallDisplayName=A Real Engine
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist\installer
OutputBaseFilename=a-real-engine-{#Version}-setup
; An open editor would keep its program file from being replaced.
CloseApplications=yes

[Tasks]
Name: "desktopicon"; Description: "Put an icon on the desktop"; Flags: unchecked

[Files]
Source: "{#Files}\real_editor.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Files}\real_player.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Files}\real_mcp.exe"; DestDir: "{app}"; Flags: ignoreversion
; The player that games exported for browsers get a copy of.
Source: "{#WebPlayer}\game.js"; DestDir: "{app}\web_player"; Flags: ignoreversion
Source: "{#WebPlayer}\game_bg.wasm"; DestDir: "{app}\web_player"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "license.txt"; Flags: ignoreversion
; The licenses of the libraries in the programs, written by licenses.mjs.
Source: "{#Licenses}"; DestDir: "{app}"; DestName: "licenses.txt"; Flags: ignoreversion
Source: "..\docs\*.md"; DestDir: "{app}\docs"; Flags: ignoreversion
; A whole small game to open, look at and change.
Source: "..\games\coin_rush\*"; DestDir: "{app}\examples\Coin rush"; Excludes: ".editor,*.tmp,Scripts.csproj"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\A Real Engine"; Filename: "{app}\real_editor.exe"; Comment: "Make 2D and 3D games"
Name: "{autodesktop}\A Real Engine"; Filename: "{app}\real_editor.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\real_editor.exe"; Description: "Open A Real Engine"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; What the editor writes next to the example while it is open.
Type: filesandordirs; Name: "{app}\examples\Coin rush\.editor"
