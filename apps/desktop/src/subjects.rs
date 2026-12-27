// Moodle enrolments are a single index. Only opening a course fetches its contents.
#[path = "subjects/merge.rs"]
pub(crate) mod merge;

use super::*;
#[cfg(not(lumus_mobile))]
use iced::widget::column;
use reqwest::{Url, blocking::Client};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
};

type Term = (i32, u8);
const READ: &str = "Không đọc được thông tin môn học. Hãy thử tải lại.";
const DISK: &str =
    "Lumus không đọc hoặc ghi được tài liệu trên máy. Kiểm tra dung lượng và quyền ghi.";
const DOWNLOAD: &str =
    "Không tải được tài liệu. Kiểm tra mạng rồi thử lại, hoặc mở tài liệu trên Courses.";
const LIMIT: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Course {
    id: u64,
    name: String,
    short: String,
    term: Option<Term>,
}
impl Course {
    fn list_code(&self) -> &str {
        exams::course(&self.short).map_or(&self.short, |(_, code, _)| code)
    }

    fn schedule(&self) -> Option<(String, &str)> {
        let term = portal::names(self.term?).0;
        let code = exams::course(&self.short)
            .map(|(_, code, _)| code)
            .or_else(|| {
                self.short
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .find(|code| exams::valid(code))
            })?;
        Some((term, code))
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Ended(Vec<(String, String, NaiveDate)>);
impl Ended {
    pub(super) fn load() -> Result<Self> {
        Ok(read_optional(platform::data_dir().join("ended.json"))?.unwrap_or_default())
    }
    fn contains(&self, term: &str, code: &str) -> bool {
        self.0.iter().any(|(t, c, _)| t == term && c == code)
    }
    pub(super) fn hidden(&self, term: &str, code: &str, day: NaiveDate) -> bool {
        // Older Portal snapshots did not keep the term on each class.
        self.0.iter().any(|(t, c, from)| {
            c == code
                && day >= *from
                && if term.is_empty() {
                    *t == portal::names(portal::terms(day)[0]).0
                } else {
                    t == term
                }
        })
    }
    fn toggle(&mut self, term: String, code: &str, day: NaiveDate, preview: bool) -> Result<()> {
        let mut next = if preview { self.clone() } else { Self::load()? };
        if next.contains(&term, code) != self.contains(&term, code) {
            return Err("Danh sách môn vừa được đổi ở nơi khác. Hãy mở lại Lumus rồi thử lại.");
        }
        if next.contains(&term, code) {
            next.0.retain(|(t, c, _)| t != &term || c != code);
        } else {
            next.0.push((term, code.into(), day));
        }
        if !preview {
            let dir = platform::data_dir();
            fs::create_dir_all(&dir).map_err(|_| DISK)?;
            reminders::save(
                &dir.join("ended.json"),
                &serde_json::to_vec(&next).map_err(|_| DISK)?,
            )?;
        }
        *self = next;
        Ok(())
    }
    pub(super) fn set_all(
        &mut self,
        keys: &[(String, String)],
        target: bool,
        day: NaiveDate,
        preview: bool,
    ) -> Result<()> {
        let mut next = if preview { self.clone() } else { Self::load()? };
        for (term, code) in keys {
            if target {
                if !next.contains(term, code) {
                    next.0.push((term.clone(), code.clone(), day));
                }
            } else {
                next.0.retain(|(t, c, _)| t != term || c != code);
            }
        }
        if !preview {
            let dir = platform::data_dir();
            fs::create_dir_all(&dir).map_err(|_| DISK)?;
            reminders::save(
                &dir.join("ended.json"),
                &serde_json::to_vec(&next).map_err(|_| DISK)?,
            )?;
        }
        *self = next;
        Ok(())
    }
}
// The numeric user id survives a new login. Offline, require the same keychain session.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
struct Owner {
    id: u64,
    session: [u8; 32],
}
#[derive(Debug, Clone)]
struct Subject {
    site: Site,
    owner: Owner,
    course: Course,
}
impl Subject {
    fn end_key(&self) -> (String, &str) {
        // Without a timetable code we can mark this Courses entry only.
        self.course
            .schedule()
            .unwrap_or_else(|| (format!("{}:{}", self.site.key, self.course.id), ""))
    }

    fn same(&self, other: &Self) -> bool {
        self.site == other.site && self.owner == other.owner && self.course.id == other.course.id
    }
    fn same_term(&self, other: &Self) -> bool {
        self.same(other) && self.course.term == other.course.term
    }
    fn token(&self) -> Result<String> {
        platform::saved(self.site)?
            .filter(|t| fingerprint(t) == self.owner.session)
            .ok_or("Bạn đã đổi tài khoản Courses. Hãy tải lại danh sách môn.")
    }
    fn root(&self) -> PathBuf {
        root(self.site, self.owner).join(self.course.id.to_string())
    }
}
fn fingerprint(s: &str) -> [u8; 32] {
    Sha256::digest(s.as_bytes()).into()
}
fn root(site: Site, owner: Owner) -> PathBuf {
    platform::data_dir()
        .join("materials")
        .join(site.key)
        .join(owner.id.to_string())
}
pub(super) fn hex(id: [u8; 32]) -> String {
    id.iter().map(|n| format!("{n:02x}")).collect()
}

fn course(v: &Value) -> Option<Course> {
    let short = v["shortname"].as_str()?.trim().to_owned();
    let term = exams::course(&short)
        .map(|((y, h), _, _)| (2000 + i32::from(y / 100), h))
        .or_else(|| crate::parse_course_term(&short))
        .or_else(|| v["startdate"].as_i64().and_then(crate::term_from_startdate));
    Some(Course {
        id: v["id"].as_u64()?,
        name: reminders::html_text(v["fullname"].as_str()?),
        short,
        term,
    })
}
fn list(site: Site, token: &str) -> Result<(Owner, Vec<Course>)> {
    let http = crate::client_with_timeout(Duration::from_secs(10))?;
    let info = crate::site_data(site, &http, token, false)?;
    crate::check(&info)?;
    let owner = Owner {
        id: crate::account(&info)?,
        session: fingerprint(token),
    };
    let data = crate::site_data(site, &http, token, true)?;
    if let Some(rows) = data.as_array() {
        return Ok((owner, rows.iter().filter_map(course).collect()));
    }
    crate::check(&data)?;
    Err(READ)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Doc {
    section: String,
    name: String,
    bytes: u64,
    key: [u8; 32],
    #[serde(skip)]
    url: String,
}
// A link in a course page that leads to a document kept elsewhere, such as a Drive file.
#[derive(Debug, Clone)]
struct Link {
    section: String,
    name: String,
    url: String,
}
impl Doc {
    fn dir(&self, s: &Subject) -> PathBuf {
        s.root().join(hex(self.key))
    }
    fn file(&self, dir: &Path) -> PathBuf {
        // Keep remote names out of paths, including on Windows.
        let ext = self.name.rsplit_once('.').map_or("", |(_, e)| e);
        let ext =
            if !ext.is_empty() && ext.len() <= 12 && ext.bytes().all(|b| b.is_ascii_alphanumeric())
            {
                ext
            } else {
                "bin"
            };
        dir.join(format!("document.{ext}"))
    }
}
#[derive(Clone, Debug)]
struct Saved {
    subject: Subject,
    doc: Doc,
}
fn folders(path: &Path) -> Result<Vec<PathBuf>> {
    if !path.try_exists().map_err(|_| DISK)? {
        return Ok(vec![]);
    }
    let mut result = vec![];
    for entry in fs::read_dir(path).map_err(|_| DISK)? {
        let entry = entry.map_err(|_| DISK)?;
        if entry.file_type().map_err(|_| DISK)?.is_dir() {
            result.push(entry.path())
        }
    }
    Ok(result)
}
fn saved(site: Site, owner: Owner) -> Result<Vec<Saved>> {
    let mut rows = vec![];
    for folder in folders(&root(site, owner))? {
        for dir in folders(&folder)? {
            let Ok(raw) = fs::read(dir.join("info.json")) else {
                continue;
            };
            let Ok((course, doc)) = serde_json::from_slice::<(Course, Doc)>(&raw) else {
                continue;
            };
            let subject = Subject {
                site,
                owner,
                course,
            };
            if doc.dir(&subject) == dir
                && doc
                    .file(&dir)
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_file() && m.len() == doc.bytes)
            {
                rows.push(Saved { subject, doc });
            }
        }
    }
    Ok(rows)
}

#[derive(Debug, Clone, Default)]
pub(super) struct Catalog {
    subjects: Vec<Subject>,
    local: Vec<Saved>,
    reviewed: Vec<(Site, Term)>,
    errors: Vec<String>,
}
fn catalog(sites: Vec<Site>, online: bool) -> Result<Catalog> {
    let mut data = Catalog::default();
    for mut part in crate::across_sites(&SITES, |site| {
        let mut data = Catalog::default();
        let mut read = || -> Result<()> {
            let base = platform::data_dir().join("materials").join(site.key);
            let binding = base.join("active.json");
            if !online && !binding.try_exists().map_err(|_| DISK)? {
                return Ok(());
            }
            let Some(token) = platform::saved(site)? else {
                return Ok(());
            };
            let requested = (online && sites.contains(&site)).then(|| list(site, &token));
            let owner = if let Some(Ok((owner, courses))) = requested.as_ref() {
                data.subjects
                    .extend(courses.iter().cloned().map(|course| Subject {
                        site,
                        owner: *owner,
                        course,
                    }));
                fs::create_dir_all(&base).map_err(|_| DISK)?;
                reminders::save(&binding, &serde_json::to_vec(owner).map_err(|_| DISK)?)?;
                #[cfg(lumus_mobile)]
                if let Ok(bytes) = serde_json::to_vec(&(owner, courses)) {
                    let _ = reminders::save(&base.join("courses.json"), &bytes);
                }
                Some(*owner)
            } else {
                fs::read(binding)
                    .ok()
                    .and_then(|raw| serde_json::from_slice::<Owner>(&raw).ok())
                    .filter(|o| o.session == fingerprint(&token))
            };
            if let Some(owner) = owner {
                #[cfg(lumus_mobile)]
                if !matches!(requested, Some(Ok(_)))
                    && sites.contains(&site)
                    && let Ok(bytes) = fs::read(base.join("courses.json"))
                    && let Ok((saved, courses)) =
                        serde_json::from_slice::<(Owner, Vec<Course>)>(&bytes)
                    && saved == owner
                {
                    data.subjects
                        .extend(courses.into_iter().map(|course| Subject {
                            site,
                            owner,
                            course,
                        }));
                }
                if let Ok(bytes) = fs::read(root(site, owner).join("reviewed"))
                    && let Ok(term) = serde_json::from_slice::<Term>(&bytes)
                {
                    data.reviewed.push((site, term));
                }
                data.local.extend(saved(site, owner)?)
            }
            if let Some(Err(e)) = requested {
                return Err(e);
            }
            Ok(())
        };
        if let Err(e) = read() {
            data.errors.push(format!("{}: {e}", site.name))
        }
        data
    }) {
        data.subjects.append(&mut part.subjects);
        data.local.append(&mut part.local);
        data.reviewed.append(&mut part.reviewed);
        data.errors.append(&mut part.errors);
    }
    for item in &data.local {
        if sites.contains(&item.subject.site)
            && !data.subjects.iter().any(|s| s.same(&item.subject))
        {
            data.subjects.push(item.subject.clone())
        }
    }
    data.subjects.sort_by_key(|s| normalize(&s.course.name));
    Ok(data)
}

#[derive(Debug, Clone, Default)]
pub(super) struct Detail {
    teachers: Vec<(String, Option<String>)>,
    docs: Vec<Doc>,
    links: Vec<Link>,
    errors: Vec<String>,
}
fn email(s: &str) -> bool {
    s.split_once('@')
        .is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.contains('@'))
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-_+@".contains(&c))
}
fn teachers(s: &Subject, http: &Client, token: &str) -> Result<Vec<(String, Option<String>)>> {
    let id = s.course.id.to_string();
    let meta = crate::request_fields(
        s.site,
        http,
        token,
        "core_course_get_courses_by_field",
        &[("field", "id"), ("value", &id)],
    )?;
    crate::check(&meta)?;
    let row = meta["courses"]
        .as_array()
        .and_then(|cs| cs.iter().find(|c| c["id"] == s.course.id))
        .ok_or(READ)?;
    let mut result = vec![];
    // Only query published course contacts, never the student roster.
    for contact in row["contacts"].as_array().into_iter().flatten() {
        let (Some(uid), Some(name)) = (contact["id"].as_u64(), contact["fullname"].as_str()) else {
            continue;
        };
        let profile = crate::request_fields(
            s.site,
            http,
            token,
            "core_user_get_course_user_profiles",
            &[
                ("userlist[0][userid]", &uid.to_string()),
                ("userlist[0][courseid]", &id),
            ],
        );
        let mail = profile.ok().and_then(|v| {
            (v[0]["id"] == uid)
                .then(|| {
                    v[0]["email"]
                        .as_str()
                        .filter(|e| email(e))
                        .map(str::to_owned)
                })
                .flatten()
        });
        result.push((name.to_owned(), mail));
    }
    Ok(result)
}
fn file_url(site: Site, raw: &str) -> Result<Url> {
    let mut url = Url::parse(raw).map_err(|_| DOWNLOAD)?;
    if url.origin().ascii_serialization() != site.url
        || !url.username().is_empty()
        || url.password().is_some()
        || !url.path().starts_with("/webservice/pluginfile.php/")
    {
        return Err(DOWNLOAD);
    }
    url.set_query(None);
    url.set_fragment(None);
    Ok(url)
}
fn documents(site: Site, data: &Value) -> Result<Vec<Doc>> {
    let mut docs = vec![];
    let Some(sections) = data.as_array() else {
        crate::check(data)?;
        return Err(READ);
    };
    for section in sections {
        for module in section["modules"].as_array().into_iter().flatten() {
            for file in module["contents"].as_array().into_iter().flatten() {
                if file["type"] != "file" {
                    continue;
                }
                let (Some(name), Some(raw), Some(bytes)) = (
                    file["filename"].as_str(),
                    file["fileurl"].as_str(),
                    file["filesize"].as_u64(),
                ) else {
                    continue;
                };
                // Courses lists a page's text as an empty index.html: nothing to download.
                if bytes == 0 {
                    continue;
                }
                let Ok(url) = file_url(site, raw) else {
                    continue;
                };
                let key = fingerprint(&format!("{}:{}:{}", url, file["timemodified"], bytes));
                if docs.iter().any(|d: &Doc| d.key == key) {
                    continue;
                }
                let title = section["name"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("Tài liệu chung");
                docs.push(Doc {
                    section: title.into(),
                    name: name.into(),
                    bytes,
                    key,
                    url: url.into(),
                });
            }
        }
    }
    Ok(docs)
}
fn leads_to_document(url: &Url) -> bool {
    const HOSTS: [&str; 6] = [
        "docs.google.com",
        "drive.google.com",
        "1drv.ms",
        "onedrive.live.com",
        "sharepoint.com",
        "dropbox.com",
    ];
    const EXTENSIONS: [&str; 9] = [
        "pdf", "doc", "docx", "ppt", "pptx", "xls", "xlsx", "zip", "rar",
    ];
    if !matches!(url.scheme(), "http" | "https") || !url.username().is_empty() {
        return false;
    }
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    HOSTS
        .iter()
        .any(|h| host == *h || host.ends_with(&format!(".{h}")))
        || url
            .path()
            .rsplit_once('.')
            .is_some_and(|(_, e)| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}
fn links(data: &Value) -> Vec<Link> {
    let mut links: Vec<Link> = vec![];
    for section in data.as_array().into_iter().flatten() {
        for module in section["modules"].as_array().into_iter().flatten() {
            for item in module["contents"].as_array().into_iter().flatten() {
                let Some(url) = item["type"]
                    .as_str()
                    .filter(|t| *t == "url")
                    .and_then(|_| item["fileurl"].as_str())
                    .and_then(|raw| Url::parse(raw).ok())
                    .filter(leads_to_document)
                else {
                    continue;
                };
                if links.iter().any(|l| l.url == url.as_str()) {
                    continue;
                }
                let name = [&module["name"], &item["filename"]]
                    .into_iter()
                    .find_map(|n| n.as_str().map(str::trim).filter(|n| !n.is_empty()))
                    .unwrap_or(url.as_str());
                links.push(Link {
                    section: section["name"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or("Tài liệu chung")
                        .into(),
                    name: name.into(),
                    url: url.into(),
                });
            }
        }
    }
    links
}
fn version_label(doc: &Doc, docs: &[Doc]) -> String {
    let size = size(doc.bytes);
    if docs.iter().any(|d| {
        d.key != doc.key
            && d.name == doc.name
            && d.section == doc.section
            && d.url.is_empty() != doc.url.is_empty()
    }) {
        format!(
            "{size}, {}",
            if doc.url.is_empty() {
                "Bản lưu trước"
            } else {
                "Bản trên Courses"
            }
        )
    } else {
        size
    }
}
fn detail(s: &Subject, contacts: bool) -> Result<Detail> {
    let http = crate::client_with_timeout(Duration::from_secs(10))?;
    let token = s.token()?;
    let mut detail = Detail::default();
    if !contacts {
        match crate::request_fields(
            s.site,
            &http,
            &token,
            "core_course_get_contents",
            &[("courseid", &s.course.id.to_string())],
        )
        .and_then(|v| Ok((documents(s.site, &v)?, links(&v))))
        {
            Ok((docs, links)) => {
                detail.docs = docs;
                detail.links = links;
            }
            Err(e) => detail.errors.push(format!("Tài liệu: {e}")),
        }
    } else {
        match teachers(s, &http, &token) {
            Ok(rows) => detail.teachers = rows,
            Err(e) => detail.errors.push(format!("Giảng viên: {e}")),
        }
    }
    s.token()?;
    Ok(detail)
}

fn download(item: &Saved, progress: impl FnMut(u64)) -> Result<()> {
    let Saved { subject: s, doc } = item;
    if doc.bytes > LIMIT {
        return Err("Tệp lớn hơn 512 MB nên Lumus không tải được. Hãy mở trên Courses.");
    }
    let mut url = file_url(s.site, &doc.url)?;
    url.query_pairs_mut().append_pair("token", &s.token()?);
    let response = crate::client_with_timeout(Duration::from_secs(180))?
        .get(url)
        .send()
        .map_err(|_| DOWNLOAD)?;
    if response.status() != reqwest::StatusCode::OK
        || response.content_length().is_some_and(|n| n != doc.bytes)
    {
        return Err(DOWNLOAD);
    }
    fs::create_dir_all(s.root()).map_err(|_| DISK)?;
    save_document(item, &doc.dir(s), response, progress, || {
        s.token().map(drop)
    })
}

fn save_document(
    item: &Saved,
    dir: &Path,
    mut response: impl Read,
    mut progress: impl FnMut(u64),
    check: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let Saved { subject: s, doc } = item;
    let tmp = dir.with_extension(format!("{}.part", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir(&tmp).map_err(|_| DISK)?;
    let result = (|| {
        let mut file = fs::File::create_new(doc.file(&tmp)).map_err(|_| DISK)?;
        let mut buf = [0; 65536];
        let mut total = 0;
        let mut previous = 0;
        loop {
            let n = response.read(&mut buf).map_err(|_| DOWNLOAD)?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > doc.bytes {
                return Err(DOWNLOAD);
            }
            file.write_all(&buf[..n]).map_err(|_| DISK)?;
            if total * 100 / doc.bytes > previous {
                progress(total);
                previous = total * 100 / doc.bytes;
            }
        }
        if total != doc.bytes {
            return Err(DOWNLOAD);
        }
        file.sync_all().map_err(|_| DISK)?;
        drop(file);
        check()?;
        let meta = serde_json::to_vec(&(&s.course, doc)).map_err(|_| DISK)?;
        fs::write(tmp.join("info.json"), meta).map_err(|_| DISK)?;
        fs::rename(&tmp, dir).map_err(|_| DISK)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(tmp);
    }
    result
}

fn remove_copy(doc: &Doc, dir: &Path) -> Result<()> {
    fs::remove_file(doc.file(dir)).map_err(|_| DISK)?;
    let _ = fs::remove_file(dir.join("info.json"));
    let _ = fs::remove_dir(dir);
    Ok(())
}

#[cfg(not(lumus_mobile))]
pub(super) fn launch(target: &str) -> Result<()> {
    #[cfg(windows)]
    return platform::open_target(target);
    #[cfg(target_os = "linux")]
    return if target.starts_with('/') {
        platform::open_file(target)
    } else {
        platform::open_url(target)
    };
    #[cfg(target_os = "macos")]
    {
        if std::process::Command::new("/usr/bin/open")
            .args(["--", target])
            .status()
            .is_ok_and(|s| s.success())
        {
            Ok(())
        } else {
            Err("Không mở được. Máy chưa có ứng dụng mặc định cho tệp hoặc liên kết này.")
        }
    }
}
#[cfg(not(lumus_mobile))]
fn open(item: &Saved) -> Result<()> {
    let dir = item.doc.dir(&item.subject);
    let path = item.doc.file(&dir);
    if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err(DISK);
    }
    // Never launch a downloaded program, shortcut or script.
    let ext = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let target = match ext.as_str() {
        "pdf" | "docx" | "xlsx" | "pptx" | "png" | "jpg" | "jpeg" | "txt" | "zip" | "mp4"
        | "mp3" | "odt" | "ods" | "odp" => path,
        _ => dir,
    };
    launch(target.to_str().ok_or(DISK)?)
}
pub(super) fn clear(site: Site) -> Result<()> {
    match fs::remove_dir_all(platform::data_dir().join("materials").join(site.key)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        _ => Err(DISK),
    }
}

// Android drives this tab through plain calls instead of the Iced state machine.
#[cfg(lumus_mobile)]
#[path = "../../android/core/src/book/subjects.rs"]
pub(crate) mod mobile;

#[derive(Debug, Clone)]
pub(super) enum Action {
    Reload,
    Loaded(u64, bool, Result<Catalog>),
    Term(Option<Term>),
    Select(usize),
    AskEnd(bool),
    ConfirmEnd,
    Back,
    Details(u64, Result<Detail>),
    Contacts(u64, Result<Detail>),
    Copy(String),
    Mail(String),
    Download(usize),
    Progress(u64),
    Done(Result<()>),
    Open(usize),
    Opened(Result<()>),
    Review,
    ToggleOld(usize),
    #[cfg(not(lumus_mobile))]
    SelectAllOld,
    #[cfg(not(lumus_mobile))]
    CloseReview,
    FinishReview(bool),
    Ask(usize, bool),
    Cancel,
    Delete,
}
use Action::*;
pub(crate) fn size(n: u64) -> String {
    if n >= 1_048_576 {
        format!("{:.1} MiB", n as f64 / 1_048_576.)
    } else if n >= 1024 {
        format!("{:.1} KiB", n as f64 / 1024.)
    } else {
        format!("{n} byte")
    }
}
#[cfg(not(lumus_mobile))]
fn msg(a: Action) -> Msg {
    Msg::Subjects(a)
}

#[derive(Default)]
pub(super) struct State {
    term: Option<Term>,
    data: Catalog,
    current: Option<Term>,
    review: Option<Vec<Subject>>,
    review_error: Option<&'static str>,
    loaded: bool,
    loading: bool,
    generation: u64,
    selected: Option<usize>,
    ask_end: bool,
    detail: Detail,
    transfer: Option<(Saved, u64)>,
    contacts_loading: bool,
    confirm: Option<(usize, bool)>,
    message: Option<String>,
    #[cfg(not(lumus_mobile))]
    error: bool,
    #[cfg(not(lumus_mobile))]
    copied_email: Option<String>,
}
impl State {
    fn old(&self, s: &Subject, current: Term) -> bool {
        s.course
            .term
            .is_some_and(|t| (1..=3).contains(&t.1) && t < current)
            && !self.data.reviewed.contains(&(s.site, current))
    }
    fn remove_files(&mut self, matches: impl Fn(&Saved) -> bool) -> Result<()> {
        self.confirm = None;
        let mut result = Ok(());
        self.data.local.retain(|r| {
            if !matches(r) {
                return true;
            }
            if remove_copy(&r.doc, &r.doc.dir(&r.subject)).is_err() {
                result = Err(DISK);
                return true;
            }
            false
        });
        self.detail.docs.retain(|d| !d.url.is_empty());
        self.show_saved();
        result
    }
    fn finish_review(&mut self, current: Term, delete: bool) -> Result<()> {
        let mut accounts = vec![];
        for r in &self.data.local {
            let s = &r.subject;
            if self.old(s, current) && !accounts.contains(&(s.site, s.owner)) {
                s.token()?;
                accounts.push((s.site, s.owner));
            }
        }
        if delete {
            let chosen = self.review.take().unwrap_or_default();
            if chosen.is_empty() {
                return Ok(());
            }
            self.remove_files(|r| {
                accounts.contains(&(r.subject.site, r.subject.owner))
                    && chosen.iter().any(|s| s.same_term(&r.subject))
                    && r.subject.course.term.is_some_and(|t| t < current)
            })?;
        }
        for (site, owner) in accounts {
            reminders::save(
                &root(site, owner).join("reviewed"),
                &serde_json::to_vec(&current).map_err(|_| DISK)?,
            )?;
            self.data.reviewed.push((site, current));
        }
        self.review = None;
        Ok(())
    }
    pub(super) fn chat_courses(&self) -> impl Iterator<Item = (&str, &str)> {
        self.data
            .subjects
            .iter()
            .map(|s| (s.course.name.as_str(), s.course.list_code()))
    }
    pub(super) fn downloading(&self) -> bool {
        self.transfer.is_some()
    }
    pub(super) fn selected(&self) -> bool {
        self.selected.is_some()
    }
    #[cfg(not(lumus_mobile))]
    pub(super) fn cancel_prompt(&mut self) -> bool {
        let active = self.confirm.is_some() || self.ask_end;
        self.confirm = None;
        self.ask_end = false;
        active
    }
    pub(super) fn reset(&mut self) {
        *self = Self {
            generation: self.generation + 1,
            transfer: self.transfer.take(),
            ..Self::default()
        };
    }
    fn local(&self, s: &Subject, d: &Doc) -> Option<usize> {
        self.data
            .local
            .iter()
            .position(|r| r.subject.same(s) && r.doc.key == d.key)
    }
    fn show_saved(&mut self) {
        let Some(s) = self.selected.and_then(|i| self.data.subjects.get(i)) else {
            return;
        };
        for r in &self.data.local {
            if r.subject.same(s) && !self.detail.docs.iter().any(|d| d.key == r.doc.key) {
                self.detail.docs.push(r.doc.clone());
            }
        }
    }
}
#[cfg(not(lumus_mobile))]
impl App {
    pub(super) fn ensure_subjects(&mut self) -> Task<Msg> {
        if self.page != Page::Agenda || self.guide.step != 0 || !(self.ready() || self.preview) {
            return Task::none();
        }
        let online = self.section == SUBJECTS;
        let current = self.studies.term(self.now.date());
        if self.subjects.current != Some(current) && !self.preview {
            if self.subjects.downloading() {
                return Task::none();
            }
            self.subjects.reset();
        } else if !online || self.subjects.loaded {
            return Task::none();
        }
        self.load_subjects(online)
    }
    pub(super) fn load_subjects(&mut self, online: bool) -> Task<Msg> {
        if self.subjects.loaded || self.subjects.loading {
            return Task::none();
        }
        let sites = crate::synced_sites(&self.studies, &self.off);
        let state = &mut self.subjects;
        state.current = Some(self.studies.term(self.now.date()));
        state.term = state.current;
        if self.preview {
            state.loaded = true;
            state.data.subjects = self
                .portal
                .classes
                .iter()
                .enumerate()
                .map(|(i, c)| Subject {
                    site: SITES[0],
                    owner: Owner {
                        id: 0,
                        session: [0; 32],
                    },
                    course: Course {
                        id: i as u64,
                        short: c.code.clone(),
                        name: c.name.clone(),
                        term: state.term,
                    },
                })
                .collect();
            return Task::none();
        }
        state.generation += 1;
        let gen_id = state.generation;
        state.loading = true;
        worker(
            move || catalog(sites, online),
            move |r| msg(Loaded(gen_id, online, r)),
        )
    }
    pub(super) fn subject_action(&mut self, a: Action) -> Task<Msg> {
        match &a {
            Term(term) if *term != self.subjects.term => self.animate(Change::SubjectList),
            Select(i) if *i < self.subjects.data.subjects.len() => {
                self.animate(Change::SubjectDetail(true))
            }
            Back => self.animate(Change::SubjectDetail(false)),
            Loaded(g, true, _) if *g == self.subjects.generation && self.section == SUBJECTS => {
                self.animate(Change::SubjectList)
            }
            ToggleOld(i) => self.animate(Change::ReviewChoice(*i)),
            _ => {}
        }
        let state = &mut self.subjects;
        match a {
            Reload if !state.downloading() => {
                let term = state.term;
                state.reset();
                let task = self.load_subjects(true);
                self.subjects.term = term;
                return Task::batch([
                    task,
                    self.update(Msg::Classroom(gcal::classroom::Action::Sync)),
                ]);
            }
            Loaded(g, online, r) if state.generation == g => {
                state.loading = false;
                state.confirm = None;
                state.review = None;
                state.review_error = None;
                state.loaded = online;
                match r {
                    Ok(data) => state.data = data,
                    Err(e) => state.message = Some(e.into()),
                }
                if !online {
                    return self.ensure_subjects();
                }
            }
            Term(term) => {
                state.term = term;
                state.confirm = None;
                state.ask_end = false;
                state.message = None;
                state.error = false;
                self.query.clear();
                self.reset_scroll_fades();
                return top();
            }
            AskEnd(ask) => state.ask_end = ask,
            ConfirmEnd if state.ask_end => {
                state.ask_end = false;
                let Some((term, code)) = state
                    .selected
                    .and_then(|i| state.data.subjects.get(i))
                    .map(Subject::end_key)
                else {
                    return Task::none();
                };
                if let Err(e) = self.ended.toggle(term, code, self.now.date(), self.preview) {
                    state.message = Some(e.into());
                    state.error = true;
                    return Task::none();
                }
                state.message = None;
                state.error = false;
                self.google_checked = None;
                return if self.preview {
                    self.google_tick()
                } else {
                    Task::batch([self.google_tick(), self.start_exams(false)])
                };
            }
            Select(i) => {
                state.ask_end = false;
                let Some(s) = state.data.subjects.get(i).cloned() else {
                    return Task::none();
                };
                state.confirm = None;
                state.selected = Some(i);
                state.generation += 1;
                let g = state.generation;
                state.message = None;
                state.error = false;
                state.copied_email = None;
                state.detail = Detail::default();
                state.show_saved();
                state.loading = !self.preview;
                if self.preview {
                    state.detail.teachers = vec![
                        ("Nguyễn An".into(), Some("an@example.edu".into())),
                        ("Trần Minh".into(), None),
                    ];
                    state.detail.docs = vec![
                        Doc {
                            section: "Tuần 1: Giới thiệu".into(),
                            name: "Đề cương môn học.pdf".into(),
                            bytes: 156008,
                            key: [0; 32],
                            url: String::new(),
                        },
                        Doc {
                            section: "Tuần 2: Thực hành".into(),
                            name: "Bài thực hành 01.zip".into(),
                            bytes: 2034567,
                            key: [1; 32],
                            url: String::new(),
                        },
                    ];
                    state.detail.links = vec![Link {
                        section: "Tuần 2: Thực hành".into(),
                        name: "Bài đọc thêm (Google Drive)".into(),
                        url: "https://drive.google.com/file/d/example/view".into(),
                    }];
                    self.reset_scroll_fades();
                    return top();
                }
                let contact = s.clone();
                state.contacts_loading = true;
                self.reset_scroll_fades();
                return Task::batch([
                    top(),
                    worker(move || detail(&s, false), move |r| msg(Details(g, r))),
                    worker(move || detail(&contact, true), move |r| msg(Contacts(g, r))),
                ]);
            }
            Back => {
                state.ask_end = false;
                state.selected = None;
                state.generation += 1;
                state.loading = false;
                state.message = None;
                state.error = false;
                state.copied_email = None;
                state.confirm = None;
                self.reset_scroll_fades();
                return top();
            }
            Contacts(g, r) if state.generation == g => {
                state.contacts_loading = false;
                match r {
                    Ok(detail) => {
                        state.detail.teachers = detail.teachers;
                        state.detail.errors.extend(detail.errors)
                    }
                    Err(e) => state.detail.errors.push(e.into()),
                }
            }
            Details(g, r) if state.generation == g => {
                state.loading = false;
                match r {
                    Ok(detail) => {
                        state.detail.docs = detail.docs;
                        state.detail.links = detail.links;
                        state.detail.errors.extend(detail.errors)
                    }
                    Err(e) => {
                        state.message = Some(e.into());
                        state.error = true;
                    }
                }
                state.show_saved();
            }
            Copy(address) => {
                state.copied_email = Some(address.clone());
                state.message = None;
                state.error = false;
                return iced::clipboard::write(address);
            }
            Mail(address) if !self.preview && email(&address) => {
                return worker(
                    move || launch(&format!("mailto:{address}")),
                    |r| msg(Opened(r)),
                );
            }
            Open(i) if !self.preview => {
                if let Some(item) = state.data.local.get(i).cloned() {
                    return worker(move || open(&item), |r| msg(Opened(r)));
                }
            }
            Opened(r) => {
                state.error = r.is_err();
                state.message = r.err().map(str::to_owned);
            }
            Download(i) if !self.preview && !state.downloading() => {
                let Some(subject) = state
                    .selected
                    .and_then(|i| state.data.subjects.get(i))
                    .cloned()
                else {
                    return Task::none();
                };
                let Some(doc) = state.detail.docs.get(i).cloned() else {
                    return Task::none();
                };
                if doc.url.is_empty() || state.local(&subject, &doc).is_some() {
                    return Task::none();
                }
                let item = Saved { subject, doc };
                state.message = None;
                state.error = false;
                state.transfer = Some((item.clone(), 0));
                let (send, recv) = iced::futures::channel::mpsc::unbounded();
                std::thread::spawn(move || {
                    let r = download(&item, |n| {
                        let _ = send.unbounded_send(Progress(n));
                    });
                    let _ = send.unbounded_send(Done(r));
                });
                return Task::run(recv, msg);
            }
            Progress(n) => {
                if let Some((_, bytes)) = &mut state.transfer {
                    *bytes = n
                }
            }
            Done(result) => {
                if let Some((r, _)) = state.transfer.take() {
                    match result {
                        Ok(()) => {
                            if state.data.subjects.iter().any(|s| s.same(&r.subject)) {
                                state.data.local.push(r)
                            }
                        }
                        Err(e) => {
                            state.message = Some(e.into());
                            state.error = true;
                        }
                    }
                }
            }
            Review => {
                state.review_error = None;
                state.review = Some(vec![]);
            }
            ToggleOld(i) => {
                if let Some(item) = state.data.local.get(i)
                    && state.old(&item.subject, self.studies.term(self.now.date()))
                    && let Some(chosen) = &mut state.review
                {
                    if let Some(index) = chosen.iter().position(|s| s.same_term(&item.subject)) {
                        chosen.remove(index);
                    } else {
                        chosen.push(item.subject.clone());
                    }
                }
            }
            SelectAllOld => {
                let current = self.studies.term(self.now.date());
                if state.current == Some(current) && state.review.is_some() {
                    let mut all = vec![];
                    for item in &state.data.local {
                        if state.old(&item.subject, current)
                            && !all.iter().any(|s: &Subject| s.same_term(&item.subject))
                        {
                            all.push(item.subject.clone());
                        }
                    }
                    state.review = Some(all);
                }
            }
            CloseReview => {
                state.review = None;
                state.review_error = None;
            }
            FinishReview(delete) if !self.preview && !state.downloading() => {
                let current = self.studies.term(self.now.date());
                if state.current == Some(current) {
                    state.review_error = state.finish_review(current, delete).err();
                }
            }
            Ask(i, all) => state.confirm = Some((i, all)),
            Cancel => state.confirm = None,
            Delete if !self.preview => {
                if let Some((i, all)) = state.confirm.take()
                    && let Some(item) = state.data.local.get(i).cloned()
                {
                    let err = state
                        .remove_files(|r| {
                            r.subject.same(&item.subject) && (all || r.doc.key == item.doc.key)
                        })
                        .err()
                        .map(str::to_owned);
                    state.error = err.is_some();
                    state.message = err;
                }
            }
            _ => {}
        }
        Task::none()
    }
}

#[cfg(not(lumus_mobile))]
impl State {
    fn remove_button(&self, p: Colors, i: usize, all: bool) -> El<'static> {
        if self.confirm == Some((i, all)) {
            row![
                p.text_action(label("Huỷ", 14, p.muted), msg(Cancel)),
                p.danger_btn(
                    label(
                        if all {
                            "Xoá các tệp trên máy"
                        } else {
                            "Xoá trên máy"
                        },
                        14,
                        p.danger
                    ),
                    msg(Delete),
                )
            ]
            .spacing(8)
            .align_y(Center)
            .into()
        } else {
            p.text_action(
                label(if all { "Xoá tất cả" } else { "Xoá" }, 14, p.danger),
                msg(Ask(i, all)),
            )
            .into()
        }
    }
    pub(super) fn storage(&self, p: Colors) -> El<'static> {
        let mut rows = vec![];
        for (i, item) in self.data.local.iter().enumerate() {
            let s = &item.subject;
            if self.data.local[..i].iter().any(|r| r.subject.same(s)) {
                continue;
            }
            let bytes = self
                .data
                .local
                .iter()
                .filter(|r| r.subject.same(s))
                .map(|r| r.doc.bytes)
                .sum();
            rows.push(
                row![
                    column![
                        label(s.course.name.clone(), 14, p.ink),
                        label(
                            format!("{}, {}, {}", s.site.name, s.course.short, size(bytes)),
                            12,
                            p.muted
                        )
                    ]
                    .width(Fill),
                    self.remove_button(p, i, true)
                ]
                .padding(10)
                .align_y(Center)
                .into(),
            );
        }
        let total = self.data.local.iter().map(|r| r.doc.bytes).sum();
        let mut body = column![row![
            label("Tài liệu đã tải", 16, p.ink).font(BOLD),
            gap(),
            label(size(total), 14, p.muted)
        ]]
        .spacing(8);
        if rows.is_empty() {
            body = body.push(label("Chưa có tài liệu nào được tải về.", 14, p.muted));
        } else {
            body = body.push(p.settings_group(rows));
        }
        if let Some(e) = &self.message {
            body = body.push(label(
                e.clone(),
                14,
                if self.error { p.danger } else { p.muted },
            ));
        }
        body.into()
    }
    fn course_view(
        &self,
        p: Colors,
        s: &Subject,
        ended: &Ended,
        preview: bool,
        narrow: bool,
    ) -> Column<'static, Msg> {
        let courses_url = format!("{}/course/view.php?id={}", s.site.url, s.course.id);
        let courses_btn = p
            .btn(
                label(
                    "Mở trên Courses",
                    14,
                    if preview { p.muted } else { p.blue },
                ),
                Msg::Open(courses_url.clone()),
                if preview { p.hover } else { p.tint },
            )
            .on_press_maybe((!preview).then_some(Msg::Open(courses_url)));
        let courses_el: El<'static> = if preview {
            p.tip(courses_btn, "Không khả dụng ở chế độ xem trước")
        } else {
            courses_btn.into()
        };
        let mut body = column![
            row![
                p.tip(p.square("left", msg(Back)), "Quay lại (Esc)"),
                column![
                    label(s.course.name.clone(), 22, p.ink).font(BOLD),
                    label(format!("{}, {}", s.site.name, s.course.short), 14, p.muted)
                ]
                .spacing(4)
                .width(Fill),
                courses_el
            ]
            .align_y(Center)
            .spacing(12)
        ]
        .width(Fill)
        .max_width(960)
        .spacing(14);
        let (term, code) = s.end_key();
        let done = ended.contains(&term, code);
        let action = if done {
            "Mở lại môn"
        } else {
            "Đánh dấu đã kết thúc"
        };
        if self.ask_end {
            let question = if code.is_empty() {
                "Chưa xác định được mã môn hoặc học kỳ. Chỉ đổi trạng thái trong Môn học và giữ nguyên lịch?"
            } else if done {
                "Hiện lại các buổi học trên thời khoá biểu và đồng bộ lại với Google Calendar nếu đã kết nối?"
            } else {
                "Gỡ các buổi học từ hôm nay khỏi thời khoá biểu và Google Calendar nếu đã kết nối? Lịch thi, hạn nộp và tài liệu vẫn được giữ."
            };
            body = body.push(
                container(
                    column![
                        label(question, 14, p.ink),
                        row![
                            p.btn(label(action, 14, p.blue), msg(ConfirmEnd), p.tint),
                            p.text_action(label("Huỷ", 14, p.muted), msg(AskEnd(false)))
                        ]
                        .spacing(12)
                        .align_y(Center),
                    ]
                    .spacing(10),
                )
                .width(Fill)
                .padding(12)
                .style(move |_| p.surface(12)),
            );
        } else {
            body = body.push(
                row![
                    done.then(|| {
                        container(label("Đã kết thúc", 12, p.muted))
                            .padding([3, 8])
                            .style(move |_| p.surface(6))
                    }),
                    p.btn(label(action, 14, p.blue), msg(AskEnd(true)), CLEAR)
                        .padding(if done { [4, 8] } else { [4, 0] })
                ]
                .spacing(10)
                .align_y(Center),
            );
        }
        if let Some(e) = &self.message {
            body = body.push(label(
                e.clone(),
                14,
                if self.error { p.danger } else { p.muted },
            ));
        }
        for e in &self.detail.errors {
            body = body.push(label(e.clone(), 14, p.danger))
        }
        body = body.push(label("Giảng viên", 16, p.ink).font(BOLD));
        if self.detail.teachers.is_empty() {
            body = body.push(label(
                if self.contacts_loading {
                    "Đang lấy thông tin giảng viên…"
                } else {
                    "Chưa có thông tin giảng viên từ Courses."
                },
                14,
                p.muted,
            ));
        } else {
            body = body.push(
                p.settings_group(
                    self.detail
                        .teachers
                        .iter()
                        .map(|(name, email)| {
                            let contact = email.as_ref().map(|mail| {
                                let copied = self.copied_email.as_deref() == Some(mail.as_str());
                                row![
                                    p.tip(
                                        p.text_action(
                                            label(mail.clone(), 14, p.blue),
                                            msg(Mail(mail.clone())),
                                        ),
                                        "Mở ứng dụng email",
                                    ),
                                    p.text_action(
                                        label(
                                            if copied {
                                                "Đã sao chép"
                                            } else {
                                                "Sao chép"
                                            },
                                            13,
                                            if copied { p.muted } else { p.blue },
                                        ),
                                        msg(Copy(mail.clone())),
                                    )
                                ]
                                .align_y(Center)
                                .spacing(4)
                            });
                            if narrow {
                                let mut col = column![
                                    row![icon("user", 16, p.muted), label(name.clone(), 14, p.ink)]
                                        .align_y(Center)
                                        .spacing(8)
                                ]
                                .spacing(4);
                                col = col.push(
                                    container(contact.map_or_else(
                                        || label("Chưa có email", 13, p.muted).into(),
                                        El::from,
                                    ))
                                    .padding(padding::left(24)),
                                );
                                col.padding(12).into()
                            } else {
                                let mut line = row![
                                    icon("user", 16, p.muted),
                                    label(name.clone(), 14, p.ink).width(Fill)
                                ]
                                .align_y(Center)
                                .spacing(8);
                                if let Some(contact) = contact {
                                    line = line.push(contact);
                                } else {
                                    line = line.push(label("Chưa có email", 13, p.muted));
                                }
                                line.padding(12).into()
                            }
                        })
                        .collect(),
                ),
            );
        }
        body = body.push(label("Tài liệu môn học", 16, p.ink).font(BOLD));
        if self.loading {
            body = body.push(label("Đang lấy tài liệu…", 14, p.muted));
        } else if self.detail.docs.is_empty() && self.detail.links.is_empty() {
            body = body.push(label(
                "Không có tệp tải trực tiếp. Mở trên Courses để xem các liên kết và nội dung khác.",
                14,
                p.muted,
            ));
        }
        // Links to documents join the files of their section; a section with only links gets its own.
        let link_rows = |section: &String| -> Vec<El<'static>> {
            self.detail
                .links
                .iter()
                .filter(|l| l.section == *section)
                .map(|link| {
                    let open_btn = p
                        .text_action(
                            label("Mở", 14, if preview { p.muted } else { p.blue }),
                            Msg::Open(link.url.clone()),
                        )
                        .on_press_maybe((!preview).then(|| Msg::Open(link.url.clone())));
                    let open_el: El<'static> = if preview {
                        p.tip(open_btn, "Không khả dụng ở chế độ xem trước")
                    } else {
                        open_btn.into()
                    };
                    row![
                        icon("open", 17, p.muted),
                        label(link.name.clone(), 14, p.ink).width(Fill),
                        open_el
                    ]
                    .align_y(Center)
                    .spacing(8)
                    .padding([10, 14])
                    .into()
                })
                .collect()
        };
        let mut i = 0;
        for group in self.detail.docs.chunk_by(|a, b| a.section == b.section) {
            let mut rows = vec![];
            for doc in group {
                let mut line = row![
                    icon("file", 17, p.muted),
                    column![
                        label(doc.name.clone(), 14, p.ink),
                        label(version_label(doc, &self.detail.docs), 12, p.muted)
                    ]
                    .spacing(3)
                    .width(Fill)
                ]
                .align_y(Center)
                .spacing(8);
                if let Some(index) = self.local(s, doc) {
                    if self.confirm != Some((index, false)) {
                        line = line.push(p.text_action(label("Mở", 14, p.blue), msg(Open(index))));
                    }
                    line = line.push(self.remove_button(p, index, false));
                } else if let Some((current, n)) = &self.transfer
                    && current.subject.same(s)
                    && current.doc.key == doc.key
                {
                    line = line.push(label(
                        format!("Đang tải {}%", n * 100 / doc.bytes.max(1)),
                        14,
                        p.blue,
                    ));
                } else if doc.bytes > LIMIT {
                    let over: El<'static> = if doc.url.is_empty() {
                        label("Tải trên Courses", 13, p.muted).into()
                    } else if preview {
                        p.tip(
                            label("Tải trên Courses", 13, p.muted),
                            "Không khả dụng ở chế độ xem trước",
                        )
                    } else {
                        p.text_action(
                            label("Tải trên Courses", 13, p.blue),
                            Msg::Open(
                                doc.url
                                    .replace("/webservice/pluginfile.php/", "/pluginfile.php/"),
                            ),
                        )
                        .into()
                    };
                    line = line.push(over);
                } else {
                    let blocked = self.downloading() || preview;
                    let dl = p
                        .btn(
                            label("Tải về", 14, if blocked { p.muted } else { p.blue }),
                            msg(Download(i)),
                            if blocked { p.hover } else { p.tint },
                        )
                        .on_press_maybe((!blocked).then_some(msg(Download(i))));
                    line = line.push(if preview {
                        p.tip(dl, "Không khả dụng ở chế độ xem trước")
                    } else if self.downloading() {
                        p.tip(dl, "Đang tải tệp khác…")
                    } else {
                        dl.into()
                    });
                }
                rows.push(line.padding([10, 14]).into());
                i += 1;
            }
            rows.extend(link_rows(&group[0].section));
            body = body
                .push(label(group[0].section.clone(), 14, p.muted).font(BOLD))
                .push(p.settings_group(rows));
        }
        let mut leftover = vec![];
        for link in &self.detail.links {
            let section = &link.section;
            if !self.detail.docs.iter().any(|d| d.section == *section)
                && !leftover.contains(&section)
            {
                leftover.push(section);
            }
        }
        for section in leftover {
            body = body
                .push(label(section.clone(), 14, p.muted).font(BOLD))
                .push(p.settings_group(link_rows(section)));
        }
        body
    }
}
#[cfg(not(lumus_mobile))]
impl App {
    pub(super) fn term_notice(&self, p: Colors) -> Option<El<'static>> {
        let state = &self.subjects;
        let current = self.studies.term(self.now.date());
        if self.page != Page::Agenda
            || self.guide.step != 0
            || state.current != Some(current)
            || state.downloading()
            || state.loading
        {
            return None;
        }
        let mut count = 0;
        let mut bytes = 0;
        let mut rows = vec![];
        for (i, item) in state.data.local.iter().enumerate() {
            let s = &item.subject;
            if !state.old(s, current) {
                continue;
            }
            let selected = state
                .review
                .as_ref()
                .is_some_and(|list| list.iter().any(|c| c.same_term(s)));
            if state.review.is_none() || selected {
                count += 1;
                bytes += item.doc.bytes;
            }
            if state.review.is_none()
                || state.data.local[..i].iter().any(|r| r.subject.same_term(s))
            {
                continue;
            }
            let (year, hk) = s.course.term?;
            let term = if hk == 3 {
                "Hè".into()
            } else {
                format!("HK {hk}")
            };
            rows.push(
                p.settings_btn(
                    row![
                        column![
                            label(s.course.name.clone(), 14, p.ink),
                            label(
                                format!(
                                    "{}, {}, {term} {year}–{}",
                                    s.site.name,
                                    s.course.short,
                                    year + 1
                                ),
                                13,
                                p.muted
                            )
                        ]
                        .width(Fill),
                        toggle(p, self.switch_progress(Change::ReviewChoice(i), selected))
                    ]
                    .align_y(Center)
                    .spacing(8),
                    msg(ToggleOld(i)),
                )
                .padding([8, 12])
                .width(Fill)
                .into(),
            );
        }
        if rows.is_empty() && count == 0 && state.review_error.is_none() {
            return None;
        }
        let mut body = column![label("Đã sang học kỳ mới", 16, p.ink).font(BOLD)].spacing(8);
        let box_btn = |text: String, text_color: Color, target: Msg, active: bool| {
            let mut b = p
                .btn(
                    label(text, 14, if active { text_color } else { p.muted }),
                    target.clone(),
                    p.paper,
                )
                .style(move |_, s| {
                    let hovered = matches!(s, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: Some(
                            if !active {
                                p.paper
                            } else if s == button::Status::Pressed {
                                mix(p.paper, p.blue, 0.08)
                            } else if hovered {
                                p.hover
                            } else {
                                p.paper
                            }
                            .into(),
                        ),
                        text_color: if active { text_color } else { p.muted },
                        border: border::rounded(8).width(1).color(p.line),
                        ..Default::default()
                    }
                });
            if !active {
                b = b.on_press_maybe(None);
            }
            b
        };
        let mut foot = Row::new().align_y(Center).spacing(8);
        if state.review.is_some() {
            body = body
                .push(label(
                    "Chọn môn để xoá tài liệu trên máy. Bản trên Courses vẫn được giữ.",
                    14,
                    p.ink,
                ))
                .push(p.settings_group(rows));
            foot = foot
                .push(p.text_action(label("Đóng", 14, p.muted), msg(CloseReview)))
                .push(box_btn(
                    "Chọn tất cả".into(),
                    p.blue,
                    msg(SelectAllOld),
                    true,
                ))
                .push(p.text_action(label("Giữ lại tất cả", 14, p.ink), msg(FinishReview(false))))
                .push(box_btn(
                    format!("Xoá {count} tệp ({})", size(bytes)),
                    p.danger,
                    msg(FinishReview(true)),
                    count > 0,
                ));
        } else {
            body = body.push(label(
                format!(
                    "Bạn có muốn xoá {count} tệp của các kỳ trước trên máy để giải phóng {}?",
                    size(bytes)
                ),
                14,
                p.ink,
            ));
            foot = foot
                .push(p.text_action(label("Giữ lại tất cả", 14, p.ink), msg(FinishReview(false))))
                .push(box_btn("Xem và xoá".into(), p.blue, msg(Review), true));
        }
        if let Some(error) = state.review_error {
            body = body.push(label(error, 14, p.danger));
        }
        body = body.push(foot.wrap().vertical_spacing(6));
        Some(
            container(body)
                .width(Fill)
                .padding(14)
                .style(move |_| panel(p.tint, 12))
                .into(),
        )
    }
    pub(super) fn subjects_view(&self, p: Colors) -> Column<'static, Msg> {
        let state = &self.subjects;
        let detail = state.selected.and_then(|i| state.data.subjects.get(i));
        let t = self.transition(Change::SubjectDetail(detail.is_some()));
        let offset = (10. * (1. - t)).round();
        let slide = if detail.is_some() {
            padding::left(offset)
        } else {
            padding::right(offset)
        };
        let p = p.fade(0.6 + 0.4 * t);
        if let Some(s) = detail {
            return state
                .course_view(p, s, &self.ended, self.preview, self.width < 760.)
                .padding(slide);
        }
        let current = self.studies.term(self.now.date());
        let (year, hk) = state.term.unwrap_or(current);
        let choose = |t| msg(Term(Some(t)));
        let no_term = state.term.is_none();
        let year_btn = |name, hint, target| {
            p.tip(
                p.btn(
                    container(icon(name, 20, if no_term { p.muted } else { p.ink })).center(40),
                    target,
                    CLEAR,
                )
                .padding(0),
                hint,
            )
        };
        let years = row![
            year_btn("left", "Năm trước", choose((year - 1, hk))),
            label(
                format!("{year} – {}", year + 1),
                15,
                if no_term { p.muted } else { p.ink }
            )
            .font(BOLD),
            year_btn("right", "Năm sau", choose((year + 1, hk)))
        ]
        .spacing(3)
        .align_y(Center);
        let mut options = vec![];
        for (n, name) in [(1, "HK 1"), (2, "HK 2"), (3, "Hè")] {
            options.push((
                name.to_owned(),
                state.term == Some((year, n)),
                choose((year, n)),
            ));
        }
        let small = self.width < 850.;
        let busy = state.loading || state.downloading();
        let reload = p
            .btn(
                row![
                    icon("refresh", 14, if busy { p.muted } else { p.blue }),
                    label("Làm mới", 14, if busy { p.muted } else { p.blue })
                ]
                .spacing(6)
                .align_y(Center),
                msg(Reload),
                CLEAR,
            )
            .on_press_maybe((!busy).then_some(msg(Reload)));
        let header = container(
            row![
                label("Môn học", if small { 22 } else { 28 }, p.ink).font(BOLD),
                gap(),
                (state.term != Some(current))
                    .then(|| p.text_action(label("Kỳ hiện tại", 14, p.blue), choose(current))),
                reload
            ]
            .spacing(8)
            .align_y(Center),
        )
        .center_y(48);
        let mut body = column![
            header,
            row![
                years,
                segmented(p, 62, options),
                state
                    .data
                    .subjects
                    .iter()
                    .any(|s| s.course.term.is_none())
                    .then(|| filter_button(p, "Chưa rõ kỳ".into(), no_term, msg(Term(None))))
            ]
            .spacing(12)
            .align_y(Center)
            .wrap()
            .vertical_spacing(6)
        ]
        .width(Fill)
        .max_width(1160)
        .padding(slide)
        .spacing(16);
        for error in &state.data.errors {
            body = body.push(label(error.clone(), 14, p.danger))
        }
        if let Some(text) = &state.message {
            body = body.push(label(
                text.clone(),
                14,
                if state.error { p.danger } else { p.muted },
            ));
        }
        let query = normalize(&self.query);
        let classroom = (state.term == Some(current))
            .then(|| self.classroom.subjects(p, &query))
            .flatten();
        let has_classroom = classroom.is_some();
        if let Some(classes) = classroom {
            body = body.push(classes);
        }
        if state.loading {
            return body.push(label("Đang lấy danh sách môn từ Courses…", 14, p.muted));
        }
        let reveal = self.transition(Change::SubjectList);
        let p = p.fade(0.6 + 0.4 * reveal);
        let mut rows = Vec::new();
        for (i, s) in state.data.subjects.iter().enumerate() {
            let c = &s.course;
            if c.term != state.term
                || !normalize(&format!("{} {}", c.name, c.short)).contains(&query)
            {
                continue;
            }
            let count = state
                .data
                .local
                .iter()
                .filter(|r| r.subject.same(s))
                .count();
            let (term, code) = s.end_key();
            rows.push(
                p.settings_btn(
                    row![
                        icon("book", 18, p.muted),
                        column![
                            label(c.name.clone(), 15, p.ink).font(BOLD),
                            label(format!("{}, {}", s.site.name, c.list_code()), 13, p.muted)
                        ]
                        .width(Fill)
                        .spacing(4),
                        self.ended.contains(&term, code).then(|| {
                            container(label("Đã kết thúc", 12, p.muted))
                                .padding([2, 8])
                                .style(move |_| p.surface(6))
                        }),
                        (count > 0).then(|| label(format!("{count} tệp trên máy"), 13, p.muted)),
                        icon("right", 16, p.muted)
                    ]
                    .spacing(12)
                    .align_y(Center),
                    msg(Select(i)),
                )
                .padding(row_padding(14., 16., reveal))
                .width(Fill)
                .into(),
            );
        }
        if rows.is_empty() && has_classroom {
            return body;
        }
        if rows.is_empty() {
            let (symbol, title, desc, action) = if !query.is_empty() {
                (
                    "search",
                    "Không tìm thấy môn phù hợp",
                    None,
                    Some(("Xoá tìm kiếm", Msg::Search(String::new()))),
                )
            } else if state.data.subjects.is_empty() {
                (
                    "book",
                    "Chưa có môn nào",
                    Some("Kiểm tra kết nối Courses trong Cài đặt.".into()),
                    Some(("Mở Cài đặt", Msg::Settings)),
                )
            } else {
                (
                    "book",
                    "Không có môn trong kỳ này",
                    Some("Hãy chọn học kỳ hoặc năm học khác.".into()),
                    (state.term != Some(current))
                        .then_some(("Về kỳ hiện tại", msg(Term(Some(current))))),
                )
            };
            body.push(self.state_block(
                p,
                symbol,
                title,
                desc,
                action.map(|(name, m)| row![p.btn(label(name, 14, p.blue), m, p.next)]),
            ))
        } else if self.width >= 1060. && rows.len() >= 2 {
            let mut grid = Column::new().spacing(12);
            let mut cards = rows.into_iter().map(|item| p.settings_group(vec![item]));
            while let Some(left) = cards.next() {
                let right = cards.next().unwrap_or_else(|| space().width(Fill).into());
                grid = grid.push(row![left, right].spacing(12));
            }
            body.push(grid)
        } else {
            body.push(p.settings_group(rows))
        }
    }
}

