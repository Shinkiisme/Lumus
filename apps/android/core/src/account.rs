// "Tài khoản và dữ liệu": sign out everywhere, wipe this phone, and the downloaded documents.
// The file lists follow the desktop's `accounts.rs`; the paths are parameters so a test can use a temp dir.
use crate::api::LumusError;
use crate::{SITES, platform, reminders};
use std::{fs, io::ErrorKind, path::Path};

const ERROR: &str = "Chưa xoá hết dữ liệu. Kiểm tra quyền ghi và thử lại.";

static ACCOUNT_EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub(crate) static LOGIN_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
enum SlotState {
    Unloaded,
    Active(String),
    Cancelled,
}

static ACTIVE_LOGINS: std::sync::Mutex<[SlotState; SITES.len()]> =
    std::sync::Mutex::new([const { SlotState::Unloaded }; SITES.len()]);

fn site_idx(site: crate::Site) -> Option<usize> {
    SITES.iter().position(|s| *s == site)
}

fn login_req_path(data: &Path, site: crate::Site) -> std::path::PathBuf {
    data.join(format!("login-req-{}.id", site.key))
}

pub(crate) fn register_site_login(site: crate::Site, request_id: &str) -> Result<(), LumusError> {
    let _login = LOGIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(idx) = site_idx(site) else {
        return Err("Không có trang Courses này.".into());
    };
    let dir = platform::data_dir();
    fs::create_dir_all(&dir).map_err(|_| ERROR)?;
    reminders::save(&login_req_path(&dir, site), request_id.as_bytes())?;
    ACTIVE_LOGINS.lock().unwrap_or_else(|e| e.into_inner())[idx] =
        SlotState::Active(request_id.to_owned());
    Ok(())
}

pub(crate) fn clear_site_login_locked(site: crate::Site) -> Result<(), LumusError> {
    if let Some(idx) = site_idx(site) {
        ACTIVE_LOGINS.lock().unwrap_or_else(|e| e.into_inner())[idx] = SlotState::Cancelled;
    }
    remove_file(&login_req_path(&platform::data_dir(), site))
}

