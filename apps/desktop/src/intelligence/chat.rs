// Shared, immutable on-device phrase embeddings and constrained reply model.
use super::*;
use std::collections::HashMap;
#[path = "catalog.rs"]
mod catalog;
#[path = "personal.rs"]
mod personal;
pub(crate) use catalog::{Catalog, catalogued};
pub(crate) use personal::personalized;

#[derive(serde::Deserialize)]
struct Model {
    vectors: HashMap<String, Vec<i8>>,
    frames: HashMap<String, Vec<String>>,
    grams: HashMap<String, HashMap<String, u32>>,
}

fn model() -> Option<&'static Model> {
    static PACK: LazyLock<Option<Model>> = LazyLock::new(|| {
        let bytes = include_bytes!("models/chat.json");
        if !runtime::verified("models/chat.json", bytes) {
            return None;
        }
        let mut m: Model = serde_json::from_slice(bytes).ok()?;
        // Lexical aliases can occur inside longer topics. Index the same
        // normalized spelling that both query and record ranking receive.
        let mut aliases: Vec<_> = m.vectors.keys().cloned().collect();
        aliases.sort();
        for phrase in aliases {
            let key = query::course_name(&phrase);
            if !m.vectors.contains_key(&key) {
                m.vectors.insert(key, m.vectors[&phrase].clone());
            }
        }
        m.vectors.values().all(|v| v.len() == 48).then_some(m)
    });
    if runtime::active() {
        PACK.as_ref()
    } else {
        None
    }
}

// Longest non-overlapping topic spans. All other query terms still need
// lexical evidence, including every identifier and course suffix.
pub(super) struct Topics {
    required: Vec<usize>,
    neighbors: Vec<Vec<(&'static str, f32)>>,
}

impl Topics {
    pub(super) fn new(filters: &[String]) -> Option<Self> {
        let m = model()?;
        let mut required = vec![];
        let mut neighbors = vec![];
        let mut i = 0;
        while i < filters.len() {
            if let Some((end, v)) = (i + 1..=filters.len().min(i + 6)).rev().find_map(|end| {
                m.vectors
                    .get(&filters[i..end].join(" "))
                    .map(|v| (end, v.as_slice()))
            }) {
                // Build the small neighborhood once per question, not per record.
                // Both vectors are unit length, quantized at scale 127.
                neighbors.push(
                    m.vectors
                        .iter()
                        .filter_map(|(phrase, other)| {
                            let dot: i32 = v
                                .iter()
                                .zip(other)
                                .map(|(&a, &b)| i32::from(a) * i32::from(b))
                                .sum();
                            let similarity = dot as f32 / (127. * 127.);
                            (similarity >= 0.85).then_some((phrase.as_str(), similarity))
                        })
                        .collect(),
                );
                i = end;
            } else {
                required.push(i);
                i += 1;
            }
        }
        (!neighbors.is_empty()).then_some(Self {
            required,
            neighbors,
        })
    }

    pub(super) fn required(&self) -> &[usize] {
        &self.required
    }

    pub(super) fn similarity(&self, canonical: &str) -> Option<f32> {
        let mut score = 1f32;
        for neighbors in &self.neighbors {
            let best = neighbors
                .iter()
                .filter(|(phrase, _)| has(canonical, phrase))
                .map(|(_, score)| *score)
                .reduce(f32::max)?;
            score = score.min(best);
        }
        Some(score)
    }
}

impl Model {
    fn sentence(&self, scene: &str, follow: bool) -> Option<&str> {
        let tone = if follow && self.grams.contains_key(&format!("next {scene} ^ ^")) {
            "next"
        } else {
            "first"
        };
        let score = |line: &String| {
            let (mut a, mut b) = ("^", "^");
            let mut logp = 0f32;
            for word in line.split_whitespace().chain(["$"]) {
                let context = format!("{tone} {scene} {a} {b}");
                let counts = self.grams.get(&context)?;
                logp += (*counts.get(word)? as f32 / counts.values().sum::<u32>() as f32).ln();
                (a, b) = (b, word);
            }
            Some(logp)
        };
        self.frames
            .get(scene)?
            .iter()
            .filter_map(|s| Some((score(s)?, s.as_str())))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, s)| s)
    }
}

