; The installer of A Real Engine, for Inno Setup 6.
; Built by installer\build.ps1, which passes Version, Files, Licenses and WebPlayer.
;
; The editor also runs it to update itself, with /SILENT and /UPDATE=<file>
; (crates/real_editor/src/updates/install.rs). [Code] below has that part.

#ifndef Version
  #error Run installer\build.ps1 instead of compiling this file directly.
#endif

; For tests of updates beside a real installation: installer\test-update.ps1
; passes an AppKey of its own. Such an installer puts nothing in the Start menu.
#ifndef AppKey
  #define AppKey "994E010A-CE74-4763-9A1A-8320861F4D9A"
  #define AppTitle "A Real Engine"
#else
  #define Test
  #define AppTitle "A Real Engine (test of updates)"
#endif

[Setup]
; Stays the same for every version, so that a new one replaces the old one.
AppId={{{#AppKey}}
AppName={#AppTitle}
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
UninstallDisplayName={#AppTitle}
WizardStyle=modern
#ifdef Test
Compression=lzma2/fast
#else
Compression=lzma2/max
#endif
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#ifdef Output
OutputDir={#Output}
#else
OutputDir=..\dist\installer
#endif
OutputBaseFilename=a-real-engine-{#Version}-setup
; An open editor would keep its program file from being replaced.
CloseApplications=yes

[Tasks]
Name: "desktopicon"; Description: "Put an icon on the desktop"; Flags: unchecked

[Files]
Source: "{#Files}\real_editor.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Files}\real_player.exe"; DestDir: "{app}"; Flags: ignoreversion
; The same with V8, for games with much JavaScript. Only tests of updates leave it out, build.ps1 looks for it.
Source: "{#Files}\real_player_fast.exe"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#Files}\real_mcp.exe"; DestDir: "{app}"; Flags: ignoreversion
; The player that games exported for browsers get a copy of.
Source: "{#WebPlayer}\game.js"; DestDir: "{app}\web_player"; Flags: ignoreversion
Source: "{#WebPlayer}\game_bg.wasm"; DestDir: "{app}\web_player"; Flags: ignoreversion
; .NET for games with C# scripts there. Only tests of updates leave it out, build.ps1 looks for it.
Source: "{#WebPlayer}\csharp\*"; DestDir: "{app}\web_player\csharp"; Flags: ignoreversion recursesubdirs skipifsourcedoesntexist
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "license.txt"; Flags: ignoreversion
; The licenses of the libraries in the programs, written by licenses.mjs.
Source: "{#Licenses}"; DestDir: "{app}"; DestName: "licenses.txt"; Flags: ignoreversion
Source: "..\docs\*.md"; DestDir: "{app}\docs"; Flags: ignoreversion
; A whole small game to open, look at and change.
Source: "..\games\coin_rush\*"; DestDir: "{app}\examples\Coin rush"; Excludes: ".editor,*.tmp,Scripts.csproj"; Flags: ignoreversion recursesubdirs; Check: ExampleIsOurs

#ifndef Test
[Icons]
Name: "{autoprograms}\A Real Engine"; Filename: "{app}\real_editor.exe"; Comment: "Make 2D and 3D games"
Name: "{autodesktop}\A Real Engine"; Filename: "{app}\real_editor.exe"; Tasks: desktopicon

; Links of the website, such as arealengine://library/locked-door, open the editor.
[Registry]
Root: HKA; Subkey: "Software\Classes\arealengine"; ValueType: string; ValueData: "A Real Engine"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\arealengine"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\arealengine\DefaultIcon"; ValueType: string; ValueData: "{app}\real_editor.exe,0"
Root: HKA; Subkey: "Software\Classes\arealengine\shell\open\command"; ValueType: string; ValueData: """{app}\real_editor.exe"" --link ""%1"""
#endif

[Run]
Filename: "{app}\real_editor.exe"; Description: "Open A Real Engine"; Flags: nowait postinstall skipifsilent
; After an update, with the project that was open before.
Filename: "{app}\real_editor.exe"; Parameters: "--updated"; Flags: nowait runasoriginaluser; Check: Updating

[UninstallDelete]
; What the editor writes next to the example while it is open.
Type: filesandordirs; Name: "{app}\examples\Coin rush\.editor"
; Programs that were set aside, see below.
Type: files; Name: "{app}\*.old*.exe"
Type: files; Name: "{app}\web_player\*.old*"
Type: files; Name: "{app}\examples\Coin rush is yours.txt"

[Code]
{ How an update from within the editor goes on:
  1. The editor starts this program and waits for the file /UPDATE names.
  2. InitializeSetup writes it. The editor closes.
  3. PrepareToInstall waits until its program file is free, and sets aside
     what gets replaced.
  4. The files are installed, and [Run] opens the new editor.
  5. If anything goes wrong, DeinitializeSetup puts back what was set aside
     and opens the old editor, which says so.

  Assistants keep real_mcp.exe running, often several times, without a window
  that could be closed. Windows does not let anyone replace a program that
  runs, but it does let it be renamed. They go on with the old one, which
  works with the new editor too. }

const
  EditorPatience = 60; { seconds }

var
  { What was set aside, and where it is now. }
  Aside, Kept: TStringList;
  Installed: Boolean;
  ExampleChanged: Boolean;

function Updating: Boolean;
begin
  Result := ExpandConstant('{param:update|}') <> '';
end;

function InitializeSetup: Boolean;
begin
  Aside := TStringList.Create;
  Kept := TStringList.Create;
  if Updating then
    SaveStringToFile(ExpandConstant('{param:update}'), 'ready', False);
  Result := True;
end;

{ Whether nobody runs or reads a file. }
function IsFree(const Name: String): Boolean;
var
  Stream: TFileStream;
begin
  Result := True;
  if not FileExists(Name) then
    exit;
  try
    Stream := TFileStream.Create(Name, fmOpenReadWrite or fmShareExclusive);
    Stream.Free;
  except
    Result := False;
  end;
end;

{ Renames name.exe to name.old1.exe, or the next number that is free. }
procedure SetAside(const Name: String);
var
  Ending, Other: String;
  Number: Integer;
begin
  if not FileExists(Name) then
    exit;
  Ending := ExtractFileExt(Name);
  Number := 0;
  repeat
    Number := Number + 1;
    Other := ChangeFileExt(Name, '.old' + IntToStr(Number) + Ending);
    { Left from before. If it still runs, it stays. }
    if FileExists(Other) then
      DeleteFile(Other);
  until not FileExists(Other);
  if RenameFile(Name, Other) then
  begin
    Aside.Add(Name);
    Kept.Add(Other);
  end
  else
    Log('Could not set aside ' + Name);
end;

{ Whether something in a folder was written after a moment. What the editor
  writes by itself does not count. }
function HasNewer(const Folder: String; const Since: TFileTime): Boolean;
var
  Found: TFindRec;
  Written: TFileTime;
begin
  Result := False;
  if not FindFirst(Folder + '\*', Found) then
    exit;
  try
    repeat
      if (Found.Name = '.') or (Found.Name = '..') or (Found.Name = '.editor')
        or (Found.Name = 'Scripts.csproj') then
        continue;
      if Found.Attributes and FILE_ATTRIBUTE_DIRECTORY <> 0 then
        Result := HasNewer(Folder + '\' + Found.Name, Since)
      else
      begin
        Written := Found.LastWriteTime;
        Result := (Written.dwHighDateTime > Since.dwHighDateTime)
          or ((Written.dwHighDateTime = Since.dwHighDateTime)
            and (Written.dwLowDateTime > Since.dwLowDateTime));
      end;
    until Result or not FindNext(Found);
  finally
    FindClose(Found);
  end;
end;

{ An example that the user changed since it was installed is theirs, and is
  never written over. A note beside it remembers that for the next version. }
procedure LookAtExample;
var
  Last: TFindRec;
  Note: String;
begin
  Note := ExpandConstant('{app}\examples\Coin rush is yours.txt');
  ExampleChanged := FileExists(Note);
  { Written at the end of every installation. }
  if ExampleChanged or not FindFirst(ExpandConstant('{app}\unins000.dat'), Last) then
    exit;
  FindClose(Last);
  ExampleChanged := HasNewer(ExpandConstant('{app}\examples\Coin rush'), Last.LastWriteTime);
  if ExampleChanged then
    SaveStringToFile(Note, 'You changed the example Coin rush, so new versions of A Real Engine leave it as it is.'
      + #13#10 + 'To get the newest one instead, delete its folder and this file, and run the setup again.' + #13#10, False);
end;

function ExampleIsOurs: Boolean;
begin
  Result := not ExampleChanged;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Editor: String;
  Waited: Integer;
begin
  Result := '';
  LookAtExample;
  Editor := ExpandConstant('{app}\real_editor.exe');
  if Updating then
  begin
    Waited := 0;
    while (not IsFree(Editor)) and (Waited < EditorPatience * 10) do
    begin
      Sleep(100);
      Waited := Waited + 1;
    end;
    if not IsFree(Editor) then
    begin
      Result := 'The editor is still open.';
      exit;
    end;
    SetAside(Editor);
    SetAside(ExpandConstant('{app}\web_player\game.js'));
    SetAside(ExpandConstant('{app}\web_player\game_bg.wasm'));
  end;
  { Without an update, Setup itself asks to close an open editor. }
  SetAside(ExpandConstant('{app}\real_mcp.exe'));
  SetAside(ExpandConstant('{app}\real_player.exe'));
  SetAside(ExpandConstant('{app}\real_player_fast.exe'));
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    Installed := True;
end;

procedure DeinitializeSetup;
var
  Index, Code: Integer;
  Name, Folder: String;
begin
  for Index := 0 to Aside.Count - 1 do
  begin
    Name := Aside[Index];
    if Installed then
      DeleteFile(Kept[Index])
    else
    begin
      DeleteFile(Name);
      RenameFile(Kept[Index], Name);
    end;
  end;
  if Updating and not Installed then
  begin
    Folder := ExpandConstant('{param:dir|}');
    try
      ExecAsOriginalUser(Folder + '\real_editor.exe', '--updated', '', SW_SHOWNORMAL, ewNoWait, Code);
    except
      Log('Could not open the editor again: ' + GetExceptionMessage);
    end;
  end;
end;
