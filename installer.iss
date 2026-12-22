; Makes battery-hud-<version>-setup.exe with Inno Setup 7 (https://jrsoftware.org). release.ps1 calls it like this:
; ISCC installer.iss /DVersion=0.1.0 /DFiles=dist\battery-hud-0.1.0-windows-x64

#ifndef Name
  #define Name "Battery HUD"
#endif
; Also the name of the value that starts the app with Windows, see src\startup.rs.
#ifndef Id
  #define Id "BatteryHud"
#endif
#define Page "https://github.com/UvejsGj/battery-hud"
#define Run "Software\Microsoft\Windows\CurrentVersion\Run"

[Setup]
AppId={#Id}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name} {#Version}
AppPublisher=UvejsGj
AppPublisherURL={#Page}
AppSupportURL={#Page}/issues
AppUpdatesURL={#Page}/releases
VersionInfoVersion={#Copy(Version, 1, Pos("-", Version + "-") - 1)}
VersionInfoProductTextVersion={#Version}
UninstallDisplayName={#Name}
UninstallDisplayIcon={app}\battery-hud.exe

; Only for this user. The app has to be able to replace itself when it updates.
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#Name}
MinVersion=10.0.19041
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

OutputDir=dist
OutputBaseFilename=battery-hud-{#Version}-setup
Compression=lzma2/max
SolidCompression=yes

WizardStyle=modern dynamic
SetupIconFile=assets\battery-hud.ico
WizardImageFile=assets\setup.png
WizardImageFileDynamicDark=assets\setup.png
WizardSmallImageFile=assets\battery-hud.png
WizardSmallImageFileDynamicDark=assets\battery-hud.png
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
UsePreviousTasks=no
SetupMutex={#Id}Setup

[Messages]
WizardSelectTasks=Install {#Name}
SelectTasksDesc=It takes a few seconds, and only installs it for you.
SelectTasksLabel2=You can change this later in the settings of the app.
FinishedHeadingLabel={#Name} is ready
FinishedLabelNoIcons=Its icon is near the clock, or behind the ^ arrow there. Click it to see your batteries.
FinishedLabel=Its icon is near the clock, or behind the ^ arrow there. Click it to see your batteries.
ClickFinish=

[Tasks]
; An update leaves this as it is in the settings of the app.
Name: autostart; Description: "Start with Windows"; Check: IsNew

[Files]
Source: "{#Files}\*"; DestDir: "{app}"; Excludes: "appsettings.json"; Flags: ignoreversion recursesubdirs
; Someone who had the zip before keeps the settings, and what the app has learned.
Source: "{code:OldFile|appsettings.json}"; DestDir: "{app}"; DestName: "appsettings.json"; Check: HasOldProgram; Flags: external onlyifdoesntexist skipifsourcedoesntexist
Source: "{code:OldFile|battery-life.json}"; DestDir: "{app}"; DestName: "battery-life.json"; Check: HasOldProgram; Flags: external onlyifdoesntexist skipifsourcedoesntexist
Source: "{#Files}\appsettings.json"; DestDir: "{app}"; Flags: onlyifdoesntexist

[Icons]
Name: "{autoprograms}\{#Name}"; Filename: "{app}\battery-hud.exe"

[Registry]
Root: HKCU; Subkey: "{#Run}"; ValueName: "{#Id}"; ValueType: string; ValueData: """{app}\battery-hud.exe"""; Tasks: autostart

[Run]
Filename: "{app}\battery-hud.exe"; Parameters: "--open"; Description: "Open {#Name}"; Flags: postinstall nowait skipifsilent
Filename: "{app}\battery-hud.exe"; Flags: nowait; Check: WizardSilent and WasRunning

[UninstallDelete]
; What the app itself has written.
Type: files; Name: "{app}\battery-hud-log.txt"
Type: files; Name: "{app}\battery-hud-update-notice.txt"
Type: files; Name: "{app}\appsettings.json"
Type: files; Name: "{app}\battery-life.json"
Type: filesandordirs; Name: "{app}\battery-hud-update"

[Code]
const
  WM_CLOSE = $0010;
  SYNCHRONIZE = $00100000;
  PROCESS_QUERY_LIMITED_INFORMATION = $1000;

var
  { The copy that was running, or that starts with Windows. It can be in another folder. }
  OldProgram: String;
  WasRunningBefore, IsNewKnown, IsNewResult: Boolean;

function GetWindowThreadProcessId(Window: HWND; var ProcessId: Cardinal): Cardinal;
  external 'GetWindowThreadProcessId@user32.dll stdcall';
function OpenProcess(Access: Cardinal; Inherit: Boolean; ProcessId: Cardinal): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function QueryFullProcessImageName(Process: THandle; Flags: Cardinal; Name: String; var Size: Cardinal): Boolean;
  external 'QueryFullProcessImageNameW@kernel32.dll stdcall';
function WaitForSingleObject(Handle: THandle; Milliseconds: Cardinal): Cardinal;
  external 'WaitForSingleObject@kernel32.dll stdcall';
function CloseHandle(Handle: THandle): Boolean;
  external 'CloseHandle@kernel32.dll stdcall';

{ The process of the copy that is running, or 0. }
function OpenRunning(Access: Cardinal; var Window: HWND): THandle;
var
  ProcessId: Cardinal;
begin
  Result := 0;
  Window := FindWindowByClassName('{#Name}');
  if Window <> 0 then begin
    GetWindowThreadProcessId(Window, ProcessId);
    Result := OpenProcess(Access, False, ProcessId);
  end;
end;

function RunningProgram: String;
var
  Window: HWND;
  Process: THandle;
  Size: Cardinal;
begin
  Result := '';
  Process := OpenRunning(PROCESS_QUERY_LIMITED_INFORMATION, Window);
  if Process <> 0 then begin
    Size := 1024;
    SetLength(Result, Size);
    if not QueryFullProcessImageName(Process, 0, Result, Size) then
      Size := 0;
    SetLength(Result, Size);
    CloseHandle(Process);
  end;
end;

{ Does the same as Exit in the app. }
function CloseRunning: Boolean;
var
  Window: HWND;
  Process: THandle;
begin
  Process := OpenRunning(SYNCHRONIZE, Window);
  Result := Window = 0;
  if Process <> 0 then begin
    PostMessage(Window, WM_CLOSE, 0, 0);
    Result := WaitForSingleObject(Process, 10000) = 0;
    CloseHandle(Process);
  end;
end;

function AutostartProgram: String;
begin
  if not RegQueryStringValue(HKCU, '{#Run}', '{#Id}', Result) then
    Result := '';
  Result := RemoveQuotes(Result);
end;

function IsNew: Boolean;
begin
  if not IsNewKnown then begin
    IsNewResult := not FileExists(ExpandConstant('{app}\battery-hud.exe'));
    IsNewKnown := True;
  end;
  Result := IsNewResult;
end;

function WasRunning: Boolean;
begin
  Result := WasRunningBefore;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  OldProgram := RunningProgram;
  WasRunningBefore := OldProgram <> '';
  if not WasRunningBefore then
    OldProgram := AutostartProgram;
  if not CloseRunning then
    Result := '{#Name} is still running. Click its icon near the clock, open the settings and choose Exit. Then try again.';
end;

function HasOldProgram: Boolean;
begin
  Result := OldProgram <> '';
end;

function OldFile(Name: String): String;
begin
  Result := ExtractFilePath(OldProgram) + Name;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  { The copy from the zip must not start with Windows any more when the user does not want that. }
  if (CurStep = ssPostInstall) and IsNew and not WizardIsTaskSelected('autostart') then
    RegDeleteValue(HKCU, '{#Run}', '{#Id}');
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpSelectTasks then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ThisProgram: String;
begin
  if CurUninstallStep = usUninstall then begin
    ThisProgram := ExpandConstant('{app}\battery-hud.exe');
    if CompareText(RunningProgram, ThisProgram) = 0 then
      CloseRunning;
    if CompareText(AutostartProgram, ThisProgram) = 0 then
      RegDeleteValue(HKCU, '{#Run}', '{#Id}');
  end;
end;