// Fill slots only after decoding, so neither a course name nor a time can
// influence generation. The platform keeps the original rows and links.
pub(crate) fn reply(
    kind: &str,
    count: usize,
    course: &str,
    date: &str,
    time: &str,
    follow: bool,
) -> String {
    if kind == "ambiguous" {
        return "Có nhiều bài trùng số Lab. Bạn chọn môn nào? Gõ tên môn hoặc số thứ tự nhé."
            .into();
    }
    let at = date
        .parse::<NaiveDate>()
        .ok()
        .zip(NaiveTime::parse_from_str(time.split('-').next().unwrap_or_default(), "%H:%M").ok())
        .map(|(d, t)| format!("{} ngày {}", t.format("%H:%M"), d.format("%d/%m")));
    let scene = match kind {
        "unsupported" => "outside".to_owned(),
        _ if count == 0 => "empty".to_owned(),
        "requirements" => kind.to_owned(),
        "open" | "lessons" | "exams"
            if count == 1 && at.is_some() && (kind == "open" || !course.is_empty()) =>
        {
            kind.to_owned()
        }
        _ => format!("{kind}_list"),
    };
    if let Some(s) = model().and_then(|m| m.sentence(&scene, follow)) {
        return s
            .replace("{n}", &count.to_string())
            .replace("{time}", at.as_deref().unwrap_or(""))
            .replace("{course}", course);
    }
    match scene.as_str() {
        "outside" => "Bạn thử hỏi về lịch học, lịch thi hoặc bài tập nhé.".into(),
        "empty" => "Mình chưa thấy mục phù hợp trong dữ liệu đã lưu.".into(),
        _ => format!("Mình tìm thấy {count} kết quả."),
    }
}

#[derive(Default)]
pub(crate) struct Plan {
    pub query: String,
    pub course: String,
    pub course_code: String,
    pub pick: Option<u32>,
    pub prompt: String,
    pub follow: bool,
    pub kind: String,
}

#[cfg(any(not(lumus_mobile), test))]
impl Plan {
    pub(crate) fn matches_course(
        &self,
        names: &[String],
        name: &str,
        lesson_code: Option<&str>,
    ) -> bool {
        if self.course.is_empty() {
            return true;
        }
        if let Some(code) = lesson_code
            && !code.is_empty()
            && !self.course_code.is_empty()
        {
            return code.eq_ignore_ascii_case(&self.course_code);
        }
        names.iter().any(|n| n == name)
    }
}

fn ordinal(t: &str) -> Option<(u32, &str)> {
    static SELECT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"^(?:(?:cai|bai|muc|mon|buoi|ca|tin) )?(?:(?:thu|so) )?(dau tien|dau|nhat|hai|ba|tu|nam|[0-9]{1,6})(?: ((?:can |phai )?nop (?:nhung |file |tep )?gi|yeu cau gi|khi nao(?: den han| nop)?|may gio(?: nop)?|(?:han |han nop |nop )luc nao|han bao gio|o dau|thi sao))?$"
    ).unwrap()
    });
    if t.starts_with("thu ") {
        return None;
    }
    let cap = SELECT.captures(t)?;
    let n = match &cap[1] {
        "dau tien" | "dau" | "nhat" => 1,
        "hai" => 2,
        "ba" => 3,
        "tu" => 4,
        "nam" => 5,
        s => s.parse().ok()?,
    };
    Some((n, cap.get(2).map_or("", |m| m.as_str())))
}

// If the user corrects a selection after opening a row, use the most
// recent numbered list, not the one-row answer that replaced it.
pub(crate) fn reselect(text: &str) -> bool {
    personal::correction(&normalize(text), "open").is_some_and(|s| ordinal(&s).is_some())
}

