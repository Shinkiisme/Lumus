use super::*;
use std::collections::BTreeMap;

// Constructed from the active user's current data on each request. Curriculum
// entries can supply a code but can never introduce a new source record.
#[derive(Default)]
pub(crate) struct Catalog {
    entries: BTreeMap<String, Vec<String>>,
    exams: BTreeMap<String, (String, String)>,
}

fn key(text: &str) -> String {
    normalize(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn initials(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            if w.bytes().all(|b| b.is_ascii_digit()) {
                w
            } else {
                &w[..w.chars().next().unwrap().len_utf8()]
            }
        })
        .collect()
}

fn phrase_range(haystack: &str, needle: &str) -> Option<std::ops::Range<usize>> {
    haystack.match_indices(needle).find_map(|(i, m)| {
        let end = i + m.len();
        (!haystack[..i].ends_with(char::is_alphanumeric)
            && !haystack[end..].starts_with(char::is_alphanumeric)
            && !haystack[end..]
                .strip_prefix('-')
                .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit())))
        .then_some(i..end)
    })
}

fn one_edit(a: &str, b: &str) -> bool {
    if !a.bytes().chain(b.bytes()).all(|x| x.is_ascii_alphabetic()) || a.len().abs_diff(b.len()) > 1
    {
        return false;
    }
    let (a, b) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let i = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    if i == b.len() {
        return a.len() != b.len();
    }
    if a.len() != b.len() {
        return a[i + 1..] == b[i..];
    }
    a[i + 1..] == b[i + 1..]
        || i + 1 < a.len()
            && a.as_bytes()[i] == b.as_bytes()[i + 1]
            && b.as_bytes()[i] == a.as_bytes()[i + 1]
            && a[i + 2..] == b[i + 2..]
}

// Course titles may append a cohort. Keep subject qualifiers and level numbers.
fn course_title(name: &str) -> &str {
    let name = name.trim();
    let parts = [" - ", " – ", " — "]
        .iter()
        .find_map(|sep| name.rsplit_once(sep))
        .or_else(|| name.strip_suffix(')').and_then(|s| s.rsplit_once(" (")))
        .or_else(|| name.strip_suffix(']').and_then(|s| s.rsplit_once(" [")));
    if let Some((title, suffix)) = parts {
        let tag = key(suffix);
        if matches!(
            tag.as_str(),
            "cntn" | "clc" | "cttt" | "apcs" | "ctda" | "cq" | "vlvh"
        ) || (tag.len() >= 4
            && tag.bytes().all(|b| b.is_ascii_alphanumeric())
            && tag.bytes().any(|b| b.is_ascii_alphabetic())
            && tag.bytes().filter(u8::is_ascii_digit).count() >= 2)
        {
            return title.trim();
        }
    }
    name
}

fn course_code(code: &str) -> bool {
    let letters = code.bytes().take_while(u8::is_ascii_alphabetic).count();
    matches!((letters, code.len() - letters), (3, 5) | (2..=4, 3))
        && code[letters..].bytes().all(|b| b.is_ascii_digit())
}

impl Catalog {
    // Register only visible scheduled slots, after Portal and curriculum aliases.
    pub(crate) fn add_exam(&mut self, slot: &str, name: &str) {
        let title = course_title(name);
        let raw = slot.rsplit('-').nth(1).unwrap_or(slot);
        let code = if course_code(raw) {
            key(raw)
        } else {
            String::new()
        };
        for alias in [title, name] {
            let normalized = key(alias);
            if !self.entries.keys().any(|n| key(n) == normalized) {
                self.add(alias, "");
            }
        }
        self.exams.insert(slot.into(), (name.into(), code));
    }

