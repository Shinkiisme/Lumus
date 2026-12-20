pub mod bridge;
use crate::{Result, Site, agenda, platform};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    sync::{Arc, Mutex, mpsc::Sender},
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct Request {
    pub tool: String,
    pub args: Value,
    pub session: String,
    pub reply: Sender<Value>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gated_tools() {
        let mut p = Permissions {
            prepare: true,
            ..Default::default()
        };
        assert!(!p.allows("prepare_submission"));
        p.enabled = true;
        assert!(p.allows("prepare_submission"));
        assert!(!p.allows("get_assignment"));
        assert!(!p.allows("submit"));
        assert!(!p.allows("propose_schedule_change"));
        p.schedule = true;
        assert!(p.allows("list_schedule_notices") && p.allows("propose_schedule_change"));
        // Settings saved before the schedule permission existed still load.
        let old: Permissions =
            serde_json::from_str(r#"{"enabled":true,"list":true,"details":false,"prepare":false}"#)
                .unwrap();
        assert!(!old.schedule);
    }
    #[test]
    fn filter_links_and_bind_assignment_ids() {
        assert_eq!(
            clean("Đề https://example.invalid/?token=private"),
            "Đề [liên kết đã ẩn]"
        );
        let [a, b, _] = crate::SITES;
        assert_ne!(assignment_id(a, 1, 5), assignment_id(a, 2, 5));
        assert_ne!(assignment_id(a, 1, 5), assignment_id(b, 1, 5));
    }
    #[test]
    fn expired_or_cancelled_cannot_be_reused() {
        let t = Ticket {
            generation: epoch(),
            site: crate::SITES[0],
            account: 1,
            session: "client".into(),
            id: "request".into(),
            expires: Instant::now(),
            state: Arc::new(Mutex::new("pending".into())),
            always_valid: false,
        };
        assert!(!t.valid());
        assert_eq!(t.result()["status"], "expired");
        t.finish("submitted");
        assert_eq!(t.result()["status"], "expired");
    }
    #[test]
    fn proposal_only_opens_review_and_returns_a_ticket() {
        let mut server = Server::default();
        let input = proposal(json!({"id":"a","text":"Đọc thử","files":["Lab.pdf"]})).unwrap();
        let mut incoming = None;
        let reply = server
            .prepare(
                (crate::SITES[0], 4),
                10,
                &input,
                "client",
                epoch(),
                &mut |r| {
                    incoming = Some(r);
                    true
                },
            )
            .unwrap();
        assert_eq!(reply["status"], "pending");
        let request = incoming.unwrap();
        assert_eq!(request.files, ["Lab.pdf"]);
        assert_eq!(request.text, "Đọc thử");
        assert_eq!(request.ticket.account, 10);
        assert!(reply.get("text").is_none());
        request.ticket.finish("cancelled");
        assert_eq!(server.last.unwrap().result()["status"], "cancelled");
    }
    #[test]
    fn reject_path_and_auto_approval() {
        for args in [
            json!({"id":"a","files":["../b"]}),
            json!({"id":"a","files":["C:\\a"]}),
            json!({"id":"a","confirmed":true}),
        ] {
            assert!(proposal(args).is_err());
        }
    }
}

static EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn epoch() -> u64 {
    EPOCH.load(std::sync::atomic::Ordering::SeqCst)
}
pub const TOOLS: [&str; 5] = [
    "list_assignments",
    "get_assignment",
    "prepare_submission",
    "list_schedule_notices",
    "propose_schedule_change",
];
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Permissions {
    pub enabled: bool,
    pub list: bool,
    pub details: bool,
    pub prepare: bool,
    // Read class notices and the timetable, and suggest lesson changes for the student to accept.
    #[serde(default)]
    pub schedule: bool,
}
impl Permissions {
    pub fn load() -> Self {
        std::fs::read(platform::config_dir().join("mcp.json"))
            .ok()
            .and_then(|s| serde_json::from_slice(&s).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) -> Result<()> {
        let dir = platform::config_dir();
        std::fs::create_dir_all(&dir).map_err(|_| "Chưa tạo được thư mục cấu hình của Lumus.")?;
        crate::reminders::save(
            &dir.join("mcp.json"),
            &serde_json::to_vec(self).map_err(|_| "Chưa lưu được quyền kết nối AI.")?,
        )?;
        EPOCH.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }
    fn allows(self, tool: &str) -> bool {
        self.enabled
            && match tool {
                "list_assignments" => self.list,
                "get_assignment" => self.details,
                "prepare_submission" => self.prepare,
                "list_schedule_notices" | "propose_schedule_change" => self.schedule,
                _ => false,
            }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    id: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    files: Vec<String>,
}
fn proposal(args: Value) -> Result<Proposal> {
    let input: Proposal = serde_json::from_value(args).map_err(|_| "Yêu cầu không hợp lệ.")?;
    if input.id.is_empty()
        || input.files.len() > 100
        || input.files.iter().any(|f| {
            f.trim().is_empty()
                || f.len() > 255
                || matches!(f.as_str(), "." | "..")
                || f.contains(['/', '\\', ':'])
                || f.chars().any(char::is_control)
        })
        || input.text.contains('\0')
    {
        return Err("Chỉ cho phép tên tệp, không dùng đường dẫn.");
    }
    Ok(input)
}
#[derive(Clone)]
pub struct Ticket {
    pub account: u64,
    generation: u64,
    site: Site,
    id: String,
    session: String,
    expires: Instant,
    state: Arc<Mutex<String>>,
    #[cfg(test)]
    always_valid: bool,
}
impl std::fmt::Debug for Ticket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Ticket")
    }
}
impl Ticket {
    pub fn valid(&self) -> bool {
        #[cfg(test)]
        if self.always_valid {
            return self.state.lock().is_ok_and(|s| *s == "pending");
        }
        self.generation == epoch()
            && Instant::now() < self.expires
            && Permissions::load().allows(TOOLS[2])
            && enabled_sites().contains(&self.site)
            && self.state.lock().is_ok_and(|s| *s == "pending")
    }
    pub fn finish(&self, status: &str) {
        if let Ok(mut s) = self.state.lock()
            && *s == "pending"
        {
            *s = status.to_owned()
        }
    }
    fn result(&self) -> Value {
        if Instant::now() >= self.expires {
            self.finish("expired");
        }
        json!({"request_id":self.id,"status":self.state.lock().map(|s|s.clone()).unwrap_or_default()})
    }
}
#[cfg(test)]
pub(crate) fn test_ticket(site: Site, account: u64, state: Arc<Mutex<String>>) -> Ticket {
    Ticket {
        account,
        generation: epoch(),
        site,
        id: "test".into(),
        session: "test".into(),
        expires: Instant::now() + std::time::Duration::from_secs(60),
        state,
        always_valid: true,
    }
}
#[derive(Clone)]
pub struct Incoming {
    pub key: (Site, u64),
    pub text: String,
    pub files: Vec<String>,
    pub ticket: Ticket,
}
impl std::fmt::Debug for Incoming {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AI request")
    }
}
fn enabled_sites() -> Vec<Site> {
    crate::synced_sites(&crate::Studies::saved(), &crate::saved_off())
}
fn clean(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            if w.contains("://") || w.to_ascii_lowercase().contains("token=") {
                "[liên kết đã ẩn]"
            } else {
                w
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
fn assignment_id(site: Site, user: u64, id: u64) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(format!("{}:{user}:{id}", site.key)))
}
fn assignments(site: Site, with_status: bool) -> Result<(u64, Vec<agenda::Item>)> {
    let token = crate::login::saved(site)?.ok_or("Chưa kết nối Courses trong Lumus.")?;
    let client = crate::client_with_timeout(Duration::from_secs(6))?;
    let info = crate::request(site, &client, &token, crate::INFO, None)?;
    crate::check(&info)?;
    let user = crate::account(&info)?;
    let data = crate::request(site, &client, &token, crate::LIST, None)?;
    crate::check(&data)?;
    let mut items = agenda::parse(site, &data)?;
    items.retain(|i| i.due > chrono::Local::now().naive_local());
    // Bound lookups to keep the stdio response within the bridge timeout.
    if with_status {
        let start = Instant::now();
        for item in items
            .iter_mut()
            .filter(|i| i.status == agenda::Status::Pending)
            .take(16)
        {
            if start.elapsed() >= Duration::from_secs(7) || !Permissions::load().allows(TOOLS[0]) {
                break;
            }
            let Ok(value) = crate::request(site, &client, &token, crate::STATUS, Some(item.id))
            else {
                break;
            };
            if crate::check(&value).is_ok() {
                item.status = agenda::status(&value, item.team);
            }
        }
    }
    if crate::login::saved(site)?.as_ref() != Some(&token) {
        return Err("Tài khoản đã thay đổi.");
    }
    Ok((user, items))
}

