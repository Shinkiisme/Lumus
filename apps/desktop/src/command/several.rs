// "Mai nghỉ hết mấy lớp, trừ Toán": one change for many things. The words say which kind, whose,
// when and which not; every filter works alone, and one that is not understood gives up, because
// a card with the wrong things on it is worse than none.
use super::{
    Act, Card, Kind, Thing, World, available, flat, matching,
    model::Tags,
    read::{self, Mention},
    refuse,
};
use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Timelike, Weekday};
use std::ops::Range;

#[derive(Clone, Copy, PartialEq)]
enum Do {
    Remind,
    Undone,
    Off,
    Change,
    Done,
}

// Words of a title that say nothing about which one.
const PLAIN: &str = "ky moi tin rieng lai het luc bai tap viec lam nop hoc buoi ca cai mon lop tuan ngay di ve cho va voi lai mai toi sang chieu trua giup gium minh nha het may cac nhung rieng nao thi han deadline gio truoc sau qua vao len xuong mot hai ba bon nam cua o la co khong nay do con da xong chua lich hom moi dau cuoi nghi doi xoa huy bo nhac tat ca toan them lan luot trong cung";

struct Text<'a> {
    // As typed, and without marks with "sang" the direction told from "sáng" the morning.
    words: &'a [String],
    f: &'a [String],
    stops: &'a [usize],
    days: Vec<Mention<Vec<NaiveDate>>>,
    times: Vec<Mention<NaiveTime>>,
    rooms: Vec<Mention<String>>,
}

#[derive(Default)]
struct Filter<'a> {
    kinds: Vec<Kind>,
    // Works and tasks whose title has the words said.
    named: Vec<&'a str>,
    courses: Vec<&'a str>,
    days: Option<Vec<NaiveDate>>,
    from: Option<NaiveDate>,
    until: Option<NaiveDate>,
    part: Option<Range<u32>>,
    // Not before, before, or exactly at this hour.
    clock: Vec<(char, NaiveTime)>,
    rooms: Vec<String>,
    // "Mấy buổi Toán thứ năm": every Thursday.
    weekdays: Vec<Weekday>,
    // Whether an hour is set.
    timed: Option<bool>,
    // "Giữa kỳ" or "cuối kỳ", without marks.
    term: Option<&'static str>,
}

impl Filter<'_> {
    fn says(&self) -> bool {
        self.whose() || self.when() || !self.kinds.is_empty() || !self.rooms.is_empty()
    }
    fn whose(&self) -> bool {
        !self.named.is_empty() || !self.courses.is_empty()
    }
    fn when(&self) -> bool {
        self.days.is_some()
            || self.from.is_some()
            || self.until.is_some()
            || self.part.is_some()
            || !self.clock.is_empty()
            || !self.weekdays.is_empty()
            || self.timed.is_some()
    }
    fn has(&self, x: &Thing) -> bool {
        let named = self.named.contains(&x.id.as_str());
        let course = self.courses.contains(&x.course.as_str());
        let hour = x.start.map(|t| t.hour());
        let timed = |t: NaiveTime| (t.hour(), t.minute()) != (23, 59);
        (!self.whose() || named || course)
            && (self.kinds.is_empty() || self.kinds.contains(&x.kind))
            && (self.weekdays.is_empty() || self.weekdays.contains(&x.date.weekday()))
            && (self.term).is_none_or(|t| x.kind != Kind::Exam || flat(&x.label).contains(t))
            && self
                .timed
                .is_none_or(|yes| x.start.is_some_and(timed) == yes)
            && self.days.as_ref().is_none_or(|d| d.contains(&x.date))
            && self.from.is_none_or(|d| x.date >= d)
            && self.until.is_none_or(|d| x.date <= d)
            && (self.part.as_ref()).is_none_or(|p| hour.is_some_and(|h| p.contains(&h)))
            && self.clock.iter().all(|(how, t)| {
                x.start.is_some_and(|s| match how {
                    '>' => s >= *t,
                    '<' => s < *t,
                    _ => s == *t,
                })
            })
            && (self.rooms.is_empty()
                || self.rooms.iter().any(|r| {
                    let bare = |s: &str| flat(s).replace([' ', '-'], "");
                    bare(&x.room).contains(&bare(r))
                }))
    }
}

