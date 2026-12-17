// The stdio process never opens the credential store or reads the user's files.
use super::Request;
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Write},
    sync::mpsc,
    time::Duration,
};

const LIMIT: usize = 256 * 1024;
const TIMEOUT: Duration = Duration::from_secs(60);
const UNAVAILABLE: &str = "Không kết nối được. Hãy mở Lumus và bật Kết nối AI (MCP).";

fn tools() -> [Value; 5] {
    [
        json!({"name":"list_assignments","description":"List assignments available in Lumus.",
            "inputSchema":{"type":"object","properties":{},"additionalProperties":false}}),
        json!({"name":"get_assignment","description":"Read assignment instructions by ID.",
            "inputSchema":{"type":"object","properties":{"id":{"type":"string"}},"required":["id"],"additionalProperties":false}}),
        json!({"name":"prepare_submission","description":"Request review in Lumus using id, text and suggested filenames only. No submission is sent by this tool. To check status, send only request_id.",
            "inputSchema":{"type":"object","properties":{"id":{"type":"string"},"text":{"type":"string"},"files":{"type":"array","items":{"type":"string"}},"request_id":{"type":"string"}},"additionalProperties":false}}),
        json!({"name":"list_schedule_notices","description":"List the student's weekly classes from the HCMUS Portal timetable and recent class forum notices, to find cancelled lessons, make-up lessons and room changes.",
            "inputSchema":{"type":"object","properties":{},"additionalProperties":false}}),
        json!({"name":"propose_schedule_change","description":"Suggest one lesson change read from a notice. It is only listed in Lumus for the student to accept; nothing changes until they do. kind is off (lesson cancelled that date), makeup (extra lesson, needs start and end as HH:MM) or room (new room; lasting=true when it holds from that date on) or exam (an exam, oral exam, seminar or presentation the lecturer set; needs start as HH:MM and label naming it, such as Vấn đáp or Seminar).",
            "inputSchema":{"type":"object","properties":{"code":{"type":"string"},"kind":{"type":"string","enum":["off","makeup","room","exam"]},"date":{"type":"string","description":"YYYY-MM-DD"},"start":{"type":"string"},"end":{"type":"string"},"room":{"type":"string"},"lasting":{"type":"boolean"},"quote":{"type":"string","description":"The sentence of the notice that says so."},"notice_id":{"type":"string"},"label":{"type":"string"}},"required":["code","kind","date","quote"],"additionalProperties":false}}),
    ]
}

