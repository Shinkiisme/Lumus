// What the Kotlin app calls. Every call blocks, so the app runs them off the main thread.
use crate::agenda::{self, Item, Status};
use crate::{FACULTIES, INFO, PROGRAMS, SITES, Site, Studies, check, client, login, platform};
use chrono::{Local, NaiveDateTime, TimeZone};
use std::{fmt, fs, path::PathBuf, sync::Arc};

// Flat, so Kotlin sees the Vietnamese text as the exception message.
#[derive(Debug, uniffi::Error)]
#[uniffi(flat_error)]
pub enum LumusError {
    Failed(String),
}
impl fmt::Display for LumusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::Failed(message) = self;
        f.write_str(message)
    }
}
impl std::error::Error for LumusError {}
impl From<&'static str> for LumusError {
    fn from(message: &'static str) -> Self {
        Self::Failed(message.into())
    }
}
type Result<T> = std::result::Result<T, LumusError>;

#[uniffi::export]
pub fn init(
    config_dir: String,
    data_dir: String,
    host: Arc<dyn platform::Host>,
    installed_at: i64,
) {
    crate::reminders::set_installed(installed_at);
    crate::shared::errlog::init(PathBuf::from(&data_dir), env!("CARGO_PKG_VERSION"));
    platform::init(PathBuf::from(config_dir), PathBuf::from(data_dir), host);
    for site in SITES {
        let _ = login::migrate_legacy_moodle_pair(site);
    }
    std::thread::spawn(crate::academic::refresh);
}

#[derive(uniffi::Record)]
pub struct ProgramInfo {
    pub key: String,
    pub name: String,
}
#[derive(uniffi::Record)]
pub struct MajorInfo {
    pub name: String,
    pub programs: Vec<ProgramInfo>,
    pub preferred_program: Option<String>,
}
#[derive(uniffi::Record)]
pub struct FacultyInfo {
    pub key: String,
    pub name: String,
    pub majors: Vec<MajorInfo>,
}
#[derive(uniffi::Record)]
pub struct StudiesInfo {
    pub faculty: Option<String>,
    pub major: Option<String>,
    pub program: Option<String>,
    /// The choice is complete enough to know which Courses sites apply.
    pub ready: bool,
}