fn inside(r: &Range<usize>, of: &Range<usize>) -> bool {
    of.start <= r.start && r.end <= of.end
}

impl Text<'_> {
    fn at(&self, i: usize) -> &str {
        self.f.get(i).map_or("", String::as_str)
    }
    fn before(&self, i: usize) -> &str {
        i.checked_sub(1).map_or("", |i| self.at(i))
    }
    fn said(&self, r: Range<usize>) -> String {
        self.f[r].join(" ")
    }
    // What the words in `r` leave over. `new` are places that say the change, not which things.
    // `other` is the part that says which ones not.
    fn filter<'a>(
        &self,
        r: Range<usize>,
        new: &[Range<usize>],
        world: &World<'a>,
        other: bool,
    ) -> Filter<'a> {
        let mut filter = Filter::default();
        let text = self.said(r.clone());
        let mut kind = |k, yes: bool| {
            if yes {
                filter.kinds.push(k)
            }
        };
        let exam = (r.clone()).any(|i| {
            self.words[i] == "thi"
                && (re!(r"^(?:mon|buoi|ky|lich|bai|ca|cai|may|hai|cac|moi|gio)$")
                    .is_match(self.before(i))
                    || self.words != self.f && !stops_verb(self.before(i))
                    || re!(r"^(?:mon|giua|cuoi)$").is_match(self.at(i + 1)))
        });
        kind(Kind::Exam, exam || re!(r"\bkiem tra\b").is_match(&text));
        kind(
            Kind::Lesson,
            re!(r"\b(?:lop|tiet|(?:mon|buoi|gio|ca) hoc|ly thuyet)\b").is_match(&text),
        );
        kind(
            Kind::Deadline,
            re!(r"\b(?:deadline|dl|han nop|(?:cai|may|cac|moi) han|bai|btvn)\b").is_match(&text)
                && !re!(r"\bbai (?:thi|kiem tra)\b").is_match(&text),
        );
        kind(
            Kind::Task,
            re!(r"\bviec\b|\bca nhan\b|\b(?:cua|lich) rieng\b").is_match(&text),
        );
        filter.term = if re!(r"\bgiua k[yi]\b|\bgk\b").is_match(&text) {
            Some("giua ky")
        } else if re!(r"\bcuoi k[yi]\b|\bck\b").is_match(&text) {
            Some("cuoi ky")
        } else {
            None
        };
        let free = |i: usize| {
            !new.iter().any(|x| x.contains(&i))
                && !self.days.iter().any(|x| x.0.contains(&i))
                && !self.times.iter().any(|x| x.0.contains(&i))
        };
        let mut known = matching::courses(self.f, world);
        known.retain(|c| c.score > 0.45 && inside(&c.span, &r) && c.span.clone().all(free));
        let best: Vec<_> = known.iter().map(|c| (c.span.clone(), c.score)).collect();
        known.retain(|c| {
            !(best.iter())
                .any(|(s, q)| s.start < c.span.end && c.span.start < s.end && *q > c.score + 0.12)
        });
        let mut runs = self.titles(r.clone(), &free, world);
        // "Giải tích" is the course, though "Ôn giải tích" has it; "họp nhóm thuế" is that task.
        runs.retain(|(run, _)| !known.iter().any(|c| inside(run, &c.span)));
        known.retain(|c| !runs.iter().any(|(run, _)| inside(&c.span, run)));
        // "Quiz ngân hàng": the course beside a title says whose quiz it is.
        for (run, ids) in &mut runs {
            let beside = |c: &matching::Course| c.span.start == run.end || c.span.end == run.start;
            let Some(k) = known.iter().position(beside) else {
                continue;
            };
            let whose = |id: &&str| {
                (world.things.iter()).any(|x| x.id == **id && x.course == known[k].name)
            };
            if ids.iter().any(whose) {
                ids.retain(|id| whose(id));
                known.remove(k);
            }
        }
        filter.named = runs.into_iter().flat_map(|x| x.1).collect();
        filter.courses = known.iter().map(|c| c.name).collect();
        let lesson = re!(r"\b(?:buoi|ca|gio)\b").is_match(&text);
        if lesson && !filter.courses.is_empty() && filter.kinds.is_empty() {
            filter.kinds.push(Kind::Lesson)
        }
        filter.timed = if re!(r"\b(?:khong|chua|k|ko) (?:co |ghi |dat )*gio\b").is_match(&text) {
            Some(false)
        } else if re!(r"\bco (?:ghi |dat )?gio\b").is_match(&text) {
            Some(true)
        } else {
            None
        };

        let (mut single, mut long): (Vec<NaiveDate>, Vec<NaiveDate>) = (vec![], vec![]);
        let here: Vec<_> = (self.days.iter())
            .filter(|(d, _)| inside(d, &r) && !new.contains(d))
            .collect();
        let today = world.now.date();
        let onward = re!(r"\btu (?:gio|nay|bay gio|hom nay)\b").is_match(&text);
        if onward {
            filter.from = Some(today)
        }
        let month = re!(r"\b(?:het|cuoi) thang(?: nay)?\b").is_match(&text);
        if month {
            let next = today
                .with_day(1)
                .and_then(|d| d.checked_add_months(chrono::Months::new(1)));
            filter.until = next.and_then(|d| d.pred_opt())
        }
        // "Từ 22 tới 28", "tuần 22-28".
        let numbers = re!(
            r"\b(?:tuan|tu|ngay|hom) (?:tu |ngay |thu hai )*(\d{1,2})(?: thang \d+)?(?: (?:den|toi|het|ngay))* (\d{1,2})\b(?: (gio|h|phut|tieng|thang))?"
        )
        .captures(&text)
        .filter(|m| m.get(3).is_none_or(|u| u.as_str() == "thang"));
        let mut ranged = false;
        if let Some(m) = numbers {
            let near = |day: u32| (today.iter_days().take(62)).find(|d| Some(d.day()) == Some(day));
            if let (Some(from), Some(to)) = (
                m[1].parse().ok().and_then(near),
                m[2].parse().ok().and_then(near),
            ) && from <= to
            {
                (filter.from, filter.until) = (Some(from), Some(to));
                ranged = true
            }
        }
        for (d, dates) in here.iter().filter(|x| !ranged || x.1.len() > 1) {
            let (Some(first), Some(last)) = (dates.first(), dates.last()) else {
                continue;
            };
            let word = self.before(d.start);
            // "Lớp tối tuần sau" is an evening, not "tới tuần sau".
            let evening = d.start > 0 && self.words[d.start - 1] == "tối"
                || word == "toi"
                    && d.start > 1
                    && matches!(self.at(d.start - 2), "lop" | "buoi" | "ca" | "tiet");
            let to = matches!(word, "toi" | "den" | "het") && !evening;
            let bare = re!(r"^(?:thu \w+|t\d|cn|chu nhat)$").is_match(&self.said(d.clone()));
            if word == "tu" || word == "sau" && !to {
                let after = i64::from(word == "sau");
                let edge = if word == "sau" { last } else { first };
                filter.from = Some(*edge + Duration::days(after))
            } else if word == "truoc" {
                filter.until = Some(*first - Duration::days(1))
            } else if to {
                filter.until = Some(*last)
            } else if bare && (other || !filter.courses.is_empty()) {
                filter.weekdays.push(first.weekday())
            } else if dates.len() > 2 {
                long.extend(dates)
            } else {
                single.extend(dates)
            }
        }
        // "Tuần sau, thứ ba": that day of that week.
        if !single.is_empty() && !long.is_empty() {
            let both: Vec<_> = (long.iter())
                .filter(|d| single.iter().any(|s| s.weekday() == d.weekday()))
                .copied()
                .collect();
            single = if both.is_empty() {
                [single, long].concat()
            } else {
                both
            }
        } else {
            single.extend(long)
        }
        if !single.is_empty() {
            filter.days = Some(single)
        }
        filter.part = r.clone().find_map(|i| {
            let marked = matches!(self.words[i].as_str(), "sáng" | "trưa" | "chiều" | "tối");
            let plain = re!(r"^(?:lop|buoi|ca|viec|tiet|hoc)$").is_match(self.before(i))
                && matches!(self.words[i].as_str(), "sang" | "trua" | "chieu" | "toi");
            let plain = plain
                || re!(r"^(?:sang|trua|chieu|toi) (?:nao|nay|mai|thu|cn)\b")
                    .is_match(&self.said(i..(i + 2).min(r.end)))
                    && self.words[i] == self.f[i];
            let clock = self.times.iter().any(|x| x.0.contains(&i));
            let gone = new.iter().any(|x| x.contains(&i) || x.start == i + 1);
            if !(marked || plain) || clock || gone {
                return None;
            }
            Some(match flat(&self.words[i]).as_str() {
                "sang" => 0..12,
                "trua" => 10..14,
                "chieu" => 12..18,
                _ => 17..24,
            })
        });
        for (at, t) in &self.times {
            if inside(at, &r) && !new.contains(at) {
                let how = match self.before(at.start) {
                    "truoc" => '<',
                    "tu" | "sau" => '>',
                    _ if re!(r"^tro (?:di|len)").is_match(&self.said(at.end..r.end)) => '>',
                    _ => '=',
                };
                filter.clock.push((how, *t))
            }
        }
        for (at, room) in &self.rooms {
            if inside(at, &r) && !new.contains(at) {
                filter.rooms.push(room.clone())
            }
        }
        filter
    }
    // Works and tasks with these words in their title, the longest run of words first.
    fn titles<'a>(
        &self,
        r: Range<usize>,
        free: &dyn Fn(usize) -> bool,
        world: &World<'a>,
    ) -> Vec<(Range<usize>, Vec<&'a str>)> {
        let mut runs = vec![];
        let titles: Vec<_> = (world.things.iter())
            .filter(|x| matches!(x.kind, Kind::Deadline | Kind::Task))
            .map(|x| (x, read::tokens(&flat(&x.name)).0))
            .collect();
        let mut i = r.start;
        while i < r.end {
            let run = (i + 1..=r.end.min(i + 8)).rev().find(|&j| {
                let words = &self.f[i..j];
                let telling = words
                    .iter()
                    .any(|w| w.len() > 1 && !PLAIN.split(' ').any(|p| p == w));
                (i..j).all(free)
                    && !self.stops.iter().any(|s| i < *s && *s < j)
                    && (telling || j - i > 1 && words.iter().any(|w| w == "ca" || w == "lam"))
                    && (titles.iter()).any(|(_, t)| t.windows(j - i).any(|t| t == words))
            });
            let Some(j) = run else {
                i += 1;
                continue;
            };
            let words = &self.f[i..j];
            let has = |t: &&(&'a Thing, Vec<String>)| t.1.windows(j - i).any(|t| t == words);
            runs.push((
                i..j,
                titles.iter().filter(has).map(|t| t.0.id.as_str()).collect(),
            ));
            i = j
        }
        runs
    }
    // The part that says which ones not: "trừ Toán", "riêng thứ bảy vẫn học".
    fn except(&self) -> Option<Range<usize>> {
        let n = self.f.len();
        let ends = |i: usize| self.stops.iter().copied().find(|s| *s > i).unwrap_or(n);
        for i in 1..n {
            let two = [self.at(i), self.at(i + 1)];
            let start = match two {
                ["ngoai", "tru"] | ["khong" | "khoi", "tinh" | "ke"] | ["dung", "dung"] => i + 2,
                ["tru", _] | ["khoi", "nhac" | "doi" | "xoa"] => i + 1,
                _ if self.words[i] == "chừa" => i + 1,
                _ => continue,
            };
            let start = start + usize::from(matches!(self.at(start), "ra" | "moi" | "cai"));
            return (start < n).then(|| start..ends(start));
        }
        let begins = |i: usize| {
            self.stops.contains(&i) || matches!(self.at(i), "nhung" | "rieng" | "chu" | "con")
        };
        (1..n).find_map(|i| {
            let r = i..ends(i);
            let kept = re!(
                r"\bvan (?:di|hoc|de|giu|lam|con|cu)\b|\bde (?:nguyen|yen)\b|\bgiu (?:lai|nguyen)$|\bthi (?:thoi|khoi|dung)\b|\bkhoi (?:nhac|doi|xoa)?$|\bchua (?:lam|xong|nop)\b"
            );
            (begins(i) && r.len() > 1 && kept.is_match(&self.said(r.clone()))).then_some(r)
        })
    }
}
fn stops_verb(w: &str) -> bool {
    matches!(w, "" | "xong" | "nao" | "roi")
}

