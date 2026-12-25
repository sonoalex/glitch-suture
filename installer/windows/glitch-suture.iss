; Glitch Suture installer for Windows (Inno Setup 6).
;
; Built by scripts/release-windows.sh, which stages the files and passes:
;   /DAppVersion=0.9.0-beta.1   the version as shown
;   /DNumericVersion=0.9.0.0    the file version (numbers only)
;   /DStage=<dir>               the staged "Glitch Suture.vst3" and "Glitch Suture.clap"
;   /DOutDir=<dir>              where the installer goes
;
; It installs the plug-ins in the standard system folders (Common Files\VST3 and \CLAP), each
; one optional, and registers an uninstaller.

#ifndef AppVersion
  #define AppVersion "0.0.0-dev"
#endif
#ifndef NumericVersion
  #define NumericVersion "0.0.0.0"
#endif
#ifndef Stage
  #define Stage "..\..\dist\stage-windows"
#endif
#ifndef OutDir
  #define OutDir "..\..\dist"
#endif

#define AppName "Glitch Suture"

[Setup]
; Never change the AppId: Windows uses it to find an installed copy to upgrade or remove.
AppId={{4BAB7371-2990-4CAD-BC57-18C44B8866A8}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Glitch Suture contributors
VersionInfoVersion={#NumericVersion}
VersionInfoProductName={#AppName}
VersionInfoCopyright=GPL-3.0-or-later, Glitch Suture contributors
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
LicenseFile=..\..\LICENSE
OutputDir={#OutDir}
OutputBaseFilename=Glitch-Suture-{#AppVersion}-Windows-Setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; 64-bit only, like the plug-ins.
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; The system plug-in folders (Common Files) need administrator rights.
PrivilegesRequired=admin
UninstallDisplayName={#AppName}

[Types]
Name: "full"; Description: "VST3 and CLAP"
Name: "custom"; Description: "Choose"; Flags: iscustom

[Components]
Name: "vst3"; Description: "VST3 plug-in (Ableton Live, Cubase, FL Studio, Studio One...)"; Types: full custom
Name: "clap"; Description: "CLAP plug-in (Bitwig, Reaper...)"; Types: full custom

[Files]
Source: "{#Stage}\{#AppName}.vst3\*"; DestDir: "{commoncf64}\VST3\{#AppName}.vst3"; Components: vst3; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Stage}\{#AppName}.clap"; DestDir: "{commoncf64}\CLAP"; Components: clap; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "{#Stage}\READ ME.txt"; DestDir: "{app}"; Flags: ignoreversion isreadme

[Icons]
Name: "{group}\Uninstall {#AppName}"; Filename: "{uninstallexe}"

[UninstallDelete]
; The plug-in bundle is a folder: remove what is left of it.
Type: filesandordirs; Name: "{commoncf64}\VST3\{#AppName}.vst3"
