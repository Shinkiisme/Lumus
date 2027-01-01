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
    if count == 0 && matches!(kind, "news" | "inbox") {
        return if kind == "news" {
            "Mình chưa tìm thấy tin phù hợp trong các bài đã tải và tin đã lưu."
        } else {
            "Mình chưa tìm thấy thông báo phù hợp trong Hộp thư."
        }
        .into();
    }
    if count > 0 {
        match kind {
            "done" => {
                return format!(
                    "Bạn đã đánh dấu xong {count} mục. Trạng thái nộp trên Courses được kiểm tra riêng."
                );
            }
            "personal" => return format!("Mình tìm thấy {count} việc cá nhân."),
            "schedule" => {
                return format!("Mình tìm thấy {count} buổi học và ca thi trong lịch đã lưu.");
            }
            "inbox" => return format!("Có {count} thông báo phù hợp trong Hộp thư."),
            _ => {}
        }
    }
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
        r"^(?:(?:cai|bai|muc|mon|buoi|ca|tin) )?(?:(?:thu|so) )?(dau tien|dau|nhat|hai|ba|tu|nam|[0-9]{1,6})(?: ((?:can |phai )?nop (?:nhung |file |tep )?gi|yeu cau gi|khi nao(?: den han| nop)?|may gio(?: nop)?|(?:han |han nop |nop )luc nao|han bao gio|o dau|thi sao|con (?:han )?bao lau|(?:da )?nop chua|noi dung|mo ta))?$"
    ).unwrap()
    });
    if t.starts_with("thu ") {
        return None;
    }
    let t = ["the con ", "vay con ", "the ", "con ", "vay "]
        .iter()
        .find_map(|prefix| t.strip_prefix(prefix))
        .unwrap_or(t);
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
    let t = query::query_text(text);
    let correction = personal::correction(&t, "open");
    ordinal(correction.as_deref().unwrap_or(&t)).is_some()
}

// "Mấy giờ nộp?" and "Nộp file gì?" both mention submission.
// Only the second requests the assignment checklist.
fn selection_kind<'a>(request: &str, previous: &'a str) -> &'a str {
    if let Some(kind) = dialogue::reference(request) {
        return kind;
    }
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
        "status" => "Trạng thái nộp bài",
        "countdown" => "Deadline còn bao lâu",
        "content" => "Nội dung bài",
        "news" => "Tin trường",
        "search" => "Tìm mọi nơi",
        "inbox" => "Hộp thư",
        "personal" => "Việc cá nhân",
        "done" => "Bài đã xong",
        "schedule" => "Lịch học và thi",
        "free" => "Có rảnh không",
        _ => "Bài chưa nộp",
    }
}

fn date_change(t: &str) -> Option<&str> {
    // Only a complete time expression may replace the previous window.
    // Strip discourse particles here, before "thì" can become an exam cue.
    let t = [" nhi", " nhe", " vay", " a", " ha"]
        .iter()
        .find_map(|x| t.strip_suffix(x))
        .unwrap_or(t);
    let t = [" thi sao", " thi the nao", " the nao", " sao"]
        .iter()
        .find_map(|x| t.strip_suffix(x))
        .unwrap_or(t);
    let date = [
        "the con ",
        "vay con ",
        "con ",
        "chuyen sang ",
        "vay ",
        "the ",
    ]
    .iter()
    .find_map(|prefix| t.strip_prefix(prefix))
    .unwrap_or(t);
    let date = if date == "ngay mot" { "ngay kia" } else { date };
    static SPECIFIC_DATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"^(?:(?:ngay )?\d{1,2}/\d{1,2}(?:/\d{2,4})?|(?:thu (?:hai|ba|tu|nam|sau|bay|[2-7])|t[2-7]|chu nhat|cn) tuan (?:nay|sau|toi|truoc))$"
    ).unwrap()
    });
    if SPECIFIC_DATE.is_match(date) {
        return Some(date);
    }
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
            | "hom qua"
            | "hom kia"
            | "tuan truoc"
            | "cuoi tuan truoc"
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

// Date-only turns inherit the last search, never the list of links (it can
// be empty or incomplete). Keep the topic through repeated changes of week.
// The kind of an answer given by `Book::tell`.
pub(crate) const TOLD: &str = "told";

