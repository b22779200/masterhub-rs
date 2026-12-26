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
AppName=MasterHub
AppVersion={#AppVersion}
AppVerName=MasterHub (masterhub-rs) {#AppVersion}
AppPublisher=masterhub-rs contributors
AppPublisherURL=https://github.com/b22779200/masterhub-rs
AppSupportURL=https://github.com/b22779200/masterhub-rs/issues
AppUpdatesURL=https://github.com/b22779200/masterhub-rs/releases
; The vendor's software is called MasterHUB, so this has to look different in the list.
UninstallDisplayName=MasterHub (masterhub-rs)
UninstallDisplayIcon={app}\{#Window}
VersionInfoVersion={#FileVersion}
PrivilegesRequired=lowest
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
en.StillRuns=MasterHub is still running. Choose “Quit completely” from its icon beside the clock, then try again.
zhtw.StillRuns=MasterHub 還在執行。請從右下角的圖示選「完全結束」，再試一次。
zhcn.StillRuns=MasterHub 还在运行。请从右下角的图标选“完全结束”，再试一次。
ja.StillRuns=MasterHub がまだ動作しています。右下のアイコンから「完全に終了」を選び、もう一度お試しください。
de.StillRuns=MasterHub läuft noch. Wähle „Ganz beenden“ beim Symbol neben der Uhr und versuche es noch einmal.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[InstallDelete]
; What an older version has and this one does not.
Type: filesandordirs; Name: "{app}\app"
Type: files; Name: "{app}\*.cmd"
Type: files; Name: "{userprograms}\MasterHub 控制台.lnk"

[Files]
Source: "{#Stage}\*"; Excludes: "*.cmd"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{userprograms}\MasterHub"; Filename: "{app}\{#Window}"
Name: "{userdesktop}\MasterHub"; Filename: "{app}\{#Window}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#Window}"; Description: "{cm:LaunchProgram,MasterHub}"; Flags: nowait postinstall skipifsilent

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

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  { The new one, because the version before may not know how. }
  ExtractTemporaryFile('{#Window}');
  if not EndMasterHub(ExpandConstant('{tmp}\{#Window}')) then
    Result := CustomMessage('StillRuns');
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
