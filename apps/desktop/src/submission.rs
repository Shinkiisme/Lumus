use crate::{Result, Site, agenda::Status};
use sha2::{Digest, Sha256};
use std::{borrow::Cow, path::PathBuf, sync::Arc};
// Explicit path: Android includes this file with #[path], which looks beside it.
#[path = "submission/archive.rs"]
mod archive;
#[path = "submission/groups.rs"]
mod groups;
#[path = "submission/moodle.rs"]
mod moodle;
pub(crate) use groups::clear_groups;
#[cfg(lumus_mobile)]
pub use moodle::{WebLoginStatus, clear_all_web_sessions, verify_android_web_session};
pub use moodle::{clear_web_session, inspect, invalidate_web_cache};
#[cfg(not(lumus_mobile))]
pub use moodle::{keep_alive_web_sessions, web_login};
#[cfg(lumus_mobile)]
#[path = "../../android/core/src/book/submit.rs"]
pub(crate) mod mobile;

const INVALID: &str = "Lumus chưa đọc được bài này. Hãy mở bài trên Courses để nộp.";
const CHANGED: &str =
    "Bài hoặc tệp vừa thay đổi, hoặc bạn đã bị đăng xuất. Hãy mở lại bài rồi nộp lại.";
const LIMIT: u64 = 128 * 1024 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FitNhomKind {
    Solo,
    Group,
}
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FitNhomMember {
    pub id: u64,
    pub label: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preset {
    pub kind: FitNhomKind,
    pub members: Vec<u64>,
    pub missing: usize,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FitNhom {
    pub preset: Option<Preset>,
    pub options: Vec<FitNhomMember>,
    pub selected_kind: Option<FitNhomKind>,
    pub selected_members: Vec<u64>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct WebForm {
    pub url: String,
    pub fitnhom: bool,
    pub needs_web_login: bool,
}
#[derive(Clone, Debug)]
struct WebPost {
    cmid: u64,
    action_url: String,
    sesskey: String,
    lastmodified: i64,
    expanded: Option<String>,
    form_draft_itemid: Option<u64>,
    onlinetext_itemid: Option<u64>,
    has_statement: bool,
    has_fitnhom: bool,
    submit_label: String,
}
impl PartialEq for WebPost {
    // Only ephemeral per-GET tokens are ignored; lastmodified guards against concurrent saves.
    fn eq(&self, other: &Self) -> bool {
        self.cmid == other.cmid
            && self.action_url == other.action_url
            && self.lastmodified == other.lastmodified
            && self.has_statement == other.has_statement
            && self.has_fitnhom == other.has_fitnhom
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub web_form: Option<WebForm>,
    pub fitnhom: Option<FitNhom>,
    course: Option<u64>,
    pub account: u64,
    pub status: Status,
    pub group: Option<u64>,
    pub draft_enabled: bool,
    pub statement: Option<String>,
    pub text: Option<String>,
    pub files: Vec<String>,
    pub max_files: usize,
    pub max_bytes: u64,
    pub extensions: String,
    pub allow_text: bool,
    pub max_words: usize,
    pub due: i64,
    site: Site,
    id: u64,
    mock: bool,
    web_editable: Option<bool>,
    web_post: Option<WebPost>,
    token_hash: [u8; 32],
    edit: bool,
    submit: bool,
    attempt: u64,
    policy: Vec<u8>,
    version: Vec<u8>,
    pending: Vec<u64>,
    remote: Vec<Remote>,
    raw_text: Option<(String, u64)>,
}
impl Snapshot {
    pub fn can_edit(&self) -> bool {
        self.edit
    }
    pub fn can_submit(&self) -> bool {
        self.edit || (self.submit && self.status == Status::Draft)
    }
    pub fn attempt_key(&self) -> (Site, u64, u64, Option<u64>, u64) {
        (self.site, self.id, self.account, self.group, self.attempt)
    }
}
#[derive(Clone, Debug, PartialEq)]
struct Remote {
    url: String,
    size: u64,
}
pub fn mock(site: Site, id: u64) -> Snapshot {
    Snapshot {
        web_form: None,
        fitnhom: None,
        course: None,
        site,
        id,
        account: 0,
        status: Status::Open,
        group: None,
        draft_enabled: true,
        statement: None,
        text: None,
        files: vec![],
        max_files: 5,
        max_bytes: 20 * 1024 * 1024,
        extensions: String::new(),
        allow_text: true,
        max_words: 0,
        due: 0,
        mock: true,
        web_editable: Some(true),
        web_post: None,
        token_hash: [0; 32],
        edit: true,
        submit: true,
        attempt: 0,
        policy: vec![],
        version: vec![],
        pending: vec![],
        remote: vec![],
        raw_text: None,
    }
}
#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub text: String,
    pub add: Vec<PathBuf>,
    pub remove: Vec<String>,
    pub save_draft: bool,
    pub fitnhom_kind: Option<FitNhomKind>,
    pub fitnhom_members: Vec<u64>,
}
pub(crate) fn normalized_members(kind: Option<FitNhomKind>, members: &[u64]) -> Vec<u64> {
    if kind != Some(FitNhomKind::Group) {
        return Vec::new();
    }
    let mut out = members.to_vec();
    out.sort_unstable();
    out.dedup();
    out
}
#[derive(Clone, Debug, Default)]
pub struct Consent {
    pub confirmed: bool,
    pub group: bool,
    pub overwrite: bool,
    pub statement: bool,
}
#[derive(Clone, Debug)]
pub struct Review {
    pub overwrites: bool,
    pub sizes: Vec<u64>,
    snap: Snapshot,
    draft: Draft,
    bytes: Vec<Arc<Vec<u8>>>,
    changed: bool,
}
pub struct Approved(Review);
#[derive(Clone, Debug)]
pub struct Outcome {
    pub waiting_team: bool,
    pub status: Option<Status>,
    pub message: &'static str,
}
impl Review {
    pub fn checklist(&self, text: &str) -> Vec<String> {
        let mut names: Vec<_> = self
            .snap
            .files
            .iter()
            .filter(|n| !self.draft.remove.contains(n))
            .cloned()
            .collect();
        let mut unchecked = names
            .iter()
            .any(|n| n.to_ascii_lowercase().ends_with(".zip"));
        names.extend(
            self.draft
                .add
                .iter()
                .filter_map(|p| name(p).ok().map(str::to_owned)),
        );
        let mut budget = 2000usize;
        for (path, bytes) in self.draft.add.iter().zip(&self.bytes) {
            if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
            {
                match archive::names(bytes) {
                    Some(entries) if entries.len() <= budget => {
                        budget -= entries.len();
                        names.extend(entries);
                    }
                    _ => unchecked = true,
                }
            }
        }
        let mut rows = crate::intelligence::checklist(text, &names);
        if unchecked && !rows.is_empty() {
            rows.push(
                "Chưa kiểm tra được toàn bộ tệp ZIP. Hãy xem lại nội dung trước khi gửi."
                    .to_owned(),
            );
        }
        rows
    }
    pub fn approve(self, c: Consent) -> Result<Approved> {
        if !c.confirmed
            || self.snap.group.is_some() && !c.group
            || self.overwrites && !c.overwrite
            || self.snap.statement.is_some() && !c.statement
        {
            return Err("Hãy đánh dấu đủ các ô xác nhận trước khi nộp.");
        }
        Ok(Approved(self))
    }
}
fn name(path: &std::path::Path) -> Result<&str> {
    let n = path.file_name().and_then(|n| n.to_str()).ok_or(INVALID)?;
    if n.contains(['/', '\\', '"', ':']) || n.chars().any(char::is_control) || n.trim() != n {
        return Err("Tên tệp này không dùng được. Hãy đổi tên tệp rồi chọn lại.");
    }
    Ok(n)
}
fn local(path: &std::path::Path, limit: u64) -> Result<Vec<u8>> {
    use std::io::Read;
    if !path.is_absolute() || !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err("Chỉ chọn được tệp trên máy, không chọn được thư mục.");
    }
    let f = std::fs::File::open(path)
        .map_err(|_| "Không mở được tệp. Kiểm tra tệp còn ở đúng chỗ rồi chọn lại.")?;
    if !f
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() > 0 && m.len() <= limit)
    {
        return Err("Tệp trống hoặc quá nặng để nộp.");
    }
    let mut buf = Vec::new();
    f.take(limit + 1)
        .read_to_end(&mut buf)
        .map_err(|_| "Không đọc được tệp. Hãy đóng tệp ở ứng dụng khác rồi chọn lại.")?;
    if buf.is_empty() || buf.len() as u64 > limit {
        return Err(CHANGED);
    }
    Ok(buf)
}
pub fn review(mut s: Snapshot, mut d: Draft) -> Result<Review> {
    // Local suggestions are never part of the Moodle snapshot checked before upload.
    if let Some(f) = &mut s.fitnhom {
        f.preset = None;
    }
    if s.web_form.is_some()
        || d.save_draft && !s.draft_enabled
        || !s.allow_text && !d.text.is_empty()
    {
        return Err(INVALID);
    }
    d.fitnhom_members = normalized_members(d.fitnhom_kind, &d.fitnhom_members);
    if let Some(f) = &s.fitnhom {
        let Some(kind) = d.fitnhom_kind else {
            return Err("Hãy chọn em làm một mình hoặc bài nhóm.");
        };
        if kind == FitNhomKind::Group {
            if d.fitnhom_members.is_empty() {
                return Err("Hãy chọn ít nhất một bạn cùng làm cho bài nhóm.");
            }
            if d.fitnhom_members
                .iter()
                .any(|id| !f.options.iter().any(|m| m.id == *id))
            {
                return Err(INVALID);
            }
        }
    } else if d.fitnhom_kind.is_some() || !d.fitnhom_members.is_empty() {
        return Err(INVALID);
    }
    if s.max_words > 0 && d.text.split_whitespace().count() > s.max_words {
        return Err("Bài viết dài quá số từ cho phép. Hãy rút ngắn lại.");
    }
    if d.text.contains('\0') || d.remove.iter().any(|n| !s.files.contains(n)) {
        return Err(INVALID);
    }
    let mut names: Vec<_> = s
        .files
        .iter()
        .filter(|n| !d.remove.contains(n))
        .map(|n| n.to_lowercase())
        .collect();
    if names.len() + d.add.len() > s.max_files {
        return Err("Bài nhận không quá số tệp cho phép. Hãy bỏ bớt tệp.");
    }
    if names.is_empty() && d.add.is_empty() && d.text.trim().is_empty() {
        return Err("Chưa có gì để nộp. Hãy thêm tệp hoặc viết bài trước.");
    }
    let fitnhom_changed = s.fitnhom.as_ref().is_some_and(|f| {
        d.fitnhom_kind != f.selected_kind || d.fitnhom_members != f.selected_members
    });
    let changed = d.text != s.text.as_deref().unwrap_or("")
        || !d.add.is_empty()
        || !d.remove.is_empty()
        || fitnhom_changed;
    if (changed && !s.edit)
        || (!changed && (d.save_draft || !s.submit || s.status != Status::Draft))
    {
        return Err("Bài này không cho sửa theo cách đó. Hãy mở bài trên Courses để xem.");
    }
    let mut bytes = vec![];
    let mut sizes = vec![];
    let mut remaining = LIMIT;
    for (old, meta) in s.files.iter().zip(&s.remote) {
        if !d.remove.contains(old) {
            remaining = remaining
                .checked_sub(meta.size)
                .ok_or("Các tệp cộng lại nặng quá 128 MB. Hãy bỏ bớt tệp.")?;
        }
    }
    for path in &d.add {
        let n = name(path)?.to_lowercase();
        if names.contains(&n) {
            return Err("Đã có tệp trùng tên. Muốn thay thì hãy bỏ tệp cũ trước.");
        }
        if !allows_extension(&s.extensions, &n) {
            return Err("Bài này không nhận loại tệp đó. Xem yêu cầu của bài trên Courses.");
        }
        names.push(n);
        let b = local(
            path,
            if s.max_bytes == 0 {
                remaining
            } else {
                remaining.min(s.max_bytes)
            },
        )?;
        sizes.push(b.len() as u64);
        remaining -= b.len() as u64;
        bytes.push(Arc::new(b));
    }
    let overwrites = changed
        && (!s.files.is_empty()
            || s.text.is_some()
            || matches!(s.status, Status::Draft | Status::Submitted));
    Ok(Review {
        snap: s,
        draft: d,
        bytes,
        sizes,
        overwrites,
        changed,
    })
}
fn result_for(orig: &Snapshot, final_snap: &Snapshot) -> Outcome {
    if orig.fitnhom.is_some()
        && final_snap.fitnhom.is_none()
        && final_snap.web_editable == Some(false)
        && final_snap.status == Status::Submitted
    {
        return Outcome {
            waiting_team: false,
            status: Some(Status::Submitted),
            message: "Courses đã nhận bài nộp của bạn, nhưng bài đã khoá chỉnh sửa nên Lumus không đọc lại được danh sách thành viên nhóm. Hãy kiểm tra trên Courses nếu cần.",
        };
    }
    result(final_snap.status)
}
fn error(message: &'static str) -> Outcome {
    Outcome {
        waiting_team: false,
        status: None,
        message,
    }
}
fn waiting(s: &Snapshot) -> bool {
    s.status == Status::Draft
        && s.group.is_some()
        && !s.pending.is_empty()
        && !s.pending.contains(&s.account)
}
fn team_result() -> Outcome {
    Outcome {
        waiting_team: true,
        status: Some(Status::Draft),
        message: "Phần của bạn đã xong. Bài sẽ nộp khi các thành viên khác xác nhận.",
    }
}
pub fn verify(s: Snapshot) -> Outcome {
    if s.mock {
        return error("Đây là bài mẫu nên chưa gửi gì lên Courses.");
    }
    match moodle::read(s.site, s.id) {
        Ok(now)
            if s.web_form.is_some()
                && s.account == now.account
                && s.site == now.site
                && s.id == now.id =>
        {
            let mut out = result(now.status);
            if s.status == Status::Submitted && now.status == Status::Submitted {
                out.message =
                    "Courses đã có bài nộp. Mở lại bài để xem đó có phải bản mới nhất không.";
            }
            out
        }
        Ok(now) if same(&s, &now) => {
            if waiting(&now) {
                team_result()
            } else {
                Outcome {
                    status: Some(now.status),
                    waiting_team: false,
                    message: match now.status {
                        Status::Submitted => {
                            "Courses đã có bài nộp. Mở bài để xem đó có phải bản mới nhất không."
                        }
                        Status::Draft => "Courses đang có bản nháp. Xem lại nội dung rồi hãy nộp.",
                        _ => "Courses chưa nhận bài nộp nào.",
                    },
                }
            }
        }
        _ => error("Lumus chưa kiểm tra được. Hãy mở bài trên Courses để xem."),
    }
}
fn same(a: &Snapshot, b: &Snapshot) -> bool {
    b.web_form.is_none()
        && a.site == b.site
        && a.id == b.id
        && a.account == b.account
        && a.course == b.course
        && a.group == b.group
        && a.attempt == b.attempt
}
pub fn send(Approved(r): Approved, valid: impl Fn() -> bool) -> Outcome {
    if r.snap.mock {
        return error("Xong phần thử. Chưa có gì được gửi lên Courses.");
    }
    match moodle::Session::new(r.snap.site, r.snap.id) {
        Ok(api) => {
            let outcome = run(&api, &r, &valid);
            if outcome.status.is_some() && r.snap.fitnhom.is_some() {
                let _ = groups::remember(&r, || valid() && api.token_valid());
            }
            outcome
        }
        Err(e) => error(e),
    }
}
pub(crate) fn allows_extension(extensions: &str, filename_lower: &str) -> bool {
    if extensions.trim().is_empty() {
        return true;
    }
    let filename_lower = filename_lower.to_ascii_lowercase();
    extensions.split([',', ' ', ';']).any(|raw| {
        let token = raw.trim().to_ascii_lowercase();
        if token.is_empty() {
            return false;
        }
        if matches!(token.as_str(), "*" | "*.*" | "all" | "any") {
            return true;
        }
        for ext in filetype_extensions(&token) {
            if filename_lower.ends_with(&format!(".{ext}")) {
                return true;
            }
        }
        let ext = token
            .strip_prefix("*.")
            .or_else(|| token.strip_prefix('.'))
            .unwrap_or(&token);
        !ext.is_empty() && !ext.contains('/') && filename_lower.ends_with(&format!(".{ext}"))
    })
}

#[cfg(any(not(lumus_mobile), test))]
pub(crate) fn dialog_extensions(extensions: &str) -> Vec<String> {
    if extensions.trim().is_empty() {
        return vec![];
    }
    let mut out = Vec::new();
    for raw in extensions.split([',', ' ', ';']) {
        let token = raw.trim().to_ascii_lowercase();
        if token.is_empty() {
            continue;
        }
        if matches!(token.as_str(), "*" | "*.*" | "all" | "any") {
            return vec![];
        }
        let group = filetype_extensions(&token);
        if !group.is_empty() {
            out.extend(group.iter().map(|s| (*s).to_owned()));
        } else if token.contains('/') {
            return vec![];
        } else {
            let ext = token
                .strip_prefix("*.")
                .or_else(|| token.strip_prefix('.'))
                .unwrap_or(&token);
            if !ext.is_empty() {
                out.push(ext.to_owned());
            }
        }
    }
    out
}

fn filetype_extensions(token: &str) -> &'static [&'static str] {
    match token {
        "document" | "documents" => &["pdf", "doc", "docx", "rtf", "odt", "txt"],
        "archive" | "archives" => &["zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz"],
        "image" | "images" | "web_image" => &["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp"],
        "spreadsheet" | "spreadsheets" => &["xls", "xlsx", "csv", "ods"],
        "presentation" | "presentations" => &["ppt", "pptx", "odp"],
        "sourcecode" => &[
            "c", "cpp", "cc", "h", "hpp", "py", "java", "kt", "rs", "js", "ts", "go", "cs", "rb",
            "php", "sh", "sql", "html", "css",
        ],
        "audio" | "audio/*" | "html_audio" => &["mp3", "wav", "ogg", "m4a", "flac", "aac"],
        "video" | "video/*" | "html_video" => &["mp4", "webm", "mkv", "mov", "avi", "m4v"],
        "image/*" => &["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp"],
        "text/*" => &["txt", "md", "csv", "log", "json", "xml", "html", "css"],
        "text/plain" => &["txt"],
        "text/csv" => &["csv"],
        "application/pdf" | "pdf" => &["pdf"],
        "application/zip" => &["zip"],
        "application/msword" => &["doc"],
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => &["docx"],
        _ => &[],
    }
}