pub(crate) fn contextual_query(text: &str, previous: &str, prior_query: &str) -> String {
    if !matches!(
        previous,
        "news"
            | "inbox"
            | "search"
            | "open"
            | "draft"
            | "submitted"
            | "group"
            | "requirements"
            | "status"
            | "content"
            | "countdown"
            | "personal"
            | TOLD
    ) || prior_query.is_empty()
    {
        return text.to_owned();
    }
    let current = query::query_text(text);
    let current = personal::correction(&current, previous).unwrap_or(current);
    let Some(date) = date_change(&current) else {
        return text.to_owned();
    };
    static DATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"\b(?:(?:sang|chieu|toi|trua) (?:nay|mai)|(?:cuoi )?tuan (?:nay|sau|toi|truoc)|cuoi tuan|hom (?:nay|qua|kia)|(?:ngay )?(?:mai|kia)|thu (?:hai|ba|tu|nam|sau|bay|[2-7])|t[2-7]|chu nhat|cn|\d{1,2}/\d{1,2}(?:/\d{2,4})?)\b"
    ).unwrap()
    });
    let prior = query::query_text(prior_query);
    if !matches!(previous, "news" | "inbox" | "search" | TOLD)
        && !any(
            &prior,
            &[
                "lab",
                "nhom",
                "nhap",
                "qua han",
                "con han",
                "chua nop",
                "viec ca nhan",
                "da nop",
            ],
        )
    {
        return text.to_owned();
    }
    format!(
        "{} {date}",
        DATE.replace_all(&prior, " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    )
}

// A bare Lab number can complete a pending request. A new sentence
// always goes through normal planning with its own subject and date.
fn clarification(text: &str, pending: &str) -> Option<String> {
    if pending.is_empty() {
        return None;
    }
    let prior = query::query_text(pending);
    let response = query::query_text(text);
    if query::conflicting_due(&prior)
        && matches!(
            response.as_str(),
            "qua han" | "con han" | "da qua han" | "van con han"
        )
    {
        return Some(query::resolve_due(&prior, &response));
    }
    if query::LAB_NUMBER.find(&response)?.as_str() != response {
        return None;
    }
    if dialogue::reference(&prior) == Some("status") {
        return Some(format!("{response} nộp chưa"));
    }
    // Retain course and time qualifiers outside a coordinated list.
    static PAIR: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\blab\s*(?:so\s*)?[-#:]?\s*\d+ (?:va|hay|hoac) lab\s*(?:so\s*)?[-#:]?\s*\d+\b")
            .unwrap()
    });
    if PAIR.is_match(&prior) && dialogue::frame(&prior).is_some() {
        return Some(PAIR.replace(&prior, response.as_str()).into_owned());
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn plan_turn(
    text: &str,
    previous: &str,
    prior_query: &str,
    courses: &[String],
    pending: &str,
    focus: &str,
    sample: bool,
    catalog: &Catalog,
) -> Plan {
    // Do not turn an unbound yes/no question into a list of submissions.
    if courses.is_empty()
        && focus.is_empty()
        && dialogue::reference(&query::query_text(text)) == Some("status")
    {
        return Plan {
            prompt: "Bạn muốn kiểm tra bài nào? Nhắn tên bài hoặc số Lab nhé.".into(),
            ..Plan::default()
        };
    }
    let contextual = clarification(text, pending)
        .unwrap_or_else(|| contextual_query(text, previous, prior_query));
    let mut plan = catalogued(
        &contextual,
        previous,
        courses,
        pending,
        focus,
        sample,
        catalog,
    );
    if plan.prompt.is_empty() && plan.pick.is_none() && !plan.follow && plan.kind != "unsupported" {
        let q = query::query_text(&plan.query);
        if matches!(plan.kind.as_str(), "open" | "draft" | "group" | "personal")
            && query::conflicting_due(&q)
        {
            plan.prompt = "Bạn muốn xem các bài đã quá hạn hay các bài vẫn còn hạn?".into();
        } else if matches!(
            plan.kind.as_str(),
            "status" | "requirements" | "content" | "countdown"
        ) && query::LAB_NUMBER.find_iter(&q).nth(1).is_some()
        {
            plan.prompt = "Có nhiều số Lab trong câu hỏi. Bạn muốn kiểm tra Lab nào trước?".into();
        }
    }
    if contextual != text && plan.course.is_empty() && plan.kind == previous {
        plan.course = focus.into();
    }
    plan
}

pub(crate) fn source_note(text: &str, kind: &str, count: usize, note: String) -> String {
    let t = query::query_text(text);
    if kind == "news" && any(&t, &["con han", "het han", "han nop", "con dang ky"]) {
        return format!(
            "{note} Mình chưa xác minh được hạn đăng ký. Bạn xem ngày hết hạn trong tin gốc nhé."
        );
    }
    // A request taken for a question must not look done.
    if kind == "unsupported" && crate::command::names_an_action(text) {
        return "Câu này mình chưa trả lời được. Nếu bạn cần mình làm giúp thì nhắn thẳng nhé, ví dụ “dời Toán sang thứ sáu”. Lịch của bạn vẫn giữ nguyên.".into();
    }
    if count == 0 {
        return note;
    }
    let reason = match kind {
        "news" => "Tìm trong tiêu đề và nội dung đã tải",
        "open" | "group" | "draft" | "personal" => match query::due_reason(&t) {
            Some(reason) => reason,
            None => return note,
        },
        _ => return note,
    };
    format!("{note}\n{reason}")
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
    if matches!(
        t,
        "bai nao can lam truoc" | "uu tien bai nao" | "bai nao gap nhat" | "bai nao gap hon"
    ) && courses.is_empty()
    {
        p.kind = "open".into();
        p.query = "Deadline gần nhất".into();
        return p;
    }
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
    if any(t, &["khong hoc mon nao", "khong thi mon nao"]) {
        p.prompt="Bạn muốn xem những môn có lịch hay tìm khoảng giờ rảnh? Mình chưa thể xác định môn nào không có lịch.".into();
        return p;
    }
    if matches!(
        t,
        "tim moi noi" | "tim trong tat ca cac nguon" | "tim tat ca nguon"
    ) {
        p.prompt = "Bạn muốn tìm gì? Ví dụ “Tìm mọi nơi học bổng ASEAN”.".into();
        return p;
    }
    if !matches!(previous, "" | "unsupported" | TOLD)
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
    if courses.is_empty()
        && focus.is_empty()
        && (matches!(
            dialogue::reference(t),
            Some("status" | "countdown" | "content")
        ) || (dialogue::reference(t).is_some()
            && any(t, &["cai do", "bai do", "bai nay", "bai ay", "no"])))
    {
        p.prompt = "Bạn đang hỏi bài nào? Cho mình tên môn hoặc tên bài nhé.".into();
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
        let schedule = matches!(previous, "lessons" | "exams" | "schedule");
        let task_ref = dialogue::reference(t);
        if task_ref.is_some()
            && matches!(
                previous,
                "lessons" | "exams" | "news" | "inbox" | "schedule" | "search" | "free"
            )
        {
            p.prompt = "Bạn đang hỏi bài tập nào? Nhắn tên môn và tên bài giúp mình nhé.".into();
            return p;
        }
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
        } else if task_ref.is_some()
            || (schedule && matches!(t, "phong nao" | "phong may" | "luc may gio"))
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
            && !matches!(
                previous,
                "lessons" | "exams" | "news" | "schedule" | "inbox" | "free" | "search"
            )
        {
            p.prompt = "Bạn cần xem yêu cầu bài nào? Chọn tên môn hoặc số thứ tự nhé.".into();
            return p;
        } else if is_follow_up(text)
            && !matches!(
                previous,
                "lessons" | "exams" | "news" | "schedule" | "inbox" | "free" | "search"
            )
        {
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
        && matches!(
            previous,
            "lessons" | "exams" | "news" | "schedule" | "inbox" | "free" | "search"
        )
        && (matches!(
            forced,
            Some("requirements" | "countdown" | "status" | "content")
        ) || ordinal(t).is_some_and(|(_, tail)| any(tail, &["nop", "han"])))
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

// Compare with unfiltered records too. A "pending only" or time filter can
// otherwise hide a conflicting copy and make an answer look definitive.
// `ready`: the school's side of this kind was fetched at least once.
pub(crate) fn review_answer(
    kind: &str,
    facts: &[Fact],
    hits: &[usize],
    ready: bool,
    now: chrono::NaiveDateTime,
) -> Option<String> {
    if hits.is_empty()
        && let Some(note) = nothing(kind, facts, ready, now)
    {
        return Some(note);
    }
    if hits.iter().any(|&i| i >= facts.len()) {
        return Some("Danh sách đã thay đổi. Bạn tra lại trước khi chọn nhé.".into());
    }
    let selected = hits.iter().map(|&i| &facts[i]);
    let available = facts.iter().any(|f| relevant(kind, &f.kind));
    if hits.is_empty()
        || !matches!(
            kind,
            "open"
                | "submitted"
                | "draft"
                | "group"
                | "status"
                | "countdown"
                | "content"
                | "requirements"
        )
    {
        return evidence_note(kind, available, selected);
    }
    let identities: std::collections::HashSet<_> = selected.filter_map(task_identity).collect();
    evidence_note(
        kind,
        available,
        facts
            .iter()
            .filter(|f| task_identity(f).is_some_and(|key| identities.contains(&key))),
    )
}

// Nothing left to do is good news; nothing fetched yet is not. Say which of the two it is.
fn nothing(kind: &str, facts: &[Fact], ready: bool, now: chrono::NaiveDateTime) -> Option<String> {
    let work = matches!(kind, "open" | "countdown" | "draft" | "group");
    if !ready {
        return match kind {
            _ if work || matches!(kind, "submitted" | "status" | "content" | "requirements") => Some(
                "Lumus chưa có danh sách bài tập của bạn. Bạn kết nối Courses hoặc Google Classroom trong Cài đặt nhé.",
            ),
            "lessons" | "schedule" => Some(
                "Lumus chưa có thời khoá biểu của bạn. Bạn kết nối Portal trong Cài đặt nhé.",
            ),
            _ => None,
        }
        .map(str::to_owned);
    }
    match kind {
        "lessons" => return Some("Bạn không có buổi học nào trong phần vừa hỏi.".into()),
        "schedule" => {
            return Some("Bạn không có buổi học hay ca thi nào trong phần vừa hỏi.".into());
        }
        _ if !work => return None,
        _ => {}
    }
    let left = (facts.iter()).filter(|f| matches!(f.kind.as_str(), "open" | "draft" | "personal"));
    let now = now.format("%Y-%m-%d %H:%M").to_string();
    let (ahead, late): (Vec<_>, Vec<_>) =
        left.partition(|f| format!("{} {}", f.date, f.time) >= now);
    Some(match (ahead.len(), late.len()) {
        (0, 0) => "Bạn hết deadline rồi, không còn bài nào cần nộp.".into(),
        (0, n) => format!("Không còn hạn nộp nào sắp tới, nhưng có {n} bài quá hạn chưa xong."),
        (n, _) if kind == "draft" => {
            format!("Không có bài nào đang để nháp. Bạn còn {n} bài chưa xong.")
        }
        (n, _) if kind == "group" => format!("Không có bài nhóm nào. Bạn còn {n} bài chưa xong."),
        (n, _) => {
            format!("Không có bài nào đúng với phần vừa hỏi. Bạn còn {n} bài khác chưa xong.")
        }
    })
}

fn task_identity(f: &Fact) -> Option<(&str, &str)> {
    matches!(
        f.kind.as_str(),
        "open" | "submitted" | "draft" | "done" | "unknown"
    )
    .then_some((f.text.lines().next()?, f.date.as_str()))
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
    if !available && kind == "search" {
        return Some("Chưa có dữ liệu để tra trong các nguồn trên máy.".into());
    }
    if !available && kind == "done" {
        return Some("Mình chưa thấy mục nào được đánh dấu xong. Bạn có thể hỏi riêng các bài đã nộp trên Courses.".into());
    }
    if !available && matches!(kind, "lessons" | "schedule") {
        return Some("Mình chưa thấy lịch phù hợp trong khoảng này. Bạn kiểm tra thời khóa biểu đã đồng bộ nhé.".into());
    }
    if !available && kind == "news" {
        return Some(
            "Chưa có tin hiển thị. Mở Tin trường để kiểm tra nguồn tin và các mục đã ẩn nhé."
                .into(),
        );
    }
    if !available && kind == "inbox" {
        return Some("Hộp thư chưa có thông báo để tra cứu.".into());
    }
    if !available && kind == "personal" {
        return Some("Mình chưa thấy việc cá nhân nào trong danh sách.".into());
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
            "open" | "draft" | "submitted" | "unknown" | "done" => (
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
        "search" => true,
        "news" | "inbox" | "personal" => record == kind,
        "done" => matches!(record, "done" | "personal_done"),
        "schedule" => matches!(record, "lesson" | "exam"),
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
