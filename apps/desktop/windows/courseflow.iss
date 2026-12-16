#define AppIdName "io.courseflow.Desktop"
#define ReminderTask "CourseFlow-{%USERDOMAIN}-{%USERNAME}"
[Setup]
AppId={#AppIdName}
AppName=Lumus
AppPublisher=Shinkii
AppCopyright=Copyright (C) 2026 Shinkii
AppVersion=0.6.0
DefaultDirName={localappdata}\Programs\CourseFlow
DisableDirPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
MinVersion=10.0
SetupIconFile=..\assets\logo.ico
UninstallDisplayIcon={app}\CourseFlow.exe
OutputDir=..\target
OutputBaseFilename=Lumus-Setup
CloseApplications=force
RestartApplications=no
ChangesAssociations=yes
WizardStyle=modern

[Files]
#include "..\target\pdf-tools.iss"
Source: "..\..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\..\NOTICE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\courseflow-poc.exe"; DestDir: "{app}"; DestName: "CourseFlow.exe"; Flags: ignoreversion
Source: "..\target\release\courseflow-portal.exe"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
Type: files; Name: "{userprograms}\CourseFlow.lnk"

[Icons]
Name: "{userprograms}\Lumus"; Filename: "{app}\CourseFlow.exe"; AppUserModelID: "{#AppIdName}"

[Registry]
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\{#AppIdName}"; ValueType: string; ValueName: "DisplayName"; ValueData: "Lumus"; Flags: uninsdeletekey

[Run]
Filename: "{app}\CourseFlow.exe"; Description: "Mở Lumus"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\schtasks.exe"; Parameters: "/Delete /TN ""{#ReminderTask}"" /F"; Flags: runhidden waituntilterminated; RunOnceId: "CourseFlowReminders"
Filename: "{app}\CourseFlow.exe"; Parameters: "--unregister"; Flags: runhidden waituntilterminated skipifdoesntexist; RunOnceId: "CourseFlowProtocols"

[Code]
function XmlText(Value: String): String;
var
  I: Integer;
begin
  StringChangeEx(Value, '&', '&amp;', True);
  StringChangeEx(Value, '<', '&lt;', True);
  StringChangeEx(Value, '>', '&gt;', True);
  { The file stays plain ASCII, so schtasks cannot misread its encoding; a Windows }
  { account name or folder with accents becomes character references. }
  Result := '';
  for I := 1 to Length(Value) do
    if Ord(Value[I]) < 128 then
      Result := Result + Value[I]
    else
      Result := Result + '&#' + IntToStr(Ord(Value[I])) + ';';
end;

procedure RegisterReminders;
var
  Account, TaskFile, Definition, Params: String;
  Code: Integer;
begin
  Account := XmlText(ExpandConstant('{%USERDOMAIN}\{%USERNAME}'));
  TaskFile := ExpandConstant('{tmp}\reminders.xml');
  Definition :=
    '<Task version="1.3" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">' +
      '<RegistrationInfo><Description>' + XmlText('Kiểm tra hạn nộp bài trên Courses mỗi 5 phút.') + '</Description></RegistrationInfo>' +
      '<Triggers>' +
        '<LogonTrigger><UserId>' + Account + '</UserId></LogonTrigger>' +
        '<TimeTrigger>' +
          '<StartBoundary>' + GetDateTimeString('yyyy-mm-dd', '-', ':') + 'T00:00:00</StartBoundary>' +
          '<Repetition><Interval>PT5M</Interval></Repetition>' +
        '</TimeTrigger>' +
      '</Triggers>' +
      '<Principals><Principal id="User">' +
        '<UserId>' + Account + '</UserId>' +
        '<LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel>' +
      '</Principal></Principals>' +
      '<Settings>' +
        '<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>' +
        '<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>' +
        '<StartWhenAvailable>true</StartWhenAvailable>' +
      '</Settings>' +
      '<Actions Context="User"><Exec>' +
        '<Command>' + XmlText(ExpandConstant('{app}\CourseFlow.exe')) + '</Command>' +
        '<Arguments>--remind</Arguments>' +
      '</Exec></Actions>' +
    '</Task>';
  if not SaveStringToFile(TaskFile, AnsiString(Definition), False) then
    RaiseException('Không ghi được cấu hình nhắc hạn.');
  Params := ExpandConstant('/Create /TN "{#ReminderTask}" /F /XML "') + TaskFile + '"';
  Log('Registering CourseFlow reminders with schtasks.exe');
  { Its own words go to the setup log, to explain a failure. }
  if not ExecAndLogOutput(ExpandConstant('{sys}\schtasks.exe'), Params, '', SW_HIDE,
     ewWaitUntilTerminated, Code, nil) or (Code <> 0) then
    RaiseException(Format('Không tạo được tác vụ nhắc hạn (mã %d).', [Code]));
  Log('Registered CourseFlow reminders');
end;

{ Settings, saved data and sign-ins live outside the app folder, so a reinstall would find them. }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Code: Integer;
begin
  if (CurUninstallStep = usUninstall) and not UninstallSilent and
     (MsgBox('Xoá cả cài đặt, dữ liệu và đăng nhập của Lumus trên máy này?' + #13#10 +
       'Chọn Không để giữ lại cho lần cài sau.', mbConfirmation, MB_YESNO) = IDYES) then
    if not Exec(ExpandConstant('{app}\CourseFlow.exe'), '--forget', '', SW_HIDE,
       ewWaitUntilTerminated, Code) or (Code <> 0) then
      MsgBox('Chưa xoá hết dữ liệu Lumus. Có thể xoá tay thư mục CourseFlow trong %APPDATA% và %LOCALAPPDATA%.',
        mbError, MB_OK);
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
begin
  if CurStep = ssPostInstall then begin
    Log('Registering CourseFlow protocols');
    if not Exec(ExpandConstant('{app}\CourseFlow.exe'), '--register', '', SW_HIDE, ewWaitUntilTerminated, Code)
       or (Code <> 0) then
      RaiseException('Không đăng ký được liên kết Lumus.');
    RegisterReminders;
  end;
end;