// "Mấy giờ nộp?" and "Nộp file gì?" both mention submission.
// Only the second requests the assignment checklist.
fn selection_kind<'a>(request: &str, previous: &'a str) -> &'a str {
    if any(
        request,
        &["nop gi", "nop nhung gi", "nop file", "nop tep", "yeu cau"],
    ) {
        "requirements"
    } else if previous == "requirements" && any(request, &["han", "khi nao", "may gio", "luc nao"])
    {
        "open"
    } else {
        previous
    }
}

fn base(kind: &str) -> &'static str {
    match kind {
        "lessons" => "Lịch học",
        "exams" => "Lịch thi",
        "draft" => "Bài nháp",
        "group" => "Bài nhóm",
        "submitted" => "Bài đã nộp",
        "requirements" => "Cần nộp những gì",
        "news" => "Tin trường",
        _ => "Bài chưa nộp",
    }
}

fn date_change(t: &str) -> Option<&str> {
    let date = ["the con ", "vay con ", "con ", "chuyen sang "]
        .iter()
        .find_map(|prefix| t.strip_prefix(prefix))
        .unwrap_or(t);
    let date = if date == "ngay mot" { "ngay kia" } else { date };
    matches!(
        date,
        "t2" | "t3"
            | "t4"
            | "t5"
            | "t6"
            | "t7"
            | "cn"
            | "thu 2"
            | "thu 3"
            | "thu 4"
            | "thu 5"
            | "thu 6"
            | "thu 7"
            | "sang nay"
            | "chieu nay"
            | "toi nay"
            | "cuoi tuan"
            | "cuoi tuan sau"
            | "thu hai"
            | "thu ba"
            | "thu tu"
            | "thu nam"
            | "thu sau"
            | "thu bay"
            | "chu nhat"
            | "hom nay"
            | "mai"
            | "ngay mai"
            | "ngay kia"
            | "tuan nay"
            | "tuan sau"
            | "tuan toi"
            | "sang mai"
            | "chieu mai"
            | "toi mai"
    )
    .then_some(date)
}

