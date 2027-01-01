use super::{
    Act, Blank, Card, Kind, Reply, Thing, World, ask, available, flat, matching, question, read,
    refuse::{self, is},
    understand,
};
use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Timelike};

const YES: &str = "ừ ừm ờ ờm uh uhm uk ok oke okay okie oki yes yep đúng chuẩn phải được đc dc làm lưu chốt triển";
const NO: &str = "huỷ hủy bỏ khỏi đừng dừng dẹp đóng cancel stop kệ sai nhầm lộn";
const NOT: &str = "không ko k hông hong hổng";
// Words that go with either answer and decide nothing.
const EITHER: &str = "đi luôn lun nha nhé nhá giùm dùm giúp vậy rồi r như thế cứ mình tôi tui em t lumus bạn ơi cho với ạ á a ha nghen hen nữa cần muốn nó cái này đó ấy liền ngay lại hết chứ thì cũng để mốc ngày giờ phòng buổi lớp môn hạn ý thẻ lịch yêu cầu là";

// What the card would do, said again: "ừ nhắc đi", "xác nhận huỷ".
fn own(act: Act) -> &'static str {
    match act {
        Act::MoveLesson | Act::ChangeExam | Act::SetDue => "dời đổi chuyển sửa đặt",
        Act::CancelLesson | Act::Delete => "huỷ hủy bỏ nghỉ xoá xóa",
        Act::MarkDone => "tick tích đánh dấu xong",
        Act::MarkUndone => "bỏ tick tích đánh dấu xong",
        Act::RemindBefore => "nhắc báo",
        Act::AddTask => "thêm tạo ghi",
        Act::QuietHours => "tắt im lặng",
        _ => "mở tìm",
    }
}

// Some(true) agrees, Some(false) drops the card. Every word of the reply must fit.
fn verdict(words: &[String], act: Act) -> Option<bool> {
    let f = words.join(" ");
    let f = re!(
        r"đồng ý|dong y|chính xác|chinh xac|okela|xác nhận|xac nhan|áp dụng|ap dung|cứ để|cu de"
    )
    .replace_all(&f, "ok");
    let f = re!(r"^(?:vậy|vay|thế|the) (?:đi|di)$").replace_all(&f, "ok");
    let f =
        re!(r"để sau|de sau|bỏ qua|bo qua|như cũ|nhu cu|giữ nguyên|giu nguyen|để nguyên|de nguyen")
            .replace_all(&f, "cancel");
    let w: Vec<_> = f.split(' ').collect();
    // "Giữ nguyên phòng" is a detail.
    if w.windows(2)
        .any(|p| p[0] == "cancel" && is(p[1], "phòng giờ ngày"))
    {
        return None;
    }
    if act == Act::MoveLesson
        && w.windows(2)
            .any(|p| is(p[0], "buổi lần tuần hôm bữa") && is(p[1], "này đó ấy"))
    {
        return None;
    }
    let (mut yes, mut no, mut enough, mut named) = (false, false, false, false);
    for (i, &x) in w.iter().enumerate() {
        let next = w.get(i + 1).copied().unwrap_or_default();
        if x == "dung" {
            // Without marks "dung" is "đúng" in "đúng rồi" and "đừng" in "đừng làm".
            if is(next, "rồi r vậy thế đó ngày giờ phòng ý") {
                yes = true
            } else if next.is_empty() {
                return None;
            } else {
                no = true
            }
        } else if is(x, own(act)) && (yes || no || !is(x, NO)) {
            named = true
        } else if x == "có" || is(x, YES) {
            yes = true
        } else if is(x, NOT) {
            // "Được không" still asks.
            if next.is_empty() && yes {
                return None;
            }
            no = true
        } else if is(x, NO) {
            no = true
        } else if is(x, "thôi") || x == "thui" {
            enough = true
        } else if !is(x, EITHER) {
            return None;
        }
    }
    // "Mở luôn đi bạn" agrees; "đổi đi" may ask for something else.
    let plain = named && !matches!(act, Act::MoveLesson | Act::ChangeExam | Act::SetDue);
    match (yes, no, enough) {
        _ if w.len() > 13 => None,
        (_, true, _) | (false, _, true) => Some(false),
        (true, _, false) => Some(true),
        _ => plain.then_some(true),
    }
}