    pub(crate) fn exam_keys(&self, plan: &mut Plan, text: &str) -> Vec<String> {
        if plan.kind != "exams" || plan.course.is_empty() || plan.pick.is_some() {
            return vec![];
        }
        let question = key(text);
        let mut codes: Vec<_> = self
            .entries
            .get(&plan.course)
            .into_iter()
            .flatten()
            .filter(|c| course_code(c))
            .collect();
        if let Some((_, explicit)) = self
            .exams
            .values()
            .find(|(_, code)| !code.is_empty() && phrase_range(&question, code).is_some())
        {
            codes = vec![explicit];
        } else if codes.iter().any(|c| phrase_range(&question, c).is_some()) {
            codes.retain(|c| phrase_range(&question, c).is_some());
        }
        let full = key(&plan.course);
        let title = key(course_title(&plan.course));
        let mut found = std::collections::BTreeSet::new();
        let mut slots = vec![];
        for (slot, (name, code)) in &self.exams {
            let matches = if !codes.is_empty() && !code.is_empty() {
                codes.contains(&code)
            } else if title != full {
                key(name) == full
            } else {
                key(course_title(name)) == title
            };
            if matches {
                if !code.is_empty() {
                    found.insert(code.to_uppercase());
                }
                slots.push(slot.clone());
            }
        }
        if found.len() > 1 {
            plan.prompt = format!(
                "Có nhiều môn trùng tên. Bạn hỏi lại kèm mã môn nhé ({})",
                found.into_iter().collect::<Vec<_>>().join(", ")
            );
            return vec![];
        }
        slots
    }

    // Different sources use different titles. A shared code is stronger
    // evidence than a title, and conflicting codes block title-only joins.
    pub(crate) fn course_names(&self, plan: &mut Plan, text: &str) -> Vec<String> {
        if plan.course.is_empty()
            || plan.kind == "exams"
            || plan.pick.is_some()
            || !plan.prompt.is_empty()
        {
            return vec![plan.course.clone()];
        }
        let full = key(&plan.course);
        let base = key(course_title(&plan.course));
        let mut possible = std::collections::BTreeSet::new();
        let mut direct = std::collections::BTreeSet::new();
        let mut related = Vec::new();
        for (name, aliases) in &self.entries {
            let same = key(course_title(name)) == base;
            let codes: Vec<_> = aliases.iter().filter(|a| course_code(a)).collect();
            if same {
                possible.extend(codes.iter().copied());
                if key(name) == full {
                    direct.extend(codes.iter().copied());
                }
            }
            related.push((name, same, codes));
        }
        let question = key(text);
        let mut selected = if direct.is_empty() {
            possible.clone()
        } else {
            direct
        };
        if selected
            .iter()
            .any(|c| phrase_range(&question, c).is_some())
        {
            selected.retain(|c| phrase_range(&question, c).is_some());
        }
        if selected.len() > 1 {
            let options = selected
                .iter()
                .map(|c| c.to_uppercase())
                .collect::<Vec<_>>()
                .join(", ");
            plan.prompt = format!("Có nhiều môn cùng tên ({options}). Bạn hỏi lại kèm mã môn nhé.");
            return vec![];
        }
        let code = selected.first().copied();
        if let Some(c) = code {
            plan.course_code = c.to_uppercase();
        }
        let mut names = Vec::new();
        let mut sections = Vec::new();
        for (name, same, codes) in related {
            let matched = if !codes.is_empty() {
                code.is_some_and(|c| codes.contains(&c))
            } else {
                same && possible.len() <= 1
                    && (full == base || key(name) == base || key(name) == full)
            };
            if matched {
                if codes.is_empty() && key(name) != base {
                    sections.push(name.as_str());
                }
                names.push(name.clone());
            }
        }
        if sections.len() > 1 && full == base && plan.kind != "lessons" {
            plan.prompt = format!(
                "Bạn hỏi lớp nào? Hãy hỏi lại kèm tên lớp nhé.\n{}",
                sections.join("\n")
            );
            return vec![];
        }
        if !names.contains(&plan.course) {
            names.push(plan.course.clone());
        }
        names
    }

    pub(crate) fn add(&mut self, name: &str, code: &str) {
        if name.trim().is_empty() || name.len() > 512 {
            return;
        }
        let codes = self.entries.entry(name.into()).or_default();
        let code = key(code);
        if (4..=12).contains(&code.len())
            && code.bytes().all(|b| b.is_ascii_alphanumeric())
            && code.bytes().any(|b| b.is_ascii_digit())
            && !codes.contains(&code)
        {
            codes.push(code);
        }
    }

    pub(crate) fn link(&mut self, titles: &[(String, String)]) {
        let mut aliases: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (title, code) in titles {
            aliases.entry(key(title)).or_default().push(key(code));
            aliases.entry(key(code)).or_default().push(key(title));
        }
        for (name, codes) in &mut self.entries {
            if let Some(values) = aliases.get(&key(name)) {
                codes.extend(values.iter().cloned());
                codes.sort();
                codes.dedup();
            }
        }
    }