// Positions are in display order, never the order of a set of source IDs.
// A prompt suspends its question until a number or a course is supplied.
pub(crate) fn plan(
    text: &str,
    previous: &str,
    courses: &[String],
    pending: &str,
    focus: &str,
) -> Plan {
    let corrected = personal::correction(&normalize(text), previous);
    let text = corrected.as_deref().unwrap_or(text);
    let normalized = query::query_text(text);
    let t = normalized.trim_end_matches(['?', '!', '.', ' ']);
    let mut p = Plan {
        query: text.to_owned(),
        ..Plan::default()
    };
    let greeting = match t {
        "hi" | "hello" | "alo" | "chao" | "xin chao" | "chao lumus" | "lumus oi" => {
            "Chào bạn! Bạn muốn xem lịch học, lịch thi hay bài cần nộp?"
        }
        "cam on" | "cam on nhe" | "cam on ban" | "thanks" | "thank you" => {
            "Không có gì! Khi cần tra lịch hay bài tập, cứ nhắn mình nhé."
        }
        _ => "",
    };
    if !greeting.is_empty() {
        p.prompt = greeting.into();
        return p;
    }
    if !matches!(previous, "" | "unsupported" | "free")
        && let Some(date) = date_change(t)
    {
        p.query = format!("{} {date}", base(previous));
        p.kind = previous.into();
        p.course = focus.to_owned();
        return p;
    }

    if courses.is_empty() && !focus.is_empty() && is_follow_up(text) {
        p.prompt = "Danh sách vừa rồi trống. Bạn thử hỏi sang ngày khác nhé.".into();
        return p;
    }
    let mut forced = None;
    if !courses.is_empty() || !focus.is_empty() {
        let mut choices = Vec::new();
        for c in courses.iter().filter(|c| !c.is_empty()) {
            if !choices.contains(&c) {
                choices.push(c);
            }
        }
        let selected = ordinal(t);
        let schedule = matches!(previous, "lessons" | "exams");
        let mut request = t.to_owned();
        let pending_query = query::query_text(pending);
        // An explicit reply like "CSDL á" may select a previous item, but
        // only when its course has a unique match in the displayed rows.
        let name = t.strip_prefix("mon ").unwrap_or(t);
        let name = if text.trim_end_matches(['?', '!', '.', ' ']).ends_with(" á") {
            name.strip_suffix(" a").unwrap_or(name)
        } else {
            name
        };
        let name = query::course_name(name);
        let mut names = choices
            .iter()
            .enumerate()
            .filter(|(_, s)| query::course_name(s) == name);
        let named = names
            .next()
            .filter(|_| names.next().is_none())
            .map(|(i, _)| i);
        // With only one course, a clarification asks for the row, not
        // another course. Several sessions can share the same title.
        if choices.len() > 1
            && any(
                &pending_query,
                &["mon do", "mon nay", "mon ay", "hoc phan do"],
            )
        {
            let i = selected.map(|(n, _)| n.wrapping_sub(1) as usize).or(named);
            if let Some(idx) = i {
                if let Some(c) = choices.get(idx) {
                    p.course = (*c).clone();
                    request = pending_query.clone();
                } else {
                    p.prompt = format!("Bạn chọn một số từ 1 đến {} nhé.", choices.len());
                    return p;
                }
            }
        }
        if any(&request, &["mon do", "mon nay", "mon ay", "hoc phan do"]) {
            if choices.is_empty() && !focus.is_empty() {
                p.course = focus.to_owned();
            }
            if p.course.is_empty() && choices.len() == 1 {
                p.course = choices[0].clone();
            }
            if p.course.is_empty() {
                p.prompt = "Bạn muốn hỏi môn nào?".into();
                for (i, c) in choices.iter().enumerate() {
                    p.prompt.push_str(&format!("\n{}. {c}", i + 1));
                }
                return p;
            }
            for phrase in ["mon do", "mon nay", "mon ay", "hoc phan do"] {
                request = request.replace(phrase, " ");
            }
            let rest = request.trim_matches(['?', '!', '.', ' ']);
            let rest = rest.strip_prefix("con ").unwrap_or(rest).trim_start();
            if schedule && matches!(rest, "luc may gio" | "may gio" | "o dau" | "phong nao") {
                let mut rows = courses.iter().enumerate().filter(|(_, c)| **c == p.course);
                if let Some((i, _)) = rows.next()
                    && rows.next().is_none()
                {
                    p.pick = Some(i as u32);
                    p.kind = previous.into();
                    return p;
                }
                p.prompt = "Bạn chọn số thứ tự của buổi cần xem nhé.".into();
                return p;
            }
            p.query = if rest.is_empty() || matches!(rest, "con" | "thi sao" | "sao") {
                base(previous).into()
            } else if let Some(date) = date_change(rest) {
                format!("{} {date}", base(previous))
            } else if has(rest, "bai tap") && !any(rest, &["nop", "nhom", "nhap", "yeu cau"]) {
                rest.replace("bai tap", "bai chua nop")
            } else if has(rest, "thi") && !has(rest, "lich thi") {
                rest.replacen("thi", "lich thi", 1)
            } else {
                rest.to_owned()
            };
        } else if let Some(i) = named {
            let mut indices = courses.iter().enumerate().filter(|(_, c)| *c == choices[i]);
            let (first, c) = indices.next().unwrap();
            if indices.next().is_some() {
                p.prompt =
                    format!("Có nhiều mục của môn {c}. Bạn chọn số thứ tự trong danh sách nhé.");
                return p;
            }
            p.pick = Some(first as u32);
            p.course = c.clone();
            forced = Some(selection_kind(&pending_query, previous));
        } else if let Some((n, tail)) = selected {
            let idx = n.wrapping_sub(1);
            if idx as usize >= courses.len() {
                p.prompt = format!(
                    "Danh sách vừa rồi có {} mục. Bạn muốn xem mục số mấy?",
                    courses.len()
                );
                return p;
            }
            p.pick = Some(idx);
            p.course = courses[idx as usize].clone();
            let request = if tail.is_empty() {
                &pending_query
            } else {
                tail
            };
            forced = Some(selection_kind(request, previous));
        } else if (schedule && matches!(t, "phong nao" | "phong may" | "luc may gio"))
            || matches!(
                t,
                "can nop gi nua"
                    | "can nop file nao"
                    | "nop nhung file gi"
                    | "no can nop gi"
                    | "bai ay can nop gi"
                    | "no yeu cau gi"
                    | "bai do yeu cau gi"
                    | "bai do can nop gi"
                    | "bai nay can nop gi"
                    | "no khi nao den han"
                    | "bai do khi nao den han"
                    | "han bao gio"
                    | "khi nao den han"
                    | "may gio nop"
                    | "han nop luc nao"
                    | "no o dau"
                    | "may gio"
                    | "o dau"
            )
        {
            if schedule && any(t, &["han", "nop", "yeu cau"]) {
                p.prompt =
                    "Bạn muốn xem hạn hoặc yêu cầu của bài nào? Cho mình tên bài hoặc số Lab nhé."
                        .into();
                return p;
            }
            if courses.len() > 1 {
                p.prompt =
                    "Bạn muốn xem mục nào? Gõ tên môn hoặc số thứ tự trong danh sách nhé.".into();
                return p;
            }
            if courses.is_empty() {
                p.prompt =
                    "Mình chưa thấy mục nào để xem lại. Bạn cho mình tên môn hoặc tên bài nhé."
                        .into();
                return p;
            }
            p.pick = Some(0);
            p.course = courses[0].clone();
            forced = Some(selection_kind(t, previous));
        } else if courses.len() > 1
            && asks_requirements(text)
            && !matches!(previous, "lessons" | "exams" | "news")
        {
            p.prompt = "Bạn cần xem yêu cầu bài nào? Chọn tên môn hoặc số thứ tự nhé.".into();
            return p;
        } else if is_follow_up(text) && !matches!(previous, "lessons" | "exams" | "news") {
            p.follow = true;
            p.course = focus.to_owned();
            forced = Some(if asks_requirements(text) {
                "requirements"
            } else if has(t, "nhom") {
                "group"
            } else if has(t, "nhap") {
                "draft"
            } else {
                "open"
            });
        }
    }
    if p.pick.is_some()
        && matches!(previous, "lessons" | "exams" | "news")
        && (forced == Some("requirements")
            || ordinal(t).is_some_and(|(_, tail)| any(tail, &["nop", "han"])))
    {
        p.pick = None;
        p.prompt = "Bạn cho mình tên bài hoặc số Lab cần kiểm tra nhé.".into();
    }
    p.kind = forced
        .map(str::to_owned)
        .unwrap_or_else(|| query_kind(&p.query));
    p
}

