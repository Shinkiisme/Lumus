use super::*;
use remote::{Remote, enc};
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Book {
    pub account: String,
    pub email: String,
    pub detached: bool,
    calendars: BTreeMap<String, String>,
    pub(super) targets: Vec<String>,
    pub rows: Vec<RowData>,
    base: BTreeMap<String, RowData>,
    pending: BTreeMap<String, RowData>,
    conflicts: BTreeMap<String, RowData>,
    ignored: BTreeMap<String, String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct RowData {
    pub id: String,
    pub calendar: String,
    pub title: String,
    pub start: String,
    pub end: String,
    pub location: String,
    pub link: String,
    pub etag: String,
    pub series: String,
    pub(super) original: Value,
    pub(super) mark: String,
    pub(super) task: Option<u64>,
    pub(super) done: bool,
    pub(super) deleted: bool,
}
impl Book {
    // Lumus-tagged events that left the wanted set; untagged and task events are never touched.
    fn stale(
        &self,
        remote: &BTreeMap<String, RowData>,
        wanted: impl Fn(&str) -> bool,
    ) -> Vec<RowData> {
        self.base
            .iter()
            .filter(|(id, o)| {
                !o.mark.is_empty()
                    && o.task.is_none()
                    && !o.deleted
                    && remote.contains_key(*id)
                    && !self.ignored.contains_key(*id)
                    && !wanted(id)
            })
            .map(|(_, o)| RowData {
                deleted: true,
                ..o.clone()
            })
            .collect()
    }
}
impl RowData {
    fn same(&self, b: &Self) -> bool {
        self.deleted == b.deleted
            && self.done == b.done
            && self.title == b.title
            && self.start == b.start
            && self.end == b.end
            && self.location == b.location
    }
    pub fn days(&self) -> Vec<NaiveDate> {
        self.days_from(Local::now().date_naive())
    }
    fn days_from(&self, now: NaiveDate) -> Vec<NaiveDate> {
        let Ok(start) = self
            .start
            .get(..10)
            .unwrap_or_default()
            .parse::<NaiveDate>()
        else {
            return vec![];
        };
        let Ok(mut end) = self.end.get(..10).unwrap_or_default().parse::<NaiveDate>() else {
            return vec![];
        };
        if (self.end.len() == 10 || self.end.ends_with("T00:00:00")) && end > start {
            end -= Span::days(1);
        }
        let from = start.max(now - chrono::Days::new(DAYS_BACK));
        let until = end.min(now + chrono::Days::new(DAYS_AHEAD));
        from.iter_days().take_while(|d| *d <= until).collect()
    }
    pub fn when(&self) -> String {
        if self.start.len() == 10 {
            "Cả ngày".into()
        } else {
            format!(
                "{}–{}",
                self.start.get(11..16).unwrap_or(""),
                self.end.get(11..16).unwrap_or("")
            )
        }
    }
    pub(super) fn body(&self) -> Result<Value> {
        let time = |s: &str| -> Result<Value> {
            if s.len() == 10 {
                let d = s.parse::<NaiveDate>().map_err(|_| OFFLINE)?;
                return Ok(json!({"date":d}));
            }
            let t = s.parse::<NaiveDateTime>().map_err(|_| OFFLINE)?;
            Ok(
                json!({"dateTime":Local.from_local_datetime(&t).earliest().ok_or(OFFLINE)?.to_rfc3339()}),
            )
        };
        if self.start >= self.end
            || self.start.len() != self.end.len()
            || self.title.trim().is_empty()
        {
            return Err("Kiểm tra tên và giờ kết thúc sự kiện.");
        }
        let mut b = json!({"summary":self.title,"location":self.location,"start":time(&self.start)?,"end":time(&self.end)?});
        if self.etag.is_empty() {
            b["id"] = json!(self.id);
        }
        Ok(b)
    }
}
fn parse(v: &Value, calendar: &str) -> Result<RowData> {
    let field = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    let time = |k: &str| -> Result<String> {
        if let Some(d) = v[k]["date"].as_str() {
            return d
                .parse::<NaiveDate>()
                .map(|x| x.to_string())
                .map_err(|_| OFFLINE);
        }
        chrono::DateTime::parse_from_rfc3339(v[k]["dateTime"].as_str().ok_or(OFFLINE)?)
            .map(|t| {
                t.with_timezone(&Local)
                    .format("%Y-%m-%dT%H:%M:%S")
                    .to_string()
            })
            .map_err(|_| OFFLINE)
    };
    let p = &v["extendedProperties"]["private"];
    let id = field("id");
    let etag = field("etag");
    if id.is_empty() || etag.is_empty() {
        return Err(OFFLINE);
    }
    let link = field("htmlLink");
    Ok(RowData {
        id,
        calendar: calendar.into(),
        title: field("summary"),
        start: time("start")?,
        end: time("end")?,
        location: field("location"),
        link: if link.starts_with("https://www.google.com/calendar/")
            || link.starts_with("https://calendar.google.com/")
        {
            link
        } else {
            String::new()
        },
        etag,
        series: field("recurringEventId"),
        original: v["originalStartTime"].clone(),
        mark: p["lumus"]
            .as_str()
            .or(p["courseflow"].as_str())
            .unwrap_or_default()
            .into(),
        task: p["lumusTask"].as_str().and_then(|s| s.parse().ok()),
        done: p["lumusDone"] == "true",
        deleted: false,
    })
}
impl Book {
    fn identify(&mut self, id: &str) -> Result<()> {
        if id.is_empty() {
            return Err("Hãy chọn lại đúng tài khoản Google đã liên kết.");
        }
        if !self.account.is_empty() && self.account != id {
            if self.detached && self.pending.is_empty() {
                *self = Self::default();
            } else {
                return Err("Hãy chọn lại đúng tài khoản Google đã liên kết.");
            }
        }
        self.account = id.into();
        Ok(())
    }
    pub fn name(&self, s: &str) -> String {
        self.calendars
            .get(s)
            .cloned()
            .unwrap_or_else(|| "Lumus".into())
    }
}
// Older builds cached events from other calendars. Do not display them even offline.
fn decode(bytes: &[u8]) -> Result<State> {
    let mut s: State =
        serde_json::from_slice(bytes).map_err(|_| "Không đọc được dữ liệu Google Calendar.")?;
    s.book
        .rows
        .retain(|e| !s.calendar.is_empty() && e.calendar == s.calendar);
    s.book
        .calendars
        .retain(|id, _| id == &s.calendar || s.book.targets.contains(id));
    Ok(s)
}
pub(super) fn read() -> Result<State> {
    match fs::read(path()) {
        Ok(b) => decode(&b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
        Err(_) => Err(OFFLINE),
    }
}
pub(super) fn detach() -> Result<()> {
    let mut s = read()?;
    s.book.detached = true;
    s.book.rows.clear();
    store(&s)
}
pub(super) fn options(s: &State) -> Vec<(String, String)> {
    let b = &s.book;
    let mut o = vec![];
    if s.calendar.is_empty() {
        for (idx, id) in b.targets.iter().enumerate() {
            let name = b.name(id);
            let dup = b
                .targets
                .iter()
                .filter(|other| b.name(other) == name)
                .count()
                > 1;
            let label = if dup {
                format!("Dùng và ghi đè {name} ({})", idx + 1)
            } else {
                format!("Dùng và ghi đè {name}")
            };
            o.push((label, format!("target:{id}")));
        }
        if b.targets.is_empty() {
            o.push(("Tạo lịch Lumus và đồng bộ".into(), "create".into()));
        }
    } else {
        o.push((
            format!("Đồng bộ ngay với {}", b.name(&s.calendar)),
            "sync".into(),
        ));
        let dup_count = b.targets.iter().filter(|id| *id != &s.calendar).count();
        if dup_count > 0 {
            o.push((format!("Xoá {dup_count} lịch cũ trùng"), "dedup".into()));
        }
    }
    for (id, r) in &b.conflicts {
        let Some(l) = b.pending.get(id) else { continue };
        let details = |e: &RowData| {
            if e.deleted {
                "Đã xoá".into()
            } else {
                format!("{} {}", e.title, e.start.replace('T', " "))
            }
        };
        o.push((
            format!("Giữ trên máy: {}", details(l)),
            format!("local:{id}"),
        ));
        o.push((
            format!("Giữ Google: {}", details(r)),
            format!("remote:{id}"),
        ));
    }
    o
}
pub(super) fn conflicts(s: &State) -> Vec<(String, String, String)> {
    let b = &s.book;
    let details = |e: &RowData| {
        if e.deleted {
            "Đã xoá".into()
        } else {
            format!("{} ({})", e.title, e.start.replace('T', " "))
        }
    };
    b.conflicts
        .iter()
        .filter_map(|(id, r)| {
            let l = b.pending.get(id)?;
            Some((id.clone(), details(l), details(r)))
        })
        .collect()
}
pub(super) fn valid_draft(cmd: &str) -> Result<()> {
    let Some(raw) = cmd.strip_prefix("event:") else {
        return Ok(());
    };
    let e: RowData = serde_json::from_str(raw).map_err(|_| OFFLINE)?;
    if !e.deleted {
        e.body()?;
        if e.days().is_empty() {
            return Err("Chọn ngày từ hôm qua đến hết 35 ngày tới.");
        }
    }
    Ok(())
}
pub(super) fn edit(s: &mut State, cmd: &str) -> Result<bool> {
    let b = &mut s.book;
    if let Some(id) = cmd.strip_prefix("local:") {
        let r = b.conflicts.remove(id).ok_or(OFFLINE)?;
        let l = b.pending.get_mut(id).ok_or(OFFLINE)?;
        if r.etag.is_empty() {
            return Err("Chưa xác minh được phiên bản sự kiện.");
        }
        l.etag = r.etag.clone();
        b.base.insert(id.into(), r);
    } else if let Some(id) = cmd.strip_prefix("remote:") {
        let r = b.conflicts.remove(id).ok_or(OFFLINE)?;
        let l = b.pending.remove(id).ok_or(OFFLINE)?;
        if !l.mark.is_empty() && l.task.is_none() {
            b.ignored.insert(id.into(), l.mark);
        }
        b.base.remove(id);
        if let Some(task) = l.task {
            personal::google_update(task, &r.title, &r.end, r.deleted, r.done)?;
        }
    } else if let Some(kind) = cmd.strip_prefix("kind:") {
        match kind {
            "lessons" => s.kinds.lessons = !s.kinds.lessons,
            "exams" => s.kinds.exams = !s.kinds.exams,
            "deadlines" => s.kinds.deadlines = !s.kinds.deadlines,
            "personal" => s.kinds.personal = !s.kinds.personal,
            _ => return Err(OFFLINE),
        }
        s.pushed.clear();
    } else if let Some(raw) = cmd.strip_prefix("event:") {
        let mut e: RowData = serde_json::from_str(raw).map_err(|_| OFFLINE)?;
        if e.id.is_empty() && (!e.etag.is_empty() || e.deleted) {
            return Err(REVOKED);
        }
        if s.calendar.is_empty() || b.detached {
            return Err(REVOKED);
        }
        if e.id.is_empty() {
            e.id = event_id(&format!(
                "new:{}",
                Local::now().timestamp_nanos_opt().ok_or(OFFLINE)?
            ));
        } else if !b
            .rows
            .iter()
            .any(|r| r.calendar == s.calendar && r.id == e.id && r.etag == e.etag)
        {
            return Err(OFFLINE);
        }
        if !e.mark.is_empty()
            || e.task.is_some()
            || (!e.calendar.is_empty() && e.calendar != s.calendar)
        {
            return Err(REVOKED);
        }
        if !e.etag.is_empty() {
            let old = b
                .rows
                .iter()
                .find(|r| r.id == e.id && r.calendar == s.calendar && r.mark.is_empty())
                .ok_or(REVOKED)?;
            b.base.insert(e.id.clone(), old.clone());
        }
        e.calendar = s.calendar.clone();
        if !e.deleted {
            e.body()?;
            if e.days().is_empty() {
                return Err("Chọn ngày từ hôm qua đến hết 35 ngày tới.");
            }
        } else if e.etag.is_empty() {
            return Err(OFFLINE);
        }
        b.pending.insert(e.id.clone(), e);
    } else {
        return Ok(false);
    }
    Ok(true)
}
const DESCRIPTION: &str = "Lumus / Calendar v2";
const LEGACY_DESCRIPTION: &str = "CourseFlow / Calendar v2";
fn calendar_priority(desc: &str) -> Option<u8> {
    if desc == DESCRIPTION {
        Some(0)
    } else if desc == LEGACY_DESCRIPTION {
        Some(1)
    } else if desc.starts_with("Lịch học, lịch thi và hạn nộp do Lumus tự cập nhật.")
    {
        Some(2)
    } else if desc.starts_with("Lịch học, lịch thi và hạn nộp do CourseFlow tự cập nhật.")
    {
        Some(3)
    } else {
        None
    }
}
fn is_lumus_calendar(v: &Value) -> bool {
    if v["accessRole"] != "owner" || v["primary"] == true {
        return false;
    }
    v["description"]
        .as_str()
        .is_some_and(|d| calendar_priority(d).is_some())
}
fn apply_discovered_calendars(s: &mut State, list: &[Value]) -> Vec<(String, String)> {
    s.book.calendars.clear();
    s.book.targets.clear();
    let mut found = vec![];
    for v in list {
        let Some(id) = v["id"].as_str() else {
            continue;
        };
        let summary = v["summary"].as_str().unwrap_or(id).to_owned();
        if is_lumus_calendar(v) {
            let desc = v["description"].as_str().unwrap_or_default().to_owned();
            let prio = calendar_priority(&desc).unwrap_or(3);
            found.push((prio, summary.clone(), id.to_owned(), desc));
            s.book.calendars.insert(id.to_owned(), summary);
        } else if id == s.calendar {
            s.book.calendars.insert(id.to_owned(), summary);
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut candidates = Vec::with_capacity(found.len());
    for (_, _, id, desc) in found {
        s.book.targets.push(id.clone());
        candidates.push((id, desc));
    }
    s.book.detached = false;
    if !s.calendar.is_empty() && !s.book.calendars.contains_key(&s.calendar) {
        s.calendar.clear();
        s.pushed.clear();
        s.at = 0;
        s.book.base.clear();
        s.book.rows.clear();
        s.book.conflicts.clear();
    }
    candidates
}
fn overwrite_etag(base: Option<&RowData>, remote: Option<&RowData>, is_task: bool) -> String {
    if let Some(b) = base {
        b.etag.clone()
    } else if !is_task
        && let Some(r) = remote
        && !r.mark.is_empty()
        && r.task.is_none()
        && !r.deleted
    {
        r.etag.clone()
    } else {
        String::new()
    }
}
// A device removes only what is in its own base: retired here, or gone from a source that still has
// entries. An empty source may just be unread or signed out, so it removes nothing.
fn removals(
    book: &Book,
    remote: &BTreeMap<String, RowData>,
    events: &[Event],
    active_ids: &std::collections::HashSet<&str>,
) -> Vec<RowData> {
    // `wanted` titles exams "Thi …" and deadlines "Hạn nộp: …"; the rest are lessons.
    let source = |title: &str| (title.starts_with("Thi "), title.starts_with("Hạn nộp: "));
    book.stale(remote, |id| {
        active_ids.contains(id)
            || (!events.iter().any(|e| e.id == id)
                && !book.base.get(id).is_some_and(|old| {
                    events
                        .iter()
                        .any(|e| e.task.is_none() && source(&e.summary) == source(&old.title))
                }))
    })
}
fn strip_class_code(name: &str) -> &str {
    match name.rsplit_once(" - ") {
        Some((course, class))
            if !class.contains(' ') && class.chars().any(|c| c.is_ascii_digit()) =>
        {
            course
        }
        _ => name,
    }
}
fn lesson_title_matches(a: &str, b: &str) -> bool {
    let norm = |s: &str| {
        strip_class_code(s)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let na = norm(a);
    let nb = norm(b);
    !na.is_empty()
        && !nb.is_empty()
        && (na == nb
            || (na.chars().count() >= 4 && nb.contains(&na))
            || (nb.chars().count() >= 4 && na.contains(&nb)))
}
fn manual_lesson_overlap(remote: &BTreeMap<String, RowData>, e: &Event) -> bool {
    let parse_dt = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").ok();
    remote.values().any(|r| {
        r.mark.is_empty()
            && !r.deleted
            && r.start.len() > 10
            && r.end.len() > 10
            && parse_dt(&r.start)
                .zip(parse_dt(&r.end))
                .is_some_and(|(rs, re)| rs < e.end && e.start < re)
            && lesson_title_matches(&r.title, &e.summary)
    })
}
pub(super) const NO_SELECTION: &str = "Chọn ít nhất một mục để đồng bộ";

pub(super) fn run(s: &mut State, token: &str, events: &[Event], cmd: &str) -> Result<()> {
    if s.kinds == SyncKinds::default() {
        return Err(NO_SELECTION);
    }
    let api = Remote {
        http: crate::client()?,
        token,
    };
    if cmd != "connect" && (s.book.detached || s.book.account.is_empty()) {
        return Err(REVOKED);
    }
    let user = api.get("https://www.googleapis.com/oauth2/v3/userinfo")?;
    s.book.identify(user["sub"].as_str().ok_or(REVOKED)?)?;
    s.book.email = user["email"].as_str().ok_or(REVOKED)?.into();
    if cmd == "connect" {
        let list = api.list(&format!("{API}/users/me/calendarList?minAccessRole=owner"))?;
        let candidates = apply_discovered_calendars(s, &list);
        if s.calendar.is_empty() && candidates.len() == 1 {
            let (id, desc) = &candidates[0];
            let (status, _) = call(
                &api.http,
                token,
                Method::PATCH,
                &format!("{API}/calendars/{}", enc(id)),
                Some(json!({"description": desc})),
            )?;
            if (200..=299).contains(&status) {
                s.calendar = id.clone();
            } else if matches!(status, 403 | 404) {
                s.book.targets.retain(|x| x != id);
                s.book.calendars.remove(id);
            } else {
                ok(status)?;
            }
        }
        return Ok(());
    }
    if cmd == "create" && s.calendar.is_empty() {
        let list = api.list(&format!("{API}/users/me/calendarList?minAccessRole=owner"))?;
        let candidates = apply_discovered_calendars(s, &list);
        for (id, _) in candidates {
            let (status, _) = call(
                &api.http,
                token,
                Method::PATCH,
                &format!("{API}/calendars/{}", enc(&id)),
                Some(json!({"summary": "Lumus", "description": DESCRIPTION})),
            )?;
            if (200..=299).contains(&status) {
                s.calendar = id.clone();
                s.book.calendars.insert(id.clone(), "Lumus".into());
                if !s.book.targets.contains(&id) {
                    s.book.targets.push(id);
                }
                s.pushed.clear();
                s.book.base.clear();
                s.book.rows.clear();
                s.book.conflicts.clear();
                return store(s);
            }
            if matches!(status, 403 | 404) {
                s.book.targets.retain(|x| x != &id);
                s.book.calendars.remove(&id);
                continue;
            }
            ok(status)?;
        }
        let (n, v) = call(
            &api.http,
            token,
            Method::POST,
            &format!("{API}/calendars"),
            Some(
                json!({"summary":"Lumus","description":DESCRIPTION,"timeZone":"Asia/Ho_Chi_Minh"}),
            ),
        )?;
        ok(n)?;
        let new_id = v["id"].as_str().ok_or(OFFLINE)?.to_owned();
        s.calendar = new_id.clone();
        s.book.calendars.insert(new_id.clone(), "Lumus".into());
        if !s.book.targets.contains(&new_id) {
            s.book.targets.push(new_id);
        }
        s.pushed.clear();
        return store(s);
    }
    if let Some(id) = cmd.strip_prefix("target:") {
        if !s.calendar.is_empty() || !s.book.targets.iter().any(|x| x == id) {
            return Err(REVOKED);
        }
        let v = api.get(&format!("{API}/users/me/calendarList/{}", enc(id)))?;
        if v["accessRole"] != "owner" || v["id"] != id || v["primary"] == true {
            return Err(REVOKED);
        }
        let (status, _) = call(
            &api.http,
            token,
            Method::PATCH,
            &format!("{API}/calendars/{}", enc(id)),
            Some(json!({"summary": "Lumus", "description": DESCRIPTION})),
        )?;
        if matches!(status, 403 | 404) {
            s.book.targets.retain(|x| x != id);
            s.book.calendars.remove(id);
            store(s)?;
            return Err(
                "Lịch này do phiên bản cũ tạo và Google không cấp quyền ghi đè. Hãy chọn lịch Lumus khác hoặc tạo lịch mới.",
            );
        }
        ok(status)?;
        s.calendar = id.into();
        s.book.calendars.insert(s.calendar.clone(), "Lumus".into());
        s.pushed.clear();
        s.book.base.clear();
        s.book.rows.clear();
        s.book.conflicts.clear();
        return store(s);
    }
    if cmd == "dedup" {
        if s.calendar.is_empty() {
            return Err(REVOKED);
        }
        let list = api.list(&format!("{API}/users/me/calendarList?minAccessRole=owner"))?;
        let confirm: std::collections::HashSet<String> = list
            .iter()
            .filter(|v| is_lumus_calendar(v))
            .filter_map(|v| v["id"].as_str().map(str::to_owned))
            .collect();
        let others: Vec<String> = s
            .book
            .targets
            .iter()
            .filter(|id| *id != &s.calendar && confirm.contains(*id))
            .cloned()
            .collect();
        let mut skipped_legacy = false;
        for other_id in others {
            let (status, _) = call(
                &api.http,
                token,
                Method::DELETE,
                &format!("{API}/calendars/{}", enc(&other_id)),
                None,
            )?;
            if (200..=299).contains(&status) || matches!(status, 404 | 410) {
                s.book.targets.retain(|x| x != &other_id);
                s.book.calendars.remove(&other_id);
            } else if status == 403 {
                skipped_legacy = true;
                s.book.targets.retain(|x| x != &other_id);
            } else {
                ok(status)?;
            }
        }
        store(s)?;
        if skipped_legacy {
            return Err(
                "Đã xoá lịch trùng do Lumus tạo. Lịch CourseFlow cũ không thuộc quyền ứng dụng cần xoá thủ công trên Google Calendar.",
            );
        }
        return Ok(());
    }
    if cmd != "sync" {
        return Err(OFFLINE);
    }
    let mut rows = vec![];
    if !s.calendar.is_empty() {
        reconcile(&api, s, events, &mut rows)?;
    }
    rows.sort_by(|a, b| {
        a.start
            .cmp(&b.start)
            .then(a.calendar.cmp(&b.calendar))
            .then(a.id.cmp(&b.id))
    });
    rows.dedup_by(|a, b| a.id == b.id && a.calendar == b.calendar);
    s.book.rows = rows;
    Ok(())
}
fn reconcile(api: &Remote, s: &mut State, events: &[Event], rows: &mut Vec<RowData>) -> Result<()> {
    let mut remote = BTreeMap::new();
    for v in api.events(&s.calendar)? {
        if v["status"] != "cancelled" {
            let e = parse(&v, &s.calendar)?;
            remote.insert(e.id.clone(), e);
        }
    }
    let mut bodies = BTreeMap::new();
    let tasks = personal::calendar_items()?;
    // A user can edit a task while pages are loading. Retry against a fresh local snapshot.
    for event in events {
        if let Some(id) = event.task
            && !tasks.iter().any(|i| {
                i.id == id
                    && event.summary == format!("Việc: {}", i.title)
                    && i.due == event.end
                    && (i.status == Status::Submitted) == event.done
            })
        {
            return Err("Việc riêng vừa thay đổi. Hãy đồng bộ lại.");
        }
    }
    s.book.pending.retain(|_, p| p.mark.is_empty());
    if s.kinds.personal {
        for (id, old) in &s.book.base {
            if let Some(task) = old.task
                && !tasks.iter().any(|i| i.id == task)
                && personal::removed(task)?
                && !old.deleted
            {
                let mut deletion = old.clone();
                deletion.deleted = true;
                s.book.pending.insert(id.clone(), deletion);
            }
        }
    }

    // Drop derived intents and rebuild them from fresh local data. An explicit edit
    // to an untagged event has no other durable source and must survive every retry.

    let active_ids: std::collections::HashSet<&str> = events
        .iter()
        .filter(|e| !e.retired && !(e.lesson && manual_lesson_overlap(&remote, e)))
        .map(|e| e.id.as_str())
        .collect();
    for e in events {
        if e.retired || (e.lesson && manual_lesson_overlap(&remote, e)) {
            continue;
        }
        s.book.pending.remove(&e.id);
        let mut body = e.body();
        if let Some(id) = e.task {
            body["extendedProperties"]["private"]["lumusDone"] = json!(e.done.to_string());
            body["extendedProperties"]["private"]["lumusTask"] = json!(id.to_string());
        }
        body["etag"] = json!("new");
        let mut l = parse(&body, &s.calendar)?;
        l.etag.clear();
        body.as_object_mut().unwrap().remove("etag");
        bodies.insert(e.id.clone(), body);
        if s.book.ignored.get(&e.id) == Some(&l.mark) {
            continue;
        }
        if let Some(r) = remote.get(&e.id)
            && e.task.is_some()
            && r.title.strip_prefix("Việc: ").unwrap_or(&r.title)
                == e.summary.strip_prefix("Việc: ").unwrap_or(&e.summary)
            && r.end == l.end
        {
            l.title = r.title.clone();
            l.start = r.start.clone();
            l.location = r.location.clone();
        }
        if let Some(r) = remote.get(&e.id)
            && l.same(r)
        {
            s.book.base.insert(e.id.clone(), r.clone());
            s.book.pending.remove(&e.id);
            s.book.conflicts.remove(&e.id);
            continue;
        }
        l.etag = overwrite_etag(s.book.base.get(&e.id), remote.get(&e.id), e.task.is_some());
        s.book.pending.insert(e.id.clone(), l);
    }
    for removal in removals(&s.book, &remote, events, &active_ids) {
        s.book.pending.insert(removal.id.clone(), removal);
    }
    s.book
        .conflicts
        .retain(|id, _| s.book.pending.contains_key(id));
    // A missing instance can simply be outside the window. Ask by exact ID before deciding.
    for id in s.book.pending.keys().cloned().collect::<Vec<_>>() {
        if !remote.contains_key(&id) && s.book.base.contains_key(&id) {
            let url = format!("{API}/calendars/{}/events/{}", enc(&s.calendar), enc(&id));
            let (status, v) = call(&api.http, api.token, Method::GET, &url, None)?;
            if matches!(status, 404 | 410) || v["status"] == "cancelled" {
                // Gone for good (404/410) is the same as cancelled: deleted remotely.
                ok(if matches!(status, 404 | 410) {
                    200
                } else {
                    status
                })?;
                let mut r = s.book.base[&id].clone();
                r.deleted = true;
                r.etag = v["etag"].as_str().unwrap_or_default().into();
                remote.insert(id, r);
            } else {
                remote.insert(id, parse(&v, &s.calendar)?);
            }
        }
    }
    store(s)?;
    let mut failed = None;
    for (id, l) in s.book.pending.clone() {
        let b = s.book.base.get(&id);
        let r = remote.get(&id);
        if let Some(r) = r {
            if l.deleted && r.deleted || l.same(r) {
                s.book.base.insert(id.clone(), r.clone());
                s.book.pending.remove(&id);
                s.book.conflicts.remove(&id);
                continue;
            }
            if l.etag != r.etag || r.deleted && !b.is_some_and(|x| x.deleted) {
                if !l.deleted
                    && !r.deleted
                    && let Some(task) = l.task
                    && b.is_some_and(|x| x.same(&l))
                    && r.end.len() > 10
                {
                    personal::google_update(task, &r.title, &r.end, r.deleted, r.done)?;
                    s.book.base.insert(id.clone(), r.clone());
                    s.book.pending.remove(&id);
                    continue;
                }
                s.book.conflicts.insert(id.clone(), r.clone());
                continue;
            }
        } else if !l.etag.is_empty() || l.deleted {
            continue;
        }
        if s.book.conflicts.contains_key(&id) {
            continue;
        }
        let body = if l.deleted {
            None
        } else if let Some(mut body) = bodies.remove(&id) {
            if let Some(remote) = r {
                if !remote.deleted {
                    body.as_object_mut().unwrap().remove("status");
                }
                for k in ["id", "description"] {
                    body.as_object_mut().unwrap().remove(k);
                }
            }
            Some(body)
        } else {
            Some(l.body()?)
        };
        if let Some(task) = l.task
            && !l.deleted
            && l.etag.is_empty()
            && personal::removed(task)?
        {
            continue;
        }
        let v = match api.write(s, &id, &l.etag, body) {
            Ok(v) => v,
            // The rest stay pending: asking on would only prolong the block.
            Err(LIMITED) => {
                failed = Some(LIMITED);
                break;
            }
            Err(e) => {
                // One failing event must not block the rest.
                failed.get_or_insert(e);
                continue;
            }
        };
        if l.deleted {
            remote.remove(&id);
            s.book.base.remove(&id);
            s.book.conflicts.remove(&id);
        } else {
            let x = parse(&v, &s.calendar)?;
            s.book.base.insert(id.clone(), x.clone());
            remote.insert(id.clone(), x);
        }
        s.book.pending.remove(&id);
        store(s)?;
    }
    for (id, e) in remote {
        if e.deleted {
            continue;
        }
        if let Some(task) = e.task
            && event_id(&format!("due|{}|{task}", agenda::PERSONAL.key)) == id
        {
            if s.kinds.personal
                && !s.book.base.contains_key(&id)
                && !tasks.iter().any(|i| i.id == task)
                && !personal::removed(task)?
                && e.end.len() > 10
            {
                personal::google_update(task, &e.title, &e.end, false, e.done)?;
                s.book.base.insert(id, e);
            }
        } else if e.task.is_none() && (e.mark.is_empty() || s.book.ignored.contains_key(&id)) {
            rows.push(e);
        }
    }
    failed.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_selection_blocks_google_requests() {
        let mut state = State::default();
        assert!(
            !state.kinds.lessons
                && !state.kinds.exams
                && !state.kinds.deadlines
                && !state.kinds.personal
        );
        assert_eq!(run(&mut state, "", &[], "sync"), Err(NO_SELECTION));
    }
    #[test]
    fn upgrades() {
        let s:State=serde_json::from_value(json!({"calendar":"old","subject_colors":{"A":2},"pushed":"","at":12,"tried":1,"events":4})).unwrap();
        assert_eq!(s.calendar, "old");
        assert_eq!(s.subject_colors["A"], 2);
        assert_eq!(s.at, 12);
        assert_eq!(s.kinds, SyncKinds::default());
        assert!(s.book.account.is_empty());
    }
    #[test]
    fn different_accounts() {
        let mut b = Book {
            account: "1".into(),
            ..Default::default()
        };
        assert!(b.identify("2").is_err());
        let row = |mark: &str, task| RowData {
            mark: mark.into(),
            task,
            ..Default::default()
        };
        let mut b2 = Book::default();
        for (id, r) in [
            ("a", row("m", None)),
            ("b", row("", None)),
            ("c", row("m", None)),
            ("d", row("m", Some(1))),
        ] {
            b2.base.insert(id.into(), r);
        }
        let remote = b2.base.clone();
        let stale = b2.stale(&remote, |id| id == "c");
        assert_eq!(stale.len(), 1);
        assert!(stale[0].deleted);
        b2.ignored.insert("a".into(), String::new());
        assert_eq!(b2.stale(&remote, |_| false).len(), 1);
        assert!(b.identify("").is_err());
        let mut switched = Book {
            account: "1".into(),
            detached: true,
            ..Default::default()
        };
        assert!(switched.identify("2").is_ok());
        assert_eq!(switched.account, "2");
        assert!(!switched.detached);
    }
    #[test]
    fn upgrade_keeps_only_linked_calendar() {
        let mut old = json!(State::default());
        old["calendar"] = json!("one");
        old["book"] = json!({"extra":true,"selected":["two"],"calendars":{"one":"Lumus","two":"Lumus"},
            "rows":[{"calendar":"one","id":"same"},{"calendar":"two","id":"same"}]});
        let mut s = decode(&serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(s.book.rows.len(), 1);
        assert_eq!(s.book.rows[0].calendar, "one");
        assert!(!s.book.calendars.contains_key("two"));
        assert!(edit(&mut s, r#"event:{"calendar":"two","id":"same"}"#).is_err());
        assert!(s.book.pending.is_empty());
        assert_eq!(options(&s).len(), 1);
    }
    #[test]
    fn offline_create_reuses_id_after_restart() {
        let mut s = State {
            calendar: "a".into(),
            ..Default::default()
        };
        let now = Local::now().date_naive();
        let v = json!({"title":"Test","start":now,"end":now.succ_opt().unwrap()});
        edit(&mut s, &format!("event:{v}")).unwrap();
        let restored: State = serde_json::from_value(json!(&s)).unwrap();
        let e = restored.book.pending.values().next().unwrap();
        let mut response = e.body().unwrap();
        response["etag"] = json!("accepted");
        let received = parse(&response, "a").unwrap();
        assert_eq!(received.id, e.id);
        assert!(e.same(&received));
    }
    #[test]
    fn recurring_instance_keeps_its_own_id_and_version() {
        let e=parse(&json!({"id":"instance","recurringEventId":"series","etag":"v2","summary":"Shift","extendedProperties":{"private":{"courseflow":"legacy"}},"start":{"dateTime":"2025-01-01T01:00:00+07:00"},"end":{"dateTime":"2025-01-01T02:00:00+07:00"}}),"c").unwrap();
        assert_eq!(e.mark, "legacy");
        assert_ne!(e.id, e.series);
        assert_eq!(
            e.start.parse::<NaiveDateTime>().unwrap() + Span::hours(1),
            e.end.parse::<NaiveDateTime>().unwrap()
        );
        let mut s = State::default();
        s.book.pending.insert(
            e.id.clone(),
            RowData {
                etag: "v1".into(),
                ..e.clone()
            },
        );
        s.book.conflicts.insert(e.id.clone(), e);
        edit(&mut s, "local:instance").unwrap();
        assert_eq!(s.book.pending["instance"].etag, "v2");
    }
    #[test]
    fn leap_day() {
        let e = parse(
            &json!({"id":"a","etag":"x","start":{"date":"2024-02-29"},"end":{"date":"2024-03-02"}}),
            "a",
        )
        .unwrap();
        assert_eq!(e.days_from("2024-02-29".parse().unwrap()).len(), 2);
    }
    #[test]
    fn toggling_sync_kinds_persists_and_invalidates_digest() {
        let mut s = State {
            pushed: "abc".into(),
            ..Default::default()
        };
        assert_eq!(s.kinds, SyncKinds::default());
        for (key, check) in [
            (
                "lessons",
                &(|k: SyncKinds| k.lessons) as &dyn Fn(SyncKinds) -> bool,
            ),
            ("exams", &|k: SyncKinds| k.exams),
            ("deadlines", &|k: SyncKinds| k.deadlines),
            ("personal", &|k: SyncKinds| k.personal),
        ] {
            s.pushed = "abc".into();
            assert!(edit(&mut s, &format!("kind:{key}")).unwrap());
            assert!(check(s.kinds));
            assert!(s.pushed.is_empty());
        }
        assert!(edit(&mut s, "kind:unknown").is_err());
        let encoded = serde_json::to_vec(&s).unwrap();
        let decoded: State = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(decoded.kinds, s.kinds);
    }
    #[test]
    fn legacy_courseflow_and_lumus_calendars_are_detected() {
        let cal = |role: &str, primary: bool, desc: &str| json!({"id": "c1", "accessRole": role, "primary": primary, "description": desc});
        assert!(is_lumus_calendar(&cal("owner", false, DESCRIPTION)));
        assert!(is_lumus_calendar(&cal(
            "owner",
            false,
            "CourseFlow / Calendar v2"
        )));
        assert!(is_lumus_calendar(&cal(
            "owner",
            false,
            "Lịch học, lịch thi và hạn nộp do Lumus tự cập nhật. Sửa ở đây sẽ bị ghi đè."
        )));
        assert!(is_lumus_calendar(&cal(
            "owner",
            false,
            "Lịch học, lịch thi và hạn nộp do CourseFlow tự cập nhật. Sửa ở đây sẽ bị ghi đè."
        )));
        assert!(!is_lumus_calendar(&cal("owner", true, DESCRIPTION)));
        assert!(!is_lumus_calendar(&cal("reader", false, DESCRIPTION)));
        assert!(!is_lumus_calendar(&cal("owner", false, "Personal")));
    }
    #[test]
    fn options_reuse_existing_targets_and_offer_dedup() {
        let mut s = State::default();
        assert_eq!(
            options(&s),
            vec![("Tạo lịch Lumus và đồng bộ".into(), "create".into())]
        );

        s.book.targets = vec!["a".into(), "b".into()];
        s.book.calendars.insert("a".into(), "Lumus".into());
        s.book.calendars.insert("b".into(), "CourseFlow".into());
        let opts = options(&s);
        assert_eq!(
            opts,
            vec![
                ("Dùng và ghi đè Lumus".into(), "target:a".into()),
                ("Dùng và ghi đè CourseFlow".into(), "target:b".into()),
            ]
        );
        assert!(!opts.iter().any(|(_, cmd)| cmd == "create"));

        s.calendar = "a".into();
        let linked = options(&s);
        assert_eq!(
            linked,
            vec![
                ("Đồng bộ ngay với Lumus".into(), "sync".into()),
                ("Xoá 1 lịch cũ trùng".into(), "dedup".into()),
            ]
        );
    }
    #[test]
    fn reconcile_overwrite_helpers_update_managed_and_protect_manual_events() {
        let row = |id: &str, etag: &str, mark: &str, task: Option<u64>, deleted: bool| RowData {
            id: id.into(),
            etag: etag.into(),
            mark: mark.into(),
            task,
            deleted,
            ..Default::default()
        };
        let managed = row("m1", "e-remote", "old-hash", None, false);
        let manual = row("u1", "e-manual", "", None, false);
        let task = row("t1", "e-task", "hash", Some(7), false);
        let deleted = row("d1", "e-del", "hash", None, true);
        let base = row("b1", "e-base", "hash", None, false);

        assert_eq!(overwrite_etag(Some(&base), Some(&managed), false), "e-base");
        assert_eq!(overwrite_etag(None, Some(&managed), false), "e-remote");
        assert_eq!(overwrite_etag(None, Some(&manual), false), "");
        assert_eq!(overwrite_etag(None, Some(&task), true), "");
        assert_eq!(overwrite_etag(None, Some(&deleted), false), "");

        let mut book = Book::default();
        book.ignored.insert("ign".into(), "old".into());
        let ignored = row("ign", "e-ign", "old", None, false);
        let keep = row("keep", "e-keep", "hash", None, false);
        let mut remote = BTreeMap::new();
        for r in [managed.clone(), manual, task, deleted, ignored, keep] {
            remote.insert(r.id.clone(), r);
        }
        let active = std::collections::HashSet::from(["keep"]);
        // None of these are in this device's base, so none may be deleted.
        let gone = removals(&book, &remote, &[], &active);
        assert!(gone.is_empty(), "{gone:?}");
    }
    #[test]
    fn a_device_deletes_only_what_it_synced_and_can_still_see() {
        let at = NaiveDateTime::parse_from_str("2026-12-21 07:30", "%Y-%m-%d %H:%M").unwrap();
        let event = |key: &str, title: &str, retired: bool| {
            let mut e = Event::new(key, title.into(), 9, at, at + Span::hours(1));
            e.retired = retired;
            e
        };
        let written = [
            event("l", "Hệ điều hành", false),
            event("x", "Thi Hệ điều hành", false),
            event("d", "Hạn nộp: Lab 1", false),
        ];
        let remote: BTreeMap<String, RowData> = written
            .iter()
            .map(|e| {
                let mut body = e.body();
                body["etag"] = json!("v");
                (e.id.clone(), parse(&body, "c").unwrap())
            })
            .collect();
        let synced = Book {
            base: remote.clone(),
            ..Default::default()
        };
        let gone = |book: &Book, events: &[Event]| {
            let active = events
                .iter()
                .filter(|e| !e.retired)
                .map(|e| e.id.as_str())
                .collect();
            let mut titles: Vec<_> = removals(book, &remote, events, &active)
                .into_iter()
                .map(|r| r.title)
                .collect();
            titles.sort();
            titles
        };
        // Another device's events: no timetable here, or the kinds are switched off.
        let off = [
            event("l", "Hệ điều hành", true),
            event("x", "Thi Hệ điều hành", true),
            event("d", "Hạn nộp: Lab 1", true),
        ];
        assert!(gone(&Book::default(), &[]).is_empty());
        assert!(gone(&Book::default(), &off).is_empty());
        // Adopted events survive a source that is now empty.
        assert!(gone(&synced, &[]).is_empty());
        // Cancelled, submitted or switched off where it was synced.
        assert_eq!(gone(&synced, &off).len(), 3);
        // A lesson that moved leaves its old slot; the empty exam and deadline sources keep theirs.
        assert_eq!(
            gone(&synced, &[event("l2", "Hệ điều hành", false)]),
            ["Hệ điều hành"]
        );
    }
    #[test]
    fn apply_discovered_calendars_preserves_kinds_and_recovers_deleted_calendar() {
        let mut s = State {
            calendar: "gone".into(),
            pushed: "digest".into(),
            at: 99,
            kinds: SyncKinds {
                lessons: false,
                exams: true,
                deadlines: false,
                personal: true,
            },
            ..Default::default()
        };
        s.book.base.insert("x".into(), RowData::default());
        s.book.rows.push(RowData::default());
        s.book.conflicts.insert("c".into(), RowData::default());
        let list = vec![
            json!({"id": "cf1", "accessRole": "owner", "primary": false, "summary": "CourseFlow", "description": "Lịch học, lịch thi và hạn nộp do CourseFlow tự cập nhật."}),
            json!({"id": "lu1", "accessRole": "owner", "primary": false, "summary": "Lumus", "description": DESCRIPTION}),
            json!({"id": "pri", "accessRole": "owner", "primary": true, "summary": "Main", "description": DESCRIPTION}),
        ];
        let candidates = apply_discovered_calendars(&mut s, &list);
        assert_eq!(
            candidates,
            vec![
                ("lu1".into(), DESCRIPTION.into()),
                (
                    "cf1".into(),
                    "Lịch học, lịch thi và hạn nộp do CourseFlow tự cập nhật.".into()
                ),
            ]
        );
        assert_eq!(s.book.targets, vec!["lu1", "cf1"]);
        assert!(s.calendar.is_empty());
        assert!(s.pushed.is_empty());
        assert_eq!(s.at, 0);
        assert!(s.book.base.is_empty() && s.book.rows.is_empty() && s.book.conflicts.is_empty());
        assert!(!s.kinds.lessons && s.kinds.exams && !s.kinds.deadlines && s.kinds.personal);
    }
    #[test]
    fn kinds_toggle_before_connect_keeps_disconnected() {
        let mut s = State::default();
        assert!(s.book.account.is_empty());
        assert!(edit(&mut s, "kind:lessons").unwrap());
        assert!(s.kinds.lessons);
        assert!(edit(&mut s, "kind:lessons").unwrap());
        assert_eq!(s.kinds, SyncKinds::default());
        assert!(s.book.account.is_empty());
        assert!(s.calendar.is_empty());
        assert_eq!(s.at, 0);
    }
    #[test]
    fn manual_lesson_overlap_skips_matching_manual_event_only() {
        let at = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").unwrap();
        let mut lesson = Event::new(
            "lesson|HDH",
            "Hệ điều hành - CQ2024/21".into(),
            9,
            at("2026-12-21T07:30:00"),
            at("2026-12-21T10:50:00"),
        );
        lesson.lesson = true;
        let manual = |id: &str, title: &str, start: &str, end: &str, mark: &str| RowData {
            id: id.into(),
            title: title.into(),
            start: start.into(),
            end: end.into(),
            mark: mark.into(),
            ..Default::default()
        };
        let mut remote = BTreeMap::new();
        remote.insert(
            "other".into(),
            manual(
                "other",
                "Họp nhóm",
                "2026-12-21T08:00:00",
                "2026-12-21T09:00:00",
                "",
            ),
        );
        remote.insert(
            "allday".into(),
            manual("allday", "Hệ điều hành", "2026-12-21", "2026-12-22", ""),
        );
        remote.insert(
            "tagged".into(),
            manual(
                "tagged",
                "Hệ điều hành",
                "2026-12-21T07:30:00",
                "2026-12-21T10:50:00",
                "lumus-hash",
            ),
        );
        remote.insert(
            "disjoint".into(),
            manual(
                "disjoint",
                "Hệ điều hành",
                "2026-12-21T13:30:00",
                "2026-12-21T16:00:00",
                "",
            ),
        );
        assert!(!manual_lesson_overlap(&remote, &lesson));
        remote.insert(
            "user_class".into(),
            manual(
                "user_class",
                "Thực hành Hệ điều hành",
                "2026-12-21T08:00:00",
                "2026-12-21T10:00:00",
                "",
            ),
        );
        assert!(manual_lesson_overlap(&remote, &lesson));
    }
}