fn change(mut card: Card, picked: bool) -> Reply {
    if picked || card.blank != Some(Blank::Target) {
        card.blank = card.change_missing();
    }
    Reply::Change(card)
}

// Leaves out what the reply turns down: "không phải 9 giờ mà 10 giờ", "thứ tư chứ không phải thứ ba".
fn kept(words: &[String], f: &[String], stops: &[usize]) -> std::ops::Range<usize> {
    let all = 0..words.len();
    let Some(i) = (1..words.len()).find(|&i| is(&words[i - 1], NOT) && f[i] == "phai") else {
        return all;
    };
    let first = i - 1;
    let next = (i + 1..words.len()).find(|&k| f[k] == "ma" || stops.contains(&k));
    match next {
        Some(k) if first < 2 => k + (f[k] == "ma") as usize..words.len(),
        _ if first > 1 => 0..first - (f[first - 1] == "chu") as usize,
        _ => all,
    }
}

// A sentence that stands on its own, though a card is open: "mở lịch thi", "dời Lý qua thứ hai".
fn fresh(text: &str, words: &[String], f: &str, card: &Card, world: &World) -> Option<Reply> {
    if !refuse::acts(words) {
        return None;
    }
    let reply = understand(text, world);
    let requests = match &reply {
        Reply::Cards(r) => r,
        Reply::Ways(_) | Reply::Problem(_) => return Some(reply),
        _ => return None,
    };
    let again =
        re!(r"^(?:a|y|khong|nham|la|u|ok|oke|uh|thoi|phai|them (?:gio|ngay|luc)) ").is_match(f);
    let new = &requests[0][0];
    if requests.len() > 1 {
        return Some(reply);
    }
    // "Cái gia hạn thẻ xe" names a task; its verb asks for nothing.
    let title = matching::items(&f.split(' ').map(str::to_owned).collect::<Vec<_>>(), world).1;
    let own: Vec<_> = words
        .iter()
        .zip(title)
        .filter(|x| !x.1)
        .map(|x| x.0.clone())
        .collect();
    if again || !refuse::acts(&own) {
        return None;
    }
    let said = new.date.is_some()
        || new.time.is_some()
        || new.room.is_some()
        || new.minutes.is_some()
        || new.until.is_some();
    let sure: f32 = requests[0]
        .iter()
        .filter(|c| c.act == new.act)
        .map(|c| c.p)
        .sum();
    let whole = if new.act == card.act {
        match new.act {
            Act::AddTask => new.text.is_some(),
            _ => said && new.blank != Some(Blank::Target) && names(words, world),
        }
    } else {
        let back = re!(r"\b(?:hoan tac|undo|nhu cu|tra lai|quay lai|lay lai)\b").is_match(f);
        (new.blank.is_none() || matches!(new.act, Act::CancelLesson | Act::AddTask))
            && sure >= 0.5
            && (new.act != Act::Undo || back)
    };
    whole.then_some(reply)
}

fn names(words: &[String], world: &World) -> bool {
    let (f, _) = read::settle(words);
    matching::courses(&f, world).iter().any(|c| c.score > 0.65)
        || matching::items(&f, world).0.values().any(|&v| v > 0.3)
}