#[derive(PartialEq)]
enum State {
    New,
    Initializing,
    Ready(std::collections::HashSet<String>),
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

fn rpc(
    state: &mut State,
    req: Value,
    forward: impl FnOnce(&str, &Value) -> Value,
) -> Option<Value> {
    let id = &req["id"];
    let method = req["method"].as_str().unwrap_or_default();
    if req["jsonrpc"] != "2.0" || method.is_empty() {
        return Some(error(&Value::Null, -32600, "Invalid Request"));
    }
    if req.get("id").is_none() {
        if method == "notifications/initialized" && *state == State::Initializing {
            *state = State::Ready(Default::default());
        }
        return None;
    }
    if !id.is_string() && !id.is_i64() && !id.is_u64() {
        return Some(error(&Value::Null, -32600, "Invalid id"));
    }
    let invalid = || Some(error(id, -32602, "Invalid parameters"));
    let params = &req["params"];
    let result = match method {
        "ping" => json!({}),
        "initialize" if *state == State::New => {
            let Some(requested) = params["protocolVersion"].as_str() else {
                return invalid();
            };
            let version = match requested {
                "2025-03-26" | "2025-06-18" => requested,
                _ => "2025-11-25",
            };
            *state = State::Initializing;
            json!({"protocolVersion":version,"capabilities":{"tools":{}},"serverInfo":{"name":"lumus","version":env!("CARGO_PKG_VERSION")}})
        }
        _ if !matches!(state, State::Ready(_)) => {
            return Some(error(id, -32002, "Not initialized"));
        }
        "tools/list" => {
            let allowed = forward("tools/list", &json!({}));
            let Some(names) = allowed.as_array() else {
                return Some(error(
                    id,
                    -32000,
                    allowed["error"].as_str().unwrap_or(UNAVAILABLE),
                ));
            };
            let list: Vec<_> = tools()
                .into_iter()
                .filter(|t| names.contains(&t["name"]))
                .collect();
            json!({"tools":list})
        }
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return invalid();
            };
            let empty = json!({});
            let args = params.get("arguments").unwrap_or(&empty);
            if !args.is_object() || !tools().iter().any(|t| t["name"] == name) {
                return invalid();
            }
            if name == "prepare_submission"
                && args.get("request_id").is_none()
                && let State::Ready(ids) = state
            {
                let key = id.to_string();
                if key.len() > 256 || ids.len() >= 4096 || !ids.insert(key) {
                    return Some(error(id, -32600, "Invalid or reused submission request id"));
                }
            }
            let reply = forward(name, args);
            json!({"isError":reply.get("error").is_some(),"content":[{"type":"text","text":reply.to_string()}]})
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

// Consume even an overlong line, without allocating its full length.
fn read_line(input: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    loop {
        let part = input.fill_buf()?;
        if part.is_empty() {
            return Ok((!bytes.is_empty()).then_some(bytes));
        }
        let end = part.iter().position(|b| *b == b'\n');
        let n = end.unwrap_or(part.len());
        if n > LIMIT - bytes.len() {
            input.skip_until(b'\n')?;
            return Ok(Some(Vec::new()));
        }
        bytes.extend_from_slice(&part[..n]);
        input.consume(n + usize::from(end.is_some()));
        if end.is_some() {
            return Ok(Some(bytes));
        }
    }
}

pub fn run() -> crate::Result<()> {
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(|_| UNAVAILABLE)?;
    let session = format!("{:032x}", u128::from_ne_bytes(random));
    let mut state = State::New;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    while let Some(line) = read_line(&mut input).map_err(|_| UNAVAILABLE)? {
        let response = match serde_json::from_slice(&line) {
            Ok(req) => rpc(&mut state, req, |tool, args| {
                let bytes = json!({"session":session,"tool":tool,"args":args}).to_string();
                if bytes.len() > LIMIT {
                    return json!({"error":"Yêu cầu quá dài."});
                }
                transport::call(bytes.as_bytes())
                    .ok()
                    .and_then(|reply| serde_json::from_slice(&reply).ok())
                    .unwrap_or_else(|| json!({"error":UNAVAILABLE}))
            }),
            Err(_) => Some(error(&Value::Null, -32700, "Parse error")),
        };
        if let Some(response) = response {
            writeln!(output, "{response}")
                .and_then(|_| output.flush())
                .map_err(|_| UNAVAILABLE)?;
        }
    }
    Ok(())
}

fn dispatch(bytes: &[u8], send: &mut impl FnMut(Request)) -> crate::Result<Vec<u8>> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Payload {
        session: String,
        tool: String,
        args: Value,
    }
    let Payload {
        session,
        tool,
        args,
    } = serde_json::from_slice(bytes).map_err(|_| UNAVAILABLE)?;
    if session.len() != 32
        || !session.bytes().all(|b| b.is_ascii_hexdigit())
        || !args.is_object()
        || (tool != "tools/list" && !tools().iter().any(|t| t["name"] == tool))
    {
        return Err(UNAVAILABLE);
    }
    let (reply, rx) = mpsc::channel();
    send(Request {
        session,
        tool,
        args,
        reply,
    });
    let value = rx.recv_timeout(TIMEOUT).map_err(|_| UNAVAILABLE)?;
    let data = value.to_string();
    if data.len() > LIMIT {
        return Ok(json!({"error":"Phản hồi quá dài."})
            .to_string()
            .into_bytes());
    }
    Ok(data.into_bytes())
}

pub fn listen(mut send: impl FnMut(Request)) {
    transport::listen(|request| dispatch(request, &mut send))
}

#[cfg(windows)]
mod transport {
    pub use crate::platform::pipe::{mcp_call as call, mcp_listen as listen};
}

#[cfg(unix)]
pub(crate) use transport::remove_sockets;

#[cfg(unix)]
mod transport {
    use super::*;
    use std::{
        fs,
        io::Read,
        net::Shutdown,
        os::{
            fd::AsRawFd,
            unix::{
                fs::{FileTypeExt, MetadataExt},
                net::{UnixListener, UnixStream},
            },
        },
        path::PathBuf,
    };