#[derive(Default)]
struct Server {
    last: Option<Ticket>,
}
impl Server {
    fn prepare(
        &mut self,
        key: (Site, u64),
        user: u64,
        input: &Proposal,
        session: &str,
        generation: u64,
        send: &mut impl FnMut(Incoming) -> bool,
    ) -> Result<Value> {
        if self.last.as_ref().is_some_and(Ticket::valid) {
            return Err("Đang chờ duyệt yêu cầu trước.");
        }
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).map_err(|_| "Không tạo được mã.")?;
        let ticket = Ticket {
            account: user,
            generation,
            site: key.0,
            id: format!("{:032x}", u128::from_le_bytes(random)),
            session: session.to_owned(),
            expires: Instant::now() + Duration::from_secs(300),
            state: Arc::new(Mutex::new("pending".into())),
            #[cfg(test)]
            always_valid: false,
        };
        if !send(Incoming {
            key,
            text: input.text.clone(),
            files: input.files.clone(),
            ticket: ticket.clone(),
        }) {
            return Err("Lumus đang bận. Thử lại sau ít giây.");
        }
        self.last = Some(ticket.clone());
        Ok(ticket.result())
    }
    fn dispatch(
        &mut self,
        req: &Request,
        send: &mut impl FnMut(Incoming) -> bool,
    ) -> Result<Value> {
        let generation = epoch();
        let p = Permissions::load();
        let tool = req.tool.as_str();
        if tool == "tools/list" {
            return Ok(json!(
                TOOLS
                    .into_iter()
                    .filter(|t| p.allows(t))
                    .collect::<Vec<_>>()
            ));
        }
        if !p.allows(tool) {
            return Err("Chưa cấp quyền trong Cài đặt → Kết nối AI.");
        }
        let args = req.args.as_object().ok_or("Thiếu tham số.")?;
        if tool == TOOLS[3] || tool == TOOLS[4] {
            return schedule(tool, &req.args);
        }
        if tool == TOOLS[2]
            && args.len() == 1
            && let Some(id) = args.get("request_id")
        {
            return self
                .last
                .as_ref()
                .filter(|t| t.session == req.session && id == &t.id)
                .map(Ticket::result)
                .ok_or("Không tìm thấy yêu cầu.");
        }
        let input = match tool {
            "list_assignments" if args.is_empty() => None,
            "get_assignment" if args.len() == 1 && args.contains_key("id") => {
                Some(proposal(req.args.clone())?)
            }
            "prepare_submission" => Some(proposal(req.args.clone())?),
            _ => return Err("Tham số không hợp lệ."),
        };
        let mut list = Vec::new();
        let mut available = false;
        let mut unavailable = vec![];
        let sites = enabled_sites();
        let fetched = crate::across_sites(&sites, |site| assignments(site, input.is_none()));
        for (site, result) in sites.into_iter().zip(fetched) {
            let Ok((user, items)) = result else {
                unavailable.push(site.name);
                continue;
            };
            available = true;
            if generation != epoch()
                || !Permissions::load().allows(tool)
                || !enabled_sites().contains(&site)
            {
                return Err("Quyền truy cập đã thay đổi.");
            }
            for item in items {
                let id = assignment_id(site, user, item.id);
                if let Some(input) = &input {
                    if input.id != id {
                        continue;
                    }
                    if tool == TOOLS[1] {
                        return Ok(json!({"id":id,"description":clean(&item.description)}));
                    }
                    return self.prepare(item.key(), user, input, &req.session, generation, send);
                }
                list.push(json!({"id":id,"site":site.name,"course":clean(&item.course),"title":clean(&item.title),"due":item.due.to_string(),"status":item.status.label().1}));
            }
        }
        if generation != epoch() {
            return Err("Quyền truy cập đã thay đổi.");
        }
        if !available {
            return Err("Chưa lấy được dữ liệu từ Courses.");
        }
        if input.is_some() {
            return Err("Không tìm thấy bài trong tài khoản hiện tại.");
        }
        Ok(json!({"assignments":list,"unavailable_sites":unavailable}))
    }
}
// A lesson change suggested by the assistant. Lumus only lists it for the student to accept.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LessonChange {
    pub code: String,
    // "off", "makeup", "room" or "exam".
    pub kind: String,
    // YYYY-MM-DD.
    pub date: String,
    #[serde(default)]
    pub start: String,
    #[serde(default)]
    pub end: String,
    #[serde(default)]
    pub room: String,
    #[serde(default)]
    pub lasting: bool,
    pub quote: String,
    #[serde(default)]
    pub notice_id: String,
    // For an exam: "Vấn đáp", "Seminar" and the like.
    #[serde(default)]
    pub label: String,
}
pub const PROPOSALS: &str = "lesson-proposals.json";