// Takes every new detail out of the reply and puts it on the card; the rest of the card stays.
fn overlay(f: &[String], spoken: &[String], card: &Card, world: &World) -> Option<Card> {
    use Act::*;
    let mut c = card.clone();
    let find = |id: &String| world.things.iter().find(|x| x.id == *id);
    let target = c.targets.first().and_then(find);
    let text = f.join(" ");
    let mut spoken = spoken.join(" ");
    let hide = |s: &mut String, r: std::ops::Range<usize>| {
        s.replace_range(r.clone(), &"|".repeat(r.len()))
    };
    let mut rest = text.clone();
    // Something was said about the card, even if it was so already.
    let mut heard = false;

    // For how long.
    if c.act == MoveLesson {
        let once = re!(
            r"\b(?:(?:chi|moi|rieng|dung) )*(?:(?:mot|1|dung mot) lan|(?:buoi|lan|tuan|hom|bua) (?:nay|do|ay)) (?:thoi|thui)\b|\b(?:chi|rieng|moi|dung) (?:(?:dung )?(?:mot|1) lan|(?:dung )?(?:buoi|lan|tuan|hom|bua) (?:nay|do|ay))\b"
        );
        let on = re!(
            r"\btu (?:(?:tuan|buoi|hom|bua) )?(?:nay|gio|sau|toi|do)(?: (?:tro|ve|di|sau|luon))*\b|\b(?:tat ca|ca|may|cac|nhung|hang|moi)(?: (?:cac|nhung))? (?:tuan|buoi|ky|ki|hoc ky)(?: (?:sau|toi|nua|luon|deu|cung|vay|nhu|hoc))*\b|\bve sau\b|\btro di\b|\bco dinh\b|\blau dai\b|^luon$"
        );
        if let Some(m) = once.find(&text).or(on.find(&text)) {
            c.lasting = !once.is_match(&text);
            heard = true;
            hide(&mut rest, m.range());
            hide(&mut spoken, m.range());
        }
    }
    // "Nghỉ luôn từ giờ": every later lesson of the course.
    if c.act == CancelLesson
        && let Some(t) = target
    {
        let on = re!(
            r"\b(?:tu (?:do|gio|nay|buoi (?:nay|do))|ve sau|tro di|tat ca|het (?:cac )?buoi)\b"
        )
        .is_match(&text);
        let one = re!(r"\b(?:mot|1|chi|dung) (?:mot |1 )?(?:buoi|lan|bua|hom)\b").is_match(&text);
        if on {
            let later = |x: &&Thing| {
                x.kind == Kind::Lesson
                    && x.course == t.course
                    && x.date >= t.date
                    && available(x, world)
            };
            c.targets = world
                .things
                .iter()
                .filter(later)
                .map(|x| x.id.clone())
                .collect();
        } else if one && c.targets.len() > 1 {
            c.targets.truncate(1)
        }
        if c.targets != card.targets {
            return Some(c);
        }
    }
    // "Ý là chưa xong ấy".
    if matches!(c.act, MarkDone | MarkUndone) {
        let open = re!(r"\bchua (?:xong|lam|nop)\b|\bbo (?:tick|tich|danh dau)\b").is_match(&text);
        if open || re!(r"\b(?:xong|nop|lam) roi\b|\bda (?:xong|lam|nop)\b").is_match(&text) {
            c.act = if open { MarkUndone } else { MarkDone }
        }
    }
    // How long before.
    if c.act == RemindBefore {
        let day = re!(r"\b(?:hom|ngay) truoc\b|\btruoc (?:mot |1 )?hom\b").is_match(&text);
        let bare = re!(r"^(?:truoc )?(\d{1,3})$").captures(&text);
        if let Some(v) = read::duration(&spoken, false).and_then(|v| u32::try_from(v).ok()) {
            c.minutes = Some(v)
        } else if day {
            c.minutes = Some(1440)
        } else if let Some(m) = bare {
            c.minutes = m[1].parse().ok()
        }
    }
    // Which one.
    let lessons = matches!(c.act, MoveLesson | CancelLesson | ChangeExam);
    let work = matches!(
        c.act,
        SetDue | MarkDone | MarkUndone | OpenSubmit | RemindBefore | Delete
    );
    let days = read::days(&rest, world.now.date());
    let course = matching::courses(f, world)
        .into_iter()
        .filter(|h| h.score > 0.65)
        .max_by(|a, b| (a.score + a.span.len() as f64).total_cmp(&(b.score + b.span.len() as f64)));
    let mut picked = false;
    let mut spent = false;
    if c.act == GetFiles {
        if let Some(hit) = &course {
            c.course = Some(hit.name.to_owned())
        }
    } else if lessons
        || c.act == RemindBefore
            && target.is_none_or(|t| matches!(t.kind, Kind::Lesson | Kind::Exam))
    {
        let label = re!(r"\b(?:(giua|cuoi) (?:ky|ki|hoc)|([gc])k|(van dap))\b").captures(&text);
        let label = label
            .and_then(|m| m.get(1).or(m.get(2)).or(m.get(3)))
            .map(|m| m.as_str()[..1].to_owned());
        let kind = match c.act {
            ChangeExam => Kind::Exam,
            RemindBefore if label.is_some() => Kind::Exam,
            RemindBefore => target.map_or(Kind::Lesson, |t| t.kind),
            _ => Kind::Lesson,
        };
        // "Buổi thứ năm cơ" is another lesson, unless the card already has a new day.
        let mine = re!(r"\b(?:buoi|ca|tiet|lop) (?:chieu |sang |toi |trua )?(?:thu|t\d|cn|chu nhat|ngay|hom|mai|mot|tuan)\b").is_match(&text)
            && c.date.is_none()
            && c.blank != Some(Blank::Date)
            && c.blank != Some(Blank::Change);
        let by_day = c.act == CancelLesson
            || c.act == RemindBefore
            || course.is_some()
            || mine
            || c.blank == Some(Blank::Target);
        let on = |x: &Thing| match days.first().filter(|_| by_day) {
            None => true,
            Some((r, d)) => {
                let weekday = d.len() == 1
                    && re!(r"^(?:thu |t\d|cn|chu nhat)").is_match(&text[r.clone()])
                    && !text[r.clone()].contains("tuan");
                d.contains(&x.date) || weekday && x.date.weekday() == d[0].weekday()
            }
        };
        let which = |x: &&Thing| {
            let name = course
                .as_ref()
                .map(|h| h.name)
                .or(target.map(|t| t.course.as_str()));
            x.kind == kind
                && available(x, world)
                && name.is_none_or(|n| x.course == n)
                && label.as_ref().is_none_or(|l| flat(&x.label).starts_with(l))
        };
        let near = |x: &&Thing| (target.is_none_or(|t| t.date != x.date), x.date, x.start);
        if course.is_some() || label.is_some() || !days.is_empty() && by_day {
            let all = || world.things.iter().filter(which);
            let hit = all().filter(|x| on(x)).min_by_key(near);
            spent = hit.is_some() && by_day;
            let other = || {
                (course.is_some() || label.is_some())
                    .then(|| all().min_by_key(near))
                    .flatten()
            };
            // Named by its day alone, there must be only one such lesson.
            let alone = || {
                let mut list = world
                    .things
                    .iter()
                    .filter(|x| x.kind == kind && available(x, world) && on(x));
                let first = list.next();
                first.filter(|_| list.next().is_none() && course.is_none() && target.is_none())
            };
            if let Some(x) = hit.or_else(other).or_else(alone) {
                c.targets = vec![x.id.clone()];
                picked = true;
            } else if c.act != RemindBefore {
                return None;
            }
        }
    } else if work {
        let scores = matching::items(f, world).0;
        let of = |x: &Thing| scores.get(x.id.as_str()).copied().unwrap_or_default();
        let fits = |x: &&Thing| match x.kind {
            Kind::Deadline => c.act != Delete,
            Kind::Task => c.act != OpenSubmit,
            _ => false,
        };
        let best = world
            .things
            .iter()
            .filter(fits)
            .max_by(|a, b| of(a).total_cmp(&of(b)));
        let hit = best.filter(|x| of(x) > 0.3).or_else(|| {
            if c.act == Delete {
                return None;
            }
            let name = course.as_ref()?.name;
            (world.things.iter()).find(|x| x.kind == Kind::Deadline && x.course == name && !x.done)
        });
        if let Some(x) = hit {
            c.targets = vec![x.id.clone()];
            picked = true;
        }
    }
    // The new day, room and time.
    let plans = matches!(c.act, MoveLesson | ChangeExam | SetDue | AddTask);
    let base = c.date.or(target.map(|t| t.date));
    heard |= picked || plans && !days.is_empty();
    if let Some((r, d)) = days.last() {
        if plans && !spent {
            // "Tuần sau cơ" keeps the weekday.
            let same = |x: &&NaiveDate| base.is_some_and(|c| c.weekday() == x.weekday());
            c.date = if d.len() == 1 {
                d.first()
            } else {
                d.iter().find(same)
            }
            .copied()
            .or(c.date);
            if c.act == MoveLesson
                && re!(r"\b(?:chi|rieng) (?:ngay|hom|thu)\b").is_match(&text)
                && target.is_some_and(|t| Some(t.date) == c.date)
            {
                (c.date, c.lasting) = (card.date, false)
            }
        }
        hide(&mut rest, r.clone());
        hide(&mut spoken, r.clone());
    } else if plans
        && let Some(n) = re!(r"^(?:la |hom |ngay )?(\d{1,2})$")
            .captures(&bare(&text))
            .and_then(|m| m[1].parse().ok())
    {
        // "26 nha" is the day when the card has a new day, and the hour when it has a new time.
        if let Some(d) = c.date.filter(|_| c.time.is_none()) {
            c.date = d.with_day(n).or(c.date)
        } else if let Some(t) = c.time.filter(|_| c.date.is_none()) {
            let n = if n < 12 && t.hour() >= 12 && n < 7 {
                n + 12
            } else {
                n
            };
            c.time = NaiveTime::from_hms_opt(n, 0, 0).or(c.time)
        }
    }
    if matches!(c.act, MoveLesson | ChangeExam) {
        let bare = re!(r"\bphong ([a-z]*\d+(?:-\d+)?[a-z]?)\b").captures(&rest);
        let bare = bare
            .and_then(|m| m.get(1))
            .map(|m| (m.range(), m.as_str().to_owned()));
        if let Some((r, name)) = read::rooms(&rest).pop().or(bare) {
            c.room = Some(read::room(&name));
            hide(&mut spoken, r);
        }
    }
    let shift = re!(r"\b(?:som|tre|muon|lui|len|xuong|them|day)\b").is_match(&spoken);
    let by = read::duration(&spoken, true).filter(|_| shift);
    if let Some(by) = by.filter(|_| plans && !re!(r"\d ?h\b").is_match(&spoken)) {
        // "Trễ hơn 30 phút" counts from the time on the card.
        if by % 1440 == 0 {
            c.date = base.and_then(|d| d.checked_add_signed(Duration::try_days(by / 1440)?));
        } else if let Some(t) = c.time.or(target.and_then(|t| t.start)) {
            c.time = Some(t + Duration::minutes(by));
        }
    } else if plans || c.act == QuietHours {
        let part = re!(r"\b(chieu|toi|dem)\b").is_match(&spoken);
        let times = read::clocks(&spoken);
        let said = |r: &std::ops::Range<usize>| &text[r.clone()];
        match times.as_slice() {
            [] => {}
            [(a, t), .., (b, u)] if c.act == QuietHours => {
                let (from, until) = read::night((*t, said(a)), Some((*u, said(b))));
                (c.time, c.until) = (Some(from), until);
            }
            [(r, t)] if c.act == QuietHours => {
                let from = c.time.unwrap_or_default();
                let morning =
                    from.hour() >= 18 && re!(r"\b(?:sang|mo|bat|bao lai)\b").is_match(&text);
                if morning || re!(r"\b(?:den|toi|qua) ?$").is_match(&spoken[..r.start]) {
                    let hour = from.hour().to_string();
                    c.until = read::night((from, &hour), Some((*t, said(r)))).1
                } else {
                    c.time = Some(read::night((*t, said(r)), c.until.map(|u| (u, "toi"))).0)
                }
            }
            [.., (_, t)] => {
                let late = part && *t < NaiveTime::from_hms_opt(12, 0, 0)?;
                c.time = Some(if late { *t + Duration::hours(12) } else { *t })
            }
        }
    }
    if c == *card && !heard {
        return None;
    }
    if picked || c.blank != Some(Blank::Target) {
        c.blank = c.change_missing();
    }
    Some(c)
}

