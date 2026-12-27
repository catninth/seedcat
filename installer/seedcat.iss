#define Program "..\target\release\seedcat.exe"
#define AppVersion GetStringFileInfo(Program, "ProductVersion")

[Setup]
AppId={{A3D0B6E4-52C7-4F0E-8B1D-7C94E2F6A581}
AppName=SeedCat
AppVersion={#AppVersion}
AppVerName=SeedCat {#AppVersion}
AppPublisher=Cat Ninth
AppPublisherURL=https://github.com/catninth/SeedCat
DefaultDirName={localappdata}\Programs\SeedCat
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\target\installer
OutputBaseFilename=SeedCat_{#AppVersion}_x64-setup
SetupIconFile=..\assets\seedcat.ico
UninstallDisplayIcon={app}\seedcat.exe
UninstallDisplayName=SeedCat
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=no
RestartApplications=no

[Languages]
Name: "hungarian"; MessagesFile: "compiler:Languages\Hungarian.isl"

[Tasks]
Name: "desktop"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Program}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\SeedCat"; Filename: "{app}\seedcat.exe"
Name: "{userdesktop}\SeedCat"; Filename: "{app}\seedcat.exe"; Tasks: desktop

[Run]
Filename: "{app}\seedcat.exe"; Description: "{cm:LaunchProgram,SeedCat}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\seedcat.exe"; Flags: nowait; Check: WizardSilent

[UninstallRun]
Filename: "{app}\seedcat.exe"; Parameters: "--unregister"; RunOnceId: "Unregister"

[Code]
const
  RunningProgram = 'hu.seedcat.app';
  LongestShutdown = 60000;
  CheckInterval = 200;

function HasExited(Silent: Boolean; Question: String): Boolean;
var
  Waited: Integer;
begin
  Waited := 0;
  while CheckForMutexes(RunningProgram) do
  begin
    if Silent then
    begin
      if Waited >= LongestShutdown then
        break;
      Sleep(CheckInterval);
      Waited := Waited + CheckInterval;
    end
    else if MsgBox(Question, mbError, MB_OKCANCEL) <> IDOK then
      break;
  end;
  Result := not CheckForMutexes(RunningProgram);
end;

function InitializeSetup: Boolean;
begin
  Result := HasExited(WizardSilent, FmtMessage(SetupMessage(msgSetupAppRunningError), ['SeedCat']));
end;

function InitializeUninstall: Boolean;
begin
  Result := HasExited(UninstallSilent, FmtMessage(SetupMessage(msgUninstallAppRunningError), ['SeedCat']));
end;