pub(super) fn several(
    words: &[String],
    stops: &[usize],
    world: &World,
    tags: &Tags,
) -> Option<Card> {
    let (f, clock) = read::settle(words);
    let (text, mut pos) = (f.join(" "), vec![]);
    let mut p = 0;
    for w in &f {
        pos.push(p);
        p += w.len() + 1
    }
    let tokens = |r: Range<usize>| {
        pos.partition_point(|&p| p < r.start)..pos.partition_point(|&p| p < r.end)
    };
    let stops: Vec<_> = stops.iter().copied().filter(|&s| s < f.len()).collect();
    let mut name = vec![false; f.len()];
    for c in matching::courses(&f, world)
        .iter()
        .filter(|c| c.score > 0.8)
    {
        name[c.span.clone()].fill(true)
    }
    let word = |i: usize, list: &str| !name[i] && refuse::is(&words[i], list);
    let each = re!(r"\b(?:lop|mon|bai|viec|ca|buoi|deadline|cai|tiet) nao\b").is_match(&text);
    let next = |i: usize| f.get(i + 1).map_or("", String::as_str);
    let all = (0..f.len()).any(|i| {
        word(i, "mấy các những sạch ráo mọi mỗi") && !matches!(next(i), "gio" | "tiet")
            || word(i, "hết") && !matches!(next(i), "han" | "thang" | "tuan" | "roi" | "tien")
    }) || re!(r"\b(?:tat ca|toan bo|moi (?:ca|mon|lop|buoi|bai|viec|tiet|deadline)|nguyen (?:ngay|tuan)|ca (?:hai|ba|bon|ngay|tuan))\b")
        .is_match(&text);
    let count =
        re!(r"\b(hai|ba|bon|nam|[2-9]) (?:cai|mon|lop|buoi|ca|bai|deadline|viec|tiet|ky|ngay)\b")
            .captures_iter(&text)
            .find(|m| !text[..m.get(0).unwrap().start()].ends_with("thu "));
    // Things that are compared with each other, or a day counted for each: not read here.
    if re!(r"\b(?:trung|dung (?:gio|lich)|cung tuan|tuan (?:do|ay)|hom (?:do|ay)|dai (?:hon|qua)|cua moi mon|moi mon (?:mot|nghi)|dung ngay|bat lai|chia|xep|mot trong|ma sao)\b|\btuan \d (?:lop|mon|bai|cac|may)\b")
        .is_match(&text)
        || words.last().is_some_and(|w| w == "hả" || w == "hở")
    {
        return None;
    }
    let days: Vec<_> = (read::days(&text, world.now.date()).into_iter())
        .map(|(r, v)| (tokens(r), v))
        .collect();
    let spoken = clock.join(" ");
    let length = |r: &Range<usize>| tags.prob(r, &["before", "shift"]) > 0.3;
    let times: Vec<_> = (read::clocks(&spoken).into_iter())
        .map(|(r, v)| (tokens(r), v))
        .filter(|(r, _)| !length(r) && !days.iter().any(|d| inside(r, &d.0)))
        .collect();
    let rooms: Vec<_> = (read::rooms(&text).into_iter())
        .map(|(r, v)| (tokens(r), v))
        .collect();
    let said = Text {
        words,
        f: &f,
        stops: &stops,
        days,
        times,
        rooms,
    };
    let except = said.except();
    if !(all || each || count.is_some() || except.is_some()) {
        return None;
    }
    let out = except.clone().unwrap_or(0..0);
    let main: Vec<_> = (0..words.len()).filter(|i| !out.contains(i)).collect();
    let any = |list: &str| main.iter().any(|&i| word(i, list));
    let main_text = main
        .iter()
        .map(|&i| f[i].as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let what = if any("nhắc báo") {
        Do::Remind
    } else if re!(r"\bbo (?:tick|tich|dau|danh dau)\b").is_match(&main_text) {
        Do::Undone
    } else if re!(r"\bnghi lam\b").is_match(&main_text) && !any("xoá xóa huỷ hủy") {
        // Off work, not off class.
        return None;
    } else if any("nghỉ cúp off huỷ hủy xoá xóa dẹp dọn") {
        Do::Off
    } else if any("dời đổi chuyển kéo hoãn gán lùi cộng") || any("đẩy") && words != f
    {
        Do::Change
    } else if any("tick check xong") || main_text.contains("danh dau") {
        Do::Done
    } else {
        return None;
    };

    // What is new comes after "qua", "sang", "vào", or is the last thing said of its sort.
    let toward = |i: usize| {
        (i.saturating_sub(3)..i).any(|k| {
            matches!(
                said.at(k),
                "qua" | "vao" | "vo" | "thanh" | "xuong" | "ve" | "gan" | "len"
            )
        })
    };
    let mut new: Vec<Range<usize>> = vec![];
    let (mut date, mut time, mut room, mut shift) = (None, None, None, None);
    if what == Do::Change {
        let left = |r: &Range<usize>| !out.contains(&r.start);
        if let Some((r, d)) = (said.days.iter().rev()).find(|(r, _)| left(r) && toward(r.start)) {
            if d.len() > 2 {
                return None;
            }
            date = d.first().copied();
            new.push(r.clone())
        }
        let bound = |r: &Range<usize>| matches!(said.before(r.start), "truoc" | "sau" | "tu");
        let last = |r: &Range<usize>| toward(r.start) || tags.prob(r, &["ntime"]) > 0.5;
        if let Some((r, t)) =
            (said.times.iter().rev()).find(|(r, _)| left(r) && !bound(r) && last(r))
        {
            time = Some(*t);
            new.push(r.clone())
        }
        if let Some((r, v)) = (said.rooms.iter().rev()).find(|(r, _)| left(r) && toward(r.start)) {
            room = Some(read::room(v));
            new.push(r.clone())
        }
        if date.is_none() && time.is_none() {
            // From the verb on: "sau ngày 20" and "từ giờ" are no lengths.
            let from = main.iter().find(|&&i| {
                refuse::is(&words[i], "dời đổi chuyển kéo lùi sớm trễ muộn thêm cộng")
                    || words[i] == "đẩy"
            });
            let after = from.map_or(String::new(), |&i| {
                let rest = main.iter().filter(|&&k| k >= i).map(|&k| f[k].as_str());
                rest.collect::<Vec<_>>().join(" ")
            });
            shift = read::duration(&after, true)
        }
        if date.is_none() && time.is_none() && room.is_none() && shift.is_none() {
            return None;
        }
    }
    let minutes = if what == Do::Remind {
        let from = f.iter().position(|w| w == "truoc")?;
        let near = f[from.saturating_sub(4)..(from + 8).min(f.len())].join(" ");
        let after = f[from..(from + 8).min(f.len())].join(" ");
        let m = read::duration(&after, false).or_else(|| read::duration(&near, false))?;
        Some(u32::try_from(m).ok()?)
    } else {
        None
    };

    // The words on both sides of the exception say which ones.
    let mut wanted = said.filter(0..out.start.min(words.len()), &new, world, false);
    if except.is_none() {
        wanted = said.filter(0..words.len(), &new, world, false)
    } else if out.end < words.len() {
        let rest = said.filter(out.end..words.len(), &new, world, false);
        wanted.kinds.extend(rest.kinds);
        wanted.named.extend(rest.named);
        wanted.courses.extend(rest.courses);
        wanted.days = wanted.days.or(rest.days);
        wanted.part = wanted.part.or(rest.part);
        wanted.clock.extend(rest.clock);
    }
    // Which half of a course a lesson is, the calendar does not say.
    let half = |i: usize| {
        let two = format!("{} {}", said.at(i), said.at(i + 1));
        (said.at(i) == "lab" || matches!(two.as_str(), "ly thuyet" | "thuc hanh")) && !name[i]
    };
    let lessons = wanted.kinds.contains(&Kind::Lesson) || !wanted.courses.is_empty();
    if lessons && wanted.named.is_empty() && (0..f.len()).any(half) {
        return None;
    }
    let unwanted = except.map(|r| said.filter(r, &new, world, true));
    if unwanted.as_ref().is_some_and(|f| !f.says()) || !wanted.says() {
        return None;
    }
    // "Nhắc trước mọi deadline 1 ngày" is a setting, also for the ones still to come.
    if what == Do::Remind
        && unwanted.is_none()
        && wanted.kinds == [Kind::Deadline]
        && !(wanted.whose() || wanted.when())
    {
        return None;
    }
    let kinds: &[Kind] = match what {
        Do::Off if wanted.kinds.contains(&Kind::Lesson) => &[Kind::Lesson],
        Do::Off if any("huỷ hủy xoá xóa dẹp dọn") || !wanted.named.is_empty() => {
            &[Kind::Task]
        }
        Do::Off => &[Kind::Lesson],
        Do::Done | Do::Undone => &[Kind::Deadline, Kind::Task],
        _ => &[Kind::Lesson, Kind::Exam, Kind::Deadline, Kind::Task],
    };
    let today = world.now.date();
    let overdue =
        re!(r"\b(?:qua han|tre han|bi tre)\b|\b(?:viec|bai|deadline) tre\b").is_match(&main_text);
    let finished = what == Do::Off
        && re!(r"\bda (?:xong|lam|nop)\b|\b(?:xong|nop) roi\b").is_match(&main_text);
    let late = |x: &Thing| {
        x.kind != Kind::Lesson
            && x.start
                .map_or(x.date < today, |t| x.date.and_time(t) < world.now)
    };
    let state = |x: &Thing| match what {
        _ if overdue => late(x) && !x.done,
        _ if finished => x.done,
        Do::Undone => x.done,
        Do::Done => !x.done,
        _ => !x.done && !late(x),
    };
    let mut found: Vec<&Thing> = (world.things.iter())
        .filter(|x| kinds.contains(&x.kind) && available(x, world) && state(x))
        .filter(|x| wanted.has(x))
        .collect();
    if let Some(unwanted) = unwanted {
        let all = found.len();
        found.retain(|x| !unwanted.has(x));
        // Nothing left out: the exception was not understood.
        if found.len() == all {
            return None;
        }
    }
    if what == Do::Change && shift.is_none() {
        // What is that way already is not on the card.
        found.retain(|x| {
            date.is_some_and(|d| d != x.date)
                || time.is_some_and(|t| Some(t) != x.start)
                || room.as_ref().is_some_and(|r| *r != x.room)
        })
    }
    found.sort_by_key(|x| (x.date, x.start));
    if let Some(m) = count {
        let n = match &m[1] {
            "hai" => 2,
            "ba" => 3,
            "bon" => 4,
            "nam" => 5,
            n => n.parse().ok()?,
        };
        if found.len() < n {
            return None;
        }
        if re!(r"\bcuoi cung\b").is_match(&main_text) {
            found.drain(..found.len() - n);
        }
        found.truncate(n)
    }
    let only = |k: Kind| found.iter().all(|x| x.kind == k);
    // Work and tasks have no room.
    let placed = |x: &&Thing| matches!(x.kind, Kind::Lesson | Kind::Exam);
    if found.is_empty() || room.is_some() && !found.iter().all(placed) {
        return None;
    }
    let act = match what {
        Do::Remind => Act::RemindBefore,
        Do::Undone => Act::MarkUndone,
        Do::Done => Act::MarkDone,
        Do::Off if only(Kind::Lesson) => Act::CancelLesson,
        Do::Off if only(Kind::Task) => Act::Delete,
        Do::Change if only(Kind::Lesson) => Act::MoveLesson,
        Do::Change if only(Kind::Exam) => Act::ChangeExam,
        Do::Change => Act::SetDue,
        Do::Off => return None,
    };
    let mut targets: Vec<_> = found.iter().map(|x| x.id.clone()).collect();
    targets.dedup();
    Some(Card {
        targets,
        date,
        time,
        room,
        shift: shift.filter(|_| act != Act::CancelLesson),
        minutes,
        p: 0.85,
        ..Card::new(act)
    })
}