#[cfg(all(test, not(lumus_mobile)))]
mod tests {
    #[test]
    fn ended_scope() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        let mut ended = Ended::default();
        ended.toggle("26-27/1".into(), "CSC", day, true).unwrap();
        assert!(ended.hidden("26-27/1", "CSC", day));
        assert!(!ended.hidden("26-27/2", "CSC", day));
        assert!(!ended.hidden("26-27/1", "CSC", day.pred_opt().unwrap()));
        ended.toggle("26-27/1".into(), "CSC", day, true).unwrap();
        assert!(!ended.hidden("26-27/1", "CSC", day));
    }

    use super::*;
    use serde_json::json;
    #[test]
    fn term_review_only_offers_past_terms_and_remembers_the_choice() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Section(SUBJECTS));
        let current = (2026, 1);
        let mut subject = app.subjects.data.subjects[0].clone();
        assert!(app.term_notice(LIGHT).is_none());
        for term in [
            None,
            Some(current),
            Some((2026, 2)),
            Some((2025, 3)),
            Some((2024, 1)),
        ] {
            subject.course.term = term;
            app.subjects.data.local.push(Saved {
                subject: subject.clone(),
                doc: Doc {
                    section: String::new(),
                    name: "Test.pdf".into(),
                    bytes: 42,
                    key: [0; 32],
                    url: String::new(),
                },
            });
        }
        assert!(app.term_notice(LIGHT).is_some());
        let _ = app.subject_action(Review);
        assert!(app.subjects.review.as_ref().unwrap().is_empty());
        for i in 0..5 {
            let _ = app.subject_action(ToggleOld(i));
        }
        assert_eq!(app.subjects.review.as_ref().unwrap().len(), 2);
        let _ = app.subject_action(ToggleOld(3));
        let selected = app.subjects.review.as_ref().unwrap();
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].course.term, Some((2024, 1)));
        assert!(app.term_notice(DARK).is_some());
        app.subjects.data.reviewed.push((subject.site, current));
        assert!(app.term_notice(LIGHT).is_none());
        assert!(app.subjects.old(&subject, (2026, 2)));
        subject.site = SITES[1];
        assert!(app.subjects.old(&subject, current));
    }

    #[test]
    fn open_app_checks_again_at_the_term_boundary() {
        let (mut app, _) = App::new(true);
        app.preview = false;
        app.studies.faculty = Some(FACULTIES[1]);
        app.subjects.current = Some((2025, 3));
        app.subjects.loaded = true;
        let _ = app.ensure_subjects();
        assert_eq!(app.subjects.current, Some((2026, 1)));
        assert!(app.subjects.loading);
        let generation = app.subjects.generation;
        let _ = app.ensure_subjects();
        assert_eq!(generation, app.subjects.generation);
    }

    #[test]
    fn only_complete_authorized_files_are_published_and_can_be_downloaded_again() {
        let dir = std::env::temp_dir().join(format!(
            "cf-doc-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        let item = Saved {
            subject: Subject {
                site: SITES[0],
                owner: Owner {
                    id: 1,
                    session: [0; 32],
                },
                course: course(&json!({"id":1,"fullname":"Môn","shortname":"Test"})).unwrap(),
            },
            doc: Doc {
                section: String::new(),
                name: "../a.pdf".into(),
                bytes: 4,
                key: [0; 32],
                url: "private".into(),
            },
        };
        for bytes in [b"abc".as_slice(), b"abcde"] {
            assert!(save_document(&item, &dir, bytes, drop, || Ok(())).is_err());
            assert!(!dir.exists());
        }
        assert!(save_document(&item, &dir, &b"test"[..], drop, || Err(READ)).is_err());
        assert!(!dir.exists());
        for _ in 0..2 {
            let mut progress = 0;
            save_document(&item, &dir, &b"test"[..], |n| progress = n, || Ok(())).unwrap();
            assert_eq!(progress, 4);
            assert_eq!(fs::read(dir.join("document.pdf")).unwrap(), b"test");
            let meta = fs::read_to_string(dir.join("info.json")).unwrap();
            assert!(!meta.contains("private"));
            let (_, doc): (Course, Doc) = serde_json::from_str(&meta).unwrap();
            remove_copy(&doc, &dir).unwrap();
            assert!(!dir.exists());
        }
    }

    #[test]
    fn course_list_keeps_the_full_identifier_for_detail() {
        let mut c =
            course(&json!({"id":1,"fullname":"Môn","shortname":"CQ2627HK1_CSC10001_24"})).unwrap();
        assert_eq!(c.list_code(), "CSC10001");
        assert_eq!(c.short, "CQ2627HK1_CSC10001_24");
        c.short = "KHTNZERO-D".into();
        assert_eq!(c.list_code(), c.short);
    }

    #[test]
    fn enrolment_prefers_term_in_code_and_keeps_unknowns_separate() {
        let sample = |short: &str, start: i64| {
            course(&json!({"id":1,"fullname":"Môn","shortname":short,"startdate":start}))
                .unwrap()
                .term
        };
        assert_eq!(sample("CQ2627HK1_CSC10001_24", 0), Some((2026, 1)));
        assert_eq!(sample("CSC10001_25262_24", 0), Some((2025, 2)));
        assert_eq!(sample("CSC10001_CQ_2526_HK2", 0), Some((2025, 2)));
        assert_eq!(sample("other", 0), None);
        assert_eq!(sample("other", 1792108800), Some((2026, 1)));
        let aug_20 = NaiveDate::from_ymd_opt(2026, 8, 20)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .earliest()
            .unwrap()
            .timestamp();
        assert_eq!(sample("other", aug_20), Some((2026, 1)));
    }
    #[test]
    fn only_course_files_from_the_right_site_are_offered() {
        let site = SITES[0];
        let url = format!(
            "{}/webservice/pluginfile.php/1/mod_resource/content/1/notes.pdf?forcedownload=1",
            site.url
        );
        let file = json!({"type":"file","filename":"../../slides.pdf","filesize":12,"fileurl":url});
        let list = documents(
            site,
            &json!([{"name":"Tuần 1","modules":[{"contents":[file,file,{"type":"url"}]}]}]),
        )
        .unwrap();
        assert_eq!(list.len(), 1);
        let empty = json!({"type":"file","filename":"index.html","filesize":0,"fileurl":url});
        let page = json!([{"name":"Thực hành","modules":[{"contents":[empty]}]}]);
        assert!(documents(site, &page).unwrap().is_empty());
        let link = |u: &str| json!({"name":"Slide","contents":[{"type":"url","fileurl":u}]});
        let pages = json!([{"name":"Tuần 3","modules":[
            link("https://drive.google.com/file/d/1/view"),
            link("https://drive.google.com/file/d/1/view"),
            link("https://example.org/notes/Week3.PDF?x=1"),
            link("https://youtu.be/abc"),
            link("https://user@docs.google.com/d/1"),
            link("javascript:alert(1)")]}]);
        let found = links(&pages);
        assert_eq!(found.len(), 2);
        assert_eq!(
            (found[0].section.as_str(), found[0].name.as_str()),
            ("Tuần 3", "Slide")
        );
        assert!(links(&json!([{"modules":[{"contents":[{"type":"file"}]}]}])).is_empty());
        let mut old = list[0].clone();
        old.key = [0; 32];
        old.url.clear();
        let versions = [old, list[0].clone()];
        assert!(version_label(&versions[0], &versions).contains("Bản lưu trước"));
        assert!(version_label(&versions[1], &versions).contains("Bản trên Courses"));
        assert_eq!(list[0].section, "Tuần 1");
        assert_eq!(
            list[0].file(Path::new("data")),
            Path::new("data/document.pdf")
        );
        assert!(!list[0].url.contains('?'));
        assert!(file_url(SITES[1], &url).is_err());
        assert!(email("name+tag@example.edu"));
        assert!(!email("a@x.edu?bcc=b@x.edu"));
    }
    #[test]
    fn ending_a_subject_only_hides_its_lessons_from_today_until_reopened() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Section(SUBJECTS));
        let _ = app.subject_action(Select(0));
        let day = app.now.date().succ_opt().unwrap();
        let before = app.lessons_on(day).len();
        assert!(before > 0);
        let _ = app.subject_action(ConfirmEnd);
        assert_eq!(app.lessons_on(day).len(), before);
        let _ = app.subject_action(AskEnd(true));
        let _ = app.subject_action(ConfirmEnd);
        assert_eq!(app.lessons_on(day).len(), before - 1);
        let ended: Ended =
            serde_json::from_slice(&serde_json::to_vec(&app.ended).unwrap()).unwrap();
        assert!(ended.hidden("26-27/1", "CSC10006", day));
        assert!(!ended.hidden("26-27/2", "CSC10006", day));
        assert!(!ended.hidden("26-27/1", "CSC10009", day));
        assert!(!ended.hidden("26-27/1", "CSC10006", day - chrono::Days::new(7)));
        let _ = app.subject_action(AskEnd(true));
        let _ = app.subject_action(ConfirmEnd);
        assert_eq!(app.lessons_on(day).len(), before);
    }
    #[test]
    fn changing_term_and_leaving_detail_ignore_late_results() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Section(SUBJECTS));
        assert_eq!(app.subjects.term, Some((2026, 1)));
        let _ = app.subject_action(Select(0));
        let old = app.subjects.generation;
        assert_eq!(app.change, Some(Change::SubjectDetail(true)));
        let _ = app.subject_action(Back);
        assert_eq!(app.change, Some(Change::SubjectDetail(false)));
        let _ = app.subject_action(Term(Some((2025, 3))));
        assert_eq!(app.change, Some(Change::SubjectList));
        let _ = app.subject_action(Details(old, Err(READ)));
        let _ = app.update(Msg::Frame(app.frame + Duration::from_millis(300)));
        assert_eq!(app.transition(Change::SubjectList), 1.);
        assert!(app.subjects.message.is_none());
        assert_eq!(app.subjects.term, Some((2025, 3)));
    }
    #[test]
    #[ignore = "reads connected Courses accounts, only counts, no downloads"]
    fn live_current_term() {
        let current = portal::terms(Local::now().date_naive())[0];
        for site in SITES {
            let Some(token) = platform::saved(site).unwrap() else {
                continue;
            };
            let Ok((owner, courses)) = list(site, &token) else {
                eprintln!("{} unavailable", site.name);
                continue;
            };
            let active: Vec<_> = courses
                .into_iter()
                .filter(|c| c.term == Some(current))
                .collect();
            eprintln!("{} current={}", site.name, active.len());
            for course in active.into_iter().take(3) {
                let s = Subject {
                    site,
                    owner,
                    course,
                };
                let mut d = detail(&s, false).unwrap();
                d.teachers = detail(&s, true).unwrap().teachers;
                eprintln!(
                    "{} teachers={} emails={} files={} errors={}",
                    site.name,
                    d.teachers.len(),
                    d.teachers.iter().filter(|r| r.1.is_some()).count(),
                    d.docs.len(),
                    d.errors.len()
                );
            }
        }
    }
}
