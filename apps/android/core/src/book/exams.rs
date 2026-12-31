// The exam tab for Android: the desktop's exam state, driven by plain calls instead of Iced messages.
use super::*;
use crate::api::{LumusError, unix};
use std::sync::Mutex;

// The profile the state was read for, and the state itself.
static BOOK: Mutex<Option<(String, State)>> = Mutex::new(None);

#[derive(uniffi::Record)]
pub struct ExamOption {
    pub value: String,
    pub at: i64,
    pub details: String,
    // The class Lumus matched on its own.
    pub first: bool,
}

#[derive(uniffi::Record)]
pub struct ExamRow {
    pub key: String,
    pub name: String,
    pub kind: String,
    pub at: Option<i64>,
    pub class: String,
    pub place: String,
    pub separate: bool,
    // The student picked something, so "Về ca tự khớp" or "Bỏ lựa chọn" applies.
    pub chosen: bool,
    pub automatic: bool,
    pub mid: bool,
    pub options: Vec<ExamOption>,
    pub typed: String,
    pub fixed: Option<String>,
    /// The school's time and room when the student set their own, and whether those changed since.
    #[uniffi(default = false)]
    pub mine: bool,
    #[uniffi(default = None)]
    pub school_at: Option<i64>,
    #[uniffi(default = "")]
    pub school_place: String,
    #[uniffi(default = false)]
    pub moved: bool,
}

#[derive(uniffi::Record)]
pub struct ExamBook {
    pub rows: Vec<ExamRow>,
    pub hidden: Vec<ExamRow>,
    pub status: Option<String>,
    pub login: bool,
    pub retry: bool,
    pub refreshed: i64,
    pub source: String,
}

fn guard() -> std::sync::MutexGuard<'static, Option<(String, State)>> {
    BOOK.lock().unwrap_or_else(|e| e.into_inner())
}

// The Portal's exams just changed; the next call reads them again.
pub(crate) fn forget() {
    *guard() = None;
}

fn current() -> (Studies, Vec<Site>, String) {
    let studies = Studies::saved();
    let sites = crate::synced_sites(&studies, &crate::saved_off());
    let profile = profile(&studies, &sites);
    (studies, sites, profile)
}

// Reads the saved schedule once per profile, like the desktop does at startup.
fn opened(studies: &Studies, profile: &str) -> State {
    let data = portal::active_load(studies);
    let mut state = State::with_portal(&data);
    state.forum = super::super::adjust::forum_exams(&super::super::adjust::load(), &data.classes);
    let (choices, slots, stamp) = read_cache(Some(profile.into()));
    state.choices = choices;
    state.slots = slots;
    state.merge_portal();
    state.refreshed = stamp;
    state.cached_at = (stamp > 0).then_some(stamp);
    if state.prune(Local::now().naive_local())
        && let Some(stamp) = state.cached_at
    {
        save_cache(profile.into(), stamp, &state.slots);
    }
    state
}

fn row(state: &State, slot: &Slot, exam: Option<Exam>, now: NaiveDateTime) -> ExamRow {
    let choice = state.choices.get(&slot.key);
    let fixed = slot.portal.as_ref().map(|_| {
        if slot.page == "forum" {
            "Ca thi từ diễn đàn môn học.".to_owned()
        } else {
            "Ca thi được đồng bộ từ Portal HCMUS.".to_owned()
        }
    });
    let auto = slot.selected(None);
    let options = if fixed.is_some() {
        vec![]
    } else {
        slot.rows
            .iter()
            .filter(|r| r.at >= now && exam.as_ref() != Some(*r))
            .map(|r| ExamOption {
                value: slot.choice(r),
                at: unix(r.at),
                details: [r.class.as_str(), &r.place, &r.teacher]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", "),
                first: auto.as_ref() == Some(r),
            })
            .collect()
    };
    let manual_at = choice
        .and_then(|c| typed_choice(c.trim_start_matches('!')))
        .map(|at| at.format(TYPED).to_string());
    let edited = slot.edited(choice.map(|c| c.trim_start_matches('!')));
    let mine = edited.is_some();
    let (school, moved) = edited.unwrap_or_default();
    ExamRow {
        key: slot.key.clone(),
        name: slot.name.clone(),
        kind: slot.kind().into(),
        at: exam.as_ref().map(|r| unix(r.at)),
        class: exam.as_ref().map(|r| r.class.clone()).unwrap_or_default(),
        place: exam.as_ref().map(|r| r.place.clone()).unwrap_or_default(),
        separate: fixed.is_none() && choice.is_some_and(|s| s.starts_with('@')),
        chosen: choice.is_some(),
        automatic: auto.is_some(),
        mid: slot.mid,
        options,
        typed: manual_at.unwrap_or_default(),
        fixed,
        mine,
        school_at: school.as_ref().map(|s| unix(s.at)),
        school_place: school.map(|s| s.place).unwrap_or_default(),
        moved,
    }
}