pub(crate) fn clear_all_site_logins_locked() -> Result<(), LumusError> {
    let dir = platform::data_dir();
    let mut err: Option<LumusError> = None;
    let mut map = ACTIVE_LOGINS.lock().unwrap_or_else(|e| e.into_inner());
    for slot in map.iter_mut() {
        *slot = SlotState::Cancelled;
    }
    drop(map);
    for site in SITES {
        if let Err(e) = remove_file(&login_req_path(&dir, site))
            && err.is_none()
        {
            err = Some(e);
        }
    }
    match err {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

pub(crate) fn active_site_login_locked(site: crate::Site) -> Option<String> {
    let idx = site_idx(site)?;
    let mut map = ACTIVE_LOGINS.lock().unwrap_or_else(|e| e.into_inner());
    match &map[idx] {
        SlotState::Active(id) => Some(id.clone()),
        SlotState::Cancelled => None,
        SlotState::Unloaded => {
            let disk = fs::read_to_string(login_req_path(&platform::data_dir(), site))
                .ok()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty());
            map[idx] = match &disk {
                Some(id) => SlotState::Active(id.clone()),
                None => SlotState::Cancelled,
            };
            disk
        }
    }
}

pub(crate) fn epoch() -> u64 {
    ACCOUNT_EPOCH.load(std::sync::atomic::Ordering::Acquire)
}

pub(crate) fn bump_epoch() -> u64 {
    // All account transitions hold LOGIN_LOCK, as do command commits.
    crate::ui::edits::mobile::account_changed();
    ACCOUNT_EPOCH.fetch_add(1, std::sync::atomic::Ordering::AcqRel) + 1
}

pub(crate) fn retry_lock<T>(
    mut f: impl FnMut() -> std::result::Result<T, &'static str>,
) -> Result<T, LumusError> {
    for attempt in 0..40 {
        match f() {
            Ok(v) => return Ok(v),
            Err(e) => {
                if attempt + 1 == 40 {
                    return Err(e.into());
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        }
    }
    unreachable!()
}

fn remove_file(path: &Path) -> Result<(), LumusError> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(ERROR.into()),
        _ => Ok(()),
    }
}
fn remove_dir(path: &Path) -> Result<(), LumusError> {
    match fs::remove_dir_all(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(ERROR.into()),
        _ => Ok(()),
    }
}

fn history_file(name: &str) -> bool {
    let Some((prefix, id)) = name.strip_suffix(".json").and_then(|s| s.rsplit_once('-')) else {
        return false;
    };
    id.parse::<u64>().is_ok()
        && [
            "reminders",
            "assigns",
            "forums",
            "materials",
            "materials-seen",
        ]
        .iter()
        .any(|k| prefix == *k || prefix == format!("{k}-ctda") || prefix == format!("{k}-hcmus"))
}

/// The files of a sign-out of every site: exam snapshots, and the notices of Courses and exams.
fn scrub_notices(data: &Path, drop: impl Fn(&reminders::Notice) -> bool) -> Result<(), LumusError> {
    for f in ["notices.json", "pinned.json"] {
        let path = data.join(f);
        let Ok(raw) = fs::read(&path) else { continue };
        let mut notes: Vec<reminders::Notice> = serde_json::from_slice(&raw).map_err(|_| ERROR)?;
        notes.retain(|n| !drop(n));
        reminders::save(&path, &serde_json::to_vec(&notes).map_err(|_| ERROR)?)?;
    }
    Ok(())
}

pub(crate) fn scrub_notices_for_site(site: crate::Site) -> Result<(), LumusError> {
    reminders::grouping::prune_owner(site.key)?;
    let url_prefix = format!("{}/", site.url);
    let name_prefix = format!("{} · ", site.name);
    scrub_notices(&platform::data_dir(), |n| {
        n.3.starts_with(&url_prefix) || n.2.starts_with(&name_prefix)
    })
}

fn forget_account(data: &Path, config: &Path) -> Result<(), LumusError> {
    for f in [
        "fitnhom-groups.json",
        "items.json",
        "exams.json",
        "exam-check.json",
        "exam-alerts.json",
        "last-check",
        "agenda.json",
        "google-calendar.json",
        "subject-merges.json",
        "intake.json",
    ] {
        remove_file(&data.join(f))?;
    }
    remove_file(&config.join("exam-choices.json"))?;
    for site in SITES {
        remove_file(&login_req_path(data, site))?;
    }
    scrub_notices(data, |n| {
        n.1.contains("thi")
            || SITES.iter().any(|s| {
                n.3.starts_with(&format!("{}/", s.url))
                    || n.2.starts_with(&format!("{} · ", s.name))
            })
    })?;
    Ok(())
}

/// Everything student-specific: documents, school PDFs, news and its OCR cache, personal tasks, settings.
fn wipe_local(data: &Path, config: &Path) -> Result<(), LumusError> {
    forget_account(data, config)?;
    for f in [
        "notices.json",
        "pinned.json",
        "notice-groups.json",
        "notice-pins.json",
        "personal.json",
        "personal-alerts.json",
        "news.json",
        "intelligence-decisions.json",
        "news-ocr.json",
        "news-front.json",
        "news-alerts.json",
        "news-saved.json",
        "news-ignored.json",
        "lumus.log",
        "lumus.log.1",
        "portal.json",
        "portal-tcta.json",
        "portal-apcs.json",
        "ended.json",
        "lesson-changes.json",
        "intake.json",
        "lesson-proposals.json",
        "pending-adjust.json",
        "completed.json",
        "marks.json",
        "mark-alerts.json",
    ] {
        remove_file(&data.join(f))?;
    }
    for d in [
        "materials",
        "school",
        "removed-tasks",
        "portal-webview",
        "courses-webview",
    ] {
        remove_dir(&data.join(d))?;
    }
    for f in [
        "read.json",
        "faculty",
        "major",
        "program",
        "alerts.json",
        "off",
        "sync-minutes",
    ] {
        remove_file(&config.join(f))?;
    }
    for entry in fs::read_dir(data).into_iter().flatten().flatten() {
        if history_file(&entry.file_name().to_string_lossy()) {
            remove_file(&entry.path())?;
        }
    }
    Ok(())
}

/// The in-memory copies of what was just deleted from disk.
fn forget_memory() {
    crate::submission::clear_all_web_sessions();
    crate::api::invalidate_agenda();
    crate::forget_metadata();
    crate::ui::subjects::mobile::forget();
    crate::ui::exams::mobile::forget();
    crate::ui::news::mobile::forget();
}

fn sign_out_everywhere() -> Result<(), LumusError> {
    let mut failed = crate::classroom::disconnect().is_err();
    for site in SITES {
        failed |= reminders::grouping::prune_owner(site.key).is_err();
    }
    for site in SITES.into_iter().chain([crate::ui::gcal::ACCOUNT]) {
        failed |= crate::login::logout(site).is_err();
    }
    if failed {
        return Err(
            "Không xoá được một hoặc nhiều mã đăng nhập. Kiểm tra kho khoá của Android.".into(),
        );
    }
    Ok(())
}

const SIGN_OUT_WAIT: std::time::Duration = std::time::Duration::from_secs(120);

fn sign_out(
    cleanup: fn(&Path, &Path) -> Result<(), LumusError>,
    wait: std::time::Duration,
) -> Result<(), LumusError> {
    const BUSY: &str = "Lumus đang đồng bộ. Đợi một chút rồi thử lại.";
    let _login = LOGIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    bump_epoch();
    let end = std::time::Instant::now() + wait;
    let lock = reminders::wait_lock(wait, || true)?.ok_or(BUSY)?;
    let _gcal = loop {
        match crate::ui::gcal::lock() {
            Ok(guard) => break guard,
            Err(_) if std::time::Instant::now() >= end => return Err(BUSY.into()),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(250)),
        }
    };
    let _adjust = crate::ui::adjust::mobile::lock()?;
    clear_all_site_logins_locked()?;
    let _ = lock.set_len(0);
    sign_out_everywhere()?;
    let done = cleanup(&platform::data_dir(), &platform::config_dir());
    forget_memory();
    done
}