// Without "nha", "đi", "cơ" at the end.
fn bare(f: &str) -> String {
    f.trim_end_matches(' ')
        .trim_end_matches(" co")
        .split(' ')
        .rev()
        .skip_while(|w| is(w, refuse::PARTICLES))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join(" ")
}

fn title(words: &[String]) -> String {
    let n = words
        .iter()
        .rposition(|w| !is(w, refuse::PARTICLES) && w != "cơ" && w != "ấy")
        .map_or(words.len(), |i| i + 1);
    words[..n].join(" ")
}

pub(super) fn refine(text: &str, card: &Card, world: &World) -> Reply {
    use Act::*;
    let (words, stops) = read::tokens(text);
    let f = read::settle(&words).0.join(" ");
    if f.is_empty() || question(&f) {
        return Reply::Nothing;
    }
    // The whole reply must agree. Anything that only might leaves the card waiting.
    let clean = |c: char| c.is_alphabetic() || c.is_whitespace() || ".!,".contains(c);
    match verdict(&words, card.act) {
        Some(true) if text.chars().all(clean) => return Reply::Accept,
        Some(false) => return Reply::Dismiss,
        _ => {}
    }
    if re!(r"\b(khong|ko|hong|a nhi|nhi|duoc chu|the nao|may gio vay|o dau|hom nao|ngay nao|gi|gi vay|bao nhieu)$|\b(?:co|con) .*\b(?:khong|k|ko|chua)(?: (?:ban|vay|v|ta|nhi|lumus|em|anh|chi))?$")
        .is_match(&f)
        || words.last().is_some_and(|w| w == "hả" || w == "ha" && words.len() > 1)
    {
        return Reply::Nothing;
    }
    // "Mai học phòng nào" is no name for the new task on the card.
    if ask::asks(text, world) {
        return Reply::Nothing;
    }
    let mut c = card.clone();
    if matches!(c.act, AddTask | GetFiles | FindNews)
        && let Some(m) = re!(r"^(?:(?:a|y la|khong|doi|sua|dat|lai) )*(?:(?:tieu de|ten viec|ten|noi dung|chu de)(?: lai)?(?: (?:la|thanh))?|ghi (?:lai )?(?:la|thanh)) (.+)$").captures(&f)
    {
        c.text = Some(title(&words[words.len() - m[1].split(' ').count()..]));
        return Reply::Change(c);
    }
    // "Sinh nhật Khánh chứ không phải Khoa" changes that one word.
    if let Some(old) = &c.text
        && let Some(i) = (1..words.len().saturating_sub(2)).find(|&i| {
            f.split(' ').nth(i) == Some("chu")
                && is(&words[i + 1], NOT)
                && flat(&words[i + 2]) == "phai"
        })
        && let Some(gone) = words.get(i + 3)
        && let Some(at) = old.split(' ').position(|w| flat(w) == flat(gone))
    {
        let new: Vec<_> = (old.split(' ').enumerate())
            .map(|(k, w)| if k == at { words[i - 1].as_str() } else { w })
            .collect();
        c.text = Some(new.join(" "));
        return Reply::Change(c);
    }
    // "Chương 4 cơ" changes the number in "Slide chương 3".
    if let Some(old) = &c.text
        && let Some(m) = re!(r"^(?:(?:a|y la|khong|la|cua) )*([a-z]+ )(\d+)$").captures(&bare(&f))
        && let Some(at) = flat(old)
            .find(&m[1])
            .filter(|_| flat(old).chars().count() == old.chars().count())
    {
        let at = flat(old)[..at + m[1].len()].chars().count();
        let (head, tail): (String, String) = (
            old.chars().take(at).collect(),
            old.chars().skip(at).collect(),
        );
        if tail.starts_with(|c: char| c.is_ascii_digit()) {
            c.text = Some(format!(
                "{head}{}{}",
                &m[2],
                tail.trim_start_matches(|c: char| c.is_ascii_digit())
            ));
            return Reply::Change(c);
        }
    }
    if let Some(reply) = fresh(text, &words, &f, card, world) {
        return reply;
    }
    let keep = kept(&words, &read::settle(&words).0, &stops);
    let words = words[keep].to_vec();
    let (plain, clock) = read::settle(&words);
    let f = plain.join(" ");
    if matches!(c.act, MoveLesson | ChangeExam)
        && let Some(m) =
            re!(r"\b(?:giu(?: nguyen)? (phong|gio|ngay)|(phong|gio|ngay) (?:cu|khac))\b")
                .captures(&f)
    {
        match m.get(1).or(m.get(2)).map(|m| m.as_str()) {
            Some("phong") => c.room = None,
            Some("gio") => c.time = None,
            _ => c.date = None,
        }
        // "Giữ giờ cũ, chỉ đổi phòng F201".
        let from = f[..m.get(0).unwrap().end()].split(' ').count();
        let more = (from < plain.len())
            .then(|| overlay(&plain[from..], &clock[from..], &c, world))
            .flatten();
        return change(more.unwrap_or(c), false);
    }
    if words.len() < 14
        && let Some(c) = overlay(&plain, &clock, card, world)
    {
        return Reply::Change(c);
    }
    // "Khoan, đừng huỷ", "bỏ đi bạn ơi, mình coi nhầm": nothing new, only no.
    let refused = matches!(
        refuse::listen(words.clone(), vec![], world),
        refuse::Said::Refused
    );
    let no = re!(
        r"^(?:(?:ay|a|ma|khoan|khong|k|ko|hong|chua) )*(?:thoi|bo qua|bo di|huy yeu cau|dep|khoi|ke|dung (?:lam|luu|doi|bo|huy|tick|nhac))\b"
    );
    if f != "dung" && refused
        || no.is_match(&f)
        || re!(r"\b(?:giu|de) (?:nguyen|nhu cu)\b").is_match(&f)
    {
        return Reply::Dismiss;
    }
    // Whatever else is said while a new task is open is its name.
    let from = re!(r"^(?:(?:a|y (?:minh |em |t )?la|khong(?: phai)?|nham|phai la|la) )+")
        .find(&f)
        .map_or(0, |m| m.as_str().split_whitespace().count());
    if (c.act == AddTask || c.act == FindNews && from > 0)
        && !refuse::acts(&words)
        && !(c.act == AddTask && read::detail(&f, world.now.date()))
        && !re!(r"\b(?:de|khoan|cho|xem|ok|u|duoc|thoi|xong)\b").is_match(&f)
        && plain[from..].join(" ").chars().any(char::is_alphabetic)
    {
        let from = from
            + if c.act == FindNews {
                re!(r"^(?:tin|thong bao|bai)(?: ve)? ")
                    .find(&plain[from..].join(" "))
                    .map_or(0, |m| m.as_str().split_whitespace().count())
            } else {
                0
            };
        c.text = Some(title(&words[from..]));
        return Reply::Change(c);
    }
    Reply::Nothing
}