#[uniffi::export]
pub fn cached_exams() -> Option<ExamBook> {
    let (studies, _, profile) = current();
    if !crate::api::ready(&studies) {
        return None;
    }
    let mut book = guard();
    if book.as_ref().is_none_or(|(p, _)| *p != profile) {
        *book = Some((profile.clone(), opened(&studies, &profile)));
    }
    let state = &book.as_ref()?.1;
    (!state.slots.is_empty()).then(|| summary(state, false))
}

fn summary(state: &State, login: bool) -> ExamBook {
    let now = Local::now().naive_local();
    let rows: Vec<_> = state.filtered(now, "", false);
    let hidden = state.filtered(now, "", true);
    ExamBook {
        source: state.page_for(&rows).into(),
        rows: rows
            .into_iter()
            .map(|(s, e)| row(state, s, e, now))
            .collect(),
        hidden: hidden
            .into_iter()
            .map(|(s, e)| row(state, s, e, now))
            .collect(),
        status: state.status.filter(|&s| s != LOGIN).map(str::to_owned),
        login: login || state.status == Some(LOGIN),
        retry: state.status.is_some_and(|e| e != NONE && e != LOGIN),
        refreshed: state.refreshed,
    }
}

/// The desktop preview's two exams, moved by `days` days; reads and writes nothing.
pub(crate) fn sample(days: i64) -> ExamBook {
    let mut state = State::preview();
    for row in state.slots.iter_mut().flat_map(|s| s.rows.iter_mut()) {
        row.at += chrono::Duration::days(days);
    }
    summary(&state, false)
}

/// The exam list. Downloads the school's schedule when asked or after 12 hours.
#[uniffi::export]
pub fn exams(refresh: bool) -> std::result::Result<ExamBook, LumusError> {
    let (studies, sites, profile) = current();
    if !crate::api::ready(&studies) {
        return Err("Chọn khoa và chương trình trước.".into());
    }
    let due = {
        let mut book = guard();
        if book.as_ref().is_none_or(|(p, _)| *p != profile) {
            *book = Some((profile.clone(), opened(&studies, &profile)));
        }
        let state = &book.as_ref().unwrap().1;
        refresh || state.due()
    };
    // The imported timetable also identifies registered classes.
    let login = portal::active_load(&studies).classes.is_empty()
        && sites
            .iter()
            .all(|s| crate::login::saved(*s).ok().flatten().is_none());
    if due && !login {
        let ep = crate::account::epoch();
        let faculty = studies.faculty.map_or("", |f| f.key);
        let program = studies.program.map_or("", |p| p.key);
        let result = load(sites, faculty, program);
        let now = Local::now().naive_local();
        if crate::account::epoch() != ep {
            return Err("Tài khoản vừa thay đổi. Hãy tải lại.".into());
        }
        let mut book = guard();
        let Some((p, state)) = book.as_mut().filter(|(p, _)| *p == profile) else {
            return Err("Hồ sơ học tập vừa đổi. Hãy tải lại.".into());
        };
        state.refreshed = Local::now().timestamp();
        match result {
            Ok((slots, true)) => {
                state.status =
                    Some("Chưa tải được đầy đủ nên lịch thi có thể thiếu. Thử tải lại sau.");
                if state.slots.is_empty() {
                    state.slots = slots;
                    state.merge_portal();
                    state.cached_at = None;
                    state.prune(now);
                }
            }
            Ok((slots, false)) => {
                state.slots = slots;
                state.merge_portal();
                state.status = None;
                state.cached_at = Some(state.refreshed);
                state.prune(now);
                save_cache(p.clone(), state.refreshed, &state.slots);
            }
            Err(e) => {
                state.status = Some(e);
                if matches!(e, LOGIN | NONE) {
                    state.slots.clear();
                    state.merge_portal();
                }
            }
        }
    }
    let mut book = guard();
    let Some((_, state)) = book.as_mut().filter(|(p, _)| *p == profile) else {
        return Err("Hồ sơ học tập vừa đổi. Hãy tải lại.".into());
    };
    if login {
        state.status = Some(LOGIN);
        state.slots.clear();
        state.merge_portal();
    } else if state.status == Some(LOGIN) {
        state.status = None;
    }
    Ok(summary(state, login))
}

