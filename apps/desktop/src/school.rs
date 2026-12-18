// The school's public PDFs never use a Courses session.
use super::*;
use reqwest::header::{CONTENT_LENGTH, ETAG, HeaderMap, LAST_MODIFIED};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const ERROR: &str = "Chưa tải được PDF. Thử lại.";
const LIMIT: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(super) enum Kind {
    Plan,
    Curriculum,
    Timetable,
}
use Kind::*;
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(super) struct Document {
    kind: Kind,
    faculty: &'static str,
    program: &'static str,
    intake: Option<(&'static str, i32)>,
}
impl Kind {
    #[cfg(not(lumus_mobile))]
    pub(super) fn open(self) -> Msg {
        Msg::School(Action::Open(self))
    }
    fn document(self, studies: &crate::Studies, year: Option<i32>) -> Result<Document> {
        let faculty = studies.faculty.map_or("", |f| f.key);
        let program = studies.program.map_or("", |p| p.key);
        let intake = match self {
            Plan => None,
            Curriculum => Some((
                studies.major.ok_or("Cần chọn ngành")?.0,
                year.ok_or("Chờ xác định khoá")?,
            )),
            Timetable => {
                if !studies.is_fit_ctda() {
                    return Err("Chỉ dành cho CTĐA Khoa CNTT");
                }
                None
            }
        };
        Ok(Document {
            kind: self,
            faculty,
            program,
            intake,
        })
    }
    fn name(self) -> &'static str {
        match self {
            Plan => "ke-hoach-nam-hoc",
            Curriculum => "chuong-trinh-dao-tao",
            Timetable => "thoi-khoa-bieu",
        }
    }
    fn file(self, dir: &Path, key: &[u8; 32]) -> PathBuf {
        dir.join(format!("{}-{}.pdf", self.name(), subjects::hex(*key)))
    }
}

#[derive(Serialize, Deserialize)]
struct Cache {
    profile: [u8; 32],
    url: String,
    etag: Option<String>,
    modified: Option<String>,
}
impl Cache {
    fn matches(&self, headers: &HeaderMap, len: u64) -> bool {
        let value = |key| headers.get(key).and_then(|v| v.to_str().ok());
        (self.etag.is_some() || self.modified.is_some())
            && value(ETAG) == self.etag.as_deref()
            && value(LAST_MODIFIED) == self.modified.as_deref()
            && value(CONTENT_LENGTH).and_then(|v| v.parse().ok()) == Some(len)
    }
}

fn folder() -> PathBuf {
    platform::data_dir().join("school")
}

impl Document {
    fn key(self) -> [u8; 32] {
        Sha256::digest(format!(
            "{}:{}:{:?}",
            self.faculty, self.program, self.intake
        ))
        .into()
    }
    fn path(self, dir: &Path) -> PathBuf {
        self.kind.file(dir, &self.key())
    }
    fn url(self) -> Result<String> {
        match self.kind {
            Plan => exams::plan_link(self.faculty, self.program),
            Curriculum => self
                .intake
                .and_then(|(major, year)| exams::curriculum_link(major, self.program, year)),
            Timetable => exams::ctda_timetable_link(self.program),
        }
        .ok_or(ERROR)
    }
    fn refresh(self, dir: &Path, use_cache: bool) -> Result<()> {
        let meta = dir.join(format!("{}.json", self.kind.name()));
        let path = self.path(dir);
        let cached = path.is_file();
        if use_cache
            && cached
            && meta
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| m.elapsed().ok())
                .is_some_and(|age| age < Duration::from_secs(12 * 3600))
        {
            return Ok(());
        }
        self.fetch(dir, self.url()?)
    }

    fn fetch(self, dir: &Path, url: String) -> Result<()> {
        let lock_path = dir.with_extension("lock");
        if let Some(parent) = lock_path.parent() {
            fs::create_dir_all(parent).map_err(|_| ERROR)?;
        }
        let lock = fs::File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock_path)
            .map_err(|_| ERROR)?;
        let mut locked = false;
        for attempt in 0..40 {
            if lock.try_lock().is_ok() {
                locked = true;
                break;
            }
            if attempt + 1 < 40 {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        if !locked {
            return Err(ERROR);
        }
        let _guard = lock;
        let path = self.path(dir);
        let meta = dir.join(format!("{}.json", self.kind.name()));
        let previous = fs::read(&meta)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Cache>(&bytes).ok());
        let http = crate::client_with_timeout(Duration::from_secs(90))?;
        // Drive may send the entire file even on conditional GET.
        if let Some(c) = &previous
            && c.profile == self.key()
            && c.url == url
            && let Ok(local) = path.symlink_metadata()
            && local.is_file()
            && let Ok(head) = http.head(&url).send()
            && head.status().is_success()
            && c.matches(head.headers(), local.len())
        {
            if let Ok(file) = fs::OpenOptions::new().write(true).open(&meta) {
                let _ = file.set_modified(std::time::SystemTime::now());
            }
            return Ok(());
        }
        let response = http.get(&url).send().map_err(|_| ERROR)?;
        if response.status() != reqwest::StatusCode::OK {
            return Err(ERROR);
        }
        let get = |key| {
            response
                .headers()
                .get(key)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned)
        };
        let cache = Cache {
            profile: self.key(),
            url,
            etag: get(ETAG),
            modified: get(LAST_MODIFIED),
        };
        let bytes = news::pdf::read_pdf(response, LIMIT).ok_or(ERROR)?;
        let stopped = exams::STOPPED.lock().unwrap_or_else(|e| e.into_inner());
        if *stopped {
            return Err(ERROR);
        }
        fs::create_dir_all(dir).map_err(|_| ERROR)?;
        replace(&path, &bytes)?;
        reminders::save(&meta, &serde_json::to_vec(&cache).map_err(|_| ERROR)?)?;
        if let Some(old) = previous
            && old.profile != cache.profile
        {
            let _ = fs::remove_file(self.kind.file(dir, &old.profile));
        }
        Ok(())
    }
}

fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    if !bytes.starts_with(b"%PDF-")
        || !bytes.trim_ascii_end().ends_with(b"%%EOF")
        || !bytes.windows(9).rev().take(1024).any(|s| s == b"startxref")
    {
        return Err(ERROR);
    }
    if fs::read(path).is_ok_and(|existing| existing == bytes) {
        return Ok(());
    }
    reminders::save(path, bytes)
}

pub(crate) fn background(studies: &crate::Studies) {
    let year = news::saved_intake();
    for kind in [Plan, Curriculum, Timetable] {
        if let Ok(doc) = kind.document(studies, year) {
            let _ = doc.refresh(&folder(), true);
        }
    }
}

#[derive(Debug, Clone)]
pub(super) enum Action {
    Open(Kind),
    Synced(Document, Result<()>),
    Opened(Document, Result<()>),
}
#[derive(Default)]
pub(super) struct State {
    loading: Option<Document>,
    available: Option<Document>,
    error: Option<&'static str>,
    open_after: bool,
}
#[cfg(not(lumus_mobile))]
impl App {
    fn document(&self, kind: Kind) -> Result<Document> {
        if !self.ready() {
            return Err("Cần chọn chương trình");
        }
        kind.document(&self.studies, self.news.year)
    }
    pub(super) fn school_status(&self, kind: Kind) -> &'static str {
        let doc = match self.document(kind) {
            Ok(d) => d,
            Err(e) => return e,
        };
        let state = &self.school[kind as usize];
        if let Some(e) = state.error {
            return e;
        }
        if state.available == Some(doc) {
            "Mở PDF"
        } else if state.loading.is_some() {
            "Đang tải PDF…"
        } else {
            "Tải PDF"
        }
    }
    pub(super) fn school_error(&self, kind: Kind) -> bool {
        self.document(kind).is_ok()
            && self.school[kind as usize]
                .error
                .is_some_and(|e| e != "Mở PDF đã lưu")
    }
    pub(super) fn sync_school(&mut self) -> Task<Msg> {
        Task::batch([
            self.fetch_school(Plan),
            self.fetch_school(Curriculum),
            self.fetch_school(Timetable),
        ])
    }
    pub(super) fn fetch_school(&mut self, kind: Kind) -> Task<Msg> {
        if self.preview {
            return Task::none();
        }
        let Ok(doc) = self.document(kind) else {
            return Task::none();
        };
        let state = &mut self.school[kind as usize];
        if state.loading.is_some() {
            return Task::none();
        }
        state.loading = Some(doc);
        state.available = doc.path(&folder()).is_file().then_some(doc);
        state.error = None;
        worker(
            move || doc.refresh(&folder(), true),
            move |r| Msg::School(Action::Synced(doc, r)),
        )
    }
    pub(super) fn school_action(&mut self, action: Action) -> Task<Msg> {
        if self.preview {
            return Task::none();
        }
        match action {
            Action::Open(kind) => {
                if !self.ready() {
                    return self.update(Msg::Pick(if self.studies.faculty.is_none() {
                        Picker::Faculty
                    } else {
                        Picker::Program
                    }));
                }
                if kind == Curriculum && self.studies.major.is_none() {
                    return self.update(Msg::Pick(Picker::Major));
                }
                let Ok(doc) = self.document(kind) else {
                    return Task::none();
                };
                let path = doc.path(&folder());
                let state = &mut self.school[kind as usize];
                if !path.is_file() {
                    state.open_after = true;
                    return self.fetch_school(kind);
                }
                return worker(
                    move || subjects::launch(path.to_str().ok_or(ERROR)?),
                    move |r| Msg::School(Action::Opened(doc, r)),
                );
            }
            Action::Synced(doc, result) => {
                let current = self.document(doc.kind);
                let state = &mut self.school[doc.kind as usize];
                state.loading = None;
                let open = std::mem::take(&mut state.open_after);
                if current != Ok(doc) {
                    return self.fetch_school(doc.kind);
                }
                state.available = doc.path(&folder()).is_file().then_some(doc);
                state.error = match (result, state.available) {
                    (Err(_), None) => Some(ERROR),
                    (Err(_), Some(_)) => Some("Mở PDF đã lưu"),
                    _ => None,
                };
                if open && state.available.is_some() {
                    return self.school_action(Action::Open(doc.kind));
                }
            }
            Action::Opened(doc, result) if self.document(doc.kind) == Ok(doc) => {
                self.school[doc.kind as usize].error = result.err();
            }
            _ => {}
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scratch() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cf-school-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        fs::create_dir(&dir).unwrap();
        dir
    }
    #[test]
    fn plan_does_not_require_a_major_or_intake() {
        let mut studies = crate::Studies::default();
        assert!(Plan.document(&studies, None).is_ok());
        assert!(Curriculum.document(&studies, Some(2025)).is_err());
        studies.major = Some(("Khoa học máy tính", &[]));
        assert!(Curriculum.document(&studies, None).is_err());
        let path = |year| {
            Curriculum
                .document(&studies, Some(year))
                .unwrap()
                .path(Path::new("cache"))
        };
        assert_ne!(path(2024), path(2025));
    }
    #[test]
    fn changing_the_version_or_size_at_the_same_url_invalidates_the_copy() {
        let cache = Cache {
            profile: [0; 32],
            url: String::new(),
            etag: None,
            modified: Some("date1".into()),
        };
        let mut headers = HeaderMap::new();
        headers.insert(LAST_MODIFIED, "date1".parse().unwrap());
        headers.insert(CONTENT_LENGTH, "12".parse().unwrap());
        assert!(cache.matches(&headers, 12));
        assert!(!cache.matches(&headers, 11));
        headers.insert(LAST_MODIFIED, "date2".parse().unwrap());
        assert!(!cache.matches(&headers, 12));
    }
    #[test]
    fn replaces_only_complete_pdfs() {
        let dir = scratch();
        let doc = Document {
            kind: Plan,
            faculty: "cntt",
            program: "",
            intake: None,
        };
        let path = doc.path(&dir);
        let first = b"%PDF-1.4\nxref\nstartxref\n9\n%%EOF\n";
        let next = b"%PDF-1.7\nxref\nstartxref\n9\n%%EOF";
        replace(&path, first).unwrap();
        assert!(doc.fetch(&dir, "http://127.0.0.1:0/".into()).is_err());
        assert_eq!(fs::read(&path).unwrap(), first);
        for invalid in [
            b"<html>Sign in</html>".as_slice(),
            b"%PDF-1.7\nstartxref",
            b"%PDF-1.7\n%%EOF",
        ] {
            assert!(replace(&path, invalid).is_err());
            assert_eq!(fs::read(&path).unwrap(), first);
        }
        replace(&path, next).unwrap();
        assert_eq!(fs::read(&path).unwrap(), next);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_file(path).unwrap();
        fs::remove_dir(&dir).unwrap();
        let _ = fs::remove_file(dir.with_extension("lock"));
    }
    #[test]
    #[ignore = "downloads public PDFs to an isolated temporary directory"]
    fn live_school_pdfs() {
        let dir = scratch();
        let mut last = None;
        for (kind, faculty, program, intake) in [
            (Plan, "cntt", "chuan", None),
            (Plan, "cntt", "tcta", None),
            (Timetable, "cntt", "tientien", None),
            (
                Curriculum,
                "cntt",
                "chuan",
                Some(("Khoa học máy tính", 2025)),
            ),
        ] {
            let doc = Document {
                kind,
                faculty,
                program,
                intake,
            };
            doc.refresh(&dir, false).unwrap();
            let path = doc.path(&dir);
            eprintln!(
                "{kind:?} {program} {} bytes",
                fs::metadata(&path).unwrap().len()
            );
            if kind == Plan {
                if let Some(previous) = last {
                    assert!(!Path::new(&previous).exists());
                }
                last = Some(path.clone());
            }
            let modified = fs::metadata(&path).unwrap().modified().unwrap();
            doc.refresh(&dir, false).unwrap();
            assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), modified);
        }
        fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(lumus_mobile)]
fn mobile_pdf(kind: Kind) -> std::result::Result<String, crate::api::LumusError> {
    let studies = Studies::saved();
    let year = if kind == Kind::Curriculum {
        news::saved_intake().or_else(|| {
            let sites = crate::synced_sites(&studies, &crate::saved_off());
            news::detect(sites).ok().flatten()
        })
    } else {
        None
    };
    let doc = kind.document(&studies, year)?;
    let dir = folder();
    let path = doc.path(&dir);
    if let Err(error) = doc.refresh(&dir, true)
        && !path.is_file()
    {
        return Err(error.into());
    }
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(lumus_mobile)]
#[uniffi::export]
pub fn school_pdf(curriculum: bool) -> std::result::Result<String, crate::api::LumusError> {
    mobile_pdf(if curriculum {
        Kind::Curriculum
    } else {
        Kind::Plan
    })
}

#[cfg(lumus_mobile)]
#[uniffi::export]
pub fn school_timetable_pdf() -> std::result::Result<String, crate::api::LumusError> {
    mobile_pdf(Kind::Timetable)
}