/// Signs out of Courses and Google, keeping documents, personal tasks and saved news.
#[uniffi::export]
pub fn sign_out_all() -> Result<(), LumusError> {
    sign_out(forget_account, SIGN_OUT_WAIT)
}

/// Signs out and wipes everything of the student's on this phone. The app is left as on first run.
#[uniffi::export]
pub fn sign_out_and_wipe() -> Result<(), LumusError> {
    sign_out(wipe_local, SIGN_OUT_WAIT)
}

#[cfg(test)]
pub(crate) fn verify_busy_sign_out() {
    let site = SITES[0];
    register_site_login(site, "pending").unwrap();
    let before = crate::login::saved(site).unwrap().unwrap();
    let guard = reminders::lock().unwrap();
    let error = sign_out(wipe_local, std::time::Duration::ZERO).unwrap_err();
    assert!(error.to_string().contains("thử lại"));
    assert_eq!(active_site_login_locked(site).as_deref(), Some("pending"));
    assert_eq!(crate::login::saved(site).unwrap(), Some(before));
    let release = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1100));
        drop(guard);
    });
    sign_out_all().unwrap();
    release.join().unwrap();
    assert_eq!(crate::login::saved(site).unwrap(), None);
}

#[derive(uniffi::Record)]
pub struct DownloadedSubject {
    // "<site>/<owner>/<course>": the folder under `materials`.
    pub id: String,
    pub name: String,
    pub site: String,
    pub bytes: u64,
    pub size: String,
}

fn tree_bytes(dir: &Path) -> u64 {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| {
            let Ok(m) = e.metadata() else { return 0 };
            if m.is_dir() {
                tree_bytes(&e.path())
            } else {
                m.len()
            }
        })
        .sum()
}