    fn find<'a>(&'a self, t: &str, original: &str) -> Option<Selection<'a>> {
        let original = original.to_lowercase();
        let mut hits = vec![];
        for (name, codes) in &self.entries {
            let full = key(name);
            let mut forms = vec![full.clone()];
            let base = key(course_title(name));
            if base != full && base.len() >= 3 {
                forms.push(base);
            }
            // Keep numbers literal. In particular a course ending in 2 must
            // not be inferred from the initials of the words before it.
            if full.contains(' ') && full.len() >= 6 {
                forms.push(full.replace(' ', ""));
            }
            let acronym = initials(&full);
            if acronym.len() >= 3
                && acronym.starts_with(|c: char| c.is_ascii_alphabetic())
                && acronym.bytes().all(|c| c.is_ascii_alphanumeric())
            {
                forms.push(acronym);
            }
            let canonical = query::course_name(&full);
            if canonical.len() >= 3 && canonical != full {
                forms.push(canonical);
            }
            if let Some(english) = faculty::equivalent(&full) {
                forms.push(english.to_owned());
                let alias = initials(english);
                if alias.len() >= 3 && alias.bytes().all(|b| b.is_ascii_alphabetic()) {
                    forms.push(alias);
                }
                if english.contains(' ') && english.len() >= 7 {
                    forms.push(english.replace(' ', ""));
                }
            }
            for form in forms.iter().chain(codes) {
                if form.len() < 2
                    || matches!(
                        form.as_str(),
                        "lab"
                            | "hoc"
                            | "thi"
                            | "tin"
                            | "mon"
                            | "bai"
                            | "mai"
                            | "tuan"
                            | "nop"
                            | "nhom"
                            | "lich"
                            | "gio"
                            | "luu"
                            | "nhap"
                    )
                {
                    continue;
                }
                if let Some(range) = phrase_range(t, form) {
                    let accented = has(&original, &name.to_lowercase()) && !name.is_ascii();
                    let exact = form == &full || codes.contains(form);
                    hits.push((range, (exact, accented), name.as_str()));
                }
            }
        }
        // An exam-only code is searchable, but must not become an alias of
        // an enrolled course that happens to have the same title.
        for (name, code) in self.exams.values() {
            if !code.is_empty()
                && let Some(range) = phrase_range(t, code)
                && !hits.iter().any(|(r, _, _)| *r == range)
            {
                hits.push((range, (true, false), name.as_str()));
            }
        }
        // A single misspelling is safe to suggest only for a full multi-word
        // title. Never fuzzy-match course codes, acronyms or numeric suffixes.
        if hits.is_empty() {
            let words: Vec<_> = t.split_whitespace().take(80).collect();
            for name in self.entries.keys() {
                let full = key(name);
                let parts: Vec<_> = full.split_whitespace().collect();
                if parts.len() < 2 || full.len() < 7 {
                    continue;
                }
                // A truncated field name is only a course after an explicit
                // subject marker. Equal suffixes produce a choice, not a guess.
                if parts.len() >= 3 && has(t, "mon") {
                    for first in 1..parts.len() - 1 {
                        let suffix = parts[first..].join(" ");
                        if suffix.len() >= 6
                            && let Some(range) = phrase_range(t, &suffix)
                            && t[..range.start].ends_with("mon ")
                        {
                            hits.push((range, (false, false), name.as_str()));
                            break;
                        }
                    }
                }
                if parts.len() >= 4 && parts[1] == "hoc" {
                    let short = format!("{} {}", parts[0], parts[2..].join(" "));
                    if let Some(range) = phrase_range(t, &short) {
                        hits.push((range, (false, false), name.as_str()));
                    }
                }
                for span in words.windows(parts.len()) {
                    let mut diff = parts.iter().zip(span).filter(|(a, b)| a != b);
                    if let Some((a, b)) = diff.next()
                        && diff.next().is_none()
                        && (a.len().max(b.len()) >= 4
                            || (parts.len() >= 3 && a.len() == 3 && b.len() == 3))
                        && one_edit(a, b)
                    {
                        let query = span.join(" ");
                        if let Some(range) = phrase_range(t, &query) {
                            hits.push((range, (false, false), name.as_str()));
                        }
                    }
                }
            }
        }
        hits.sort_by_key(|(r, a, _)| std::cmp::Reverse((r.len(), *a)));
        let (span, accented, _) = hits.first()?;
        if hits
            .iter()
            .any(|(other, _, _)| other.end <= span.start || other.start >= span.end)
        {
            return None; // two subjects must go through the existing pair resolver
        }
        let mut choices = hits
            .iter()
            .filter(|(r, a, _)| r == span && a == accented)
            .map(|(_, _, n)| *n)
            .collect::<Vec<_>>();
        choices.dedup();
        // A code repeated under two titles is one course, not a choice.
        let label = &t[span.clone()];
        if choices.len() > 1
            && course_code(label)
            && choices
                .iter()
                .all(|n| self.entries[*n].iter().any(|c| c == label))
        {
            choices.truncate(1);
        }
        let lead = t[..span.start].trim_end();
        let lead = ["hoc phan", "mon hoc", "mon"]
            .into_iter()
            .find_map(|prefix| {
                if lead == prefix {
                    Some("")
                } else {
                    lead.strip_suffix(&format!(" {prefix}"))
                }
            })
            .unwrap_or(lead)
            .trim_end_matches([',', ' ']);
        let tail = t[span.end..].trim_start_matches([',', ' ']);
        let rest = format!("{lead} {tail}")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        Some(Selection {
            choices,
            rest,
            label: t[span.clone()].to_owned(),
        })
    }
}