// An unqualified date change should not inherit a subject just because
// the last day happened to have only one course.
pub(crate) fn explicit_course(question: &str, course: &str) -> bool {
    !course.is_empty() && has(&query::course_name(question), &query::course_name(course))
}

pub(crate) fn ambiguous(query: &str, count: usize) -> bool {
    count > 1 && query::LAB_NUMBER.is_match(&normalize(query))
}

// Keep selection IDs in the adapters. The source can change between a
// displayed list and the next turn, including a deadline becoming submitted.
// An attachment may enrich the description without changing the item.
#[cfg(any(not(lumus_mobile), test))]
pub(crate) fn same_record(before: &Fact, current: &Fact) -> bool {
    before.kind == current.kind
        && before.date == current.date
        && before.time == current.time
        && before.text.lines().next() == current.text.lines().next()
}

// A local cache with no relevant rows cannot prove the user is free.
// Never merge two incompatible versions of what looks like the same item.
pub(crate) fn evidence_note<'a>(
    kind: &str,
    available: bool,
    rows: impl IntoIterator<Item = &'a Fact>,
) -> Option<String> {
    if kind == "unsupported" || kind == "free" {
        return None;
    }
    if !available && kind == "exams" {
        return Some("Mình chưa thấy ca thi sắp tới phù hợp. Bạn mở Lịch thi để kiểm tra lớp và các mục đã ẩn nhé.".into());
    }
    if !available {
        return Some("Mình chưa có dữ liệu cho mục này trên máy. Bạn kiểm tra đồng bộ nhé.".into());
    }
    let mut seen = HashMap::new();
    for f in rows {
        let title = f.text.lines().next().unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let (key, value) = match f.kind.as_str() {
            "lesson" | "exam" => {
                let (course, room) = title.split_once(" · ").unwrap_or((title, ""));
                if room.is_empty() || f.time.is_empty() {
                    continue;
                }
                (
                    (course.to_owned(), f.date.clone(), f.time.clone()),
                    room.to_owned(),
                )
            }
            "open" | "draft" | "submitted" => (
                (title.to_owned(), f.date.clone(), String::new()),
                format!("{} {}", f.kind, f.time),
            ),
            _ => continue,
        };
        if let Some(old) = seen.insert(key, value.clone())
            && old != value
        {
            return Some("Có nhiều bản ghi cùng tên và ngày nhưng thông tin khác nhau. Bạn mở từng nguồn để đối chiếu nhé.".into());
        }
    }
    None
}