    #[cfg(target_os = "linux")]
    fn runtime_dir(uid: libc::uid_t) -> PathBuf {
        let dir = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(format!("/run/user/{uid}")));
        // Flatpak instances share only this folder.
        if crate::flatpak() {
            dir.join("app").join(crate::FLATPAK_ID)
        } else {
            dir
        }
    }
    // The per-user temporary folder that macOS keeps private to this account.
    #[cfg(target_os = "macos")]
    fn runtime_dir(_: libc::uid_t) -> PathBuf {
        use std::os::unix::ffi::OsStrExt;
        let mut buf = [0 as libc::c_char; 1024];
        let n =
            unsafe { libc::confstr(libc::_CS_DARWIN_USER_TEMP_DIR, buf.as_mut_ptr(), buf.len()) };
        if n == 0 || n > buf.len() {
            return PathBuf::new();
        }
        let path = unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) };
        PathBuf::from(std::ffi::OsStr::from_bytes(path.to_bytes()))
    }

    fn path() -> crate::Result<PathBuf> {
        let uid = unsafe { libc::geteuid() };
        let dir = runtime_dir(uid);
        let meta = fs::symlink_metadata(&dir).map_err(|_| UNAVAILABLE)?;
        if !dir.is_absolute() || !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o077 != 0 {
            return Err(UNAVAILABLE);
        }
        Ok(dir.join("lumus-mcp.sock"))
    }

    pub(crate) fn remove_sockets(errors: &mut Vec<String>) {
        let Ok(current) = path() else { return };
        for file in [current.with_file_name("courseflow-mcp.sock"), current] {
            if fs::symlink_metadata(&file).is_ok_and(|m| m.file_type().is_socket())
                && fs::remove_file(&file).is_err_and(|e| e.kind() != io::ErrorKind::NotFound)
            {
                errors.push(format!("Không xoá được {}.", file.display()));
            }
        }
    }

    // Only another process running this executable as the same user may use the channel.
    #[cfg(target_os = "linux")]
    fn same_program(stream: &UnixStream) -> crate::Result<()> {
        let mut cred = libc::ucred {
            pid: 0,
            uid: 0,
            gid: 0,
        };
        let mut len = size_of_val(&cred) as libc::socklen_t;
        if unsafe {
            libc::getsockopt(
                stream.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                (&mut cred as *mut libc::ucred).cast(),
                &mut len,
            )
        } != 0
            || len as usize != size_of_val(&cred)
            || cred.uid != unsafe { libc::geteuid() }
        {
            return Err(UNAVAILABLE);
        }
        let me = fs::metadata("/proc/self/exe").map_err(|_| UNAVAILABLE)?;
        let peer = fs::metadata(format!("/proc/{}/exe", cred.pid)).map_err(|_| UNAVAILABLE)?;
        if me.dev() != peer.dev() || me.ino() != peer.ino() {
            return Err(UNAVAILABLE);
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    fn same_program(stream: &UnixStream) -> crate::Result<()> {
        use std::os::unix::ffi::OsStrExt;
        let fd = stream.as_raw_fd();
        let (mut uid, mut gid) = (0, 0);
        let mut pid: libc::pid_t = 0;
        let mut len = size_of_val(&pid) as libc::socklen_t;
        if unsafe { libc::getpeereid(fd, &mut uid, &mut gid) } != 0
            || uid != unsafe { libc::geteuid() }
            || unsafe {
                libc::getsockopt(
                    fd,
                    libc::SOL_LOCAL,
                    libc::LOCAL_PEERPID,
                    (&mut pid as *mut libc::pid_t).cast(),
                    &mut len,
                )
            } != 0
            || len as usize != size_of_val(&pid)
        {
            return Err(UNAVAILABLE);
        }
        let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        let n = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
        if n <= 0 {
            return Err(UNAVAILABLE);
        }
        buf.truncate(n as usize);
        let me = std::env::current_exe()
            .and_then(fs::metadata)
            .map_err(|_| UNAVAILABLE)?;
        let peer = fs::metadata(std::ffi::OsStr::from_bytes(&buf)).map_err(|_| UNAVAILABLE)?;
        if me.dev() != peer.dev() || me.ino() != peer.ino() {
            return Err(UNAVAILABLE);
        }
        Ok(())
    }

    fn check(stream: &UnixStream) -> crate::Result<()> {
        same_program(stream)?;
        stream
            .set_read_timeout(Some(TIMEOUT + Duration::from_secs(2)))
            .map_err(|_| UNAVAILABLE)?;
        stream
            .set_write_timeout(Some(Duration::from_secs(2)))
            .map_err(|_| UNAVAILABLE)
    }
    fn read(stream: &UnixStream) -> crate::Result<Vec<u8>> {
        let mut data = Vec::new();
        stream
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut data)
            .map_err(|_| UNAVAILABLE)?;
        if data.is_empty() || data.len() > LIMIT {
            return Err(UNAVAILABLE);
        }
        Ok(data)
    }
    #[test]
    fn peer_and_frame_limits() {
        let (mut writer, reader) = UnixStream::pair().unwrap();
        check(&reader).unwrap();
        let task = std::thread::spawn(move || writer.write_all(&vec![1; LIMIT + 1]));
        assert!(read(&reader).is_err());
        task.join().unwrap().unwrap();
    }

    pub fn call(input: &[u8]) -> crate::Result<Vec<u8>> {
        let mut stream = UnixStream::connect(path()?).map_err(|_| UNAVAILABLE)?;
        check(&stream)?;
        stream
            .write_all(input)
            .and_then(|_| stream.shutdown(Shutdown::Write))
            .map_err(|_| UNAVAILABLE)?;
        read(&stream)
    }
    pub fn listen(mut respond: impl FnMut(&[u8]) -> crate::Result<Vec<u8>>) {
        let Ok(path) = path() else { return };
        if let Ok(meta) = fs::symlink_metadata(&path) {
            if !meta.file_type().is_socket()
                || !matches!(UnixStream::connect(&path),Err(e) if e.kind()==io::ErrorKind::ConnectionRefused)
            {
                return;
            }
            if fs::remove_file(&path).is_err() {
                return;
            }
        }
        let Ok(listener) = UnixListener::bind(path) else {
            return;
        };
        for mut stream in listener.incoming().flatten() {
            if check(&stream).is_ok()
                && stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .is_ok()
                && let Ok(input) = read(&stream)
                && let Ok(reply) = respond(&input)
            {
                let _ = stream.write_all(&reply);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handshake_and_authorized_discovery() {
        let mut state = State::New;
        let call = json!({"jsonrpc":"2.0","id":1,"method":"tools/list"});
        assert!(
            rpc(&mut state, call.clone(), |_, _| unreachable!())
                .unwrap()
                .get("error")
                .is_some()
        );
        let init = json!({"jsonrpc":"2.0","id":"i","method":"initialize","params":{"protocolVersion":"2025-11-25"}});
        assert_eq!(
            rpc(&mut state, init, |_, _| unreachable!()).unwrap()["result"]["protocolVersion"],
            "2025-11-25"
        );
        assert!(
            rpc(
                &mut state,
                json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
                |_, _| unreachable!()
            )
            .is_none()
        );
        let list = rpc(&mut state, call, |name, _| {
            assert_eq!(name, "tools/list");
            json!(["list_assignments"])
        })
        .unwrap();
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 1);
        let submit =
            json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"submit"}});
        assert_eq!(
            rpc(&mut state, submit, |_, _| unreachable!()).unwrap()["error"]["code"],
            -32602
        );
    }

    #[test]
    fn replay_does_not_reopen_confirmation() {
        let mut state = State::Ready(Default::default());
        let call = json!({"jsonrpc":"2.0","id":42,"method":"tools/call","params":{"name":"prepare_submission","arguments":{"id":"a"}}});
        rpc(&mut state, call.clone(), |_, _| json!({"status":"pending"}));
        let repeated = rpc(&mut state, call, |_, _| unreachable!()).unwrap();
        assert_eq!(repeated["error"]["code"], -32600);
    }

    #[test]
    fn bounded_lines_recover_at_next_request() {
        let mut input = std::io::Cursor::new(format!("{}\n{{}}\n", "x".repeat(LIMIT + 1)));
        assert!(read_line(&mut input).unwrap().unwrap().is_empty());
        assert_eq!(read_line(&mut input).unwrap().unwrap(), b"{}");
        assert!(read_line(&mut input).unwrap().is_none());
    }

    #[test]
    fn ipc_preserves_payload_and_rejects_invalid_sessions() {
        let mut count = 0;
        let mut send = |r: super::super::Request| {
            assert_eq!(r.tool, "get_assignment");
            assert_eq!(r.args["id"], "test");
            r.reply.send(json!({"ok":true})).unwrap();
            count += 1;
        };
        let mut data = json!({"session":"short","tool":"get_assignment","args":{"id":"test"}});
        assert!(dispatch(&serde_json::to_vec(&data).unwrap(), &mut send).is_err());
        data["session"] = json!("0".repeat(32));
        let reply = dispatch(&serde_json::to_vec(&data).unwrap(), &mut send).unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&reply).unwrap()["ok"], true);
        assert_eq!(count, 1);
    }
}