#[uniffi::export]
pub fn faculties() -> Vec<FacultyInfo> {
    FACULTIES
        .iter()
        .map(|f| FacultyInfo {
            key: f.key.into(),
            name: f.name.into(),
            majors: f
                .majors
                .iter()
                .map(|(name, programs)| MajorInfo {
                    name: (*name).into(),
                    preferred_program: crate::preferred_program(Some((*name, *programs)))
                        .map(|p| p.key.into()),
                    programs: programs
                        .iter()
                        .map(|p| ProgramInfo {
                            key: p.key.into(),
                            name: p.name.into(),
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect()
}

pub(crate) fn ready(studies: &Studies) -> bool {
    studies
        .faculty
        .is_some_and(|f| f.key != FACULTIES[0].key || studies.program.is_some())
}

#[uniffi::export]
pub fn studies() -> StudiesInfo {
    let s = Studies::saved();
    StudiesInfo {
        faculty: s.faculty.map(|f| f.key.into()),
        major: s.major.map(|m| m.0.into()),
        program: s.program.map(|p| p.key.into()),
        ready: ready(&s),
    }
}

/// Saves the same three files as the desktop settings.
#[uniffi::export]
pub fn save_studies(faculty: String, major: Option<String>, program: Option<String>) -> Result<()> {
    const INVALID: &str = "Lựa chọn khoa, ngành hoặc chương trình không hợp lệ.";
    let f = FACULTIES
        .into_iter()
        .find(|f| f.key == faculty)
        .ok_or(INVALID)?;
    let m = match &major {
        Some(name) => Some(
            f.majors
                .iter()
                .copied()
                .find(|m| m.0 == name)
                .ok_or(INVALID)?,
        ),
        None if f.majors.len() == 1 => Some(f.majors[0]),
        None => None,
    };
    let p = match &program {
        Some(key) => Some(
            PROGRAMS
                .into_iter()
                .find(|p| p.key == key && f.offers(m, *p))
                .ok_or(INVALID)?,
        ),
        None if f.key != FACULTIES[0].key => {
            let available = f.available_programs(m);
            crate::preferred_program(m).or_else(|| (available.len() == 1).then(|| available[0]))
        }
        None => None,
    };
    let dir = platform::config_dir();
    let error = "Không lưu được lựa chọn khoa.";
    fs::create_dir_all(&dir).map_err(|_| error)?;
    for (name, value) in [
        ("faculty", f.key),
        ("major", m.map_or("", |m| m.0)),
        ("program", p.map_or("", |p| p.key)),
    ] {
        crate::reminders::save(&dir.join(name), value.as_bytes()).map_err(|_| error)?;
    }
    crate::ui::exams::mobile::forget();
    crate::ui::news::mobile::forget();
    Ok(())
}

#[derive(uniffi::Record)]
pub struct SiteInfo {
    pub key: String,
    pub name: String,
    pub url: String,
    pub signed_in: bool,
    pub enabled: bool,
}

/// The Courses sites that apply to the saved studies.
#[uniffi::export]
pub fn sites() -> Result<Vec<SiteInfo>> {
    let studies = Studies::saved();
    let off = crate::saved_off();
    crate::sites_for(studies.faculty, studies.program)
        .iter()
        .copied()
        .map(|s| {
            Ok(SiteInfo {
                key: s.key.into(),
                name: s.name.into(),
                url: s.url.into(),
                signed_in: login::saved(s)?.is_some(),
                enabled: !off.contains(&s),
            })
        })
        .collect()
}

/// Enables or pauses syncing a Courses site without deleting its saved login.
#[uniffi::export]
pub fn set_site_enabled(site_key: String, enabled: bool) -> Result<()> {
    let s = site(&site_key)?;
    let mut off = crate::saved_off();
    let was_enabled = !off.contains(&s);
    if was_enabled == enabled {
        return Ok(());
    }
    off.retain(|x| *x != s);
    if !enabled {
        off.push(s);
    }
    let keys: Vec<_> = off.iter().map(|x| x.key).collect();
    fs::create_dir_all(platform::config_dir()).map_err(|_| "Không lưu được cài đặt đồng bộ.")?;
    crate::reminders::save(&crate::off_path(), keys.join("\n").as_bytes())?;
    let _login = crate::account::LOGIN_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if !enabled {
        crate::account::bump_epoch();
        crate::account::clear_site_login_locked(s)?;
    } else {
        crate::account::bump_epoch();
    }
    drop(_login);
    let _ = fs::remove_file(platform::data_dir().join("last-check"));
    invalidate_agenda();
    crate::ui::subjects::mobile::forget();
    crate::ui::exams::mobile::forget();
    crate::ui::news::mobile::forget();
    Ok(())
}

fn site(key: &str) -> Result<Site> {
    SITES
        .into_iter()
        .find(|s| s.key == key)
        .ok_or_else(|| "Không có trang Courses này.".into())
}

#[derive(uniffi::Record)]
pub struct LoginRequest {
    /// Open this in a WebView.
    pub url: String,
    /// Catch the navigation to `<scheme>://token=…` and pass it to `finish_login`.
    pub scheme: String,
    pub expected: String,
}

#[uniffi::export]
pub fn begin_login(site_key: String) -> Result<LoginRequest> {
    let site = site(&site_key)?;
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| "Không tạo được mã phiên.")?;
    let passport: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    // Moodle launch.php defines the response identifier as MD5(wwwroot + passport).
    let expected = format!("{:x}", md5::compute(format!("{}{passport}", site.url)));
    Ok(LoginRequest {
        url: format!(
            "{}/admin/tool/mobile/launch.php?service=moodle_mobile_app&passport={passport}&urlscheme={}",
            site.url, site.scheme
        ),
        scheme: site.scheme.into(),
        expected,
    })
}

#[uniffi::export]
pub fn register_login(site_key: String, request_id: String) -> Result<()> {
    let site = site(&site_key)?;
    if request_id.trim().is_empty() {
        return Err("Yêu cầu đăng nhập không hợp lệ.".into());
    }
    crate::account::register_site_login(site, request_id.trim())
}

#[uniffi::export]
pub fn cancel_login(site_key: String) -> Result<()> {
    let site = site(&site_key)?;
    let _login = crate::account::LOGIN_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::account::clear_site_login_locked(site)
}

#[uniffi::export]
pub fn cancel_all_logins() -> Result<()> {
    let _login = crate::account::LOGIN_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    crate::account::clear_all_site_logins_locked()
}

fn commit_login(site: Site, token: &str, request_id: &str, account: u64) -> Result<Option<String>> {
    let _login = crate::account::LOGIN_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if crate::account::active_site_login_locked(site).as_deref() != Some(request_id) {
        return Err("Phiên đăng nhập đã bị huỷ.".into());
    }
    let _pass = crate::account::retry_lock(crate::reminders::lock)?;
    let replaced = crate::reminders::prepare_login(site, account)?;
    // Persist the token before consuming request_id so a transient store failure stays retryable.
    login::save(site, token)?;
    let _ = crate::account::clear_site_login_locked(site);
    crate::account::bump_epoch();
    let _ = fs::remove_file(platform::data_dir().join("last-check"));
    invalidate_agenda();
    crate::forget_metadata();
    crate::ui::exams::mobile::forget();
    crate::ui::news::mobile::forget();
    crate::ui::subjects::mobile::forget();
    Ok(replaced.then(|| site.url.to_string()))
}

#[uniffi::export]
pub fn account_epoch() -> u64 {
    crate::account::epoch()
}

#[derive(uniffi::Enum, Clone, Copy, PartialEq, Eq, Debug)]
pub enum WebLoginCheck {
    Verified,
    WrongAccount,
    NeedsLogin,
    Failed,
}

#[uniffi::export]
pub fn verify_courses_web_session(site_key: String, account: u64) -> WebLoginCheck {
    let Ok(site) = site(&site_key) else {
        return WebLoginCheck::Failed;
    };
    match crate::submission::verify_android_web_session(site, account) {
        crate::submission::WebLoginStatus::Verified => WebLoginCheck::Verified,
        crate::submission::WebLoginStatus::WrongAccount => WebLoginCheck::WrongAccount,
        crate::submission::WebLoginStatus::NeedsLogin => WebLoginCheck::NeedsLogin,
        crate::submission::WebLoginStatus::Failed => WebLoginCheck::Failed,
    }
}

/// Checks the token with Moodle before keeping it.
#[uniffi::export]
pub fn finish_login(
    site_key: String,
    uri: String,
    expected: String,
    request_id: String,
) -> Result<Option<String>> {
    let site = site(&site_key)?;
    let req_id = request_id.trim();
    if req_id.is_empty() {
        return Err("Phiên đăng nhập đã bị huỷ.".into());
    }
    {
        let _login = crate::account::LOGIN_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if crate::account::active_site_login_locked(site).as_deref() != Some(req_id) {
            return Err("Phiên đăng nhập đã bị huỷ.".into());
        }
    }
    let token = login::callback(&uri, site.scheme, &expected)
        .ok_or("Moodle chưa trả về phiên hợp lệ cho Lumus.")?;
    let info = crate::request(site, &client()?, &token, INFO, None)?;
    check(&info)?;
    commit_login(site, &token, req_id, crate::account(&info)?)
}

#[uniffi::export]
pub fn logout(site_key: String) -> Result<()> {
    let s = site(&site_key)?;
    let _login = crate::account::LOGIN_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let _pass = crate::account::retry_lock(crate::reminders::lock)?;
    crate::account::bump_epoch();
    crate::account::clear_site_login_locked(s)?;
    login::logout(s)?;
    let _ = crate::ui::subjects::merge::prune_site(s.key);
    invalidate_agenda();
    crate::forget_metadata();
    crate::ui::subjects::mobile::forget();
    crate::ui::exams::mobile::forget();
    crate::account::scrub_notices_for_site(s)?;
    Ok(())
}

#[derive(uniffi::Enum, Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeadlineStatus {
    /// Not asked yet; call `statuses`.
    Pending,
    Open,
    Draft,
    Submitted,
    Unknown,
}
impl From<Status> for DeadlineStatus {
    fn from(s: Status) -> Self {
        match s {
            Status::Pending => Self::Pending,
            Status::Open => Self::Open,
            Status::Draft => Self::Draft,
            Status::Submitted => Self::Submitted,
            Status::Unknown => Self::Unknown,
        }
    }
}
#[derive(uniffi::Record)]
pub struct Link {
    pub name: String,
    pub url: String,
}
#[derive(uniffi::Record)]
pub struct ArticlePart {
    pub text: String,
    pub url: Option<String>,
}

#[uniffi::export]
pub fn article_parts(text: String, anchors: Option<String>) -> Vec<ArticlePart> {
    use crate::reminders::Article;
    let article = match anchors {
        None => Article::Plain(text),
        Some(json) => Article::Courses {
            text,
            anchors: serde_json::from_str(&json).unwrap_or_default(),
        },
    };
    article
        .parts()
        .into_iter()
        .map(|(text, url)| ArticlePart { text, url })
        .collect()
}

#[derive(uniffi::Record)]
pub struct Deadline {
    pub site: String,
    pub id: u64,
    pub team: bool,
    pub quiz: bool,
    pub title: String,
    pub course: String,
    /// Unix seconds.
    pub due: i64,
    pub status: DeadlineStatus,
    pub description: String,
    /// The Courses page, also the link a reminder carries.
    pub page: String,
    pub links: Vec<Link>,
    #[uniffi(default = None)]
    pub anchors: Option<String>,
    /// The course's own deadline, when `due` is the student's mark.
    #[uniffi(default = None)]
    pub real: Option<i64>,
}
#[derive(uniffi::Record)]
pub struct SiteFailure {
    pub site: String,
    pub message: String,
}
#[derive(uniffi::Record)]
pub struct Deadlines {
    /// Unix seconds of the sync these items came from.
    pub synced: i64,
    pub items: Vec<Deadline>,
    pub failures: Vec<SiteFailure>,
    /// A site did not answer for quizzes, so the list may lack them.
    pub quiz_missing: bool,
    #[uniffi(default = 0)]
    pub epoch: u64,
}

// Moodle times are wall-clock local time in the desktop code.
pub(crate) fn unix(t: NaiveDateTime) -> i64 {
    Local
        .from_local_datetime(&t)
        .earliest()
        .map_or_else(|| t.and_utc().timestamp(), |t| t.timestamp())
}
pub(crate) fn deadline(i: Item) -> Deadline {
    let quiz = i.quiz();
    let (description, anchors) = i.description.mobile();
    Deadline {
        site: i.site.key.into(),
        id: i.id,
        team: i.team,
        quiz,
        due: unix(i.due),
        real: i.real.map(unix),
        status: i.status.into(),
        title: i.title,
        course: i.course,
        description,
        anchors,
        page: i.page,
        links: i
            .links
            .into_iter()
            .map(|(name, url)| Link {
                name: agenda::link_title(&name, &url).into(),
                url,
            })
            .collect(),
    }
}
fn study_day(at: NaiveDateTime) -> chrono::NaiveDate {
    use chrono::Timelike;
    if at.hour() < 5 {
        at.date() - chrono::Days::new(1)
    } else {
        at.date()
    }
}
fn visible_at(items: Vec<Item>, now: NaiveDateTime) -> Vec<Deadline> {
    let today = study_day(now);
    items
        .into_iter()
        .filter(|i| {
            i.due.date() >= now.date()
                || (i.status != Status::Submitted && study_day(i.due) == today)
        })
        .map(deadline)
        .collect()
}
fn visible(items: Vec<Item>) -> Vec<Deadline> {
    visible_at(items, Local::now().naive_local())
}

// Notification links can still open older items without transferring the full archive.
#[uniffi::export]
pub fn cached_deadline(link: String) -> Option<Deadline> {
    let (_, items) = cached_items()?;
    items
        .into_iter()
        .find(|i| i.page == link && !link.is_empty())
        .map(deadline)
}

// A cancelled Kotlin call can still finish its blocking HTTP requests.
static AGENDA_VERSION: std::sync::Mutex<u64> = std::sync::Mutex::new(0);

pub(crate) fn invalidate_agenda() {
    {
        let mut version = AGENDA_VERSION.lock().unwrap_or_else(|e| e.into_inner());
        *version += 1;
    }
    let _guard = crate::reminders::AGENDA_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let _ = fs::remove_file(cache_path());
}

fn cache_path() -> PathBuf {
    platform::data_dir().join("agenda.json")
}

type StatusGen = (
    u64,
    std::collections::BTreeMap<(Site, u64), (u64, Status, u64)>,
);
static STATUS_GEN: std::sync::Mutex<StatusGen> =
    std::sync::Mutex::new((0, std::collections::BTreeMap::new()));

pub(crate) fn status_seq() -> u64 {
    STATUS_GEN.lock().unwrap_or_else(|e| e.into_inner()).0
}

pub(crate) fn committed_status_since(site: Site, id: u64, since: u64, ep: u64) -> Option<Status> {
    let st = STATUS_GEN.lock().unwrap_or_else(|e| e.into_inner());
    let &(seq, status, commit_ep) = st.1.get(&(site, id))?;
    (seq > since && commit_ep == ep).then_some(status)
}

pub(crate) fn commit_submitted_status_if(
    site: Site,
    id: u64,
    status: Status,
    valid: impl FnOnce() -> bool,
) -> bool {
    let _guard = crate::reminders::AGENDA_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if !valid() {
        return false;
    }
    let ep = crate::account::epoch();
    {
        let mut st = STATUS_GEN.lock().unwrap_or_else(|e| e.into_inner());
        st.0 += 1;
        let seq = st.0;
        st.1.insert((site, id), (seq, status, ep));
    }
    write_cached_statuses(site, &[(id, status)]);
    true
}

fn write_cached_statuses(site: Site, updates: &[(u64, Status)]) {
    if updates.is_empty() {
        return;
    }
    if let Some((synced, mut items)) = fs::read(cache_path())
        .ok()
        .and_then(|bytes| agenda::unpack(&bytes))
    {
        let mut changed = false;
        for item in &mut items {
            if item.site == site
                && let Some((_, s)) = updates.iter().find(|(id, _)| *id == item.id)
                && item.status != *s
            {
                item.status = *s;
                changed = true;
            }
        }
        if changed {
            let _ = crate::reminders::save(&cache_path(), &agenda::pack(synced, &items));
        }
    }
}

/// Loads every signed-in site that applies, and keeps the result for `cached_deadlines`.
#[uniffi::export]
pub fn deadlines() -> Result<Deadlines> {
    let ep = crate::account::epoch();
    let started_status = status_seq();
    let version = {
        let mut version = AGENDA_VERSION.lock().unwrap_or_else(|e| e.into_inner());
        *version += 1;
        *version
    };
    let studies = Studies::saved();
    let mut items = vec![];
    let mut failures = vec![];
    let mut quiz_missing = false;
    let sites = crate::synced_sites(&studies, &crate::saved_off());
    for (site, result) in sites.iter().zip(crate::across_sites(&sites, agenda::load)) {
        match result {
            Ok(Some(loaded)) => {
                quiz_missing |= loaded.quiz_missing;
                items.extend(loaded.items);
            }
            Ok(None) => {}
            Err(message) => failures.push(SiteFailure {
                site: site.key.into(),
                message: message.into(),
            }),
        }
    }
    items.sort_by_key(Item::cursor);
    let now = Local::now().naive_local();
    // A failed site keeps nothing, so only cache a complete answer.
    let latest = *AGENDA_VERSION.lock().unwrap_or_else(|e| e.into_inner());
    if latest != version || crate::account::epoch() != ep {
        return Err("Phiên đồng bộ đã đổi.".into());
    }
    for item in &mut items {
        if let Some(status) = committed_status_since(item.site, item.id, started_status, ep) {
            item.status = status;
        }
    }
    if failures.is_empty() {
        let _guard = crate::reminders::AGENDA_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if *AGENDA_VERSION.lock().unwrap_or_else(|e| e.into_inner()) != version
            || crate::account::epoch() != ep
        {
            return Err("Phiên đồng bộ đã đổi.".into());
        }
        let old_items = fs::read(cache_path())
            .ok()
            .and_then(|bytes| agenda::unpack(&bytes))
            .map(|(_, list)| list)
            .unwrap_or_default();
        let known: std::collections::BTreeMap<(Site, u64, NaiveDateTime), Status> = old_items
            .into_iter()
            .filter(|i| matches!(i.status, Status::Open | Status::Draft | Status::Submitted))
            .map(|i| ((i.site, i.id, i.due), i.status))
            .collect();
        for item in &mut items {
            if let Some(status) = committed_status_since(item.site, item.id, started_status, ep) {
                item.status = status;
            } else if item.status == Status::Pending
                && let Some(&status) = known.get(&(item.site, item.id, item.due))
            {
                item.status = status;
            }
        }
        let dir = platform::data_dir();
        let _ = fs::create_dir_all(&dir);
        let _ = crate::reminders::save(&cache_path(), &agenda::pack(now, &items));
    }
    project(&mut items);
    Ok(Deadlines {
        synced: unix(now),
        items: visible(items),
        failures,
        quiz_missing,
        epoch: ep,
    })
}

// Only project Classroom rows and the student's marks on read. The Moodle cache also feeds
// Google Calendar.
fn project(items: &mut Vec<Item>) {
    crate::classroom::merge(items);
    let marks = agenda::marks().unwrap_or_default();
    agenda::aim(items, &marks, Local::now().naive_local());
    items.sort_by_key(Item::cursor);
}
fn cached_items() -> Option<(i64, Vec<Item>)> {
    let cached = fs::read(cache_path()).ok().and_then(|b| agenda::unpack(&b));
    let (synced, mut items) = match cached {
        Some((when, rows)) => (unix(when), rows),
        None => {
            let data = crate::classroom::data().ok()?;
            if data.email.is_empty() {
                return None;
            }
            (data.at, vec![])
        }
    };
    project(&mut items);
    Some((synced, items))
}

#[uniffi::export]
pub fn cached_deadlines() -> Option<Deadlines> {
    let (synced, items) = cached_items()?;
    Some(Deadlines {
        synced,
        items: visible(items),
        failures: vec![],
        quiz_missing: false,
        epoch: crate::account::epoch(),
    })
}

#[derive(uniffi::Record)]
pub struct StatusRequest {
    pub id: u64,
    pub team: bool,
}
#[derive(uniffi::Record)]
pub struct StatusUpdate {
    pub id: u64,
    pub status: DeadlineStatus,
}

/// Asks Moodle whether these items of one site were submitted. Send a few at a time.
#[uniffi::export]
pub fn statuses(site_key: String, ids: Vec<StatusRequest>) -> Result<Vec<StatusUpdate>> {
    let site = site(&site_key)?;
    let ep = crate::account::epoch();
    let before: std::collections::BTreeMap<u64, u64> = {
        let st = STATUS_GEN.lock().unwrap_or_else(|e| e.into_inner());
        ids.iter()
            .map(|r| (r.id, st.1.get(&(site, r.id)).map_or(0, |v| v.0)))
            .collect()
    };
    let ids = ids.into_iter().map(|r| (r.id, r.team)).collect();
    let updates = agenda::statuses(site, ids)?;
    let fresh: Vec<(u64, Status)> = {
        let _guard = crate::reminders::AGENDA_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if crate::account::epoch() != ep {
            return Ok(vec![]);
        }
        let st = STATUS_GEN.lock().unwrap_or_else(|e| e.into_inner());
        let kept: Vec<(u64, Status)> = updates
            .into_iter()
            .filter(|(id, _)| {
                st.1.get(&(site, *id)).map_or(0, |v| v.0) == before.get(id).copied().unwrap_or(0)
            })
            .collect();
        drop(st);
        write_cached_statuses(site, &kept);
        kept
    };
    Ok(fresh
        .into_iter()
        .map(|(id, s)| StatusUpdate {
            id,
            status: s.into(),
        })
        .collect())
}

/// One reminder pass, as the desktop timer runs every five minutes. Notifies through `Host`.
#[uniffi::export]
pub fn run_reminders() -> Result<()> {
    Ok(crate::reminders::run()?)
}

#[uniffi::export(with_foreign)]
pub trait AlarmWork: Send + Sync {
    fn active(&self) -> bool;
}

/// False when the alarm could not acquire the reminder lock.
#[uniffi::export]
pub fn run_alarm_reminders(work: Arc<dyn AlarmWork>) -> Result<bool> {
    Ok(crate::reminders::run_alarm(|| work.active())?)
}

#[derive(uniffi::Record)]
pub struct NoticeInfo {
    /// Unix seconds.
    pub at: i64,
    pub kind: String,
    pub body: String,
    pub link: String,
    pub content: String,
    #[uniffi(default = None)]
    pub anchors: Option<String>,
}

fn notice_info((at, kind, body, link, content): crate::reminders::Notice) -> NoticeInfo {
    let (content, anchors) = content.mobile();
    NoticeInfo {
        at,
        kind,
        body: crate::reminders::tidy(&body),
        link,
        content,
        anchors,
    }
}

#[uniffi::export]
pub fn notices() -> Vec<NoticeInfo> {
    crate::reminders::recent()
        .into_iter()
        .map(notice_info)
        .collect()
}

#[derive(uniffi::Record)]
pub struct NoticeChoice {
    pub action: String,
    pub member: String,
    pub label: String,
}
#[derive(uniffi::Record)]
pub struct NoticeSource {
    pub name: String,
    pub url: String,
}
#[derive(uniffi::Record)]
pub struct NoticeGroup {
    pub group: String,
    pub version: String,
    pub head: NoticeInfo,
    pub members: Vec<NoticeInfo>,
    pub sources: Vec<NoticeSource>,
    pub quote: String,
    pub before: String,
    pub due: String,
    pub actions: Vec<NoticeChoice>,
}

fn pinned_notice(n: NoticeInfo) -> crate::reminders::Notice {
    use crate::reminders::Article;
    let content = match n.anchors.and_then(|a| serde_json::from_str(&a).ok()) {
        Some(anchors) => Article::Courses {
            text: n.content,
            anchors,
        },
        None => Article::Plain(n.content),
    };
    (n.at, n.kind, n.body, n.link, content)
}

// The worker needs only the hashes of pins that outlive the recent list.
#[uniffi::export]
pub fn notice_pins(pinned: Vec<NoticeInfo>) -> Result<()> {
    use crate::reminders::{self, grouping};
    let pins: std::collections::BTreeSet<_> = pinned
        .into_iter()
        .map(|n| grouping::alias(&pinned_notice(n)))
        .collect();
    reminders::save(
        &platform::data_dir().join("notice-pins.json"),
        &serde_json::to_vec(&pins).map_err(|_| "Không lưu được ghim.")?,
    )?;
    Ok(())
}

#[uniffi::export]
pub fn notice_groups(pinned: Vec<NoticeInfo>) -> Result<Vec<NoticeGroup>> {
    use crate::reminders::{self, grouping};
    let mut raw = reminders::try_recent()?;
    let index = grouping::Index::load(&platform::data_dir()).unwrap_or_default();
    let mut known: std::collections::BTreeSet<_> = raw.iter().map(grouping::alias).collect();
    for notice in pinned.into_iter().map(pinned_notice) {
        if known.insert(grouping::alias(&notice)) {
            raw.push(notice);
        }
    }
    Ok(grouping::project(&index, &raw)
        .into_iter()
        .map(|(n, c)| NoticeGroup {
            head: notice_info(n),
            members: c.members.into_iter().map(notice_info).collect(),
            group: c.group,
            version: c.version,
            quote: c.quote,
            before: c.before,
            due: c.due,
            actions: c
                .actions
                .into_iter()
                .map(|(action, member, label)| NoticeChoice {
                    action: action.into(),
                    member,
                    label,
                })
                .collect(),
            sources: c
                .sources
                .into_iter()
                .map(|(name, url)| NoticeSource { name, url })
                .collect(),
        })
        .collect())
}

#[uniffi::export]
pub fn notice_decision(
    group: String,
    version: String,
    action: String,
    member: String,
    due: String,
) -> Result<()> {
    Ok(crate::reminders::grouping::act(
        &group, &version, &action, &member, &due,
    )?)
}

#[uniffi::export]
pub fn completed_keys() -> Result<Vec<String>> {
    Ok(agenda::completed()?.into_iter().collect())
}

#[uniffi::export]
pub fn set_completed(key: String, done: bool) -> Result<()> {
    agenda::set_completed(key, done)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Fake {
        logins: Mutex<Vec<(String, String)>>,
        fail_save: std::sync::atomic::AtomicBool,
        cookie_gen: std::sync::atomic::AtomicU64,
        cookies: Mutex<std::collections::BTreeMap<String, String>>,
    }
    impl Fake {
        fn new() -> Self {
            Self {
                logins: Mutex::new(vec![]),
                fail_save: std::sync::atomic::AtomicBool::new(false),
                cookie_gen: std::sync::atomic::AtomicU64::new(0),
                cookies: Mutex::new(std::collections::BTreeMap::new()),
            }
        }
    }
    impl platform::Host for Fake {
        fn read_login(&self, site: String) -> Option<String> {
            let logins = self.logins.lock().unwrap();
            logins
                .iter()
                .find(|(s, _)| *s == site)
                .map(|(_, t)| t.clone())
        }
        fn save_login(&self, site: String, token: String) -> bool {
            if self.fail_save.load(std::sync::atomic::Ordering::SeqCst) {
                return false;
            }
            let mut logins = self.logins.lock().unwrap();
            logins.retain(|(s, _)| *s != site);
            logins.push((site, token));
            true
        }
        fn clear_login(&self, site: String) -> bool {
            self.logins.lock().unwrap().retain(|(s, _)| *s != site);
            true
        }
        fn web_cookies_snapshot(&self, url: String) -> platform::WebCookieSnapshot {
            let gen_now = self.cookie_gen.load(std::sync::atomic::Ordering::SeqCst);
            let cookies = self.cookies.lock().unwrap().get(&url).cloned();
            platform::WebCookieSnapshot {
                cookies,
                generation: gen_now,
            }
        }
        fn set_web_cookie_if(&self, url: String, header: String, expected_gen: u64) -> bool {
            if self.cookie_gen.load(std::sync::atomic::Ordering::SeqCst) != expected_gen {
                return false;
            }
            self.cookies.lock().unwrap().insert(url, header);
            true
        }
        fn notify(&self, _: String, _: String, _: String, _: bool) -> bool {
            true
        }
        fn download_progress(&self, _: String, _: u32, _: u64, _: u64) {}
        fn pdf_text(&self, _: Vec<u8>, _: u32) -> Option<String> {
            None
        }
        fn close_pdf(&self) {}
        fn ocr_page(&self, _: u32, _: String) -> Option<String> {
            None
        }
    }

    #[test]
    fn courses_mobile_preserves_anchor_positions() {
        let article = crate::reminders::html_article(
            "Đề <a href='/1'>Đề</a><a href='/2'>Đề</a>",
            "https://example.org",
        );
        let (text, anchors) = article.mobile();
        let parts = article_parts(text, anchors);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].text, "Đề ");
        assert_eq!(parts[0].url, None);
        assert_eq!(parts[1].url.as_deref(), Some("https://example.org/1"));
        assert_eq!(parts[2].url.as_deref(), Some("https://example.org/2"));
    }

    // Run inside the one test that owns the process-wide Android host.
    fn classroom_without_moodle_cache() {
        use crate::classroom_api::*;
        use serde_json::json;
        let dir = platform::data_dir();
        let now = Local::now().timestamp();
        let link = "https://classroom.google.com/c/9/a/5";
        let work = |id: u32, due: Option<i64>| {
            json!({
                "id":id.to_string(), "title":"Lab", "created":now, "due":due,
                "state":"CREATED", "link":link
            })
        };
        let mut snapshot = json!({
            "subject":"student", "email":"test@example.invalid", "at":now, "error":"", "modes":{},
            "classes":[{"id":"9","name":"Math","section":"","created":now,"archived":false,
                "work":[work(1,None),work(2,None),work(3,None),work(4,None)]}]
        });
        let save = |data: &serde_json::Value| {
            fs::write(dir.join("classroom.json"), data.to_string()).unwrap()
        };
        save(&snapshot);
        let data: serde_json::Value = serde_json::from_str(&classroom_data().unwrap()).unwrap();
        assert_eq!(data["classes"][0]["work"].as_array().unwrap().len(), 4);
        assert!(cached_deadlines().unwrap().items.is_empty());
        let due = now + 26 * 3600;
        snapshot["classes"][0]["work"][0] = work(1, Some(due));
        save(&snapshot);
        let list = cached_deadlines().unwrap().items;
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].site, "classroom");
        assert_eq!(cached_deadline(link.into()).unwrap().id, list[0].id);
        assert_eq!(
            crate::ui::personal::mobile::next_reminder_at(now),
            Some(due - 24 * 3600)
        );
        classroom_mode("9".into(), "off".into()).unwrap();
        assert!(cached_deadlines().unwrap().items.is_empty());
        classroom_mode("9".into(), "follow".into()).unwrap();
        classroom_fail("offline".into());
        assert_eq!(cached_deadlines().unwrap().items.len(), 1);
        assert!(!cache_path().exists());
        let key = format!("d:classroom:{}", list[0].id);
        set_completed(key.clone(), true).unwrap();
        let notes = json!([
            [now, "N", "Classroom · Lab", link, ""],
            [now, "N", "Other", link, ""]
        ]);
        for name in ["notices.json", "pinned.json"] {
            fs::write(dir.join(name), notes.to_string()).unwrap();
        }
        let files = [
            "materials-classroom-1.json",
            "materials-seen-classroom-1.json",
        ];
        for name in files {
            fs::write(dir.join(name), "{}").unwrap();
        }
        {
            let _pass = crate::reminders::lock().unwrap();
            assert!(classroom_disconnect().is_err());
            assert!(dir.join("classroom.json").exists());
        }
        classroom_disconnect().unwrap();
        assert!(files.iter().all(|name| !dir.join(name).exists()));
        assert!(cached_deadlines().is_none());
        assert!(!completed_keys().unwrap().contains(&key));
        for name in ["notices.json", "pinned.json"] {
            let kept = crate::reminders::try_read_notices(&dir.join(name)).unwrap();
            assert_eq!(kept.len(), 1);
            assert_eq!(kept[0].2, "Other");
        }
    }

    #[test]
    fn studies_login_and_sites_go_through_the_host() {
        let dir = std::env::temp_dir().join(format!("lumus-core-{}", std::process::id()));
        let fake = Arc::new(Fake::new());
        init(
            dir.join("config").display().to_string(),
            dir.join("data").display().to_string(),
            fake.clone(),
            1,
        );
        let held = crate::reminders::lock().unwrap();
        assert!(!crate::reminders::run_alarm(|| false).unwrap());
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            drop(held);
        });
        assert!(crate::reminders::run_alarm(|| true).unwrap());
        release.join().unwrap();
        assert!(!platform::data_dir().join("last-check").exists());
        assert!(!studies().ready);
        assert!(save_studies("cntt".into(), None, Some("bogus".into())).is_err());
        // An IT student needs a program before the sites are known.
        save_studies("cntt".into(), None, None).unwrap();
        assert!(!studies().ready);
        assert!(save_studies("cntt".into(), None, Some("clc".into())).is_err());
        assert!(save_studies("cntt".into(), None, Some("vietphap".into())).is_err());
        save_studies(
            "cntt".into(),
            Some("Khoa học máy tính".into()),
            Some("tcta".into()),
        )
        .unwrap();
        let chosen = studies();
        assert!(chosen.ready);
        assert_eq!(chosen.program.as_deref(), Some("tcta"));
        let list = sites().unwrap();
        let keys: Vec<_> = list.iter().map(|s| s.key.as_str()).collect();
        // TCTA is taught on HCMUS and CTĐA, not FIT.
        assert_eq!(keys, ["hcmus", "ctda"]);
        assert!(list.iter().all(|s| s.enabled));

        set_site_enabled("hcmus".into(), false).unwrap();
        let after_disable = sites().unwrap();
        assert_eq!(
            after_disable
                .iter()
                .map(|s| (s.key.as_str(), s.enabled))
                .collect::<Vec<_>>(),
            vec![("hcmus", false), ("ctda", true)]
        );
        assert_eq!(
            crate::synced_sites(&Studies::saved(), &crate::saved_off())
                .into_iter()
                .map(|s| s.key)
                .collect::<Vec<_>>(),
            vec!["ctda"]
        );

        set_site_enabled("hcmus".into(), true).unwrap();
        let after_enable = sites().unwrap();
        assert!(after_enable.iter().all(|s| s.enabled));
        assert_eq!(
            crate::synced_sites(&Studies::saved(), &crate::saved_off())
                .into_iter()
                .map(|s| s.key)
                .collect::<Vec<_>>(),
            vec!["hcmus", "ctda"]
        );
        assert!(set_site_enabled("nope".into(), false).is_err());

        let request = begin_login("hcmus".into()).unwrap();
        assert_eq!(request.scheme, "moodlemobile");
        let passport = request
            .url
            .split("passport=")
            .nth(1)
            .unwrap()
            .split('&')
            .next()
            .unwrap();
        let expected = format!(
            "{:x}",
            md5::compute(format!("https://courses.hcmus.edu.vn{passport}"))
        );
        assert_eq!(request.expected, expected);
        // A callback for another login is refused before any network call.
        register_login("hcmus".into(), "req-bad".into()).unwrap();
        assert!(
            finish_login(
                "hcmus".into(),
                "moodlemobile://token=xyz".into(),
                expected,
                "req-bad".into()
            )
            .is_err()
        );
        cancel_login("hcmus".into()).unwrap();
        assert!(sites().unwrap().iter().all(|s| !s.signed_in));
        assert!(begin_login("nope".into()).is_err());

        // R5: per-site login registration protects against logout, wipe, replacement,
        // and does not spuriously cancel overlapping logins to different sites.
        let tok_a = "11111111111111111111111111111111";
        let tok_b = "22222222222222222222222222222222";
        register_login("fit".into(), "fit-1".into()).unwrap();
        {
            let _pass = crate::reminders::lock().unwrap();
            assert!(logout("fit".into()).is_err());
        }
        logout("fit".into()).unwrap();
        assert!(commit_login(SITES[0], tok_a, "fit-1", 7).is_err());
        assert_eq!(login::saved(SITES[0]).unwrap(), None);

        register_login("fit".into(), "fit-2".into()).unwrap();
        crate::account::sign_out_all().unwrap();
        assert!(commit_login(SITES[0], tok_a, "fit-2", 7).is_err());
        assert_eq!(login::saved(SITES[0]).unwrap(), None);

        register_login("fit".into(), "fit-old".into()).unwrap();
        register_login("fit".into(), "fit-new".into()).unwrap();
        assert!(commit_login(SITES[0], tok_a, "fit-old", 7).is_err());
        assert!(commit_login(SITES[0], tok_a, "fit-new", 7).is_ok());
        assert_eq!(login::saved(SITES[0]).unwrap().as_deref(), Some(tok_a));

        register_login("fit".into(), "overlap-fit".into()).unwrap();
        register_login("hcmus".into(), "overlap-hcmus".into()).unwrap();
        assert!(commit_login(SITES[0], tok_a, "overlap-fit", 7).is_ok());
        assert!(commit_login(SITES[1], tok_b, "overlap-hcmus", 7).is_ok());
        assert_eq!(login::saved(SITES[1]).unwrap().as_deref(), Some(tok_b));

        // H2: stale web cookie write after generation bump is rejected.
        let g0 = fake.cookie_gen.load(std::sync::atomic::Ordering::SeqCst);
        assert!(platform::set_web_cookie_if(
            "https://courses.fit.hcmus.edu.vn/my/",
            "MoodleSession=A",
            g0
        ));
        fake.cookie_gen
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        assert!(!platform::set_web_cookie_if(
            "https://courses.fit.hcmus.edu.vn/my/",
            "MoodleSession=B",
            g0
        ));
        assert_eq!(
            platform::web_cookies_snapshot("https://courses.fit.hcmus.edu.vn/my/")
                .cookies
                .as_deref(),
            Some("MoodleSession=A")
        );

        // M5: transient save_login failure leaves request_id active for retry;
        // failed request-file removal propagates error yet keeps slot cancelled in memory.
        register_login("fit".into(), "retry-id".into()).unwrap();
        fake.fail_save
            .store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(commit_login(SITES[0], tok_a, "retry-id", 7).is_err());
        fake.fail_save
            .store(false, std::sync::atomic::Ordering::SeqCst);
        assert!(commit_login(SITES[0], tok_a, "retry-id", 7).is_ok());

        register_login("fit".into(), "dir-cancel".into()).unwrap();
        let req_path = platform::data_dir().join("login-req-fit.id");
        let _ = fs::remove_file(&req_path);
        fs::create_dir_all(&req_path).unwrap();
        assert!(cancel_login("fit".into()).is_err());
        assert!(commit_login(SITES[0], tok_a, "dir-cancel", 7).is_err());
        let _ = fs::remove_dir_all(&req_path);

        // H3: saved() is side-effect free; migrate_legacy_moodle_pair rewrites under lock.
        let packed = format!("{tok_a}:PrivTokAbc123");
        platform::save(SITES[0], &packed).unwrap();
        assert_eq!(login::saved(SITES[0]).unwrap().as_deref(), Some(tok_a));
        assert_eq!(
            platform::read_login(SITES[0], false).unwrap().as_deref(),
            Some(packed.as_str())
        );
        assert_eq!(login::migrate_legacy_moodle_pair(SITES[0]), Ok(true));
        assert_eq!(
            platform::read_login(SITES[0], false).unwrap().as_deref(),
            Some(tok_a)
        );
        let gcal_tok = "opaque:google:refresh";
        platform::save(crate::ui::gcal::ACCOUNT, gcal_tok).unwrap();
        assert_eq!(
            login::saved(crate::ui::gcal::ACCOUNT).unwrap().as_deref(),
            Some(gcal_tok)
        );

        // R6 & M6: commit_submitted_status_if enforces valid() inside AGENDA_LOCK;
        // committed Submitted status survives merge_agenda even when agenda.json has no prior row,
        // and drop_submitted_notices drops queued deadline notices while preserving forum notices.
        fs::create_dir_all(platform::data_dir()).unwrap();
        let due_dt = Local::now().naive_local() + chrono::Duration::days(1);
        let base_item = Item {
            site: SITES[0],
            id: 77,
            team: false,
            title: "Lab".into(),
            course: "CS".into(),
            due: due_dt,
            real: None,
            status: Status::Open,
            description: "".into(),
            links: vec![],
            page: "https://courses.fit.hcmus.edu.vn/mod/assign/view.php?id=77".into(),
        };
        fs::write(
            cache_path(),
            agenda::pack(Local::now().naive_local(), std::slice::from_ref(&base_item)),
        )
        .unwrap();
        assert!(!commit_submitted_status_if(
            SITES[0],
            77,
            Status::Submitted,
            || false
        ));
        let (_, items_after_rejected) = agenda::unpack(&fs::read(cache_path()).unwrap()).unwrap();
        assert_eq!(items_after_rejected[0].status, Status::Open);

        let started = status_seq();
        let ep_before = crate::account::epoch();
        assert!(commit_submitted_status_if(
            SITES[0],
            77,
            Status::Submitted,
            || true
        ));
        crate::reminders::merge_agenda(
            &platform::data_dir(),
            vec![(
                SITES[0],
                agenda::Loaded {
                    items: vec![base_item.clone()],
                    quiz_missing: false,
                },
            )],
            started,
            ep_before,
        );
        let (_, items_after_merge) = agenda::unpack(&fs::read(cache_path()).unwrap()).unwrap();
        assert_eq!(items_after_merge[0].status, Status::Submitted);

        // Missing cache row case (id 88).
        let _ = fs::remove_file(cache_path());
        let missing_item = Item {
            id: 88,
            page: "https://courses.fit.hcmus.edu.vn/mod/assign/view.php?id=88".into(),
            ..base_item
        };
        let started88 = status_seq();
        let ep88 = crate::account::epoch();
        assert!(commit_submitted_status_if(
            SITES[0],
            88,
            Status::Submitted,
            || true
        ));
        crate::reminders::merge_agenda(
            &platform::data_dir(),
            vec![(
                SITES[0],
                agenda::Loaded {
                    items: vec![missing_item.clone()],
                    quiz_missing: false,
                },
            )],
            started88,
            ep88,
        );
        let (_, items88) = agenda::unpack(&fs::read(cache_path()).unwrap()).unwrap();
        assert_eq!(items88[0].status, Status::Submitted);

        let mut queued = vec![
            (
                0,
                "Nhắc hạn nộp".into(),
                "Lab".into(),
                missing_item.page.clone(),
                "".into(),
            ),
            (
                0,
                "Bài tập mới".into(),
                "Bài thi".into(),
                missing_item.page.clone(),
                "".into(),
            ),
            (
                0,
                crate::reminders::FORUM_NEW.into(),
                "Thảo luận".into(),
                missing_item.page.clone(),
                "".into(),
            ),
            (
                0,
                crate::reminders::FORUM_EDIT.into(),
                "Chỉnh sửa".into(),
                "other-page".into(),
                "".into(),
            ),
        ];
        let pages = std::collections::BTreeSet::from([missing_item.page]);
        crate::reminders::drop_submitted_notices(&mut queued, &pages);
        assert_eq!(queued.len(), 2);
        assert_eq!(queued[0].1, crate::reminders::FORUM_NEW);
        assert_eq!(queued[1].1, crate::reminders::FORUM_EDIT);
        crate::account::verify_busy_sign_out();
        let mut old = Item {
            site: SITES[1],
            id: 1,
            team: false,
            title: "Test".into(),
            course: "Test".into(),
            due: Local::now().naive_local() - chrono::Duration::days(2),
            real: None,
            status: Status::Pending,
            description: "".into(),
            links: vec![],
            page: "test".into(),
        };
        let mut next = old.clone();
        next.due += chrono::Duration::days(4);
        next.id = 2;
        next.page = "next".into();
        fs::create_dir_all(platform::data_dir()).unwrap();
        old.title = "Old".into();
        fs::write(
            cache_path(),
            agenda::pack(Local::now().naive_local(), &[old, next]),
        )
        .unwrap();
        assert_eq!(cached_deadlines().unwrap().items.len(), 1);
        assert_eq!(cached_deadline("test".into()).unwrap().id, 1);
        set_site_enabled("hcmus".into(), false).unwrap();
        assert!(cached_deadlines().is_none());
        set_site_enabled("hcmus".into(), true).unwrap();
        invalidate_agenda();
        assert!(cached_deadlines().is_none());
        classroom_without_moodle_cache();
        let early_morning =
            NaiveDateTime::parse_from_str("2026-12-17 01:30", "%Y-%m-%d %H:%M").unwrap();
        let make = |id: u64, status: Status| Item {
            team: false,
            site: SITES[0],
            id,
            title: format!("B{id}"),
            course: "Môn".into(),
            due: NaiveDateTime::parse_from_str("2026-12-16 23:59", "%Y-%m-%d %H:%M").unwrap(),
            real: None,
            status,
            description: "".into(),
            links: vec![],
            page: String::new(),
        };
        let kept = visible_at(
            vec![make(1, Status::Open), make(2, Status::Submitted)],
            early_morning,
        );
        assert_eq!(kept.into_iter().map(|d| d.id).collect::<Vec<_>>(), vec![1]);
        crate::ui::adjust::mobile::verify_recovery();
        crate::ui::adjust::mobile::verify_moves_need_accept();
        crate::ui::edits::mobile::verify_edits();
        // Use the isolated profile initialized above, including the real mobile file paths.
        let mut prefs = crate::settings::alert_settings().unwrap();
        prefs.keywords = "seminar".into();
        prefs.sync_minutes = 30;
        prefs.task_hours = vec![6, 24];
        crate::settings::save_alert_settings(prefs).unwrap();
        for key in ["d:fit:7", "l:42"] {
            set_completed(key.into(), true).unwrap();
        }
        crate::ui::exams::mobile::verify_choice_recovery();
        crate::ui::news::mobile::verify_saved_news();
        assert_eq!(completed_keys().unwrap(), ["d:fit:7", "l:42"]);
        let saved = crate::settings::alert_settings().unwrap();
        assert_eq!(saved.keywords, "seminar");
        assert_eq!(saved.task_hours, [6, 24]);
        assert_eq!(saved.sync_minutes, 30);
        let path = platform::config_dir().join("alerts.json");
        fs::write(&path, b"invalid").unwrap();
        assert!(crate::settings::save_alert_settings(saved).is_err());
        assert_eq!(fs::read(path).unwrap(), b"invalid");
        let _ = fs::remove_dir_all(dir);
    }
}
