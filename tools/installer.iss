; The installer: the launcher and the engine in one file, for this user only, so without
; administrator rights. release.ps1 runs it and passes Version, Launcher, Pack (the engine's
; folder), Record (vision-release.json), Art and Out.
#define Data "{code:DataDir}\metadata\horizon\builds\vision"

[Setup]
AppId={{6E0B1C52-6E0C-4B0E-9C53-5D1D6E1B7A40}
AppName=Vision
AppVersion={#Version}
AppVerName=Vision {#Version}
AppPublisher=Vision
AppPublisherURL=https://stl0o0.github.io/vision/
AppSupportURL=https://stl0o0.github.io/vision/
VersionInfoVersion={#Version}
VersionInfoDescription=Vision Setup
VersionInfoProductName=Vision
VersionInfoOriginalFileName=Vision-Setup.exe
VersionInfoCopyright=GPL-3.0. Source: github.com/STL0o0/vision-launcher
DefaultDirName={autopf}\Vision
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
SetupArchitecture=x64
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
LicenseFile=..\LICENSE
SetupIconFile=..\crates\vision_app\assets\vision.ico
UninstallDisplayIcon={app}\vision.exe
UninstallDisplayName=Vision
WizardStyle=modern dark
WizardImageFile={#Art}\side.png
WizardSmallImageFile={#Art}\small.png
Compression=lzma2/max
SolidCompression=yes
; The launcher has no answer to a polite request; a running game is left alone, Setup then asks
CloseApplications=force
CloseApplicationsFilter=vision.exe
OutputDir={#Out}
OutputBaseFilename=Vision-Setup

[Tasks]
Name: desktop; Description: "{cm:CreateDesktopIcon}"

[Files]
Source: "{#Launcher}"; DestDir: "{app}"; DestName: "vision.exe"; Flags: ignoreversion
Source: "{#Pack}\*"; DestDir: "{#Data}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Record}"; DestDir: "{#Data}"; DestName: "vision-release.json"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Vision"; Filename: "{app}\vision.exe"
Name: "{autodesktop}\Vision"; Filename: "{app}\vision.exe"; Tasks: desktop

[Run]
Filename: "{app}\vision.exe"; Description: "{cm:LaunchProgram,Vision}"; Flags: nowait postinstall skipifsilent

; Accounts, settings and worlds stay
[UninstallDelete]
Type: filesandordirs; Name: "{#Data}"
Type: files; Name: "{app}\vision.old"
Type: files; Name: "{app}\vision.new"

[Code]
function IsProcessorFeaturePresent(Feature: DWORD): BOOL;
  external 'IsProcessorFeaturePresent@kernel32.dll stdcall';

{ The same choice as the launcher's paths.rs }
function DataDir(Param: String): String;
var
  Vision: String;
begin
  Vision := ExpandConstant('{userappdata}\Vision\');
  Result := Vision + 'Launcher';
  if not DirExists(Result) and FileExists(Vision + 'Launcher-dev\auth.json') then
    Result := Vision + 'Launcher-dev';
end;

function InitializeSetup: Boolean;
begin
  { 40: AVX2 }
  Result := IsProcessorFeaturePresent(40);
  if not Result then
    SuppressibleMsgBox('Vision needs a processor from about 2013 or newer (with AVX2).', mbCriticalError, MB_OK, IDOK);
end;
