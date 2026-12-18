#define Version GetFileVersion("..\..\dist\RustMail.exe")
[Setup]
AppId=RustMail.Desktop
AppName=RustMail
AppVersion={#Version}
VersionInfoVersion={#Version}
AppPublisher=RustMail
PrivilegesRequired=lowest
DefaultDirName={localappdata}\RustMail
DefaultGroupName=RustMail
DisableProgramGroupPage=yes
DisableDirPage=auto
DisableWelcomePage=no
DisableReadyPage=no
DisableFinishedPage=no
#ifndef Smoke
UsePreviousAppDir=yes
#endif
UsePreviousTasks=yes
WizardStyle=modern
WizardImageFile=..\icons\wizard.bmp
WizardSmallImageFile=..\icons\mark.bmp
SetupIconFile=..\icons\rustmail.ico
UninstallDisplayName=RustMail
UninstallDisplayIcon={app}\RustMail.exe
OutputDir=..\..\dist
#ifndef Smoke
OutputBaseFilename=RustMail-Setup
#endif
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=no
RestartApplications=no
ChangesAssociations=yes
ShowLanguageDialog=auto
#ifdef Smoke
OutputBaseFilename=RustMail-TestSetup
Uninstallable=no
UsePreviousAppDir=no
#endif

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "vi"; MessagesFile: "Vietnamese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\..\THIRD-PARTY.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\RustMail.exe"; DestDir: "{app}"; Flags: replacesameversion

#ifndef Smoke
[Icons]
Name: "{userprograms}\RustMail"; Filename: "{app}\RustMail.exe"; WorkingDir: "{app}"; AppUserModelID: "RustMail.Desktop"; AppUserModelToastActivatorCLSID: "6EA6DA21-A554-44CB-984B-A0CBD7873895"
Name: "{userdesktop}\RustMail"; Filename: "{app}\RustMail.exe"; WorkingDir: "{app}"; AppUserModelID: "RustMail.Desktop"; AppUserModelToastActivatorCLSID: "6EA6DA21-A554-44CB-984B-A0CBD7873895"; Tasks: desktopicon
[Registry]
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\RustMail.Desktop"; ValueType: string; ValueName: "DisplayName"; ValueData: "RustMail"; Flags: uninsdeletekey
[UninstallDelete]
Type: files; Name: "{app}\RustMail.png"
[Run]
Filename: "{app}\RustMail.exe"; Description: "{cm:LaunchProgram,RustMail}"; Flags: nowait postinstall skipifsilent
#endif
[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var Installed, Incoming: Int64;
begin
  Result := '';
  if GetPackedVersion(ExpandConstant('{app}\RustMail.exe'), Installed) then
    if StrToVersion('{#Version}', Incoming) then
      if Installed > Incoming then
        Result := 'A newer RustMail version is already installed.';
end;


