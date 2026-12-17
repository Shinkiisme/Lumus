use crate::{Result, Site, agenda::Status};
use sha2::{Digest, Sha256};
use std::{borrow::Cow, path::PathBuf, sync::Arc};
// Explicit path: Android includes this file with #[path], which looks beside it.
#[path = "submission/moodle.rs"]
mod moodle;
pub use moodle::inspect;
#[cfg(lumus_mobile)]
#[path = "../../android/core/src/book/submit.rs"]
pub(crate) mod mobile;

const INVALID: &str = "Không xác định được quyền hoặc nội dung bài. Hãy mở trên Courses.";
const CHANGED: &str = "Bài, tệp hoặc phiên đăng nhập đã thay đổi. Hãy mở lại bài để kiểm tra.";
const LIMIT: u64 = 128 * 1024 * 1024;
#[derive(Clone, Debug, PartialEq)]
pub struct WebForm {
    pub url: String,
    pub fitnhom: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub web_form: Option<WebForm>,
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
    web_editable: bool,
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
}
#[derive(Clone, Debug, PartialEq)]
struct Remote {
    url: String,
    size: u64,
}
pub fn mock(site: Site, id: u64) -> Snapshot {
    Snapshot {
        web_form: None,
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
        web_editable: false,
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
    pub fn approve(self, c: Consent) -> Result<Approved> {
        if !c.confirmed
            || self.snap.group.is_some() && !c.group
            || self.overwrites && !c.overwrite
            || self.snap.statement.is_some() && !c.statement
        {
            return Err("Hãy xác nhận đầy đủ trước khi gửi.");
        }
        Ok(Approved(self))
    }
}
fn name(path: &std::path::Path) -> Result<&str> {
    let n = path.file_name().and_then(|n| n.to_str()).ok_or(INVALID)?;
    if n.contains(['/', '\\', '"', ':']) || n.chars().any(char::is_control) || n.trim() != n {
        return Err("Tên tệp không hợp lệ.");
    }
    Ok(n)
}
fn local(path: &std::path::Path, limit: u64) -> Result<Vec<u8>> {
    use std::io::Read;
    if !path.is_absolute() || !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err("Chỉ chọn tệp thông thường trên máy.");
    }
    let f = std::fs::File::open(path).map_err(|_| "Không mở được tệp.")?;
    if !f
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() > 0 && m.len() <= limit)
    {
        return Err("Tệp trống hoặc vượt giới hạn dung lượng.");
    }
    let mut buf = Vec::new();
    f.take(limit + 1)
        .read_to_end(&mut buf)
        .map_err(|_| "Không đọc được tệp.")?;
    if buf.is_empty() || buf.len() as u64 > limit {
        return Err(CHANGED);
    }
    Ok(buf)
}
pub fn review(s: Snapshot, d: Draft) -> Result<Review> {
    if s.web_form.is_some()
        || d.save_draft && !s.draft_enabled
        || !s.allow_text && !d.text.is_empty()
    {
        return Err(INVALID);
    }
    if s.max_words > 0 && d.text.split_whitespace().count() > s.max_words {
        return Err("Văn bản vượt giới hạn số từ.");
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
        return Err("Quá số tệp được phép.");
    }
    if names.is_empty() && d.add.is_empty() && d.text.trim().is_empty() {
        return Err("Chưa có nội dung để nộp.");
    }
    let changed =
        d.text != s.text.as_deref().unwrap_or("") || !d.add.is_empty() || !d.remove.is_empty();
    if (changed && !s.edit)
        || (!changed && (d.save_draft || !s.submit || s.status != Status::Draft))
    {
        return Err("Không thể lưu thay đổi này. Hãy kiểm tra trên Courses.");
    }
    let mut bytes = vec![];
    let mut sizes = vec![];
    let mut remaining = LIMIT;
    for (old, meta) in s.files.iter().zip(&s.remote) {
        if !d.remove.contains(old) {
            remaining = remaining
                .checked_sub(meta.size)
                .ok_or("Tổng tệp vượt 128 MiB.")?;
        }
    }
    for path in &d.add {
        let n = name(path)?.to_lowercase();
        if names.contains(&n) {
            return Err("Tên tệp trùng. Hãy bỏ tệp cũ trước nếu muốn thay.");
        }
        if !allows_extension(&s.extensions, &n) {
            return Err("Loại tệp không phù hợp. Kiểm tra yêu cầu trên Courses.");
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
fn result(status: Status) -> Outcome {
    Outcome {
        waiting_team: false,
        status: Some(status),
        message: match status {
            Status::Submitted => "Courses đã xác nhận nộp bài.",
            Status::Draft => "Courses đang lưu bản nháp.",
            _ => "Chưa ghi nhận bài nộp.",
        },
    }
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
        message: "Đã xác nhận phần của bạn. Chờ thành viên khác.",
    }
}
pub fn verify(s: Snapshot) -> Outcome {
    if s.mock {
        return error("Dữ liệu mẫu. Không gửi lên Courses.");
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
                    "Courses có bài đã nộp. Mở lại biểu mẫu để xem đó có phải bản mới nhất không.";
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
                            "Courses có bài đã nộp. Hãy mở bài để kiểm tra đây có phải bản mới nhất không."
                        }
                        Status::Draft => {
                            "Courses có bản nháp. Hãy đối chiếu nội dung trước khi nộp."
                        }
                        _ => "Courses chưa xác nhận bài nộp.",
                    },
                }
            }
        }
        _ => error("Chưa xác minh. Kiểm tra trực tiếp trên Courses."),
    }
}
fn same(a: &Snapshot, b: &Snapshot) -> bool {
    b.web_form.is_none()
        && a.site == b.site
        && a.id == b.id
        && a.account == b.account
        && a.group == b.group
        && a.attempt == b.attempt
}
pub fn send(Approved(r): Approved, valid: impl Fn() -> bool) -> Outcome {
    if r.snap.mock {
        return error("Mô phỏng hoàn tất. Không gửi lên Courses.");
    }
    match moodle::Session::new(r.snap.site, r.snap.id) {
        Ok(api) => run(&api, &r, &valid),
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

trait Courses {
    fn inspect(&self) -> Result<Snapshot>;
    fn download(&self, meta: &Remote) -> Result<Vec<u8>>;
    fn upload(&self, item: u64, name: &str, b: &[u8]) -> Result<u64>;
    fn save(&self, r: &Review, item: u64) -> Result<()>;
    fn submit(&self, statement: bool) -> Result<()>;
}
fn run(api: &impl Courses, r: &Review, valid: &impl Fn() -> bool) -> Outcome {
    let s = &r.snap;
    let d = &r.draft;
    if !valid() || api.inspect().as_ref() != Ok(s) {
        return error(CHANGED);
    }
    let mut staged: Vec<(&str, Cow<'_, [u8]>)> = Vec::new();
    for (n, m) in s.files.iter().zip(&s.remote) {
        if d.remove.contains(n) {
            continue;
        }
        let Ok(bytes) = api.download(m) else {
            return error("Không giữ được tệp cũ. Hãy mở trên Courses.");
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
            if !valid() {
                return error("Đã dừng. Có thể một số tệp đã tải vào vùng tạm.");
            }
            let Ok(next) = api.upload(item, n, b.as_ref()) else {
                return error("Không xác minh được tệp tải lên. Có thể còn tệp tạm trên Courses.");
            };
            item = next;
        }
        if api.inspect().as_ref() != Ok(s) || !valid() {
            return error(
                "Bài đã thay đổi hoặc quyền bị thu hồi. Chưa lưu bài, có thể còn tệp tạm.",
            );
        }
        let saved = api.save(r, item);
        let Ok(current) = api.inspect() else {
            return error("Chưa xác minh được lần lưu. Kiểm tra Courses trước khi thử lại.");
        };
        if saved.is_err() || !matches(&current) {
            return error("Chưa xác minh nội dung đã lưu. Hãy kiểm tra trên Courses.");
        }
        state = current;
        if d.save_draft || !s.draft_enabled {
            return if state.status
                == if d.save_draft {
                    Status::Draft
                } else {
                    Status::Submitted
                } {
                result(state.status)
            } else {
                error("Trạng thái khác dự kiến. Kiểm tra trên Courses.")
            };
        }
    }
    if !state.submit
        || state.status != Status::Draft
        || api.inspect().as_ref() != Ok(&state)
        || !valid()
    {
        return error("Đã dừng trước khi nộp. Hãy kiểm tra bản nháp trên Courses.");
    }
    let submitted = api.submit(s.statement.is_some());
    let Ok(after) = api.inspect() else {
        return error("Chưa xác minh lần nộp. Không gửi lại trước khi kiểm tra.");
    };
    let ok = if r.changed && after.files == state.files && after.remote == state.remote {
        matches_meta(&after)
    } else {
        matches(&after)
    };
    if !ok {
        return error("Chưa xác minh nội dung sau khi nộp. Hãy kiểm tra trên Courses.");
    }
    if after.status == Status::Submitted {
        return result(Status::Submitted);
    }
    if submitted.is_ok() && waiting(&after) {
        return team_result();
    }
    error("Bản nháp đã lưu, chưa xác minh nộp chính thức.")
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
    }
    impl Fake {
        fn new(s: &Snapshot) -> Self {
            Self {
                state: RefCell::new(s.clone()),
                writes: Cell::new(0),
                waiting: false,
                timeout: false,
                change_statement: false,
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
        fn save(&self, r: &Review, _: u64) -> Result<()> {
            self.writes.set(self.writes.get() + 1);
            let mut now = self.state.borrow_mut();
            now.status = if now.draft_enabled {
                Status::Draft
            } else {
                Status::Submitted
            };
            now.text = Some(r.draft.text.clone());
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
}
