use crate::Result;
use std::{
    fs::File,
    io::Write,
    os::windows::{
        ffi::OsStringExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    ptr::null_mut,
    thread::sleep,
    time::{Duration, Instant},
};
use windows::core::{HSTRING, PWSTR};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::*, *},
    Storage::FileSystem::*,
    System::{Pipes::*, Threading::*},
    UI::WindowsAndMessaging::AllowSetForegroundWindow,
};

const ERROR: &str = "Không kết nối được với phiên CourseFlow của bạn.";
const LIMIT: usize = 2048;

fn user(process: HANDLE) -> Result<String> {
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
            return Err(ERROR);
        }
        let token = OwnedHandle::from_raw_handle(token);
        // Aligned space for TOKEN_USER and its variable-length SID.
        let mut buffer = [0usize; 128];
        let mut len = 0;
        if GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buffer.as_mut_ptr().cast(),
            size_of_val(&buffer) as u32,
            &mut len,
        ) == 0
        {
            return Err(ERROR);
        }
        let mut text = null_mut();
        let sid = (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        if ConvertSidToStringSidW(sid, &mut text) == 0 {
            return Err(ERROR);
        }
        let result = PWSTR(text).to_string().map_err(|_| ERROR);
        LocalFree(text.cast());
        result
    }
}

fn name(channel: &str, sid: &str) -> String {
    format!(r"\\.\pipe\CourseFlow.{sid}.{channel}")
}

pub fn bind(channel: &str) -> Result<File> {
    unsafe {
        let sid = user(GetCurrentProcess())?;
        let mut descriptor = null_mut();
        let acl = HSTRING::from(format!("D:P(A;;GA;;;{sid})"));
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            acl.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            null_mut(),
        ) == 0
        {
            return Err(ERROR);
        }
        let security = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        let pipe = CreateNamedPipeW(
            HSTRING::from(name(channel, &sid)).as_ptr(),
            PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_REJECT_REMOTE_CLIENTS | PIPE_NOWAIT,
            1,
            0,
            LIMIT as u32,
            0,
            &security,
        );
        LocalFree(descriptor);
        if pipe == INVALID_HANDLE_VALUE {
            return Err(ERROR);
        }
        Ok(File::from_raw_handle(pipe))
    }
}

// Never trust the name alone. A squatter must not receive a callback or impersonate the client.
fn verify(pipe: HANDLE, sid: &str) -> Result<u32> {
    unsafe {
        let mut pid = 0;
        if GetNamedPipeServerProcessId(pipe, &mut pid) == 0 {
            return Err(ERROR);
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return Err(ERROR);
        }
        let process = OwnedHandle::from_raw_handle(process);
        let mut path = vec![0; 32768];
        let mut len = path.len() as u32;
        if user(process.as_raw_handle())? != sid
            || QueryFullProcessImageNameW(process.as_raw_handle(), 0, path.as_mut_ptr(), &mut len)
                == 0
            || std::ffi::OsString::from_wide(&path[..len as usize])
                != std::env::current_exe().map_err(|_| ERROR)?
        {
            return Err(ERROR);
        }
        Ok(pid)
    }
}

pub fn send(channel: &str, message: &str) -> Result<()> {
    let sid = user(unsafe { GetCurrentProcess() })?;
    let path = name(channel, &sid);
    let mut options = File::options();
    options
        .write(true)
        .security_qos_flags(SECURITY_IDENTIFICATION);
    let start = Instant::now();
    let mut pipe = loop {
        match options.open(&path) {
            Ok(file) => break file,
            Err(e)
                if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32)
                    && start.elapsed() < Duration::from_secs(2) =>
            {
                sleep(Duration::from_millis(30))
            }
            Err(_) => return Err(ERROR),
        }
    };
    let pid = verify(pipe.as_raw_handle(), &sid)?;
    if channel == "window" {
        unsafe {
            AllowSetForegroundWindow(pid);
        }
    }
    pipe.write_all(message.as_bytes())
        .and_then(|_| pipe.sync_all())
        .map_err(|_| ERROR)
}

// std's read reports an empty pipe in no-wait mode as a closed one, so ask Windows itself.
fn read(pipe: HANDLE, buffer: &mut [u8]) -> std::result::Result<usize, u32> {
    let mut len = 0;
    let done = unsafe {
        ReadFile(
            pipe,
            buffer.as_mut_ptr(),
            buffer.len() as u32,
            &mut len,
            null_mut(),
        )
    };
    if done == 0 {
        Err(unsafe { GetLastError() })
    } else {
        Ok(len as usize)
    }
}

// Keep the first instance open between clients. Polling also bounds the login wait
// when a client connects but never writes.
pub fn receive(pipe: &File, until: Option<Instant>, mut accept: impl FnMut(&str) -> bool) {
    let handle = pipe.as_raw_handle();
    let mut buffer = [0; LIMIT];
    while until.is_none_or(|end| Instant::now() < end) {
        // In NOWAIT mode success means ready to listen, not connected.
        if unsafe { ConnectNamedPipe(handle, null_mut()) } != 0 {
            continue;
        }
        match unsafe { GetLastError() } {
            ERROR_PIPE_CONNECTED => (),
            ERROR_PIPE_LISTENING => {
                sleep(Duration::from_millis(100));
                continue;
            }
            ERROR_NO_DATA => {
                unsafe {
                    DisconnectNamedPipe(handle);
                }
                continue;
            }
            _ => break,
        }
        let start = Instant::now();
        // True while the pipe has nothing to say yet and the client still has time.
        let idle = |result: &std::result::Result<usize, u32>| {
            let empty = *result == Err(ERROR_NO_DATA);
            if empty && start.elapsed() < Duration::from_secs(1) {
                sleep(Duration::from_millis(10));
                return true;
            }
            false
        };
        let message = loop {
            let result = read(handle, &mut buffer);
            if !idle(&result) {
                break match result {
                    Ok(n) if n > 0 => std::str::from_utf8(&buffer[..n]).ok().map(str::to_owned),
                    _ => None,
                };
            }
        };
        // Disconnecting before the client has closed would fail its flush, although the
        // message arrived.
        while idle(&read(handle, &mut [0; 1])) {}
        unsafe {
            DisconnectNamedPipe(handle);
        }
        if until.is_none_or(|end| Instant::now() < end) && message.is_some_and(|text| accept(&text))
        {
            break;
        }
    }
}

#[test]
fn first_instance_accepts_successive_messages() {
    let channel = format!("test-{}", std::process::id());
    let server = bind(&channel).unwrap();
    assert!(bind(&channel).is_err());
    let receiver = std::thread::spawn(move || {
        let mut messages = vec![];
        receive(
            &server,
            Some(Instant::now() + Duration::from_secs(30)),
            |text| {
                messages.push(text.to_owned());
                messages.len() == 50
            },
        );
        messages
    });
    // Many in a row, as a fast receiver once failed a send now and then.
    let sent: Vec<_> = (0..50).map(|n| n.to_string()).collect();
    for message in &sent {
        send(&channel, message).unwrap();
    }
    assert_eq!(receiver.join().unwrap(), sent);
}
