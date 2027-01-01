#define AppIdName "io.lumus.Desktop"
#define ReminderTask "Lumus-{%USERDOMAIN}-{%USERNAME}"
[Setup]
AppId={#AppIdName}
AppName=Lumus
AppPublisher=Shinkii
AppCopyright=Copyright (C) 2026 Shinkii
AppVersion=0.17.0
DefaultDirName={localappdata}\Programs\Lumus
DisableDirPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
MinVersion=10.0
SetupIconFile=..\assets\logo.ico
UninstallDisplayIcon={app}\Lumus.exe
AppMutex=Local\{#AppIdName}
OutputDir=..\target
OutputBaseFilename=Lumus-Setup
CloseApplications=yes
RestartApplications=no
ChangesAssociations=yes
WizardStyle=modern

[Messages]
ConfirmUninstall=Gỡ %1 và xoá toàn bộ dữ liệu, tài liệu và đăng nhập đã lưu trên máy này? Bài trên Courses và lịch trên Google vẫn được giữ.

[Files]
Source: "..\assets\onnx\ONNX-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\onnxruntime.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\msvcp140.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\msvcp140_1.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\vcruntime140.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\vcruntime140_1.dll"; DestDir: "{app}"; Flags: ignoreversion
#include "..\target\pdf-tools.iss"
Source: "..\..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\..\NOTICE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\lumus.exe"; DestDir: "{app}"; DestName: "Lumus.exe"; Flags: ignoreversion
Source: "..\target\release\lumus-portal.exe"; DestDir: "{app}"; Flags: ignoreversion

Source: "..\target\MicrosoftEdgeWebview2Setup.exe"; Flags: dontcopy

[InstallDelete]
Type: files; Name: "{userprograms}\CourseFlow.lnk"

[Icons]
Name: "{userprograms}\Lumus"; Filename: "{app}\Lumus.exe"; AppUserModelID: "{#AppIdName}"

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Lumus Week"; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\{#AppIdName}"; ValueType: string; ValueName: "DisplayName"; ValueData: "Lumus"; Flags: uninsdeletekey

[Run]
; Always honour the independent login preference, including a silent or manual upgrade.
Filename: "{app}\Lumus.exe"; Parameters: "--widget --login"; Flags: nowait; Check: WeekEnabled
Filename: "{app}\Lumus.exe"; Description: "Mở Lumus"; Flags: nowait postinstall skipifsilent
Filename: "{app}\Lumus.exe"; Flags: nowait postinstall; Check: ShouldRelaunch

[UninstallRun]
Filename: "{app}\Lumus.exe"; Parameters: "--unregister"; Flags: runhidden waituntilterminated skipifdoesntexist; RunOnceId: "LumusProtocols"

[Code]
function WeekEnabled: Boolean;
begin
  Result := RegValueExists(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Lumus Week');
end;

function ShouldRelaunch: Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;

function WindowProcessId(Wnd: HWND; var PID: Cardinal): Cardinal;
  external 'GetWindowThreadProcessId@user32.dll stdcall';
function OpenAppProcess(Access: Cardinal; Inherit: Boolean; PID: Cardinal): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function ProcessImage(Process: THandle; Flags: Cardinal; Path: String; var Size: Cardinal): Boolean;
  external 'QueryFullProcessImageNameW@kernel32.dll stdcall';
function CloseAppHandle(Handle: THandle): Boolean;
  external 'CloseHandle@kernel32.dll stdcall';

{ A window title alone is not sufficient to identify the installed application. }
function InstalledWindow: HWND;
var
  Wnd: HWND;
  PID, Size: Cardinal;
  Handle: THandle;
  Path: String;
begin
  Result := 0;
  Wnd := FindWindowByWindowName('Lumus');
  if Wnd = 0 then exit;
  if WindowProcessId(Wnd, PID) = 0 then exit;
  Handle := OpenAppProcess($1000, False, PID);
  if Handle = 0 then exit;
  try
    Size := 32768;
    SetLength(Path, Size);
    if ProcessImage(Handle, 0, Path, Size) then begin
      SetLength(Path, Size);
      if CompareText(Path, ExpandConstant('{localappdata}\Programs\Lumus\Lumus.exe')) = 0 then
        Result := Wnd;
    end;
  finally
    CloseAppHandle(Handle);
  end;
end;

{ Runs before Inno's AppMutex prompt. Keep that guard for races and uninstall. }
function InitializeSetup: Boolean;
var
  Wnd: HWND;
  I: Integer;
begin
  Result := True;
  if not CheckForMutexes('Local\{#AppIdName}') then exit;
  Wnd := InstalledWindow;
  if Wnd <> 0 then Log('Found installed Lumus window');
  if not WizardSilent and (Wnd <> 0) then begin
    if MsgBox('Đóng Lumus để cập nhật? Hãy lưu công việc đang làm trước khi tiếp tục.',
        mbConfirmation, MB_YESNO or MB_DEFBUTTON2) <> IDYES then begin
      Result := False;
      exit;
    end;
    if InstalledWindow = Wnd then PostMessage(Wnd, $0010, 0, 0); { WM_CLOSE }
  end;
  Log('Waiting for Lumus to exit');
  for I := 1 to 150 do begin
    Sleep(100);
    if not CheckForMutexes('Local\{#AppIdName}') then exit;
  end;
  SuppressibleMsgBox('Lumus vẫn đang chạy. Hãy đóng ứng dụng rồi thử cập nhật lại.',
      mbError, MB_OK, IDOK);
  Result := False;
end;

function XmlText(Value: String): String;
var
  I, Code, Next: Integer;
begin
  StringChangeEx(Value, '&', '&amp;', True);
  StringChangeEx(Value, '<', '&lt;', True);
  StringChangeEx(Value, '>', '&gt;', True);
  { The file stays plain ASCII, so schtasks cannot misread its encoding; a Windows }
  { account name or folder with accents becomes character references. }
  Result := '';
  I := 1;
  while I <= Length(Value) do begin
    Code := Ord(Value[I]);
    if Code < 128 then
      Result := Result + Value[I]
    else begin
      if (Code >= $D800) and (Code <= $DBFF) and (I < Length(Value)) then begin
        Next := Ord(Value[I + 1]);
        if (Next >= $DC00) and (Next <= $DFFF) then begin
          Code := $10000 + ((Code - $D800) shl 10) + (Next - $DC00);
          I := I + 1;
        end;
      end;
      Result := Result + '&#' + IntToStr(Code) + ';';
    end;
    I := I + 1;
  end;
end;

{ The Portal window needs the WebView2 Runtime. Windows 11 has it, some Windows 10 images do not. }
function WebView2Installed: Boolean;
var
  Key, Version: String;
begin
  Key := 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  Result := (RegQueryStringValue(HKLM32, Key, 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0'))
    or (RegQueryStringValue(HKLM64, Key, 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0'))
    or (RegQueryStringValue(HKCU, Key, 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0'));
end;

{ Only the Portal needs it, so a failure here never stops the install. }
procedure EnsureWebView2;
var
  Code: Integer;
begin
  if WebView2Installed then begin
    Log('WebView2 Runtime already installed');
    exit;
  end;
  Log('WebView2 Runtime missing, running the Evergreen Bootstrapper');
  WizardForm.StatusLabel.Caption := 'Đang cài thành phần cho cửa sổ Portal (cần mạng, có thể mất một phút)…';
  try
    ExtractTemporaryFile('MicrosoftEdgeWebview2Setup.exe');
    if Exec(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe'), '/silent /install', '', SW_HIDE,
       ewWaitUntilTerminated, Code) and (Code = 0) and WebView2Installed then
      Log('WebView2 Runtime installed')
    else
      Log(Format('WebView2 Runtime install failed (code %d); the Portal window will not open', [Code]));
  except
    Log('WebView2 Runtime install failed: ' + GetExceptionMessage);
  end;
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
  if not Exec(ExpandConstant('{app}\Lumus.exe'), '--forget', '', SW_HIDE,
       ewWaitUntilTerminated, Code) or (Code <> 0) then begin
    Log('Lumus profile cleanup failed');
    SuppressibleMsgBox('Chưa xoá hết tác vụ, dữ liệu hoặc đăng nhập. Hãy đóng Lumus và kiểm tra lại.',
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
  { Runs for both update paths, before Restart Manager checks the files in use.
    The widget never acquires AppMutex. Leave its Run value intact. }
  if FileExists(ExpandConstant('{app}\Lumus.exe')) and
     FileExists(ExpandConstant('{localappdata}\Lumus\widget.lock')) then begin
    if not Exec(ExpandConstant('{app}\Lumus.exe'), '--stop-widget', '', SW_HIDE,
         ewWaitUntilTerminated, Code) or (Code <> 0) then begin
      { The first widget build understands the stop file but has no stop command. }
      if SaveStringToFile(ExpandConstant('{localappdata}\Lumus\widget.stop'), 'update', False) then
        Sleep(1500);
    end;
  end;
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
    EnsureWebView2;
    if not Exec(ExpandConstant('{app}\Lumus.exe'), '--migrate', '', SW_HIDE, ewWaitUntilTerminated, Code)
       or (Code <> 0) then
      RaiseException('Không chuyển được hồ sơ CourseFlow. Đóng bản cũ và thử lại.');
    Log('Registering Lumus protocols');
    if not Exec(ExpandConstant('{app}\Lumus.exe'), '--register', '', SW_HIDE, ewWaitUntilTerminated, Code)
       or (Code <> 0) then
      RaiseException('Không đăng ký được liên kết Lumus.');
    RegisterReminders;
    if not Exec(ExpandConstant('{app}\Lumus.exe'), '--check-reminders', '', SW_HIDE, ewWaitUntilTerminated, Code)
       or (Code <> 0) then
      RaiseException('Chưa kiểm tra hoặc dọn được tác vụ nhắc hạn trong Task Scheduler.');
  end;
end;
