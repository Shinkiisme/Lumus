// Moodle enrolments are a single index. Only opening a course fetches its contents.
#[path = "subjects/merge.rs"]
pub(crate) mod merge;
#[path = "subjects/updates.rs"]
pub(crate) mod updates;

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
pub(super) const NO_LIST: &str = "Mình chưa tải được danh sách môn. Kiểm tra mạng rồi thử lại nhé.";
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

// Kept beside the normal mark, under a term no course has, so older builds simply ignore it.
const CLOSED: &str = "closed ";
fn closing(keys: &[(String, String)]) -> Vec<(String, String)> {
    let key = |(term, code): &(String, String)| (format!("{CLOSED}{term}"), code.clone());
    keys.iter().map(key).collect()
}

// The courses whose lessons are over. That alone does not finish a course: see `Stage`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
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
    #[cfg(any(test, lumus_mobile))]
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
    // Saves what differs from `old`, keeping what another window marked meanwhile.
    pub(super) fn save_since(&self, old: &Self) -> Result<()> {
        let mut next = Self::load()?;
        next.0.retain(|e| !old.0.contains(e) || self.0.contains(e));
        for e in self.0.iter().filter(|e| !old.0.contains(e)) {
            if !next.contains(&e.0, &e.1) {
                next.0.push(e.clone());
            }
        }
        let dir = platform::data_dir();
        fs::create_dir_all(&dir).map_err(|_| DISK)?;
        reminders::save(
            &dir.join("ended.json"),
            &serde_json::to_vec(&next).map_err(|_| DISK)?,
        )
    }
    pub(super) fn all(&self, keys: &[(String, String)]) -> bool {
        !keys.is_empty() && keys.iter().all(|(t, c)| self.contains(t, c))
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
                next.0
                    .retain(|(t, c, _)| t.strip_prefix(CLOSED).unwrap_or(t) != term || c != code);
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
impl Ended {
    // The student said nothing more is to come, such as for a course without an exam.
    pub(super) fn closed(&self, keys: &[(String, String)]) -> bool {
        self.all(&closing(keys))
    }
    pub(super) fn close(
        &mut self,
        keys: &[(String, String)],
        day: NaiveDate,
        preview: bool,
    ) -> Result<()> {
        self.set_all(&closing(keys), true, day, preview)
    }
}
// How far a course is. Without lessons it still waits for its exam and its last work.
#[cfg(not(lumus_mobile))]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Learning,
    // No lessons left, and the exam has a day.
    Exam,
    // No lessons left; the exam has no time yet or some work is open.
    Waiting,
    Over,
}
// A course of this term that can be marked as ended.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Taken {
    pub name: String,
    pub keys: Vec<(String, String)>,
}
// Those of Courses, then the ones only the Portal knows.
fn taken(groups: &[merge::SubjectGroup], classes: &[portal::Class], current: Term) -> Vec<Taken> {
    let mut list: Vec<Taken> = (groups.iter())
        .filter(|g| g.term == Some(current))
        .map(|g| Taken {
            name: g.name.clone(),
            keys: merge::group_end_keys(&g.moodle),
        })
        .filter(|t| !t.keys.is_empty())
        .collect();
    let term = portal::names(current).0;
    for c in classes {
        let key = (term.clone(), c.code.clone());
        if (c.term.is_empty() || c.term == term) && !list.iter().any(|t| t.keys.contains(&key)) {
            list.push(Taken {
                name: c.name.clone(),
                keys: vec![key],
            });
        }
    }
    list
}
// Android keeps the list on disk; the desktop has to ask Courses.
pub(super) fn load_taken(
    now: chrono::NaiveDateTime,
    classes: &[portal::Class],
) -> Result<Vec<Taken>> {
    let studies = Studies::saved();
    let sites = crate::synced_sites(&studies, &crate::saved_off());
    let data = catalog(sites, cfg!(not(lumus_mobile)))?;
    if !data.errors.is_empty() {
        return Err(NO_LIST);
    }
    let current = studies.term(now.date());
    let groups = merge::group_subjects(&data.subjects, &[], current, &merge::MergeStore::load());
    Ok(taken(&groups, classes, current))
}
// The numeric user id survives a new login. Offline, require the same keychain session.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
struct Owner {
    id: u64,
    session: [u8; 32],
}
#[derive(Debug, Clone)]
pub(super) struct Subject {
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
fn course_page(site: Site, id: u64) -> String {
    format!("{}/course/view.php?id={id}", site.url)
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
    // Module id and file path: the same file keeps it when Courses serves a new revision.
    #[serde(skip)]
    item: String,
    // Changes only with the file itself; the address also changes when its settings are edited.
    #[serde(skip)]
    version: String,
}
// A link in a course page: a URL module, an anchor in its text, or a page to read on Courses.
#[derive(Debug, Clone)]
struct Link {
    section: String,
    name: String,
    url: String,
    item: String,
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
    // Items new since the student last opened the course; true for a replaced one.
    marks: std::collections::BTreeMap<String, bool>,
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
// Courses marks what this student may not open.
fn visible(rows: &Value) -> impl Iterator<Item = &Value> {
    rows.as_array()
        .into_iter()
        .flatten()
        .filter(|v| v["uservisible"] != false)
}
fn section_title(section: &Value) -> &str {
    section["name"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Tài liệu chung")
}
fn documents(site: Site, data: &Value) -> Result<Vec<Doc>> {
    let mut docs = vec![];
    if !data.is_array() {
        crate::check(data)?;
        return Err(READ);
    }
    for section in visible(data) {
        for module in visible(&section["modules"]) {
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
                let path = file["filepath"].as_str().unwrap_or("/");
                docs.push(Doc {
                    section: section_title(section).into(),
                    name: name.into(),
                    bytes,
                    key,
                    url: url.into(),
                    item: format!("{}{path}{name}", module["id"]),
                    version: format!("{name}:{}:{bytes}", file["timemodified"]),
                });
            }
        }
    }
    Ok(docs)
}
pub(crate) fn web_link(raw: &str) -> Option<Url> {
    Url::parse(raw).ok().filter(|url| {
        matches!(url.scheme(), "http" | "https")
            && url.username().is_empty()
            && url.password().is_none()
    })
}
// Links written in a section summary or a module description, except those back into this Courses.
fn anchors(site: Site, html: &Value) -> Vec<(String, Url)> {
    let own = web_link(site.url);
    let own = own.as_ref().and_then(Url::host_str);
    reminders::html_article(html.as_str().unwrap_or_default(), site.url)
        .parts()
        .into_iter()
        .filter_map(|(text, url)| {
            let url = web_link(&url?).filter(|u| u.host_str() != own)?;
            let name = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let name = if name.is_empty() || name == "[Ảnh]" {
                url.to_string()
            } else {
                name
            };
            Some((name, url))
        })
        .collect()
}
fn links(site: Site, data: &Value) -> Vec<Link> {
    let mut links: Vec<Link> = vec![];
    for section in visible(data) {
        let title = section_title(section);
        let mut add = |item: String, name: &str, url: Url| {
            if links.iter().all(|l| l.url != url.as_str()) {
                links.push(Link {
                    section: title.into(),
                    name: name.into(),
                    url: url.into(),
                    item,
                });
            }
        };
        for (name, url) in anchors(site, &section["summary"]) {
            add(format!("s{}:{url}", section["id"]), &name, url);
        }
        for module in visible(&section["modules"]) {
            let id = &module["id"];
            let named = |other: &Value| {
                [&module["name"], other]
                    .into_iter()
                    .find_map(|n| n.as_str().map(str::trim).filter(|n| !n.is_empty()))
                    .map(str::to_owned)
            };
            let kind = module["modname"].as_str().unwrap_or_default();
            // A page or a book is read on Courses itself.
            if matches!(kind, "page" | "book")
                && let Some(url) = module["url"].as_str().and_then(web_link)
            {
                let name = named(&Value::Null).unwrap_or_else(|| url.to_string());
                add(format!("{id}:url"), &name, url);
            }
            for item in module["contents"].as_array().into_iter().flatten() {
                let Some(url) = (item["type"] == "url")
                    .then(|| item["fileurl"].as_str().and_then(web_link))
                    .flatten()
                else {
                    continue;
                };
                let name = named(&item["filename"]).unwrap_or_else(|| url.to_string());
                // A URL module holds one link, so pointing it elsewhere is an update.
                let key = if kind == "url" {
                    format!("{id}:url")
                } else {
                    format!("{id}:{url}")
                };
                add(key, &name, url);
            }
            for (name, url) in anchors(site, &module["description"]) {
                add(format!("{id}:{url}"), &name, url);
            }
        }
    }
    links
}
#[cfg(any(test, lumus_mobile))]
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
        .and_then(|v| Ok((documents(s.site, &v)?, links(s.site, &v))))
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
    Select(String),
    AskEnd(bool),
    ConfirmEnd,
    Close,
    // The course page a notice names.
    #[cfg(not(lumus_mobile))]
    OpenCourse(String),
    MergePicker(bool),
    MergeWith(String),
    SplitSource(String),
    Back,
    Details(u64, Vec<(Subject, Detail)>),
    Contacts(u64, Vec<(Subject, Detail)>),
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
        let text = format!("{:.1}", n as f64 / 1_048_576.).replace('.', ",");
        format!("{} MB", text.trim_end_matches(",0"))
    } else if n >= 1024 {
        format!("{:.0} KB", n as f64 / 1024.)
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
    merges: merge::MergeStore,
    current: Option<Term>,
    review: Option<Vec<Subject>>,
    review_error: Option<&'static str>,
    loaded: bool,
    pub(super) loading: bool,
    generation: u64,
    selected: Option<String>,
    ask_end: bool,
    merge_picker: bool,
    raw_details: Vec<(Subject, Detail)>,
    raw_contacts: Vec<(Subject, Detail)>,
    #[cfg(not(lumus_mobile))]
    class_marks: std::collections::BTreeMap<String, bool>,
    #[cfg(not(lumus_mobile))]
    unseen: updates::Unseen,
    // A course to open as soon as the list is there.
    #[cfg(not(lumus_mobile))]
    wanted: Option<String>,
    transfer: Option<(Saved, u64)>,
    contacts_loading: bool,
    // The list was just brought up to date.
    pub(super) fresh: Option<Instant>,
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
        let active = self.confirm.is_some() || self.ask_end || self.merge_picker;
        self.confirm = None;
        self.ask_end = false;
        self.merge_picker = false;
        active
    }
    #[cfg(not(lumus_mobile))]
    pub(super) fn refresh_unseen(&mut self, classes: &[crate::classroom::ClassView]) {
        self.unseen = updates::Unseen::load(&platform::data_dir(), &self.data.subjects, classes);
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
}
#[cfg(not(lumus_mobile))]
fn fetch_group_details(members: Vec<Subject>) -> Vec<(Subject, Detail)> {
    members
        .into_iter()
        .map(|s| {
            let d = detail(&s, false).unwrap_or_else(|e| Detail {
                errors: vec![e.to_owned()],
                ..Detail::default()
            });
            (s, d)
        })
        .collect()
}
#[cfg(not(lumus_mobile))]
fn fetch_group_contacts(members: Vec<Subject>) -> Vec<(Subject, Detail)> {
    members
        .into_iter()
        .map(|s| {
            let d = detail(&s, true).unwrap_or_else(|e| Detail {
                errors: vec![e.to_owned()],
                ..Detail::default()
            });
            (s, d)
        })
        .collect()
}
#[cfg(not(lumus_mobile))]
impl App {
    fn subject_groups(&self) -> Vec<merge::SubjectGroup> {
        let current = self
            .subjects
            .current
            .unwrap_or_else(|| self.studies.term(self.now.date()));
        merge::group_subjects(
            &self.subjects.data.subjects,
            // Empty in the preview unless a capture fills it with invented classes.
            self.classroom.classes(),
            current,
            &self.subjects.merges,
        )
    }
    // None until the list has been loaded without trouble.
    pub(super) fn known_taken(&self) -> Option<Vec<Taken>> {
        let current = self.studies.term(self.now.date());
        let state = &self.subjects;
        (self.preview
            || state.loaded && state.current == Some(current) && state.data.errors.is_empty())
        .then(|| taken(&self.subject_groups(), &self.portal.classes, current))
    }
    // The course whose page is open.
    pub(super) fn subject_on_screen(&self) -> Option<String> {
        let id = (self.section == SUBJECTS).then_some(self.subjects.selected.as_ref()?)?;
        let groups = self.subject_groups().into_iter();
        groups.filter(|g| g.id == *id).map(|g| g.name).next()
    }
    pub(super) fn subject_id(&self, course: &str) -> Option<String> {
        let wanted = super::planner::subject_key(course);
        (self.subject_groups().into_iter())
            .find(|g| super::planner::subject_key(&g.name) == wanted)
            .map(|g| g.id)
    }
    // The first course of a list, or the first one with a Classroom class.
    #[cfg(debug_assertions)]
    pub(super) fn first_subject_id(&self, classroom: bool) -> Option<String> {
        self.subject_groups()
            .into_iter()
            .find(|g| !classroom || !g.classroom.is_empty())
            .map(|g| g.id)
    }
    #[cfg(debug_assertions)]
    pub(super) fn end_all(&mut self) {
        for t in self.known_taken().unwrap_or_default() {
            let _ = self.ended.set_all(&t.keys, true, self.now.date(), true);
        }
    }
    pub(super) fn sync_subjects_after_classroom(&mut self) {
        if self.preview {
            return;
        }
        self.subjects.merges = merge::MergeStore::load();
        if let Some(selected) = self.subjects.selected.clone() {
            let groups = self.subject_groups();
            if !groups.iter().any(|g| g.id == selected) {
                self.subjects.selected = None;
                self.subjects.ask_end = false;
                self.subjects.merge_picker = false;
                self.subjects.raw_details.clear();
                self.subjects.raw_contacts.clear();
                self.subjects.loading = false;
                self.subjects.contacts_loading = false;
                self.subjects.generation += 1;
            }
        }
    }
    // Opens the course a notice points at; one that is not listed opens in the browser.
    fn open_wanted(&mut self) -> Task<Msg> {
        if self.section != SUBJECTS {
            self.subjects.wanted = None;
        }
        let Some(link) = self.subjects.wanted.clone() else {
            return Task::none();
        };
        let group = self.subject_groups().into_iter().find(|g| {
            g.moodle
                .iter()
                .any(|s| course_page(s.site, s.course.id) == link)
                || g.classroom.iter().any(|c| c.link == link)
        });
        if let Some(group) = group {
            self.subjects.wanted = None;
            return self.open_group(group);
        }
        if self.subjects.loaded {
            self.subjects.wanted = None;
            return self.update(Msg::Open(link));
        }
        self.ensure_subjects()
    }
    fn open_group(&mut self, group: merge::SubjectGroup) -> Task<Msg> {
        let state = &mut self.subjects;
        state.ask_end = false;
        state.merge_picker = false;
        state.confirm = None;
        state.selected = Some(group.id.clone());
        state.generation += 1;
        let g = state.generation;
        state.message = None;
        state.error = false;
        state.copied_email = None;
        state.raw_details.clear();
        state.raw_contacts.clear();
        state.class_marks.clear();
        if !self.preview && !group.classroom.is_empty() {
            // Disconnecting deletes these files: do not write one back behind it.
            if let Ok((_guard, account)) = crate::classroom::locked() {
                let classes: Vec<_> = group
                    .classroom
                    .iter()
                    .filter(|c| c.account == account)
                    .cloned()
                    .collect();
                let now = chrono::Utc::now().timestamp();
                state.class_marks = updates::open_classes(&platform::data_dir(), &classes, now);
            }
            state.refresh_unseen(self.classroom.classes());
        }
        if self.preview {
            state.loading = false;
            state.contacts_loading = false;
            // The captures show one new attachment.
            state.class_marks = group
                .classroom
                .iter()
                .flat_map(|c| &c.feed)
                .flat_map(|u| &u.rows)
                .filter(|r| r.kind.is_empty())
                .take(1)
                .map(|r| (r.key.clone(), false))
                .collect();
            if let Some(first) = group.moodle.first().cloned() {
                state.raw_contacts.push((
                    first.clone(),
                    Detail {
                        teachers: vec![
                            ("Nguyễn An".into(), Some("an@example.edu".into())),
                            ("Trần Minh".into(), None),
                        ],
                        ..Detail::default()
                    },
                ));
                state.raw_details.push((
                    first,
                    Detail {
                        docs: vec![
                            Doc {
                                section: "Tuần 1: Giới thiệu".into(),
                                name: "Đề cương môn học.pdf".into(),
                                bytes: 156008,
                                key: [0; 32],
                                url: String::new(),
                                item: "1".into(),
                                version: String::new(),
                            },
                            Doc {
                                section: "Tuần 2: Thực hành".into(),
                                name: "Bài thực hành 01.zip".into(),
                                bytes: 2034567,
                                key: [1; 32],
                                url: String::new(),
                                item: "2".into(),
                                version: String::new(),
                            },
                        ],
                        links: vec![Link {
                            section: "Tuần 2: Thực hành".into(),
                            name: "Bài đọc thêm (Google Drive)".into(),
                            url: "https://drive.google.com/file/d/example/view".into(),
                            item: "3".into(),
                        }],
                        marks: [("2".to_owned(), true), ("3".to_owned(), false)].into(),
                        ..Detail::default()
                    },
                ));
            }
            self.reset_scroll_fades();
            return top();
        }
        if group.moodle.is_empty() {
            state.loading = false;
            state.contacts_loading = false;
            self.reset_scroll_fades();
            return top();
        }
        let members = group.moodle.clone();
        let contacts = group.moodle;
        state.loading = true;
        state.contacts_loading = true;
        self.reset_scroll_fades();
        Task::batch([
            top(),
            worker(
                move || Ok(fetch_group_details(members)),
                move |r| msg(Details(g, r.unwrap_or_default())),
            ),
            worker(
                move || Ok(fetch_group_contacts(contacts)),
                move |r| msg(Contacts(g, r.unwrap_or_default())),
            ),
        ])
    }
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
        let exams = if self.preview {
            self.scheduled_exams(None)
                .into_iter()
                .map(|(_, name, _, _)| name.to_owned())
                .collect()
        } else {
            Vec::new()
        };
        let state = &mut self.subjects;
        state.current = Some(self.studies.term(self.now.date()));
        state.term = state.current;
        if self.preview {
            state.merges = merge::MergeStore::default();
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
            for name in exams {
                if !state.data.subjects.iter().any(|s| s.course.name == name) {
                    state.data.subjects.push(Subject {
                        site: SITES[0],
                        owner: Owner {
                            id: 0,
                            session: [0; 32],
                        },
                        course: Course {
                            id: state.data.subjects.len() as u64,
                            short: String::new(),
                            name,
                            term: state.term,
                        },
                    });
                }
            }
            if let Some(subject) = state
                .data
                .subjects
                .iter()
                .find(|s| s.course.name == crate::preview::COURSES[0])
            {
                state.unseen.sample(subject, 2);
            }
            return Task::none();
        }
        state.merges = merge::MergeStore::load();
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
            Select(id) if self.subject_groups().iter().any(|g| &g.id == id) => {
                self.animate(Change::SubjectDetail(true))
            }
            Back => self.animate(Change::SubjectDetail(false)),
            Loaded(g, true, _) if *g == self.subjects.generation && self.section == SUBJECTS => {
                self.animate(Change::SubjectList)
            }
            ToggleOld(i) => self.animate(Change::ReviewChoice(*i)),
            _ => {}
        }
        match a {
            Reload if !self.subjects.downloading() => {
                let term = self.subjects.term;
                self.subjects.reset();
                let task = self.load_subjects(true);
                self.subjects.term = term;
                return Task::batch([
                    task,
                    self.update(Msg::Classroom(gcal::classroom::Action::Sync)),
                ]);
            }
            Loaded(g, online, r) if self.subjects.generation == g => {
                let state = &mut self.subjects;
                state.loading = false;
                state.fresh = online.then(Instant::now);
                state.confirm = None;
                state.review = None;
                state.review_error = None;
                state.loaded = online;
                state.merges = if self.preview {
                    merge::MergeStore::default()
                } else {
                    merge::MergeStore::load()
                };
                match r {
                    Ok(data) => state.data = data,
                    Err(e) => state.message = Some(e.into()),
                }
                if !self.preview {
                    state.refresh_unseen(self.classroom.classes());
                }
                if !online {
                    return self.ensure_subjects();
                }
                return self.open_wanted();
            }
            OpenCourse(link) => {
                let task = self.update(Msg::Section(SUBJECTS));
                self.subjects.selected = None;
                self.subjects.wanted = Some(link);
                return Task::batch([task, self.open_wanted()]);
            }
            Term(term) => {
                let state = &mut self.subjects;
                state.term = term;
                state.confirm = None;
                state.ask_end = false;
                state.merge_picker = false;
                state.message = None;
                state.error = false;
                self.query.clear();
                self.reset_scroll_fades();
                return top();
            }
            AskEnd(ask) => {
                self.subjects.ask_end = ask;
                if ask {
                    self.subjects.merge_picker = false;
                }
            }
            MergePicker(open) => {
                self.subjects.merge_picker = open;
                if open {
                    self.subjects.ask_end = false;
                }
            }
            MergeWith(target_id) => {
                let groups = self.subject_groups();
                let Some(cur) = groups
                    .iter()
                    .find(|g| Some(&g.id) == self.subjects.selected.as_ref())
                else {
                    return Task::none();
                };
                let Some(target) = groups.iter().find(|g| g.id == target_id) else {
                    return Task::none();
                };
                if cur.id == target.id || cur.term != target.term {
                    return Task::none();
                }
                let anchor = cur.source_keys()[0].clone();
                let mut next_merges = self.subjects.merges.clone();
                next_merges.merge_groups(cur.term, &cur.source_keys(), &target.source_keys());
                if !self.preview
                    && let Err(e) = next_merges.save()
                {
                    self.subjects.message = Some(e.into());
                    self.subjects.error = true;
                    return Task::none();
                }
                self.subjects.merges = next_merges;
                if let Some(next_group) = self
                    .subject_groups()
                    .into_iter()
                    .find(|g| g.source_keys().contains(&anchor))
                {
                    return self.open_group(next_group);
                }
            }
            SplitSource(source_key) => {
                let groups = self.subject_groups();
                let Some(cur) = groups
                    .iter()
                    .find(|g| Some(&g.id) == self.subjects.selected.as_ref())
                else {
                    return Task::none();
                };
                let others: Vec<String> = cur
                    .source_keys()
                    .into_iter()
                    .filter(|k| k != &source_key)
                    .collect();
                if others.is_empty() {
                    return Task::none();
                }
                let mut next_merges = self.subjects.merges.clone();
                next_merges.split_member(&source_key, &others);
                if !self.preview
                    && let Err(e) = next_merges.save()
                {
                    self.subjects.message = Some(e.into());
                    self.subjects.error = true;
                    return Task::none();
                }
                self.subjects.merges = next_merges;
                let anchor = others[0].clone();
                if let Some(next_group) = self
                    .subject_groups()
                    .into_iter()
                    .find(|g| g.source_keys().contains(&anchor))
                {
                    return self.open_group(next_group);
                }
            }
            ConfirmEnd if self.subjects.ask_end => {
                self.subjects.ask_end = false;
                let Some(group) = self
                    .subject_groups()
                    .into_iter()
                    .find(|g| Some(&g.id) == self.subjects.selected.as_ref())
                else {
                    return Task::none();
                };
                let keys = merge::group_end_keys(&group.moodle);
                if keys.is_empty() {
                    return Task::none();
                }
                let done = keys.iter().all(|(t, c)| self.ended.contains(t, c));
                if let Err(e) = self
                    .ended
                    .set_all(&keys, !done, self.now.date(), self.preview)
                {
                    self.subjects.message = Some(e.into());
                    self.subjects.error = true;
                    return Task::none();
                }
                self.subjects.message = None;
                self.subjects.error = false;
                self.google_checked = None;
                return self.google_tick();
            }
            Close => {
                let Some(group) = self
                    .subject_groups()
                    .into_iter()
                    .find(|g| Some(&g.id) == self.subjects.selected.as_ref())
                else {
                    return Task::none();
                };
                let keys = merge::group_end_keys(&group.moodle);
                let saved = self.ended.close(&keys, self.now.date(), self.preview);
                self.subjects.error = saved.is_err();
                self.subjects.message = saved.err().map(Into::into);
            }
            Select(id) => {
                let Some(group) = self.subject_groups().into_iter().find(|g| g.id == id) else {
                    return Task::none();
                };
                return self.open_group(group);
            }
            Back => {
                let state = &mut self.subjects;
                state.ask_end = false;
                state.merge_picker = false;
                state.selected = None;
                state.generation += 1;
                state.loading = false;
                state.contacts_loading = false;
                state.raw_details.clear();
                state.raw_contacts.clear();
                state.message = None;
                state.error = false;
                state.copied_email = None;
                state.confirm = None;
                self.reset_scroll_fades();
                return top();
            }
            Contacts(g, rows) if self.subjects.generation == g => {
                self.subjects.contacts_loading = false;
                self.subjects.raw_contacts = rows;
            }
            Details(g, mut rows) if self.subjects.generation == g => {
                if !self.preview {
                    let dir = platform::data_dir();
                    let now = chrono::Utc::now().timestamp();
                    for (s, d) in &mut rows {
                        if d.errors.is_empty() {
                            d.marks = updates::open(&dir, s, &d.docs, &d.links, now);
                        }
                    }
                    self.subjects.refresh_unseen(self.classroom.classes());
                }
                self.subjects.loading = false;
                self.subjects.raw_details = rows;
            }
            Copy(address) => {
                self.subjects.copied_email = Some(address.clone());
                self.subjects.message = None;
                self.subjects.error = false;
                return iced::clipboard::write(address);
            }
            Mail(address) if !self.preview && email(&address) => {
                return worker(
                    move || launch(&format!("mailto:{address}")),
                    |r| msg(Opened(r)),
                );
            }
            Open(i) if !self.preview => {
                if let Some(item) = self.subjects.data.local.get(i).cloned() {
                    return worker(move || open(&item), |r| msg(Opened(r)));
                }
            }
            Opened(r) => {
                self.subjects.error = r.is_err();
                self.subjects.message = r.err().map(str::to_owned);
            }
            Download(i) if !self.preview && !self.subjects.downloading() => {
                let Some(group) = self
                    .subject_groups()
                    .into_iter()
                    .find(|g| Some(&g.id) == self.subjects.selected.as_ref())
                else {
                    return Task::none();
                };
                let merged = merge::merge_detail(
                    &group,
                    &self.subjects.raw_details,
                    &self.subjects.raw_contacts,
                    &self.subjects.data.local,
                    &self.subjects.class_marks,
                );
                let Some(gdoc) = merged.docs.get(i) else {
                    return Task::none();
                };
                if gdoc.doc.url.is_empty() || gdoc.is_local {
                    return Task::none();
                }
                let item = Saved {
                    subject: gdoc.subject.clone(),
                    doc: gdoc.doc.clone(),
                };
                let state = &mut self.subjects;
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
                if let Some((_, bytes)) = &mut self.subjects.transfer {
                    *bytes = n
                }
            }
            Done(result) => {
                let state = &mut self.subjects;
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
                self.subjects.review_error = None;
                self.subjects.review = Some(vec![]);
            }
            ToggleOld(i) => {
                let current = self.studies.term(self.now.date());
                let state = &mut self.subjects;
                if let Some(item) = state.data.local.get(i)
                    && state.old(&item.subject, current)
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
                let state = &mut self.subjects;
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
                self.subjects.review = None;
                self.subjects.review_error = None;
            }
            FinishReview(delete) if !self.preview && !self.subjects.downloading() => {
                let current = self.studies.term(self.now.date());
                let state = &mut self.subjects;
                if state.current == Some(current) {
                    state.review_error = state.finish_review(current, delete).err();
                }
            }
            Ask(i, all) => self.subjects.confirm = Some((i, all)),
            Cancel => self.subjects.confirm = None,
            Delete if !self.preview => {
                let state = &mut self.subjects;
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
        group: &merge::SubjectGroup,
        all_groups: &[merge::SubjectGroup],
        app: &App,
    ) -> Column<'static, Msg> {
        let preview = app.preview;
        let narrow = app.width < 760.;
        let wide = app.width >= 1000.;
        let stage = app.stage(group);
        let paint = app.course_paint(p, &group.name, hatch::Kind::Normal);
        let merged = merge::merge_detail(
            group,
            &self.raw_details,
            &self.raw_contacts,
            &self.data.local,
            &self.class_marks,
        );
        let subtitle = [group.list_code.as_str(), group.source_label.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let mut open_buttons: Vec<El<'static>> = group
            .sources
            .iter()
            .filter(|src| !src.url.is_empty())
            .map(|src| {
                let blocked = preview && !src.classroom;
                let on = paint.on(p);
                let btn = on
                    .btn(
                        label(
                            src.label.clone(),
                            15,
                            if blocked { on.muted } else { on.ink },
                        ),
                        Msg::Open(src.url.clone()),
                        CLEAR,
                    )
                    .on_press_maybe((!blocked).then(|| Msg::Open(src.url.clone())));
                if blocked {
                    p.tip(btn, "Không khả dụng ở chế độ xem trước")
                } else {
                    btn.into()
                }
            })
            .collect();
        let mut head = row![
            p.tip(
                hatch::focusable(p, paint.on(p).square("left", msg(Back)), msg(Back), 20.),
                "Quay lại (Esc)"
            ),
            column![
                label(group.name.clone(), 26, paint.text).font(BOLD),
                label(subtitle, 15, paint.text.scale_alpha(0.88))
            ]
            .spacing(4)
            .width(Fill),
        ]
        .align_y(Center)
        .spacing(12);
        if open_buttons.len() == 1 && !narrow {
            head = head.push(open_buttons.pop().unwrap());
        }
        let header = hatch::block(
            container(head).center_y(118).width(Fill).padding([16, 12]),
            paint,
            hatch::shape(20., 0.58, 0.78),
        );
        let mut body = column![header].width(Fill).spacing(16);
        if !open_buttons.is_empty() {
            body = body.push(
                Row::with_children(open_buttons)
                    .spacing(8)
                    .wrap()
                    .vertical_spacing(6),
            );
        }

        // Rarely needed, so it comes after what the page is opened for.
        let mut manage = Column::new().width(Fill).spacing(16);
        let candidates: Vec<&merge::SubjectGroup> = if preview {
            vec![]
        } else {
            all_groups
                .iter()
                .filter(|g| g.term == group.term && g.id != group.id)
                .collect()
        };
        let end_keys = merge::group_end_keys(&group.moodle);
        let can_end = !end_keys.is_empty();
        let done = stage != Stage::Learning;
        let action = if done {
            "Mở lại môn"
        } else {
            "Không còn buổi học"
        };
        if can_end && self.ask_end {
            let question = if end_keys.iter().all(|(_, code)| code.is_empty()) {
                "Chưa xác định được mã môn hoặc học kỳ. Chỉ đổi trạng thái trong Môn học và giữ nguyên lịch?"
            } else if done {
                "Hiện lại các buổi học trên thời khoá biểu và đồng bộ lại với Google Calendar nếu đã kết nối?"
            } else {
                "Gỡ các buổi học từ hôm nay khỏi thời khoá biểu và Google Calendar nếu đã kết nối? Lịch thi, hạn nộp và tài liệu vẫn được giữ."
            };
            manage = manage.push(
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
            let mut actions = Row::new().spacing(10).align_y(Center);
            if can_end {
                actions = actions
                    .push(done.then(|| {
                        let name = if stage == Stage::Over {
                            "Đã kết thúc"
                        } else {
                            "Đã nghỉ học"
                        };
                        container(label(name, 14, p.muted))
                            .padding([3, 8])
                            .style(move |_| p.surface(6))
                    }))
                    .push(p.btn(label(action, 14, p.ink), msg(AskEnd(true)), p.soft))
                    .push((stage == Stage::Waiting).then(|| {
                        p.tip(
                            p.btn(label("Kết thúc hẳn", 14, p.ink), msg(Close), p.soft),
                            "Dùng khi môn không thi và không còn bài",
                        )
                    }));
            }
            if !candidates.is_empty() {
                actions = actions.push(p.btn(
                    label("Gộp với môn khác", 14, p.ink),
                    msg(MergePicker(!self.merge_picker)),
                    p.soft,
                ));
            }
            manage = manage.push(actions.wrap().vertical_spacing(6));
        }

        if self.merge_picker && !candidates.is_empty() {
            let rows: Vec<El<'static>> = candidates
                .iter()
                .map(|c| {
                    let info = [c.list_code.as_str(), c.source_label.as_str()]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(", ");
                    row![
                        column![label(c.name.clone(), 16, p.ink), label(info, 14, p.muted)]
                            .spacing(2)
                            .width(Fill),
                        p.btn(
                            label("Gộp", 14, p.blue).font(BOLD),
                            msg(MergeWith(c.id.clone())),
                            p.tint
                        )
                        .padding([5, 10])
                    ]
                    .spacing(10)
                    .align_y(Center)
                    .padding([8, 12])
                    .into()
                })
                .collect();
            manage = manage.push(
                container(
                    column![
                        row![
                            label("Chọn môn cùng kỳ để gộp", 14, p.ink).font(BOLD),
                            gap(),
                            p.text_action(label("Huỷ", 14, p.muted), msg(MergePicker(false)))
                        ]
                        .align_y(Center),
                        p.settings_group(rows)
                    ]
                    .spacing(8),
                )
                .width(Fill)
                .padding(12)
                .style(move |_| p.surface(12)),
            );
        }

        if let Some(e) = &self.message {
            body = body.push(label(
                e.clone(),
                14,
                if self.error { p.danger } else { p.muted },
            ));
        }
        for e in &merged.errors {
            body = body.push(label(e.clone(), 14, p.danger))
        }

        // Who teaches stands beside the materials, once the window has the room.
        let mut side = Column::new().width(Fill).spacing(16);
        if group.sources.len() >= 2 {
            let rows: Vec<El<'static>> = group
                .sources
                .iter()
                .map(|src| {
                    row![
                        icon(if src.classroom { "layers" } else { "book" }, 16, p.muted),
                        column![
                            label(src.tag.clone(), 16, p.ink),
                            label(src.detail.clone(), 14, p.muted)
                        ]
                        .spacing(2)
                        .width(Fill),
                        (!preview).then(|| {
                            p.text_action(
                                label("Tách", 14, p.danger),
                                msg(SplitSource(src.key.clone())),
                            )
                        })
                    ]
                    .spacing(8)
                    .align_y(Center)
                    .padding([8, 12])
                    .into()
                })
                .collect();
            side = side
                .push(label("Nguồn trong môn", 18, p.ink).font(BOLD))
                .push(p.settings_group(rows));
        }

        if !group.moodle.is_empty() {
            side = side.push(label("Giảng viên", 18, p.ink).font(BOLD));
            if merged.teachers.is_empty() {
                side = side.push(label(
                    if self.contacts_loading {
                        "Đang lấy thông tin giảng viên…"
                    } else {
                        "Chưa có thông tin giảng viên từ Courses."
                    },
                    14,
                    p.muted,
                ));
            } else {
                side = side.push(
                    p.settings_group(
                        merged
                            .teachers
                            .iter()
                            .map(|(name, email)| {
                                let contact = email.as_ref().map(|mail| {
                                    let copied =
                                        self.copied_email.as_deref() == Some(mail.as_str());
                                    row![
                                        // Takes what the icon leaves, so a long address never squeezes it.
                                        container(p.tip(
                                            p.text_action(
                                                label(mail.clone(), 14, p.blue),
                                                msg(Mail(mail.clone())),
                                            ),
                                            "Mở ứng dụng email",
                                        ))
                                        .width(if narrow || wide { Fill } else { iced::Shrink }),
                                        p.tip(
                                            p.small_square(
                                                if copied { "tick" } else { "copy" },
                                                msg(Copy(mail.clone())),
                                            ),
                                            if copied {
                                                "Đã sao chép"
                                            } else {
                                                "Sao chép email"
                                            },
                                        )
                                    ]
                                    .align_y(Center)
                                });
                                if narrow || wide {
                                    let mut col = column![
                                        row![
                                            icon("user", 16, p.muted),
                                            label(name.clone(), 16, p.ink)
                                        ]
                                        .align_y(Center)
                                        .spacing(8)
                                    ]
                                    .spacing(4);
                                    col = col.push(
                                        container(contact.map_or_else(
                                            || label("Chưa có email", 14, p.muted).into(),
                                            El::from,
                                        ))
                                        .padding(padding::left(24)),
                                    );
                                    col.padding(12).into()
                                } else {
                                    let mut line = row![
                                        icon("user", 16, p.muted),
                                        label(name.clone(), 16, p.ink).width(Fill)
                                    ]
                                    .align_y(Center)
                                    .spacing(8);
                                    if let Some(contact) = contact {
                                        line = line.push(contact);
                                    } else {
                                        line = line.push(label("Chưa có email", 14, p.muted));
                                    }
                                    line.padding(12).into()
                                }
                            })
                            .collect(),
                    ),
                );
            }
        }

        let mut main = Column::new().width(Fill).spacing(16);
        if !group.classroom.is_empty() {
            main = main.push(label("Bài tập Classroom", 18, p.ink).font(BOLD));
            if merged.classroom_work.is_empty() {
                main = main.push(label("Chưa có bài tập trên Classroom.", 14, p.muted));
            } else {
                let rows: Vec<El<'static>> = merged
                    .classroom_work
                    .iter()
                    .map(|item| {
                        let date = item
                            .work
                            .due
                            .and_then(|ts| chrono::DateTime::from_timestamp(ts, 0))
                            .map(|at| {
                                at.with_timezone(&Local)
                                    .format("%H:%M %d/%m/%Y")
                                    .to_string()
                            })
                            .unwrap_or_else(|| "Không có hạn".into());
                        let mut meta = vec![item.work.status.clone(), date];
                        if !item.source.is_empty() {
                            meta.push(item.source.clone());
                        }
                        let content = column![
                            label(item.work.title.clone(), 16, p.ink),
                            label(meta.join(", "), 14, p.muted)
                        ]
                        .width(Fill)
                        .spacing(3);
                        if !item.work.link.is_empty() {
                            p.settings_btn(
                                row![content, icon("open", 14, p.blue)]
                                    .align_y(Center)
                                    .spacing(8),
                                Msg::Open(item.work.link.clone()),
                            )
                            .width(Fill)
                            .padding([10, 14])
                            .into()
                        } else {
                            container(content).padding([10, 14]).into()
                        }
                    })
                    .collect();
                main = main.push(p.settings_group(rows));
            }
        }

        if !group.moodle.is_empty() || !merged.links.is_empty() {
            main = main.push(label("Tài liệu môn học", 18, p.ink).font(BOLD));
            if self.loading {
                main = main.push(label("Đang lấy tài liệu…", 14, p.muted));
            } else if merged.docs.is_empty() && merged.links.is_empty() {
                main = main.push(label(
                    "Môn này chưa có tài liệu hay liên kết. Mở trên Courses để xem nội dung khác.",
                    14,
                    p.muted,
                ));
            }
            let words = |parts: &[&str]| {
                parts
                    .iter()
                    .copied()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            // The whole row opens or downloads what it names.
            let press = |line: El<'static>, act: Option<Msg>| -> El<'static> {
                let row = p
                    .settings_btn(line, msg(Back))
                    .width(Fill)
                    .padding([10, 14]);
                match act {
                    Some(act) => hatch::focusable(p, row.on_press(act.clone()), act, 12.),
                    None if preview => p.tip(
                        row.on_press_maybe(None),
                        "Không khả dụng ở chế độ xem trước",
                    ),
                    None => row.on_press_maybe(None).into(),
                }
            };
            // Each row says whether it is old, so that new ones can go first.
            let link_rows = |section: &String| -> Vec<(bool, El<'static>)> {
                merged
                    .links
                    .iter()
                    .filter(|l| l.section == *section)
                    .map(|link| {
                        let meta = words(&[updates::label(link.mark), &link.source_tag]);
                        let content = column![label(link.name.clone(), 16, p.ink)]
                            .push((!meta.is_empty()).then(|| label(meta, 14, p.muted)))
                            .spacing(2)
                            .width(Fill);
                        let open = label("Mở", 14, if preview { p.muted } else { p.blue });
                        let line = row![icon("open", 17, p.muted), content, open]
                            .align_y(Center)
                            .spacing(8);
                        let act = (!preview).then(|| Msg::Open(link.url.clone()));
                        (link.mark.is_none(), press(line.into(), act))
                    })
                    .collect()
            };
            let mut i = 0;
            for chunk in merged.docs.chunk_by(|a, b| a.section == b.section) {
                let mut rows = vec![];
                for gdoc in chunk {
                    let s = &gdoc.subject;
                    let doc = &gdoc.doc;
                    let meta = words(&[
                        updates::label(gdoc.mark),
                        &merge::doc_version_label(gdoc, &merged.docs),
                        &gdoc.source_tag,
                    ]);
                    let mut line = row![
                        icon("file", 17, p.muted),
                        column![label(doc.name.clone(), 16, p.ink), label(meta, 14, p.muted)]
                            .spacing(3)
                            .width(Fill)
                    ]
                    .align_y(Center)
                    .spacing(8);
                    let mut act = None;
                    if let Some(index) = self.local(s, doc) {
                        if self.confirm != Some((index, false)) {
                            line = line.push(label("Mở", 14, p.blue));
                            act = Some(msg(Open(index)));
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
                    } else {
                        let large = doc.bytes > LIMIT;
                        if large && !doc.url.is_empty() && !preview {
                            act = Some(Msg::Open(
                                doc.url
                                    .replace("/webservice/pluginfile.php/", "/pluginfile.php/"),
                            ));
                        } else if !large && !preview && !self.downloading() {
                            act = Some(msg(Download(i)));
                        }
                        line = line.push(label(
                            if large {
                                "Tải trên Courses"
                            } else {
                                "Tải về"
                            },
                            14,
                            if act.is_some() { p.blue } else { p.muted },
                        ));
                    }
                    rows.push((gdoc.mark.is_none(), press(line.into(), act)));
                    i += 1;
                }
                rows.extend(link_rows(&chunk[0].section));
                rows.sort_by_key(|(old, _)| *old);
                main = main
                    .push(label(chunk[0].section.clone(), 14, p.muted).font(BOLD))
                    .push(p.settings_group(rows.into_iter().map(|(_, row)| row).collect()));
            }
            let mut leftover = vec![];
            for link in &merged.links {
                let section = &link.section;
                if !merged.docs.iter().any(|d| d.section == *section)
                    && !leftover.contains(&section)
                {
                    leftover.push(section);
                }
            }
            for section in leftover {
                main = main
                    .push(label(section.clone(), 14, p.muted).font(BOLD))
                    .push(p.settings_group(
                        link_rows(section).into_iter().map(|(_, row)| row).collect(),
                    ));
            }
        }
        if group.sources.len() < 2 && group.moodle.is_empty() {
            body.push(main).push(manage)
        } else if wide {
            body.push(
                row![
                    main.width(iced::Length::FillPortion(2)),
                    side.push(manage).width(iced::Length::FillPortion(1))
                ]
                .spacing(48),
            )
        } else {
            body.push(main).push(side).push(manage)
        }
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
    // The next lesson or exam of each subject, and whether it is an exam.
    fn stage(&self, g: &merge::SubjectGroup) -> Stage {
        let keys = merge::group_end_keys(&g.moodle);
        if !self.ended.all(&keys) {
            return Stage::Learning;
        }
        let key = planner::subject_key(&g.name);
        let same = |name: &str| planner::subject_key(name) == key;
        if self.scheduled_exams(None).iter().any(|e| same(e.1)) {
            Stage::Exam
        } else if self.ended.closed(&keys)
            || g.term != Some(self.studies.term(self.now.date()))
            || self.exams.fetched()
                && !self.exams.undated(self.now).any(same)
                && !self.open_work().any(|i| same(&i.course))
        {
            Stage::Over
        } else {
            Stage::Waiting
        }
    }
    fn upcoming_by_subject(
        &self,
    ) -> std::collections::BTreeMap<String, (NaiveDate, chrono::NaiveTime, bool)> {
        let mut upcoming = std::collections::BTreeMap::new();
        for offset in 0..14 {
            let day = self.now.date() + chrono::Days::new(offset);
            let mut blocks = self.blocks(day);
            blocks.sort_by_key(|b| b.start);
            for b in blocks {
                if day.and_time(b.end) > self.now {
                    upcoming.entry(planner::subject_key(&b.title)).or_insert((
                        day,
                        b.start,
                        b.kind == planner::Kind::Exam,
                    ));
                }
            }
        }
        // Exams are often announced further ahead than the two weeks of lessons above.
        for (at, name, ..) in self.scheduled_exams(None) {
            upcoming
                .entry(planner::subject_key(name))
                .or_insert((at.date(), at.time(), true));
        }
        upcoming
    }
    pub(super) fn subjects_view(&self, p: Colors) -> Column<'static, Msg> {
        let groups = self.subject_groups();
        let state = &self.subjects;
        let detail = state
            .selected
            .as_ref()
            .and_then(|id| groups.iter().find(|g| &g.id == id));
        let t = self.transition(Change::SubjectDetail(detail.is_some()));
        let offset = (10. * (1. - t)).round();
        let slide = if detail.is_some() {
            padding::left(offset)
        } else {
            padding::right(offset)
        };
        let p = p.fade(0.6 + 0.4 * t);
        if let Some(group) = detail {
            return state.course_view(p, group, &groups, self).padding(slide);
        }
        let current = self.studies.term(self.now.date());
        let (year, hk) = state.term.unwrap_or(current);
        let choose = |t| msg(Term(Some(t)));
        let no_term = state.term.is_none();
        let year_btn = |name, hint, target| {
            p.tip(
                p.btn(
                    controls::lively(
                        name,
                        20,
                        if no_term { p.muted } else { p.ink },
                        40.,
                        false,
                        (0., 0.),
                    ),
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
        let busy = state.loading || state.downloading();
        let reload = p
            .btn(
                row![
                    icon("refresh", 14, if busy { p.muted } else { p.blue }),
                    label(
                        if state.loading {
                            "Đang tải"
                        } else if state.fresh.is_some() {
                            "Vừa xong"
                        } else {
                            "Làm mới"
                        },
                        14,
                        if busy { p.muted } else { p.blue }
                    )
                    // The rest of the line stays where it is.
                    .width(66)
                    .wrapping(text::Wrapping::None)
                ]
                .spacing(6)
                .align_y(Center),
                msg(Reload),
                CLEAR,
            )
            .on_press_maybe((!busy).then_some(msg(Reload)));
        let reload = controls::with(reload, controls::Loading(state.loading));
        let controls = row![
            reload,
            (state.term != Some(current))
                .then(|| p.text_action(label("Kỳ hiện tại", 14, p.blue), choose(current))),
            years,
            segmented(p, 62, options),
            groups
                .iter()
                .any(|g| g.term.is_none())
                .then(|| filter_button(p, "Chưa rõ kỳ".into(), no_term, msg(Term(None))))
        ]
        .spacing(12)
        .align_y(Center)
        .wrap()
        .vertical_spacing(6);
        let mut body = Column::new().width(Fill).padding(slide.top(8)).spacing(16);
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
        if state.loading {
            body = body.push(label("Đang lấy danh sách môn từ Courses…", 14, p.muted));
        }
        let query = normalize(&self.query);
        let reveal = self.transition(Change::SubjectList);
        let p = p.fade(0.6 + 0.4 * reveal);
        let mut rows = Vec::new();
        let upcoming = self.upcoming_by_subject();
        let columns = if self.width >= 900. {
            4
        } else if self.width >= 680. {
            3
        } else {
            2
        };
        let w = ((self.width.min(BODY_MAX + 2. * self.gutter()) - 2. * self.gutter() + 20.)
            / columns as f32)
            .floor()
            - 20.;
        let h = if self.width >= 1300. { 184. } else { 160. };
        for g in &groups {
            if g.term != state.term {
                continue;
            }
            if !query.is_empty()
                && !normalize(&format!(
                    "{} {} {} {}",
                    g.name, g.list_code, g.source_label, g.search_text
                ))
                .contains(&query)
            {
                continue;
            }
            let count = state
                .data
                .local
                .iter()
                .filter(|r| g.moodle.iter().any(|s| s.same(&r.subject)))
                .count();
            let stage = self.stage(g);
            let resting = matches!(stage, Stage::Exam | Stage::Waiting);
            let key = planner::subject_key(&g.name);
            let next = upcoming
                .get(&key)
                .filter(|n| (stage == Stage::Learning || n.2) && state.term == Some(current));
            let work = self
                .open_work()
                .filter(|i| planner::subject_key(&i.course) == key)
                .count();
            let when = if let Some(&(day, time, _)) = next {
                let day_name = match (day - self.now.date()).num_days() {
                    0 => "Hôm nay".to_owned(),
                    1 => "Ngày mai".to_owned(),
                    n if n < 7 => weekday(day).to_owned(),
                    _ => format!("{} tháng {}", day.day(), day.month()),
                };
                let time = time.format("%H:%M");
                if resting {
                    format!("Thi {}, {time}", day_name.to_lowercase())
                } else {
                    format!("{day_name}, {time}")
                }
            } else if stage == Stage::Over {
                "Đã kết thúc".into()
            } else if resting
                && self
                    .exams
                    .undated(self.now)
                    .any(|n| planner::subject_key(n) == key)
            {
                "Chưa có giờ thi".into()
            } else {
                g.list_code.clone()
            };
            let mut info = vec![];
            if resting {
                info.push("Đã nghỉ học".to_owned());
            }
            if next.is_some_and(|n| n.2) {
                if !resting {
                    info.push("Thi".to_owned());
                }
            } else if work > 0 && stage != Stage::Over && state.term == Some(current) {
                info.push(format!("{work} bài"));
            }
            let new = state.unseen.count(&g.moodle, &g.classroom);
            if new > 0 && stage != Stage::Over {
                info.push(format!("{new} mục mới"));
            }
            if info.is_empty() && count > 0 {
                info.push(format!("{count} tệp trên máy"));
            }
            let info = info.join(", ");
            let paint = self.course_paint(
                p,
                &g.name,
                if stage == Stage::Over {
                    hatch::Kind::Finished
                } else {
                    hatch::Kind::Normal
                },
            );
            let ink = paint.text;
            let body = column![
                fitted(planner::short_name(&g.name), 19., 1.26, BOLD, ink),
                sized(info, 15., ink).font(BOLD),
                sized(when, 15., ink.scale_alpha(0.88))
            ]
            .padding(iced::Padding::new(16.).left(20).right(14).top(17));
            let open = msg(Select(g.id.clone()));
            let press = button(body)
                .width(w)
                .height(h)
                .padding(0)
                .on_press(open.clone())
                .style(move |_, s| button::Style {
                    border: paint.edge(p, 20., false, s),
                    ..Default::default()
                });
            let tile = hatch::focusable(
                p,
                hatch::block(press, paint, hatch::shape(20., 0.55, 0.64)),
                open,
                20.,
            );
            rows.push((next.map(|n| (n.0, n.1)), tile));
        }
        rows.sort_by_key(|(at, _)| (at.is_none(), *at));
        if rows.is_empty() {
            body = body.push(controls);
            if state.loading {
                return body;
            }
            let (symbol, title, desc, action) = if !query.is_empty() {
                (
                    "search",
                    "Không tìm thấy môn phù hợp",
                    None,
                    Some(("Xoá tìm kiếm", Msg::Search(String::new()))),
                )
            } else if groups.is_empty() {
                (
                    "book",
                    "Chưa có môn nào",
                    Some("Kiểm tra kết nối Courses hoặc Classroom trong Cài đặt.".into()),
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
        } else {
            let mut tiles = rows.into_iter().map(|(_, tile)| tile).peekable();
            let mut grid = Column::new().spacing(20);
            while tiles.peek().is_some() {
                grid = grid.push(Row::with_children(tiles.by_ref().take(columns)).spacing(20));
            }
            body.push(controls).push(grid)
        }
    }
}

#[cfg(all(test, not(lumus_mobile)))]
mod tests {
    #[test]
    fn a_card_names_an_exam_weeks_away_but_a_lesson_before_it_comes_first() {
        let (mut app, _) = App::new(true);
        let name = app.portal.classes[0].name.clone();
        let at = (app.now.date() + chrono::Days::new(20))
            .and_hms_opt(9, 55, 0)
            .unwrap();
        app.exams = exams::State::sample(&name, at, "");
        let key = planner::subject_key(&name);
        assert!(!app.upcoming_by_subject()[&key].2);
        app.portal.classes.clear();
        assert_eq!(
            app.upcoming_by_subject()[&key],
            (at.date(), at.time(), true)
        );
        let (day, block) = app.next_day_with_blocks().unwrap();
        assert_eq!((day, block.kind), (at.date(), planner::Kind::Exam));
    }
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
                    item: String::new(),
                    version: String::new(),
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
                item: String::new(),
                version: String::new(),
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
    fn every_link_of_a_course_is_shown() {
        let site = SITES[0];
        let link = |id: u64, u: &str| json!({"id":id,"modname":"url","name":"Slide","contents":[{"type":"url","fileurl":u}]});
        let own = format!("{}/mod/forum/view.php?id=3", site.url);
        let data = json!([
            {"id":1,"name":"Tuần 1",
             "summary":format!("<p><a href='https://zoom.us/j/1'>Phòng học</a> <a href='{own}'>Diễn đàn</a> <a href='/user/view.php?id=2'>GV</a> <a href='javascript:alert(1)'>x</a> <a href='https://a:b@example.org/'>y</a> <a href='https://meet.google.com/abc'><img src='/pix/banner.png'></a></p>"),
             "modules":[
                link(10, "https://youtu.be/abc"),
                link(11, "https://youtu.be/abc"),
                link(12, "https://drive.google.com/file/d/1/view"),
                link(13, "https://user@docs.google.com/d/1"),
                link(14, "javascript:alert(1)"),
                {"id":20,"modname":"label","name":"Ghi chú","description":"<a href=\"https://github.com/lop/bai-tap\">Mã nguồn</a>"},
                {"id":21,"modname":"page","name":"Đọc trước","url":format!("{}/mod/page/view.php?id=21", site.url),"contents":[{"type":"file","filename":"index.html","filesize":0}]},
                {"id":22,"modname":"url","uservisible":false,"name":"Ẩn","contents":[{"type":"url","fileurl":"https://hidden.example.org/"}]},
             ]},
            {"id":2,"name":"Ẩn","uservisible":false,"summary":"<a href='https://secret.example.org/'>Kín</a>","modules":[]},
        ]);
        let found = links(site, &data);
        let found: Vec<_> = found
            .iter()
            .map(|l| (l.name.as_str(), l.url.as_str(), l.item.as_str()))
            .collect();
        let page = format!("{}/mod/page/view.php?id=21", site.url);
        assert_eq!(
            found,
            vec![
                ("Phòng học", "https://zoom.us/j/1", "s1:https://zoom.us/j/1"),
                (
                    "https://meet.google.com/abc",
                    "https://meet.google.com/abc",
                    "s1:https://meet.google.com/abc"
                ),
                ("Slide", "https://youtu.be/abc", "10:url"),
                ("Slide", "https://drive.google.com/file/d/1/view", "12:url"),
                (
                    "Mã nguồn",
                    "https://github.com/lop/bai-tap",
                    "20:https://github.com/lop/bai-tap"
                ),
                ("Đọc trước", page.as_str(), "21:url"),
            ]
        );
        assert!(links(site, &json!([{"modules":[{"contents":[{"type":"file"}]}]}])).is_empty());
    }
    #[test]
    fn a_notice_opens_its_course_and_marks_go_first() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Section(SUBJECTS));
        let group = app
            .subject_groups()
            .into_iter()
            .find(|g| g.moodle.iter().any(|s| s.course.id == 1))
            .unwrap();
        let link = course_page(SITES[0], 1);
        let _ = app.update(Msg::Section(TODAY));
        let _ = app.update(Msg::Subjects(Action::OpenCourse(link)));
        assert_eq!(app.section, SUBJECTS);
        assert_eq!(app.subjects.selected.as_ref(), Some(&group.id));
        // The sample course has one replaced file and one new link.
        let merged = merge::merge_detail(
            &group,
            &app.subjects.raw_details,
            &[],
            &[],
            &Default::default(),
        );
        assert_eq!(merged.docs.len(), 2);
        assert_eq!(merged.links[0].mark, Some(false));
    }
    #[test]
    fn ending_a_subject_only_hides_its_lessons_from_today_until_reopened() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Section(SUBJECTS));
        let first_id = app
            .subject_groups()
            .into_iter()
            .find(|g| g.moodle.iter().any(|s| s.course.id == 0))
            .unwrap()
            .id;
        let _ = app.subject_action(Select(first_id));
        let day = app.now.date();
        let before = app.lessons_on(day).len();
        assert!(before > 0);
        let _ = app.subject_action(ConfirmEnd);
        assert_eq!(app.lessons_on(day).len(), before);
        let _ = app.subject_action(AskEnd(true));
        let _ = app.subject_action(ConfirmEnd);
        assert_eq!(app.lessons_on(day).len(), before - 1);
        let ended: Ended =
            serde_json::from_slice(&serde_json::to_vec(&app.ended).unwrap()).unwrap();
        assert!(ended.hidden("26-27/1", "CSC10121", day));
        assert!(!ended.hidden("26-27/2", "CSC10121", day));
        assert!(!ended.hidden("26-27/1", "CSC10009", day));
        assert!(!ended.hidden("26-27/1", "CSC10121", day - chrono::Days::new(7)));
        let _ = app.subject_action(AskEnd(true));
        let _ = app.subject_action(ConfirmEnd);
        assert_eq!(app.lessons_on(day).len(), before);
    }
    #[test]
    fn a_course_without_lessons_waits_for_its_exam_and_work() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Section(SUBJECTS));
        let group = (app.subject_groups().into_iter())
            .find(|g| g.moodle.iter().any(|s| s.course.id == 0))
            .unwrap();
        let keys = merge::group_end_keys(&group.moodle);
        let day = app.now.date();
        let at = (day + chrono::Days::new(9)).and_hms_opt(23, 0, 0).unwrap();
        app.exams = exams::State::sample(&group.name, at, "");
        assert_eq!(app.stage(&group), Stage::Learning);
        app.ended.set_all(&keys, true, day, true).unwrap();
        assert_eq!(app.stage(&group), Stage::Exam);
        // Even "nothing more to come" does not hide an exam with a day.
        app.ended.close(&keys, day, true).unwrap();
        assert_eq!(app.stage(&group), Stage::Exam);
        // Nothing is known of the exam, then the list was read and has none for this course.
        app.exams = Default::default();
        assert_eq!(app.stage(&group), Stage::Over);
        app.ended.set_all(&keys, false, day, true).unwrap();
        assert!(!app.ended.closed(&keys));
        app.ended.set_all(&keys, true, day, true).unwrap();
        assert_eq!(app.stage(&group), Stage::Waiting);
        app.exams.read_empty();
        app.items.clear();
        assert_eq!(app.stage(&group), Stage::Over);
        let mut later = group.clone();
        later.term = Some((2025, 1));
        app.exams = Default::default();
        assert_eq!(app.stage(&later), Stage::Over);
    }
    #[test]
    fn changing_term_and_leaving_detail_ignore_late_results() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Section(SUBJECTS));
        assert_eq!(app.subjects.term, Some((2026, 1)));
        let first_id = app.subject_groups()[0].id.clone();
        let _ = app.subject_action(Select(first_id));
        let old = app.subjects.generation;
        assert_eq!(app.change, Some(Change::SubjectDetail(true)));
        let _ = app.subject_action(Back);
        assert_eq!(app.change, Some(Change::SubjectDetail(false)));
        let _ = app.subject_action(Term(Some((2025, 3))));
        assert_eq!(app.change, Some(Change::SubjectList));
        let _ = app.subject_action(Details(old, vec![]));
        let _ = app.update(Msg::Frame(app.frame + Duration::from_millis(300)));
        assert_eq!(app.transition(Change::SubjectList), 1.);
        assert!(app.subjects.message.is_none());
        assert_eq!(app.subjects.term, Some((2025, 3)));
    }
    #[test]
    fn manual_merge_split_and_merged_end_work_across_groups() {
        let (mut app, _) = App::new(true);
        let _ = app.update(Msg::Section(SUBJECTS));
        let t1 = app.studies.term(app.now.date());
        app.subjects.data.subjects = vec![
            Subject {
                site: SITES[0],
                owner: Owner {
                    id: 1,
                    session: [0; 32],
                },
                course: Course {
                    id: 1,
                    name: "Cấu trúc dữ liệu - LT".into(),
                    short: "CQ2627HK1_CSC10007_LT".into(),
                    term: Some(t1),
                },
            },
            Subject {
                site: SITES[0],
                owner: Owner {
                    id: 1,
                    session: [0; 32],
                },
                course: Course {
                    id: 2,
                    name: "Cấu trúc dữ liệu - TH".into(),
                    short: "CQ2627HK1_CSC10007_TH".into(),
                    term: Some(t1),
                },
            },
            Subject {
                site: SITES[1],
                owner: Owner {
                    id: 1,
                    session: [0; 32],
                },
                course: Course {
                    id: 9,
                    name: "Môn viết tắt".into(),
                    short: "SHORT9".into(),
                    term: Some(t1),
                },
            },
        ];
        assert_eq!(app.subject_groups().len(), 2);
        let lt_th_id = app
            .subject_groups()
            .into_iter()
            .find(|g| g.moodle.len() == 2)
            .unwrap()
            .id;
        let other_id = app
            .subject_groups()
            .into_iter()
            .find(|g| g.moodle.len() == 1)
            .unwrap()
            .id;

        let _ = app.subject_action(Select(lt_th_id.clone()));
        assert_eq!(app.subjects.selected.as_deref(), Some(lt_th_id.as_str()));

        let _ = app.subject_action(AskEnd(true));
        let _ = app.subject_action(ConfirmEnd);
        assert!(app.ended.contains(&portal::names(t1).0, "CSC10007"));

        let _ = app.subject_action(MergeWith(other_id));
        assert_eq!(app.subject_groups().len(), 1);
        assert_eq!(app.subject_groups()[0].sources.len(), 3);

        let _ = app.subject_action(SplitSource(merge::moodle_key(SITES[1], 9)));
        assert_eq!(app.subject_groups().len(), 2);
        let _ = app.subjects_view(LIGHT);
    }
    #[test]
    fn standalone_classroom_group_hides_empty_link_and_clears_on_disconnect() {
        let t1 = (2026, 1);
        let class = crate::classroom::ClassView {
            id: "cls-1".into(),
            name: "Lớp thử".into(),
            section: String::new(),
            link: String::new(),
            foreign_term: false,
            group: "Đang học".into(),
            reason: String::new(),
            mode: "auto".into(),
            follow: true,
            work: vec![crate::classroom::WorkView {
                id: 77,
                title: "Bài không hạn".into(),
                status: "Chưa nộp".into(),
                link: String::new(),
                due: None,
            }],
            ..Default::default()
        };
        let groups = merge::group_subjects(&[], &[class], t1, &merge::MergeStore::default());
        assert_eq!(groups.len(), 1);
        assert!(groups[0].moodle.is_empty());
        assert!(groups[0].sources[0].url.is_empty());

        let (mut app, _) = App::new(true);
        app.preview = false;
        app.subjects.current = Some(t1);
        app.subjects.term = Some(t1);
        app.subjects.data.subjects.clear();
        app.subjects.selected = Some("classroom:cls-1".into());
        app.sync_subjects_after_classroom();
        assert!(app.subjects.selected.is_none());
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