pub(crate) fn relevant(kind: &str, record: &str) -> bool {
    match kind {
        "lessons" => record == "lesson",
        "exams" => record == "exam",
        "news" => record == "news",
        _ => matches!(
            record,
            "open" | "submitted" | "draft" | "personal" | "done" | "unknown"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(text: &str, previous: &str, courses: &[String], pending: &str) -> Plan {
        super::plan(text, previous, courses, pending, "")
    }

    #[test]
    fn empty_results_still_remember_the_subject_and_question() {
        let p = super::plan("còn tuần sau thì sao?", "exams", &[], "", "CSDL");
        assert_eq!(p.course, "CSDL");
        assert_eq!(p.kind, "exams");
        assert_eq!(p.query, "Lịch thi tuan sau");
        let absent = super::plan("Cái nào gần nhất?", "open", &[], "", "CSDL");
        assert!(!absent.prompt.is_empty() && !absent.follow);
        let fresh = super::plan("Mai học gì?", "exams", &[], "", "CSDL");
        assert!(fresh.course.is_empty());
    }

    #[test]
    fn course_clarification_and_new_date() {
        set_edge_ai_enabled(true);
        let courses = ["CSDL".into(), "CSDL".into(), "Đại số".into()];
        let q = "Môn đó khi nào thi?";
        let prompt = plan(q, "lessons", &courses, "").prompt;
        assert!(prompt.contains("2. Đại số"), "{prompt}");
        for text in ["2", "đại số", "môn thứ hai"] {
            let p = plan(text, "lessons", &courses, q);
            assert_eq!(p.kind, "exams", "{}", p.query);
            assert_eq!(p.course, "Đại số");
            assert!(p.pick.is_none());
        }
        let p = plan("Môn đó có bài tập không?", "lessons", &courses[..1], "");
        assert_eq!(p.course, "CSDL");
        assert_eq!(p.kind, "open");
        let p = plan("Còn thứ hai thì sao?", "lessons", &courses, "");
        assert!(p.pick.is_none() && p.query.ends_with("thu hai"));
        let p = plan("Còn tuần sau thì sao?", "exams", &courses, "");
        assert_eq!(p.kind, "exams");
        assert!(!p.follow && p.query.ends_with("tuan sau"), "{}", p.query);
        let fresh = plan("Mai học gì?", "open", &courses, q);
        assert_eq!(fresh.kind, "lessons");
        assert!(fresh.course.is_empty() && fresh.pick.is_none());
    }

    #[test]
    fn ordered_reference_and_pronouns() {
        let courses = ["X".into(), "Y".into()];
        let p = plan("Bài thứ hai cần nộp gì?", "open", &courses, "");
        assert_eq!(p.pick, Some(1));
        assert_eq!(p.kind, "requirements");
        assert!(!plan("cái thứ 3", "open", &courses, "").prompt.is_empty());
        assert!(
            !plan("nó cần nộp gì", "open", &courses, "")
                .prompt
                .is_empty()
        );
        assert_eq!(
            plan("2", "open", &courses, "nó cần nộp gì").kind,
            "requirements"
        );
        assert_eq!(
            plan("nó cần nộp gì", "open", &courses[..1], "").pick,
            Some(0)
        );
        assert!(plan("cái thứ hai", "", &[], "").pick.is_none());
    }

    #[test]
    fn local_model_is_grounded() {
        set_edge_ai_enabled(true);
        assert!(model().is_some());
        for tone in [false, true] {
            let s = reply("lessons", 1, "Đại số", "2027-01-09", "07:30-09:00", tone);
            assert!(
                s.contains("Đại số") && s.contains("07:30") && s.contains("09/01"),
                "{s}"
            );
            assert!(!reply("exams", 1, "Đại số", "", "05:00", tone).contains("05:00"));
            assert!(!reply("open", 0, "", "2027-01-09", "07:30", tone).contains("07:30"));
            for scene in model().unwrap().frames.keys() {
                assert!(model().unwrap().sentence(scene, tone).is_some(), "{scene}");
            }
        }
        set_edge_ai_enabled(false);
        assert!(model().is_none());
        assert!(reply("draft", 2, "", "", "", false).contains("2"));
    }

    #[test]
    fn topic_survives_embedded_lexical_aliases() {
        set_edge_ai_enabled(true);
        let today = NaiveDate::from_ymd_opt(2026, 12, 13).unwrap();
        let rows = [
            "Lab 05: Cây tìm kiếm nhị phân · Lập trình nâng cao · Chưa nộp",
            "Lab 06: Tìm kiếm nhị phân",
        ]
        .map(|text| Fact {
            kind: "open".into(),
            text: text.into(),
            date: today.to_string(),
            time: "21:00".into(),
        });
        assert_eq!(ask("deadline bst", today, &rows), [0]);
    }

    #[test]
    fn embedding_respects_source_constraints() {
        set_edge_ai_enabled(true);
        let today = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        let rows = [
            "Lab 2 CS201 linked list",
            "Lab 2 CS201 danh sách liên kết",
            "Lab 12 CS201 linked list",
            "Lab 2 CS202 linked list",
            "Lab 2 CS201 binary tree",
            "Lab 2 CS201 linked list",
        ]
        .map(|text| Fact {
            kind: "open".into(),
            text: text.into(),
            date: "2026-12-22".into(),
            time: "16:00".into(),
        });
        let mut rows = rows;
        rows[5].date = "2026-12-23".into();
        let mut semantic = ask("Mai Lab 2 CS201 dslk cần nộp gì?", today, &rows);
        semantic.sort_unstable();
        assert_eq!(semantic, [0, 1]);
        assert_eq!(
            ask("Mai Lab 2 CS201 linked list cần nộp gì?", today, &rows),
            [0, 1]
        );
        assert!(ask("Mai Lab 2 CS203 dslk cần nộp gì?", today, &rows).is_empty());
        assert!(ask("Mai Lab 2 CS201 dslk Haskell cần nộp gì?", today, &rows).is_empty());
    }

    #[test]
    fn colloquial_and_typos() {
        set_edge_ai_enabled(true);
        let today = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        let rows = ["lesson", "exam", "open"].map(|kind| Fact {
            kind: kind.into(),
            text: "CS201".into(),
            date: "2026-12-22".into(),
            time: "16:00".into(),
        });
        assert_eq!(query::query_text("Lịch học DL-101"), "lich hoc dl-101");
        assert!(ask("Mai trời có mưa lúc đi học không?", today, &rows).is_empty());
        for (text, i) in [
            ("Mai t hc j v?", 0),
            ("Lumus ơi, mai lịch hco CS201?", 0),
            ("tuần sau có kt j k", 1),
            ("Mai có lịch tih ko", 1),
            ("còn bài nào chưa up ko", 2),
            ("mai còn dedline nào", 2),
        ] {
            let expected = if text.starts_with("tuần sau") {
                vec![]
            } else {
                vec![i]
            };
            assert_eq!(query_kind(text), ["lessons", "exams", "open"][i], "{text}");
            assert_eq!(ask(text, today, &rows), expected, "{text}");
        }
    }
}