struct Selection<'a> {
    choices: Vec<&'a str>,
    rest: String,
    label: String,
}

fn resolve(rest: &str, course: &str, previous: &str) -> Plan {
    let t = query::query_text(rest);
    let kind = if matches!(
        previous,
        "" | "unsupported" | "news" | "requirements" | "free"
    ) {
        "open"
    } else {
        previous
    };
    let mut p = if matches!(
        t.as_str(),
        "" | "con"
            | "vay con"
            | "the con"
            | "thi sao"
            | "con thi sao"
            | "the con thi sao"
            | "y minh la"
    ) {
        Plan {
            query: base(kind).into(),
            kind: kind.into(),
            ..Plan::default()
        }
    } else {
        let task = natural_request(&t);
        // A newly specified subject starts its own search. Do not treat
        // "cần nộp gì" as referring to a previously displayed assignment.
        plan(task.as_deref().unwrap_or(rest), previous, &[], "", "")
    };
    p.course = course.into();
    p
}

fn ambiguous(s: &Selection<'_>, sample: bool) -> Plan {
    let mut prompt = format!(
        "“{}” có thể là nhiều môn. Bạn chọn tên hoặc số thứ tự nhé.",
        s.label
    );
    for (i, c) in s.choices.iter().enumerate() {
        prompt.push_str(&format!("\n{}. {c}", i + 1));
    }
    if !sample
        && s.label.bytes().all(|c| c.is_ascii_alphabetic())
        && (3..=24).contains(&s.label.len())
    {
        prompt.push_str("\nĐể lưu biệt danh trên máy, nhắn “1 và ghi nhớ” với số bạn chọn.");
    }
    Plan {
        prompt,
        ..Plan::default()
    }
}