fn result(status: Status) -> Outcome {
    Outcome {
        waiting_team: false,
        status: Some(status),
        message: match status {
            Status::Submitted => "Courses đã nhận bài nộp của bạn.",
            Status::Draft => "Courses đang giữ bản nháp, bạn chưa nộp.",
            _ => "Courses chưa ghi nhận bài nộp nào.",
        },
    }
}
trait Courses {
    fn inspect(&self) -> Result<Snapshot>;
    fn download(&self, meta: &Remote) -> Result<Vec<u8>>;
    fn upload(&self, item: u64, name: &str, b: &[u8]) -> Result<u64>;
    fn save(&self, r: &Review, item: u64, valid: &dyn Fn() -> bool) -> Result<()>;
    fn submit(&self, statement: bool) -> Result<()>;
    fn token_valid(&self) -> bool {
        true
    }
}
fn run(api: &impl Courses, r: &Review, valid: &impl Fn() -> bool) -> Outcome {
    let s = &r.snap;
    let d = &r.draft;
    let still_valid = || valid() && api.token_valid();
    if !still_valid() || api.inspect().as_ref() != Ok(s) {
        return error(CHANGED);
    }
    let mut staged: Vec<(&str, Cow<'_, [u8]>)> = Vec::new();
    for (n, m) in s.files.iter().zip(&s.remote) {
        if d.remove.contains(n) {
            continue;
        }
        if !still_valid() {
            return error(CHANGED);
        }
        let Ok(bytes) = api.download(m) else {
            return error(
                "Không lấy lại được các tệp đã nộp trước đó nên chưa gửi gì. Hãy mở bài trên Courses.",
            );
        };
        staged.push((n.as_str(), Cow::Owned(bytes)));
    }
    for (p, b) in d.add.iter().zip(&r.bytes) {
        let Ok(n) = name(p) else {
            return error(CHANGED);
        };
        if local(p, b.len() as u64).as_ref() != Ok(b.as_ref()) {
            return error(CHANGED);
        }
        staged.push((n, Cow::Borrowed(b.as_ref().as_slice())));
    }
    let hashes: Vec<_> = staged
        .iter()
        .map(|(n, b)| (*n, Sha256::digest(b.as_ref())))
        .collect();
    let matches_meta = |current: &Snapshot| {
        same(s, current)
            && current.policy == s.policy
            && current.statement == s.statement
            && current.due == s.due
            && (s.text.as_ref() != Some(&d.text) || current.raw_text == s.raw_text)
            && current.files.len() == hashes.len()
            && current.text.as_deref().unwrap_or("").trim() == d.text.trim()
            && (s.fitnhom.is_none()
                || match &current.fitnhom {
                    Some(f) => {
                        f.selected_kind == d.fitnhom_kind && f.selected_members == d.fitnhom_members
                    }
                    None => {
                        current.web_editable == Some(false) && current.status == Status::Submitted
                    }
                })
    };
    let matches = |current: &Snapshot| {
        matches_meta(current)
            && current.files.iter().zip(&current.remote).all(|(n, m)| {
                hashes.iter().any(|(name, h)| {
                    *name == n && api.download(m).is_ok_and(|b| Sha256::digest(&b) == *h)
                })
            })
    };
    let mut state = s.clone();
    if r.changed {
        let mut item = 0;
        for (n, b) in staged {
            if !still_valid() {
                return error(
                    "Đã dừng giữa chừng. Có thể vài tệp đã được tải lên nhưng bài chưa được lưu.",
                );
            }
            let Ok(next) = api.upload(item, n, b.as_ref()) else {
                return error(
                    "Không chắc các tệp đã tải lên đủ chưa. Bài chưa được lưu, hãy mở bài trên Courses để xem.",
                );
            };
            item = next;
        }
        if api.inspect().as_ref() != Ok(s) || !still_valid() {
            return error("Bài vừa thay đổi hoặc bạn không còn quyền nộp. Bài chưa được lưu.");
        }
        let saved = api.save(r, item, &still_valid);
        let Ok(current) = api.inspect() else {
            return error(
                "Không chắc bài đã được lưu chưa. Hãy mở bài trên Courses để xem trước khi nộp lại.",
            );
        };
        if saved.is_err() || !matches(&current) {
            return error("Không chắc nội dung đã lưu đúng chưa. Hãy mở bài trên Courses để xem.");
        }
        state = current;
        if d.save_draft || !s.draft_enabled {
            return if state.status
                == if d.save_draft {
                    Status::Draft
                } else {
                    Status::Submitted
                } {
                result_for(s, &state)
            } else {
                error("Bài đang ở trạng thái không như dự kiến. Hãy mở bài trên Courses để xem.")
            };
        }
    }
    if !state.submit
        || state.status != Status::Draft
        || api.inspect().as_ref() != Ok(&state)
        || !still_valid()
    {
        return error("Đã dừng trước khi nộp. Hãy mở bản nháp trên Courses để xem lại.");
    }
    let submitted = api.submit(s.statement.is_some());
    let Ok(after) = api.inspect() else {
        return error(
            "Không chắc bài đã nộp chưa. Hãy mở bài trên Courses để xem, đừng nộp lại vội.",
        );
    };
    let ok = if r.changed && after.files == state.files && after.remote == state.remote {
        matches_meta(&after)
    } else {
        matches(&after)
    };
    if !ok {
        return error("Không chắc nội dung đã nộp đúng chưa. Hãy mở bài trên Courses để xem.");
    }
    if after.status == Status::Submitted {
        return result_for(s, &after);
    }
    if submitted.is_ok() && waiting(&after) {
        return team_result();
    }
    error("Bản nháp đã được lưu, nhưng chưa thấy bài được nộp. Hãy mở bài trên Courses để xem.")
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    struct Fake {
        state: RefCell<Snapshot>,
        writes: Cell<usize>,
        waiting: bool,
        timeout: bool,
        change_statement: bool,
        mismatch_fitnhom: bool,
        lock_after_save: bool,
    }
    impl Fake {
        fn new(s: &Snapshot) -> Self {
            Self {
                state: RefCell::new(s.clone()),
                writes: Cell::new(0),
                waiting: false,
                timeout: false,
                change_statement: false,
                mismatch_fitnhom: false,
                lock_after_save: false,
            }
        }
    }
    impl Courses for Fake {
        fn inspect(&self) -> Result<Snapshot> {
            Ok(self.state.borrow().clone())
        }
        fn upload(&self, _: u64, _: &str, _: &[u8]) -> Result<u64> {
            self.state.borrow_mut().version.push(1);
            self.writes.set(self.writes.get() + 1);
            Ok(42)
        }
        fn download(&self, _: &Remote) -> Result<Vec<u8>> {
            panic!("unexpected download")
        }
        fn save(&self, r: &Review, _: u64, valid: &dyn Fn() -> bool) -> Result<()> {
            assert!(valid());
            self.writes.set(self.writes.get() + 1);
            let mut now = self.state.borrow_mut();
            now.status = if now.draft_enabled {
                Status::Draft
            } else {
                Status::Submitted
            };
            now.text = Some(r.draft.text.clone());
            if let Some(f) = now.fitnhom.as_mut() {
                if self.lock_after_save {
                    now.fitnhom = None;
                    now.edit = false;
                    now.submit = false;
                    now.web_editable = Some(false);
                } else if !self.mismatch_fitnhom {
                    f.selected_kind = r.draft.fitnhom_kind;
                    f.selected_members = r.draft.fitnhom_members.clone();
                }
            }
            if self.change_statement {
                now.statement = Some("Cam kết mới".into());
            }
            if self.timeout {
                return Err("timeout");
            }
            Ok(())
        }
        fn submit(&self, _: bool) -> Result<()> {
            self.writes.set(self.writes.get() + 1);
            let mut now = self.state.borrow_mut();
            assert!(now.draft_enabled);
            assert_eq!(now.status, Status::Draft);
            if self.waiting {
                now.pending = vec![5];
            } else {
                now.status = Status::Submitted;
            }
            Ok(())
        }
    }
    fn sample() -> Snapshot {
        mock(crate::SITES[0], 55)
    }
    fn text() -> Draft {
        Draft {
            text: "Bài tập".into(),
            ..Default::default()
        }
    }
    #[test]
    fn allows_extension_handles_dots_bare_globs_groups_and_mime() {
        assert!(allows_extension("", "any.bin"));
        assert!(allows_extension(".pdf", "lab.PDF"));
        assert!(!allows_extension(".pdf", "lab.zip"));
        assert!(allows_extension("pdf, zip", "lab.pdf"));
        assert!(allows_extension("*.toml", "Cargo.toml"));
        assert!(allows_extension("document", "report.docx"));
        assert!(allows_extension("application/pdf", "paper.pdf"));
        assert!(allows_extension("document, *", "custom.xyz"));
        assert_eq!(dialog_extensions("*.pdf, zip"), vec!["pdf", "zip"]);
        assert!(dialog_extensions("document, application/octet-stream").is_empty());
    }
    #[test]
    fn distinct_consent_for_group_replace_and_statement() {
        let mut s = sample();
        s.group = Some(123);
        s.statement = Some("Cam kết".into());
        s.text = Some("old".into());
        let r = review(s, text()).unwrap();
        assert!(r.overwrites);
        for bits in 0..16 {
            let c = Consent {
                confirmed: bits & 1 > 0,
                group: bits & 2 > 0,
                statement: bits & 4 > 0,
                overwrite: bits & 8 > 0,
            };
            assert_eq!(r.clone().approve(c).is_ok(), bits == 15);
        }
    }
    #[test]
    fn stop_if_terms_change_after_save() {
        let mut s = sample();
        s.statement = Some("Cam kết đã đọc".into());
        let mut api = Fake::new(&s);
        api.change_statement = true;
        let result = run(&api, &review(s, text()).unwrap(), &|| true);
        assert!(result.status.is_none());
        assert_eq!(api.writes.get(), 1);
    }
    #[test]
    fn writes_follow_server_policy() {
        for (draft_enabled, save_draft, count) in
            [(true, true, 1), (false, false, 1), (true, false, 2)]
        {
            let mut s = sample();
            s.draft_enabled = draft_enabled;
            let api = Fake::new(&s);
            let r = review(
                s,
                Draft {
                    save_draft,
                    ..text()
                },
            )
            .unwrap();
            let result = run(&api, &r, &|| true);
            assert_eq!(api.writes.get(), count);
            assert_eq!(
                result.status,
                Some(if save_draft {
                    Status::Draft
                } else {
                    Status::Submitted
                })
            );
        }
    }
    #[test]
    fn pending_team_skips_unchanged_save() {
        let mut s = sample();
        s.group = Some(22);
        s.text = Some(text().text);
        s.status = Status::Draft;
        let mut api = Fake::new(&s);
        api.waiting = true;
        assert!(run(&api, &review(s, text()).unwrap(), &|| true).waiting_team);
        assert_eq!(api.writes.get(), 1);
    }
    #[test]
    fn reject_stale_account_revocation_and_do_not_retry_timeout() {
        let s = sample();
        let mut api = Fake::new(&s);
        let r = review(s, text()).unwrap();
        assert!(run(&api, &r, &|| false).status.is_none());
        api.state.borrow_mut().account = 17;
        assert!(run(&api, &r, &|| true).status.is_none());
        api.state.borrow_mut().account = 0;
        assert_eq!(api.writes.get(), 0);
        api.timeout = true;
        assert!(run(&api, &r, &|| true).status.is_none());
        assert_eq!(api.writes.get(), 1);
    }
    #[test]
    fn validation_and_concurrent_edit_after_upload() {
        let mut s = sample();
        s.max_words = 1;
        assert!(review(s.clone(), text()).is_err());
        let p = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join("not-a-file");
        assert!(
            review(
                s.clone(),
                Draft {
                    add: vec![p],
                    ..Default::default()
                }
            )
            .is_err()
        );
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let d = Draft {
            add: vec![p.clone()],
            ..Default::default()
        };
        s.extensions = ".pdf".into();
        assert!(review(s.clone(), d.clone()).is_err());
        s.extensions = ".toml".into();
        s.max_bytes = 1;
        assert!(review(s.clone(), d.clone()).is_err());
        s.max_bytes = 0;
        assert!(
            review(
                s.clone(),
                Draft {
                    add: vec![p.clone(), p],
                    ..Default::default()
                }
            )
            .is_err()
        );
        let api = Fake::new(&s);
        let r = review(s, d).unwrap();
        assert!(run(&api, &r, &|| true).status.is_none());
        assert_eq!(api.writes.get(), 1);
    }
    #[test]
    fn fitnhom_validation_normalization_and_verification() {
        let mut s = sample();
        s.draft_enabled = false;
        s.fitnhom = Some(FitNhom {
            preset: None,
            options: vec![
                FitNhomMember {
                    id: 19682,
                    label: "CQ-CNTT – A".into(),
                },
                FitNhomMember {
                    id: 19925,
                    label: "CQ-CNTT – B".into(),
                },
            ],
            selected_kind: None,
            selected_members: vec![],
        });
        assert!(review(s.clone(), text()).is_err());
        assert!(
            review(
                s.clone(),
                Draft {
                    fitnhom_kind: Some(FitNhomKind::Group),
                    ..text()
                }
            )
            .is_err()
        );
        assert!(
            review(
                s.clone(),
                Draft {
                    fitnhom_kind: Some(FitNhomKind::Group),
                    fitnhom_members: vec![99999],
                    ..text()
                }
            )
            .is_err()
        );
        let solo = review(
            s.clone(),
            Draft {
                fitnhom_kind: Some(FitNhomKind::Solo),
                fitnhom_members: vec![19682],
                ..text()
            },
        )
        .unwrap();
        assert!(solo.draft.fitnhom_members.is_empty());

        let r = review(
            s.clone(),
            Draft {
                fitnhom_kind: Some(FitNhomKind::Group),
                fitnhom_members: vec![19925, 19682, 19925],
                ..text()
            },
        )
        .unwrap();
        assert_eq!(r.draft.fitnhom_members, vec![19682, 19925]);
        assert!(r.changed);

        // Changing only fitnhom on an already-submitted assignment counts as changed and overwrites.
        let mut submitted = s.clone();
        submitted.status = Status::Submitted;
        submitted.text = Some(text().text);
        submitted.fitnhom.as_mut().unwrap().selected_kind = Some(FitNhomKind::Solo);
        let change_only = review(
            submitted.clone(),
            Draft {
                fitnhom_kind: Some(FitNhomKind::Group),
                fitnhom_members: vec![19682],
                ..text()
            },
        )
        .unwrap();
        assert!(change_only.changed);
        assert!(change_only.overwrites);
        let api = Fake::new(&submitted);
        assert_eq!(
            run(&api, &change_only, &|| true).status,
            Some(Status::Submitted)
        );
        assert_eq!(api.writes.get(), 1);

        // Post-save fitnhom mismatch fails verification.
        let mut mismatch = Fake::new(&submitted);
        mismatch.mismatch_fitnhom = true;
        assert!(run(&mismatch, &change_only, &|| true).status.is_none());

        // Post-submit lock (current.fitnhom == None, web_editable == false, Submitted) passes
        // and discloses that locked membership could not be reread.
        let mut locked = Fake::new(&s);
        locked.lock_after_save = true;
        let locked_out = run(&locked, &r, &|| true);
        assert_eq!(locked_out.status, Some(Status::Submitted));
        assert!(locked_out.message.contains("không đọc lại được"));

        // Local capability loss (edit == false, web_editable == true) with missing fitnhom MUST fail.
        struct LocalLossFitnhom(RefCell<Snapshot>);
        impl Courses for LocalLossFitnhom {
            fn inspect(&self) -> Result<Snapshot> {
                Ok(self.0.borrow().clone())
            }
            fn download(&self, _: &Remote) -> Result<Vec<u8>> {
                panic!("unexpected download")
            }
            fn upload(&self, _: u64, _: &str, _: &[u8]) -> Result<u64> {
                panic!("unexpected upload")
            }
            fn save(&self, r: &Review, _: u64, _: &dyn Fn() -> bool) -> Result<()> {
                let mut now = self.0.borrow_mut();
                now.status = Status::Submitted;
                now.text = Some(r.draft.text.clone());
                now.fitnhom = None;
                now.edit = false;
                now.web_editable = Some(true);
                Ok(())
            }
            fn submit(&self, _: bool) -> Result<()> {
                panic!("unexpected submit")
            }
        }
        let local_loss = LocalLossFitnhom(RefCell::new(s.clone()));
        assert!(run(&local_loss, &r, &|| true).status.is_none());

        // Missing/unknown server editability (web_editable == None) with missing fitnhom MUST fail.
        struct UnknownLockFitnhom(RefCell<Snapshot>);
        impl Courses for UnknownLockFitnhom {
            fn inspect(&self) -> Result<Snapshot> {
                Ok(self.0.borrow().clone())
            }
            fn download(&self, _: &Remote) -> Result<Vec<u8>> {
                panic!("unexpected download")
            }
            fn upload(&self, _: u64, _: &str, _: &[u8]) -> Result<u64> {
                panic!("unexpected upload")
            }
            fn save(&self, r: &Review, _: u64, _: &dyn Fn() -> bool) -> Result<()> {
                let mut now = self.0.borrow_mut();
                now.status = Status::Submitted;
                now.text = Some(r.draft.text.clone());
                now.fitnhom = None;
                now.edit = false;
                now.web_editable = None;
                Ok(())
            }
            fn submit(&self, _: bool) -> Result<()> {
                panic!("unexpected submit")
            }
        }
        let unknown_lock = UnknownLockFitnhom(RefCell::new(s.clone()));
        assert!(run(&unknown_lock, &r, &|| true).status.is_none());

        // Token invalidation before download or between uploads stops before saving.
        struct FlipValid {
            state: Snapshot,
            downloads: Cell<usize>,
            uploads: Cell<usize>,
            saves: Cell<usize>,
            token_ok: Cell<bool>,
        }
        impl Courses for FlipValid {
            fn inspect(&self) -> Result<Snapshot> {
                Ok(self.state.clone())
            }
            fn download(&self, _: &Remote) -> Result<Vec<u8>> {
                self.downloads.set(self.downloads.get() + 1);
                self.token_ok.set(false);
                Ok(b"old".to_vec())
            }
            fn upload(&self, _: u64, _: &str, _: &[u8]) -> Result<u64> {
                self.uploads.set(self.uploads.get() + 1);
                self.token_ok.set(false);
                Ok(11)
            }
            fn save(&self, _: &Review, _: u64, _: &dyn Fn() -> bool) -> Result<()> {
                self.saves.set(self.saves.get() + 1);
                Ok(())
            }
            fn submit(&self, _: bool) -> Result<()> {
                panic!("unexpected submit")
            }
            fn token_valid(&self) -> bool {
                self.token_ok.get()
            }
        }
        let mut with_file = sample();
        with_file.files = vec!["old.txt".into()];
        with_file.remote = vec![Remote {
            url: "https://courses.fit.hcmus.edu.vn/webservice/pluginfile.php/1/old.txt".into(),
            size: 3,
        }];
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let r_file = review(
            with_file.clone(),
            Draft {
                text: "new".into(),
                add: vec![p],
                ..Default::default()
            },
        )
        .unwrap();
        let flip_dl = FlipValid {
            state: with_file.clone(),
            downloads: Cell::new(0),
            uploads: Cell::new(0),
            saves: Cell::new(0),
            token_ok: Cell::new(true),
        };
        assert!(run(&flip_dl, &r_file, &|| true).status.is_none());
        assert_eq!(flip_dl.downloads.get(), 1);
        assert_eq!(flip_dl.uploads.get(), 0);
        assert_eq!(flip_dl.saves.get(), 0);

        let flip_ul = FlipValid {
            state: sample(),
            downloads: Cell::new(0),
            uploads: Cell::new(0),
            saves: Cell::new(0),
            token_ok: Cell::new(true),
        };
        let p2 = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let r_ul = review(
            sample(),
            Draft {
                add: vec![p2],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(run(&flip_ul, &r_ul, &|| true).status.is_none());
        assert_eq!(flip_ul.uploads.get(), 1);
        assert_eq!(flip_ul.saves.get(), 0);

        // Disappearing fitnhom metadata on a still-editable submission must fail verification.
        struct DropEditableFitnhom(RefCell<Snapshot>);
        impl Courses for DropEditableFitnhom {
            fn inspect(&self) -> Result<Snapshot> {
                Ok(self.0.borrow().clone())
            }
            fn download(&self, _: &Remote) -> Result<Vec<u8>> {
                panic!("unexpected download")
            }
            fn upload(&self, _: u64, _: &str, _: &[u8]) -> Result<u64> {
                panic!("unexpected upload")
            }
            fn save(&self, r: &Review, _: u64, _: &dyn Fn() -> bool) -> Result<()> {
                let mut now = self.0.borrow_mut();
                now.status = Status::Submitted;
                now.text = Some(r.draft.text.clone());
                now.fitnhom = None;
                now.edit = true;
                Ok(())
            }
            fn submit(&self, _: bool) -> Result<()> {
                panic!("unexpected submit")
            }
        }
        let dropped = DropEditableFitnhom(RefCell::new(s.clone()));
        assert!(run(&dropped, &r, &|| true).status.is_none());

        // WebPost equality ignores ephemeral form tokens, but MUST detect lastmodified changes.
        let mut a = sample();
        let mut b = sample();
        a.web_post = Some(WebPost {
            cmid: 42,
            action_url: "https://courses.fit.hcmus.edu.vn/mod/assign/view.php".into(),
            sesskey: "k1".into(),
            lastmodified: 100,
            expanded: Some("1".into()),
            form_draft_itemid: Some(111),
            onlinetext_itemid: Some(222),
            has_statement: true,
            has_fitnhom: true,
            submit_label: "Lưu".into(),
        });
        b.web_post = Some(WebPost {
            cmid: 42,
            action_url: "https://courses.fit.hcmus.edu.vn/mod/assign/view.php".into(),
            sesskey: "k2".into(),
            lastmodified: 100,
            expanded: None,
            form_draft_itemid: Some(333),
            onlinetext_itemid: Some(444),
            has_statement: true,
            has_fitnhom: true,
            submit_label: "Lưu những thay đổi".into(),
        });
        assert_eq!(a, b);
        b.web_post.as_mut().unwrap().lastmodified = 999;
        assert_ne!(a, b);
    }
}
