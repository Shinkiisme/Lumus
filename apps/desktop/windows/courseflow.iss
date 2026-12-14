#define AppIdName "io.courseflow.Desktop"
[Setup]
AppId={#AppIdName}
AppName=CourseFlow
AppVersion=0.1.0
DefaultDirName={localappdata}\Programs\CourseFlow
DisableDirPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
MinVersion=10.0
SetupIconFile=..\assets\logo.ico
UninstallDisplayIcon={app}\CourseFlow.exe
OutputDir=..\target
OutputBaseFilename=CourseFlow-Setup
CloseApplications=force
RestartApplications=no
ChangesAssociations=yes
WizardStyle=modern

[Files]
Source: "..\target\release\courseflow-poc.exe"; DestDir: "{app}"; DestName: "CourseFlow.exe"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\CourseFlow"; Filename: "{app}\CourseFlow.exe"; AppUserModelID: "{#AppIdName}"

[Registry]
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\{#AppIdName}"; ValueType: string; ValueName: "DisplayName"; ValueData: "CourseFlow"; Flags: uninsdeletekey

[Run]
Filename: "{app}\CourseFlow.exe"; Description: "Mở CourseFlow"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\CourseFlow.exe"; Parameters: "--unregister"; Flags: runhidden waituntilterminated skipifdoesntexist; RunOnceId: "CourseFlowProtocols"

[Code]
procedure Reminders(Remove: Boolean);
var
  Scheduler, Root, Network, Definition, Trigger, Action: Variant;
  Account, TaskName: String;
begin
  Network := CreateOleObject('WScript.Network');
  Account := Network.UserDomain + '\' + Network.UserName;
  TaskName := 'CourseFlow-' + Network.UserDomain + '-' + Network.UserName;
  Scheduler := CreateOleObject('Schedule.Service');
  Scheduler.Connect;
  Root := Scheduler.GetFolder('\');
  if Remove then begin
    try
      Root.DeleteTask(TaskName, 0);
    except
      Log(GetExceptionMessage);
    end;
    Exit;
  end;

  Definition := Scheduler.NewTask(0);
  Definition.RegistrationInfo.Description := 'Kiểm tra hạn nộp bài trên Courses mỗi 5 phút.';
  Definition.Settings.DisallowStartIfOnBatteries := False;
  Definition.Settings.StopIfGoingOnBatteries := False;
  Definition.Settings.StartWhenAvailable := True;
  Definition.Principal.UserId := Account;
  Definition.Principal.LogonType := 3;  { Interactive token }
  Trigger := Definition.Triggers.Create(9);  { Logon }
  Trigger.UserId := Account;
  Trigger := Definition.Triggers.Create(1);  { Time, repeat indefinitely }
  Trigger.StartBoundary := GetDateTimeString('yyyy-mm-dd', '-', ':') + 'T00:00:00';
  Trigger.Repetition.Interval := 'PT5M';
  Action := Definition.Actions.Create(0);
  Action.Path := ExpandConstant('{app}\CourseFlow.exe');
  Action.Arguments := '--remind';
  Root.RegisterTaskDefinition(TaskName, Definition, 6, Account, '', 3);
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
begin
  if CurStep = ssPostInstall then begin
    if not Exec(ExpandConstant('{app}\CourseFlow.exe'), '--register', '', SW_HIDE, ewWaitUntilTerminated, Code)
       or (Code <> 0) then
      RaiseException('Không đăng ký được liên kết CourseFlow.');
    Reminders(False);
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    Reminders(True);
end;