pub(crate) fn catalogued(
    text: &str,
    previous: &str,
    courses: &[String],
    pending: &str,
    focus: &str,
    sample: bool,
    catalog: &Catalog,
) -> Plan {
    let clean = |s: &str| {
        let s = s.trim_matches(['?', '!', '.', ' ', ',']);
        key(s.strip_suffix(" ạ").unwrap_or(s))
    };
    let raw = clean(text);
    if raw.starts_with("goi mon nay la ") || raw.starts_with("quen biet danh ") {
        return personalized(text, previous, courses, pending, focus, sample);
    }
    if !pending.is_empty()
        && let Some(s) = catalog.find(&clean(pending), pending)
        && s.choices.len() > 1
    {
        let selection = raw.strip_suffix(" va ghi nho").unwrap_or(&raw);
        let choice = selection
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|idx| s.choices.get(idx).copied())
            .or_else(|| {
                s.choices
                    .iter()
                    .copied()
                    .find(|c| c.to_lowercase() == text.trim().to_lowercase())
            });
        if let Some(course) = choice {
            if selection != raw
                && !sample
                && s.label.bytes().all(|c| c.is_ascii_alphabetic())
                && (3..=24).contains(&s.label.len())
                && !crate::decisions::nickname(&s.label, Some(course))
            {
                return Plan {
                    prompt: "Chưa lưu được biệt danh. Chọn lại số để xem kết quả nhé.".into(),
                    ..Plan::default()
                };
            }
            return resolve(&s.rest, course, previous);
        }
        if selection.parse::<usize>().is_ok() {
            return ambiguous(&s, sample);
        }
    }
    // A cross-source topic may itself be a course name. Do not consume it as a filter.
    if dialogue::across(&raw) {
        return plan(text, previous, courses, pending, focus);
    }
    let selection = catalog.find(&raw, text);
    // A course word inside a known assignment title must not consume part
    // of that title. An exact whole-course request still binds as before.
    if let Some((topic, _)) = query::deadline_topic(text)
        && selection.as_ref().is_none_or(|s| s.label != topic)
    {
        return Plan {
            kind: "open".into(),
            query: text.into(),
            ..Plan::default()
        };
    }
    let Some(s) = selection else {
        if pending.is_empty()
            && previous.is_empty()
            && let Some(task) = natural_request(&query::query_text(text))
        {
            return plan(&task, "", &[], "", "");
        }
        return personalized(text, previous, courses, pending, focus, sample);
    };
    // Selecting an item from the displayed list still uses its stable ID.
    if s.rest.is_empty() && s.choices.len() == 1 && courses.iter().any(|c| c == s.choices[0]) {
        return personalized(s.choices[0], previous, courses, pending, focus, sample);
    }
    if !sample
        && let Ok(d) = crate::decisions::load()
        && let Some(name) = d.course(&s.label)
        && s.choices.contains(&name)
    {
        return resolve(&s.rest, name, previous);
    }
    if s.choices.len() > 1 {
        return ambiguous(&s, sample);
    }
    let p = resolve(&s.rest, s.choices[0], previous);
    if p.kind == "unsupported" && !s.rest.is_empty() && !ood::query(&s.rest, "open") {
        // Keep the original subject for questions in which the remaining
        // words alone don't establish the intent.
        return personalized(text, previous, courses, pending, focus, sample);
    }
    p
}