fn notice_id(link: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(link))[..16].to_owned()
}
fn schedule(tool: &str, args: &Value) -> Result<Value> {
    let portal: Value =
        std::fs::read(platform::data_dir().join(crate::Studies::saved().portal_file()))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
    let classes = portal["classes"].as_array().cloned().unwrap_or_default();
    if classes.is_empty() {
        return Err("Chưa lấy thời khoá biểu từ Portal trong Lumus.");
    }
    let notices: Vec<_> = crate::reminders::recent()
        .into_iter()
        .filter(|n| {
            matches!(
                n.1.as_str(),
                crate::reminders::FORUM_NEW | crate::reminders::FORUM_EDIT
            )
        })
        .take(30)
        .collect();
    if tool == TOOLS[3] {
        if args.as_object().is_none_or(|a| !a.is_empty()) {
            return Err("Tham số không hợp lệ.");
        }
        let classes: Vec<_> = classes
            .iter()
            .map(|c| json!({"code":c["code"],"name":c["name"],"group":c["group"],"weekday_from_monday":c["day"],"start":c["start"],"end":c["end"],"room":c["room"],"from":c["from"],"until":c["until"]}))
            .collect();
        let notices: Vec<_> = notices
            .iter()
            .map(|(at, _, body, link, content)| {
                let text: String = content.chars().take(2000).collect();
                json!({"notice_id":notice_id(link),"posted":chrono::DateTime::from_timestamp(*at, 0).map(|t| t.to_rfc3339()),"title":clean(body),"text":clean(&text)})
            })
            .collect();
        return Ok(json!({"classes":classes,"notices":notices}));
    }
    let change: LessonChange =
        serde_json::from_value(args.clone()).map_err(|_| "Tham số không hợp lệ.")?;
    let time = |s: &str| chrono::NaiveTime::parse_from_str(s, "%H:%M").ok();
    let link = notices
        .iter()
        .find(|n| !change.notice_id.is_empty() && notice_id(&n.3) == change.notice_id)
        .map(|n| n.3.clone());
    let valid = classes.iter().any(|c| c["code"] == change.code.as_str())
        && chrono::NaiveDate::parse_from_str(&change.date, "%Y-%m-%d").is_ok()
        && change.room.chars().count() <= 24
        && !change.room.chars().any(char::is_control)
        && !change.quote.trim().is_empty()
        && change.quote.chars().count() <= 400
        && (change.notice_id.is_empty() || link.is_some())
        && match change.kind.as_str() {
            "off" => true,
            "room" => !change.room.trim().is_empty(),
            "makeup" => {
                matches!((time(&change.start), time(&change.end)), (Some(a), Some(b)) if a < b)
            }
            "exam" => {
                time(&change.start).is_some()
                    && !change.label.trim().is_empty()
                    && change.label.chars().count() <= 30
                    && !change.label.chars().any(char::is_control)
            }
            _ => false,
        };
    if !valid {
        return Err(
            "Đề xuất không hợp lệ: cần mã môn có trong thời khoá biểu, ngày YYYY-MM-DD, loại off/makeup/room, trích dẫn, và giờ HH:MM cho buổi học bù.",
        );
    }
    let path = platform::data_dir().join(PROPOSALS);
    let mut list: Vec<(LessonChange, String)> = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    if list.len() >= 50 {
        return Err("Đã có nhiều đề xuất chờ xác nhận trong Lumus.");
    }
    list.push((change, link.unwrap_or_default()));
    crate::reminders::save(
        &path,
        &serde_json::to_vec(&list).map_err(|_| "Không lưu được đề xuất.")?,
    )?;
    Ok(
        json!({"status":"pending","message":"Đã gửi vào Lumus. Sinh viên xác nhận ở trang Hôm nay."}),
    )
}
pub fn listen(mut send: impl FnMut(Incoming) -> bool) {
    let mut server = Server::default();
    bridge::listen(move |req| {
        let value = server
            .dispatch(&req, &mut send)
            .unwrap_or_else(|error| json!({"error":error}));
        let _ = req.reply.send(value);
    })
}
