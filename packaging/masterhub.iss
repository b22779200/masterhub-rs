; The installer for Windows. `scripts/package-windows.ps1 -InnoSetup <ISCC.exe>` builds it with Inno Setup 7.
; For one user, without administrator rights. The settings lie elsewhere and are never touched.
; Keep the UTF-8 mark at the start of this file.
#ifndef AppVersion
  #error Give /DAppVersion=…
#endif
#ifndef Stage
  #error Give /DStage=<folder with the files>
#endif
#define Window "masterhub-window.exe"

[Setup]
; Never change this: Windows knows the program by it, and an update finds the version before.
AppId={{6F0B0B52-5C0E-4B0B-9C53-7A1D2F1C8E41}
AppName=Starlatch
AppVersion={#AppVersion}
AppVerName=Starlatch {#AppVersion}
AppPublisher=masterhub-rs contributors
AppPublisherURL=https://github.com/b22779200/masterhub-rs
AppSupportURL=https://github.com/b22779200/masterhub-rs/issues
AppUpdatesURL=https://github.com/b22779200/masterhub-rs/releases
UninstallDisplayName=Starlatch
UninstallDisplayIcon={app}\{#Window}
VersionInfoVersion={#FileVersion}
PrivilegesRequired=lowest
; The folder keeps the name it had before the program was called Starlatch: pinned icons and starting
; with Windows point into it.
DefaultDirName={localappdata}\Programs\MasterHub
DirExistsWarning=no
DisableProgramGroupPage=yes
DisableWelcomePage=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile=masterhub.ico
WizardStyle=modern dynamic
Compression=lzma2/max
SolidCompression=yes
OutputBaseFilename=MasterHub-Setup-x64
ShowLanguageDialog=auto

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "zhtw"; MessagesFile: "compiler:Languages\ChineseTraditional.isl"
Name: "zhcn"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"
Name: "ja"; MessagesFile: "compiler:Languages\Japanese.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"

[CustomMessages]
en.StillRuns=Starlatch is still running. Choose “Quit completely” from its icon beside the clock, then try again.
zhtw.StillRuns=Starlatch 還在執行。請從右下角的圖示選「完全結束」，再試一次。
zhcn.StillRuns=Starlatch 还在运行。请从右下角的图标选“完全结束”，再试一次。
ja.StillRuns=Starlatch がまだ動作しています。右下のアイコンから「完全に終了」を選び、もう一度お試しください。
de.StillRuns=Starlatch läuft noch. Wähle „Ganz beenden“ beim Symbol neben der Uhr und versuche es noch einmal.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[InstallDelete]
; What an older version has and this one does not. By name: the folder may hold files of the user.
Type: files; Name: "{app}\app\device\dial-0.webp"
Type: files; Name: "{app}\app\device\fadercap-0.webp"
Type: files; Name: "{app}\app\device\faderled-light.webp"
Type: files; Name: "{app}\app\device\faders-0.webp"
Type: files; Name: "{app}\app\device\keys-0.webp"
Type: files; Name: "{app}\app\device\knobled-light.webp"
Type: files; Name: "{app}\app\device\knobs-180.webp"
Type: files; Name: "{app}\app\device\rollers-0.webp"
Type: dirifempty; Name: "{app}\app\device"
Type: files; Name: "{app}\開始使用.cmd"
Type: files; Name: "{app}\沒有裝置先試用.cmd"
Type: files; Name: "{app}\Start MasterHub.cmd"
Type: files; Name: "{app}\Try without a device.cmd"
; The icons were called MasterHub before. The one of the vendor may have the same name, so only ours.
Type: files; Name: "{userprograms}\MasterHub 控制台.lnk"; Check: OpensThis('{userprograms}\MasterHub 控制台.lnk')
Type: files; Name: "{userprograms}\MasterHub.lnk"; Check: OpensThis('{userprograms}\MasterHub.lnk')
Type: files; Name: "{userdesktop}\MasterHub.lnk"; Check: OpensThis('{userdesktop}\MasterHub.lnk'); Tasks: desktopicon

[Files]
Source: "{#Stage}\*"; Excludes: "*.cmd"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{userprograms}\Starlatch"; Filename: "{app}\{#Window}"
Name: "{userdesktop}\Starlatch"; Filename: "{app}\{#Window}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#Window}"; Description: "{cm:LaunchProgram,Starlatch}"; Flags: nowait postinstall skipifsilent

[Code]
const
  StartupList = 'Software\Microsoft\Windows\CurrentVersion\Run';
  StartupName = 'masterhub-rs';

{ Ends the engine the usual way, so that the modules go back to their own mode. }
function EndMasterHub(const Program_: String): Boolean;
var
  Code: Integer;
begin
  Result := Exec(Program_, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
  { It does not answer any more, but the program may need a moment to be gone. }
  if Result then Sleep(1500);
end;

{ Whether an icon opens something in the folder of this installation. It is read from a copy, because
  WScript.Shell cannot open a Chinese file name on a Windows of another language. }
function OpensThis(const Icon: String): Boolean;
var
  Shell: Variant;
  Copied, Folder, Target: String;
begin
  Result := False;
  Copied := ExpandConstant('{tmp}\icon.lnk');
  if not FileExists(ExpandConstant(Icon)) or not FileCopy(ExpandConstant(Icon), Copied, False) then Exit;
  try
    Shell := CreateOleObject('WScript.Shell');
    Folder := ExpandConstant('{app}\');
    Target := Shell.CreateShortcut(Copied).TargetPath;
    Result := CompareText(Copy(Target, 1, Length(Folder)), Folder) = 0;
  except
    { It stays, which does no harm. }
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  { The new one, because the version before may not know how. }
  ExtractTemporaryFile('{#Window}');
  if not EndMasterHub(ExpandConstant('{tmp}\{#Window}')) then
    Result := CustomMessage('StillRuns');
end;

{ Signing in would go on starting an older copy from another folder. Its settings stay. }
procedure CurStepChanged(Step: TSetupStep);
var
  Command, Before, Now: String;
  Quote: Integer;
begin
  if (Step <> ssPostInstall) or not RegQueryStringValue(HKCU, StartupList, StartupName, Command) then Exit;
  if Copy(Command, 1, 1) <> '"' then Exit;
  Quote := Pos('"', Copy(Command, 2, Length(Command)));
  if Quote = 0 then Exit;
  Before := Copy(Command, 2, Quote - 1);
  Now := '"' + ExpandConstant('{app}\hub-daemon.exe') + Copy(Command, Quote + 1, Length(Command));
  if (CompareText(ExtractFileName(Before), 'hub-daemon.exe') = 0) and (Length(Now) <= 260) then
    RegWriteStringValue(HKCU, StartupList, StartupName, Now);
end;

function InitializeUninstall(): Boolean;
begin
  Result := True;
  if FileExists(ExpandConstant('{app}\{#Window}')) then
    Result := EndMasterHub(ExpandConstant('{app}\{#Window}'));
  if not Result then
    SuppressibleMsgBox(CustomMessage('StillRuns'), mbError, MB_OK, IDOK);
end;

{ The switch in the console wrote this. Another copy of the program keeps its own. }
procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Command: String;
begin
  if (Step = usUninstall) and RegQueryStringValue(HKCU, StartupList, StartupName, Command) then
    if Pos(Lowercase(ExpandConstant('{app}\')), Lowercase(Command)) > 0 then
      RegDeleteValue(HKCU, StartupList, StartupName);
end;
