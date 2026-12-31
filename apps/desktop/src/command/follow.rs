use super::{
    Act, Blank, Card, Kind, Reply, World, available, flat, matching, question, read, understand,
};
use chrono::Datelike;

fn change(mut card: Card, filled: Blank) -> Reply {
    if card.blank == Some(filled)
        || card.blank == Some(Blank::Change) && matches!(filled, Blank::Time | Blank::Date)
    {
        card.blank = card.change_missing();
    }
    Reply::Change(card)
}

pub(super) fn refine(text: &str, card: &Card, world: &World) -> Reply {
    use Act::*;
    let (words, _) = read::tokens(text);
    let raw = words.join(" ");
    let f = flat(&raw);
    if f.is_empty()
        || question(&f)
        || re!(r"\b(khong|ko|hong|ha|a nhi|nhi|duoc chu|hay khong|the nao|may gio vay|o dau|hom nao|ngay nao|gi|gi vay|bao nhieu|phai ko)$")
            .is_match(&f)
            && f != "khong"
    {
        return Reply::Nothing;
    }
    // Confirmation must consume the entire reply. Even a short question leaves the card pending.
    if matches!(
        raw.as_str(),
        "ừ" | "u"
            | "ừm"
            | "um"
            | "ok"
            | "okay"
            | "đồng ý"
            | "dong y"
            | "đúng rồi"
            | "dung roi"
            | "làm đi"
            | "lam di"
            | "được"
            | "duoc"
    ) && text
        .chars()
        .all(|c| c.is_alphabetic() || c.is_whitespace() || ".!,".contains(c))
    {
        return Reply::Accept;
    }
    if matches!(
        f.as_str(),
        "thoi"
            | "huy"
            | "khong can nua"
            | "bo di"
            | "khong"
            | "thoi bo di"
            | "khoi"
            | "huy di"
            | "khong can"
            | "thoi khoi"
    ) {
        return Reply::Dismiss;
    }
    let detail =
        re!(r"^(?:(?:a|y la|y minh la|khong|khong phai|nham|phai la|la) )+").replace(&f, "");
    let detail = re!(r"(?: (?:co|nha|nhe|moi dung|kia co))+$").replace(&detail, "");
    let s = detail.as_ref();
    let mut c = card.clone();
    if c.act == MoveLesson {
        let lasting = match s {
            "tu tuan nay luon" | "tu tuan nay" | "tu nay" | "tu nay luon" | "tu gio"
            | "tu buoi nay" | "tu buoi nay tro di" | "tu gio tro di" | "tu nay tro di"
            | "hang tuan" | "moi tuan" | "ve sau" | "luon" => Some(true),
            "buoi nay thoi" | "chi buoi nay" | "chi buoi nay thoi" | "lan nay thoi"
            | "mot lan thoi" | "tuan nay thoi" | "chi lan nay" | "chi mot lan" => Some(false),
            _ => None,
        };
        if let Some(lasting) = lasting {
            c.lasting = lasting;
            return Reply::Change(c);
        }
    }
    if matches!(c.act, AddTask | GetFiles | FindNews)
        && let Some(m) =
            re!(r"^(?:tieu de|dat ten|ten viec|ten|noi dung|chu de)(?: la)? (.+)$").captures(s)
    {
        let n = m[1].split_whitespace().count();
        let offset = f[..f.find(s).unwrap_or(0)].split_whitespace().count()
            + s.split_whitespace().count()
            - n;
        c.text = Some(words[offset..offset + n].join(" "));
        return Reply::Change(c);
    }
    let schedule = matches!(c.act, MoveLesson | ChangeExam | SetDue | AddTask);
    let time = s
        .strip_prefix("luc ")
        .or_else(|| s.strip_prefix("den "))
        .unwrap_or(s);
    if c.act == RemindBefore {
        let span = s.strip_prefix("truoc ").unwrap_or(s);
        if let Some(v) = read::minutes(span) {
            c.minutes = Some(v);
            return change(c, Blank::Time);
        }
    }
    if (schedule || c.act == QuietHours)
        && let [(r, v)] = read::clocks(time).as_slice()
        && r.len() == time.len()
    {
        if c.act == QuietHours && s.starts_with("den ") {
            c.until = Some(*v)
        } else {
            c.time = Some(*v)
        }
        return change(c, Blank::Time);
    }
    if matches!(c.act, MoveLesson | ChangeExam) {
        let room = s.strip_prefix("phong ").unwrap_or(s);
        if s == "phong khac" {
            c.room = None;
            if c.blank.is_none() {
                c.blank = c.change_missing()
            }
            return Reply::Change(c);
        }
        if re!(format!("^{}$", read::ROOM)).is_match(room)
            || s.starts_with("phong ") && re!(r"^[a-z]*\d+[a-z]?$").is_match(room)
        {
            c.room = Some(room.to_owned());
            return change(c, Blank::Change);
        }
    }
    let target = c
        .targets
        .first()
        .and_then(|id| world.things.iter().find(|x| x.id == *id));
    let day = s
        .strip_prefix("buoi ")
        .or_else(|| s.strip_prefix("ca "))
        .unwrap_or(s);
    if (schedule || c.act == CancelLesson)
        && let [(r, dates)] = read::days(day, world.now.date()).as_slice()
        && r.len() == day.len()
        && dates.len() == 1
    {
        let date = dates[0];
        let destination = c.date.is_some()
            || matches!(c.blank, Some(Blank::Date | Blank::Change))
            || matches!(c.act, SetDue | AddTask);
        if !destination && (s != day || c.act == CancelLesson || c.blank == Some(Blank::Target)) {
            let weekday = re!(r"^(?:thu |t\d|cn|chu nhat)").is_match(day) && !day.contains("tuan");
            let mut candidates: Vec<_> = world
                .things
                .iter()
                .filter(|x| {
                    x.kind
                        == if c.act == ChangeExam {
                            Kind::Exam
                        } else {
                            Kind::Lesson
                        }
                        && available(x, world)
                        && (x.date == date || weekday && x.date.weekday() == date.weekday())
                })
                .collect();
            candidates
                .sort_by_key(|x| (target.is_none_or(|t| t.course != x.course), x.date, x.start));
            if let Some(x) = candidates.first()
                && (candidates.len() == 1 || target.is_some_and(|t| t.course == x.course))
            {
                c.targets = vec![x.id.clone()];
                return change(c, Blank::Target);
            }
            return Reply::Nothing;
        }
        if schedule {
            c.date = Some(date);
            return change(c, Blank::Date);
        }
    }
    let course = re!(r"^(?:(?:mon|buoi|lop|ca|hoc phan) )+").replace(s, "");
    let names: Vec<_> = course.split_whitespace().map(str::to_owned).collect();
    if matches!(
        c.act,
        MoveLesson
            | CancelLesson
            | ChangeExam
            | GetFiles
            | RemindBefore
            | OpenSubmit
            | SetDue
            | MarkDone
            | MarkUndone
    ) && let Some(hit) = matching::courses(&names, world)
        .into_iter()
        .filter(|h| h.span.len() == names.len())
        .max_by(|a, b| a.score.total_cmp(&b.score))
    {
        if c.act == GetFiles {
            c.course = Some(hit.name.to_string());
        } else {
            let kind = match c.act {
                ChangeExam => Kind::Exam,
                SetDue | OpenSubmit | MarkDone | MarkUndone => Kind::Deadline,
                RemindBefore => target.map_or(Kind::Lesson, |t| t.kind),
                _ => Kind::Lesson,
            };
            let candidate = world
                .things
                .iter()
                .filter(|x| x.kind == kind && x.course == hit.name && available(x, world))
                .min_by_key(|x| (target.is_none_or(|t| t.date != x.date), x.date, x.start));
            let Some(x) = candidate else {
                return Reply::Nothing;
            };
            c.targets = vec![x.id.clone()];
        }
        return change(c, Blank::Target);
    }
    let request = re!(
        r"\b(mo|them|tao|doi|chuyen|xoa|huy|nghi|nhac|luu|dat|ghi|note|cap nhat|danh dau|bat|tat|tim|lay|tai|hoan tac|kiem tra|lich|hen|chot|xong|im lang|hoan|add|undo|hien|vao|xem|an|dung|khoi|mai|hom nay|thu [2-7]|\d+h)\b"
    );
    if c.act == AddTask
        && !request.is_match(s)
        && !re!(r"^(?:ok|u|dong y|dung roi|lam di|duoc|thoi)\b").is_match(&f)
        && s.chars().any(char::is_alphabetic)
    {
        let first = f[..f.find(s).unwrap_or(0)].split_whitespace().count();
        c.text = Some(words[first..first + s.split_whitespace().count()].join(" "));
        return Reply::Change(c);
    }
    understand(text, world)
}