fn subjects_in(data: &Path) -> Vec<DownloadedSubject> {
    let mut rows = vec![];
    let dirs = |p: &Path| -> Vec<_> {
        fs::read_dir(p)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .collect()
    };
    for site in dirs(&data.join("materials")) {
        let site_name = site.file_name().to_string_lossy().into_owned();
        // `courses.json` caches the subject names of the last online list.
        let names: std::collections::HashMap<u64, String> =
            fs::read(site.path().join("courses.json"))
                .ok()
                .and_then(|raw| serde_json::from_slice::<serde_json::Value>(&raw).ok())
                .and_then(|v| v[1].as_array().cloned())
                .unwrap_or_default()
                .iter()
                .filter_map(|c| Some((c["id"].as_u64()?, c["name"].as_str()?.to_owned())))
                .collect();
        for owner in dirs(&site.path()) {
            for course in dirs(&owner.path()) {
                let bytes = tree_bytes(&course.path());
                let folder = course.file_name().to_string_lossy().into_owned();
                if bytes == 0 {
                    continue;
                }
                rows.push(DownloadedSubject {
                    id: format!(
                        "{site_name}/{}/{folder}",
                        owner.file_name().to_string_lossy()
                    ),
                    name: folder
                        .parse()
                        .ok()
                        .and_then(|n: u64| names.get(&n).cloned())
                        .unwrap_or_else(|| format!("Môn {folder}")),
                    site: SITES
                        .iter()
                        .find(|s| s.key == site_name)
                        .map_or(site_name.clone(), |s| s.name.into()),
                    bytes,
                    size: crate::ui::subjects::size(bytes),
                });
            }
        }
    }
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    rows
}

fn remove_subject(data: &Path, id: &str) -> Result<(), LumusError> {
    let parts: Vec<&str> = id.split('/').collect();
    // Plain names only: an id must never climb out of `materials`.
    if parts.len() != 3
        || parts
            .iter()
            .any(|p| p.is_empty() || *p == "." || *p == ".." || p.contains('\\'))
    {
        return Err("Môn học không hợp lệ.".into());
    }
    remove_dir(&data.join("materials").join(parts.join("/")))
}

/// The subjects with files on this phone, with the space each one takes.
#[uniffi::export]
pub fn downloaded_subjects() -> Vec<DownloadedSubject> {
    subjects_in(&platform::data_dir())
}

/// Deletes the downloaded documents of one subject.
#[uniffi::export]
pub fn remove_downloaded_subject(id: String) -> Result<(), LumusError> {
    let done = remove_subject(&platform::data_dir(), &id);
    crate::ui::subjects::mobile::forget();
    done
}

#[test]
fn only_a_full_wipe_forgets_completed_work() {
    let root = std::env::temp_dir().join(format!("lumus-completed-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let file = root.join("completed.json");
    fs::write(&file, r#"["d:fit:7"]"#).unwrap();
    forget_account(&root, &root).unwrap();
    assert!(file.exists());
    wipe_local(&root, &root).unwrap();
    assert!(!file.exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn wipe_and_sizes_use_only_the_given_dirs() {
    let root = std::env::temp_dir().join(format!("lumus-account-{}", std::process::id()));
    let (data, config) = (root.join("data"), root.join("config"));
    let _ = fs::remove_dir_all(&root);
    let course = data.join("materials/hcmus/7/42/abc");
    fs::create_dir_all(&course).unwrap();
    fs::create_dir_all(&config).unwrap();
    fs::create_dir_all(data.join("school")).unwrap();
    fs::write(course.join("a.pdf"), [0u8; 1500]).unwrap();
    fs::write(
        data.join("materials/hcmus/courses.json"),
        r#"[{}, [{"id":42,"name":"Giải tích"}]]"#,
    )
    .unwrap();
    for f in [
        "fitnhom-groups.json",
        "news-ocr.json",
        "notice-groups.json",
        "personal.json",
        "reminders-hcmus-9.json",
        "tessdata.keep",
    ] {
        fs::write(data.join(f), "[]").unwrap();
    }
    fs::write(data.join("school/plan.pdf"), "x").unwrap();
    fs::write(config.join("faculty"), "cntt").unwrap();

    let rows = subjects_in(&data);
    assert_eq!(
        (rows.len(), rows[0].bytes, rows[0].name.as_str()),
        (1, 1500, "Giải tích")
    );
    assert!(remove_subject(&data, "../x/y").is_err());
    remove_subject(&data, &rows[0].id).unwrap();
    assert!(subjects_in(&data).is_empty());

    fs::create_dir_all(&course).unwrap();
    wipe_local(&data, &config).unwrap();
    assert!(!data.join("fitnhom-groups.json").exists());
    assert!(!data.join("materials").exists() && !data.join("school").exists());
    for f in ["news-ocr.json", "personal.json", "reminders-hcmus-9.json"] {
        assert!(!data.join(f).exists(), "{f}");
    }
    assert!(!config.join("faculty").exists());
    assert!(data.join("tessdata.keep").exists());
    let _ = fs::remove_dir_all(&root);
}