// Parse the intent independently of course words. Only rewrite a complete
// frame after isolating date expressions. Unknown literals remain mandatory.
fn natural_request(t: &str) -> Option<String> {
    if ood::query(t, "open") {
        return None;
    }
    static DATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"\b(?:hom nay|hom qua|ngay mai|mai|ngay kia|tuan nay|tuan toi|tuan sau|cuoi tuan|thu (?:[2-7]|hai|ba|tu|nam|sau|bay)|t[2-7](?: nay)?|chu nhat|sang|chieu|toi nay|toi mai|buoi toi|[0-9]{1,2}/[0-9]{1,2}(?:/[0-9]{4})?)\b"
    ).unwrap()
    });
    static PADDING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"\b(?:xem giup|cho xem|hoi nho|xem ho|cho hoi|giup minh|cho minh|tim giup|tui|minh|to|em|nhi|nhe|voi|nha|vay|luon|hoi ti|coi|xem|lumus oi|ban oi|cho xin|t|v|z|a|ha|day|nua|nhe ban)\b"
    ).unwrap()
    });
    let dates = DATE
        .find_iter(t)
        .map(|m| m.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let content = DATE.replace_all(t, " ");
    let core = PADDING
        .replace_all(&content, " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let core = core.trim_matches([',', ' ']);
    let core = core
        .strip_suffix(" khong")
        .or_else(|| core.strip_suffix(" k"))
        .unwrap_or(core);
    if matches!(
        core,
        "bai nhom nop chua"
            | "bai nhom da nop chua"
            | "bai nhom da gui chua"
            | "da nop bai nhom chua"
            | "da gui bai nhom chua"
            | "bai tap nhom nop chua"
    ) {
        return Some(format!("Bài nhóm đã nộp {dates}"));
    }
    let kind = match core {
        "phai len truong"
        | "co hoc"
        | "hoc"
        | "hoc dau"
        | "hoc gi"
        | "hoc mon gi"
        | "hoc mon nao"
        | "di hoc luc may gio"
        | "hoc o dau"
        | "hoc phong nao"
        | "hoc o phong nao"
        | "hoc o phong may"
        | "hoc luc nao"
        | "hoc may gio"
        | "may gio hoc"
        | "may gio vao hoc"
        | "hoc may tiet"
        | "co tiet"
        | "co buoi hoc"
        | "co lich"
        | "co ca hoc"
        | "lich"
        | "tkb"
        | "phong hoc"
        | "hoc ca may"
        | "hoc tu may gio"
        | "hoc o giang duong nao"
        | "co di hoc"
        | "lich hoc"
        | "co phai di hoc"
        | "co phai hoc"
        | "gio vao lop" => "lessons",
        "thi" | "thi o dau" | "thi ngay may" | "thi vao ngay nao" | "thi khi nao"
        | "thi luc nao" | "thi o phong nao" | "thi may gio" | "co thi" | "lich thi"
        | "khi nao thi" | "bao gio thi" | "thi luc may gio" | "co lich thi" | "thi phong nao"
        | "thi ca may" | "ngay thi" | "khi nao di thi" | "thi may h" | "thi gi" | "thi mon gi" => {
            "exams"
        }
        "bai nao nop roi"
        | "da nop bai nao"
        | "nop bai roi"
        | "bai nao da gui"
        | "da gui bai nao"
        | "gui xong bai nao"
        | "nhung bai da nop"
        | "bai da nop"
        | "nop bai nao roi"
        | "da nop nhung gi"
        | "da nop nhung bai nao"
        | "da nop gi"
        | "da nop chua"
        | "nop chua"
        | "nop roi chua"
        | "da nop bai chua" => "submitted",
        "bai nao dang lam do"
        | "bai nao lam do"
        | "dang lam do bai nao"
        | "bai nao dang do"
        | "co ban nhap"
        | "co nhap"
        | "co bai lam do"
        | "bai nao con o nhap"
        | "co bai nhap"
        | "con bai nhap"
        | "bai nhap"
        | "ban nhap"
        | "bai nao dang nhap" => "draft",
        "nhom con bai nao"
        | "co bai nhom"
        | "bai tap nhom"
        | "bai nhom"
        | "con bai nhom nao"
        | "co bai nao lam nhom" => "group",
        "can nop nhung gi" | "nop file gi" | "phai gui gi" | "can nop gi" | "nop gi"
        | "yeu cau nop bai" | "can gui gi" => "requirements",
        "co deadline nao sap toi"
        | "deadline nao sap toi"
        | "bai can lam"
        | "bai nao sap het han"
        | "con nhung bai nao"
        | "bai nao con thieu"
        | "con no bai gi"
        | "con no bai nao"
        | "con no gi"
        | "con gi phai nop"
        | "con bai nao"
        | "co bai nao"
        | "con bai gi"
        | "con bai nao phai nop"
        | "con bai nao chua nop"
        | "co deadline"
        | "deadline"
        | "con deadline nao"
        | "con deadline"
        | "bai tap"
        | "co bai tap"
        | "han nop"
        | "han nop la khi nao"
        | "bao gio den han"
        | "chua nop bai nao"
        | "chua nop bai gi" => "open",
        _ => conversational_intent(core)?,
    };
    Some(format!("{} {dates}", base(kind)))
}

// Restrict the statistical fallback to a short, closed set of request
// words. Unrecognized words may be a title and must remain search filters.
fn conversational_intent(core: &str) -> Option<&'static str> {
    const WORDS: &str = "con nao nhung gi may can phai lam khi bao gio o dau tai ca vao di phong luc buoi tiet mon lop hoc len lich thi bai tap viec nop han cho deadline no chua xong roi da gui dang do luu tam nhap ban nhom cung chung theo file tep dinh kem yeu cau co";
    if core.is_empty()
        || core.split_whitespace().count() > 9
        || !core
            .split_whitespace()
            .all(|w| WORDS.split_whitespace().any(|v| w == v))
    {
        return None;
    }
    let intent = faculty::intent(core)?;
    let supported = match intent {
        "lessons" => any(core, &["hoc", "lop", "tiet"]) && !has(core, "thi"),
        "exams" => has(core, "thi"),
        "draft" => any(core, &["nhap", "lam do", "luu tam"]),
        "submitted" => any(core, &["da", "roi", "nop xong"]) && any(core, &["nop", "gui"]),
        "group" => any(core, &["nhom", "lam chung"]),
        "requirements" => {
            any(core, &["nop", "gui", "tep", "file", "dinh kem", "yeu cau"]) && !has(core, "da")
        }
        "open" => any(core, &["bai", "viec", "deadline", "han nop", "chua nop"]),
        _ => false,
    };
    let compound = (has(core, "nhom") && any(core, &["da", "nhap", "yeu cau", "file", "tep"]))
        || (has(core, "thi") && any(core, &["bai", "nop"]))
        || (has(core, "chua") && has(core, "da"));
    (supported && !compound).then_some(intent)
}