fn change(
    key: &str,
    edit: impl FnOnce(&mut Choices) -> bool,
) -> std::result::Result<(), LumusError> {
    let mut book = guard();
    let Some((_, state)) = book.as_mut() else {
        return Err("Lịch thi chưa mở.".into());
    };
    if key.is_empty() {
        return Err("Thiếu mã kỳ thi.".into());
    }
    let mut next = state.choices.clone();
    if edit(&mut next) {
        state.choices = save_choice(key, next.get(key).map(String::as_str))?;
    }
    Ok(())
}

/// Picks a class's exam (`value` from an option), "@" for an own time still to type, or "!" to hide.
#[uniffi::export]
pub fn exam_choose(key: String, value: String) -> std::result::Result<(), LumusError> {
    change(&key.clone(), |choices| {
        // A bare "!" hides the exam and keeps the pick behind it for "Hiện lại".
        let value = if value == "!" {
            let prior = choices.get(&key).map_or("", String::as_str);
            if prior.starts_with('!') {
                return false;
            }
            format!("!{prior}")
        } else {
            value
        };
        choices.insert(key, value);
        true
    })
}

/// Sets an own exam time typed as hh:mm dd/mm/yyyy. Returns false when the text is not a time.
#[uniffi::export]
pub fn exam_time(key: String, input: String) -> std::result::Result<bool, LumusError> {
    let Some(at) = typed(input.trim()) else {
        return Ok(false);
    };
    if at < Local::now().naive_local() {
        return Err("Giờ thi phải ở trong tương lai.".into());
    }
    exam_choose(key, format!("@{}", at.format(FORMAT)))?;
    Ok(true)
}

/// Forgets the student's pick, back to the class matched on its own.
#[uniffi::export]
pub fn exam_reset(key: String) -> std::result::Result<(), LumusError> {
    change(&key.clone(), |choices| {
        // An own time over the school's goes back to the pick made before it.
        let Some(old) = choices.remove(&key) else {
            return false;
        };
        if let Some(prior) = own(&old).and_then(|own| own.prior) {
            choices.insert(key, prior.to_owned());
        }
        true
    })
}

/// Shows a hidden exam again with the pick it had.
#[uniffi::export]
pub fn exam_restore(key: String) -> std::result::Result<(), LumusError> {
    change(&key.clone(), |choices| {
        let Some(prior) = choices.get(&key).and_then(|s| s.strip_prefix('!')) else {
            return false;
        };
        if prior.is_empty() {
            choices.remove(&key);
        } else {
            choices.insert(key, prior.to_owned());
        }
        true
    })
}

/// Lays typed digits out as hh:mm dd/mm/yyyy.
#[uniffi::export]
pub fn exam_mask(digits: String) -> String {
    lay_out(&digits, TIME_DATE)
}

#[cfg(test)]
pub(crate) fn verify_choice_recovery() {
    let hidden = "2627-1-CSC10004-true";
    let separate = "2627-1-CSC10004-false";
    *guard() = Some(("test".into(), State::default()));
    exam_choose(hidden.into(), "!".into()).unwrap();
    exam_choose(separate.into(), "@".into()).unwrap();
    forget();
    fs::write(cache_path(), b"invalid cache").unwrap();
    let (choices, slots, _) = read_cache(Some("test".into()));
    assert!(slots.is_empty());
    assert_eq!(choices[hidden], "!");
    assert_eq!(choices[separate], "@");
    fs::write(choices_path(), b"invalid choices").unwrap();
    assert!(save_choice(hidden, None).is_err());
    assert_eq!(fs::read(choices_path()).unwrap(), b"invalid choices");
}
