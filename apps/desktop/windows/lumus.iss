#define AppIdName "io.lumus.Desktop"
#define ReminderTask "Lumus-{%USERDOMAIN}-{%USERNAME}"
[Setup]
AppId={#AppIdName}
AppName=Lumus
AppPublisher=Shinkii
AppCopyright=Copyright (C) 2026 Shinkii
AppVersion=0.6.2
DefaultDirName={localappdata}\Programs\Lumus
DisableDirPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
MinVersion=10.0
SetupIconFile=..\assets\logo.ico
UninstallDisplayIcon={app}\Lumus.exe
OutputDir=..\target
OutputBaseFilename=Lumus-Setup
CloseApplications=force
RestartApplications=no
ChangesAssociations=yes
WizardStyle=modern

[Messages]
ConfirmUninstall=Gỡ %1 và xoá toàn bộ dữ liệu, tài liệu và đăng nhập đã lưu trên máy này? Bài trên Courses và lịch trên Google vẫn được giữ.

[Files]
#include "..\target\pdf-tools.iss"
Source: "..\..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\..\NOTICE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\lumus.exe"; DestDir: "{app}"; DestName: "Lumus.exe"; Flags: ignoreversion
Source: "..\target\release\lumus-portal.exe"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
Type: files; Name: "{userprograms}\CourseFlow.lnk"

[Icons]
Name: "{userprograms}\Lumus"; Filename: "{app}\Lumus.exe"; AppUserModelID: "{#AppIdName}"

[Registry]
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\{#AppIdName}"; ValueType: string; ValueName: "DisplayName"; ValueData: "Lumus"; Flags: uninsdeletekey

[Run]
Filename: "{app}\Lumus.exe"; Description: "Mở Lumus"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\Lumus.exe"; Parameters: "--unregister"; Flags: runhidden waituntilterminated skipifdoesntexist; RunOnceId: "LumusProtocols"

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
        '<Command>' + XmlText(ExpandConstant('{app}\Lumus.exe')) + '</Command>' +
        '<Arguments>--remind</Arguments>' +
      '</Exec></Actions>' +
    '</Task>';
  if not SaveStringToFile(TaskFile, AnsiString(Definition), False) then
    RaiseException('Không ghi được cấu hình nhắc hạn.');
  Params := ExpandConstant('/Create /TN "{#ReminderTask}" /F /XML "') + TaskFile + '"';
  Log('Registering Lumus reminders with schtasks.exe');
  { Its own words go to the setup log, to explain a failure. }
  if not ExecAndLogOutput(ExpandConstant('{sys}\schtasks.exe'), Params, '', SW_HIDE,
     ewWaitUntilTerminated, Code, nil) or (Code <> 0) then
    RaiseException(Format('Không tạo được tác vụ nhắc hạn (mã %d).', [Code]));
  Log('Registered Lumus reminders');
end;

{ The old installer is only invoked for upgrades. This one always clears local data. }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Code: Integer;
begin
  if CurUninstallStep <> usUninstall then exit;
  Exec(ExpandConstant('{sys}\schtasks.exe'), ExpandConstant('/Delete /TN "{#ReminderTask}" /F'),
       '', SW_HIDE, ewWaitUntilTerminated, Code);
  if not Exec(ExpandConstant('{app}\Lumus.exe'), '--forget', '', SW_HIDE,
       ewWaitUntilTerminated, Code) or (Code <> 0) then begin
    Log('Lumus profile cleanup failed');
    SuppressibleMsgBox('Chưa xoá hết dữ liệu hoặc đăng nhập. Hãy đóng Lumus và kiểm tra lại.',
        mbError, MB_OK, IDOK);
  end;
end;

{ The previous per-user Inno uninstaller keeps profiles and credentials in silent mode.
  Run before installing shortcuts, since 0.6.0 owns the same Lumus.lnk. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Previous, OldDir: String;
  Code: Integer;
begin
  Result := '';
  OldDir := ExpandConstant('{localappdata}\Programs\CourseFlow');
  if not RegQueryStringValue(HKCU,
      'Software\Microsoft\Windows\CurrentVersion\Uninstall\io.courseflow.Desktop_is1',
      'UninstallString', Previous) then exit;
  Previous := RemoveQuotes(Previous);
  if (CompareText(Previous, OldDir + '\unins000.exe') <> 0) or
     not FileExists(OldDir + '\CourseFlow.exe') then begin
    Result := 'Hãy gỡ bản cũ, chọn giữ dữ liệu rồi cài lại Lumus.';
    exit;
  end;
  if not Exec(Previous, '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART', OldDir,
      SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
    Result := 'Đóng phiên bản cũ rồi thử cài lại Lumus.';
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
begin
  if CurStep = ssPostInstall then begin
    Exec(ExpandConstant('{sys}\schtasks.exe'),
         ExpandConstant('/Delete /TN "CourseFlow-{%USERDOMAIN}-{%USERNAME}" /F'),
         '', SW_HIDE, ewWaitUntilTerminated, Code);
    if not Exec(ExpandConstant('{app}\Lumus.exe'), '--migrate', '', SW_HIDE, ewWaitUntilTerminated, Code)
       or (Code <> 0) then
      RaiseException('Không chuyển được hồ sơ CourseFlow. Đóng bản cũ và thử lại.');
    Log('Registering Lumus protocols');
    if not Exec(ExpandConstant('{app}\Lumus.exe'), '--register', '', SW_HIDE, ewWaitUntilTerminated, Code)
       or (Code <> 0) then
      RaiseException('Không đăng ký được liên kết Lumus.');
    RegisterReminders;
  end;
end;
