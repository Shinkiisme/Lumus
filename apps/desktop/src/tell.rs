// What Hỏi Lumus answers from the calendar itself: what changed, what a day holds, when a thing is,
// and which reminders are on. None leaves the question to the chat's own search. Nothing here
// changes anything.
use super::form::{capital, day_words, hm, hours, length};
use super::how::{clear, how, plain, school};
use super::*;
use crate::command::re;
use crate::intelligence::{self, When};
use adjust::{Kind as What, State};

const MANY: usize = 12;
const ALERTS: &str = "Cài đặt → Nhắc nhở và thông báo";

struct Asked {
    // Without marks.
    t: String,
    when: Option<When>,
    courses: Vec<String>,
    // Ids of the work it names.
    items: Vec<String>,
    // "Ngoài Toán còn gì": what not to list.
    except: Vec<String>,
}

// One line of an answer.
struct Row {
    day: NaiveDate,
    start: NaiveTime,
    end: Option<NaiveTime>,
    // The course or the piece of work.
    name: String,
    what: String,
    // Something to hand in or to do, not a place to be.
    work: bool,
}

impl Book {
    pub(crate) fn tell(&self, text: &str) -> Option<String> {
        let t = plain(text);
        let (courses, items) = self.world(None, |world| crate::command::named(&t, world));
        let outside = re!(r"\bngoai\b").is_match(&t)
            && !re!(r"\bngoai (?:ngu|khoa|gio|troi|thuong)\b").is_match(&t);
        let (courses, except) = if outside {
            (vec![], courses)
        } else {
            (courses, vec![])
        };
        let said = clear(text);
        let said = if said.is_ascii() {
            // "Doi ... sang t3", typed without marks, is no morning.
            re!(r"\b(doi|chuyen|dat|them|lui)\b(.*?)\bsang\b").replace_all(&said, "$1$2qua")
        } else {
            said.as_str().into()
        };
        let q = &Asked {
            when: intelligence::asked_when(&said, self.now.date()),
            courses,
            items,
            except,
            t,
        };
        let kind = intelligence::query_kind(text);
        let lessons = matches!(
            kind.as_str(),
            "unsupported" | "lessons" | "exams" | "schedule" | "free"
        );
        // The chat's own search lists the rest better.
        let open = kind == "unsupported" || !q.except.is_empty();
        (self.own_changes(q))
            .or_else(|| self.quiet_hours(q))
            .or_else(|| how(text))
            .or_else(|| self.clashes(q))
            .or_else(|| self.lesson_changes(q).filter(|_| lessons))
            .or_else(|| self.reminders(q))
            .or_else(|| school(&q.t).filter(|_| open).map(str::to_owned))
            .or_else(|| self.thing(q).filter(|_| open))
            .or_else(|| self.days(q).filter(|_| open))
    }

    fn quiet_hours(&self, q: &Asked) -> Option<String> {
        if !re!(
            r"\b(?:yen lang|im lang|khong lam phien)\b|\bban dem\b.*\b(?:keu|nhac|thong bao|ting)\b"
        )
        .is_match(&q.t)
        {
            return None;
        }
        let p = &self.prefs;
        let state = if p.has(Flag::Quiet) {
            format!("đang bật, từ {:02}:00 đến {:02}:00", p.start, p.end)
        } else {
            "đang tắt nên lúc nào cũng có nhắc".into()
        };
        Some(format!(
            "Giờ yên lặng {state}. {} Muốn đổi thì nhắn “yên lặng từ 22 giờ đến 6 giờ”, hoặc vào {ALERTS}.",
            self.held()
        ))
    }
    // What happens to a reminder in quiet hours.
    fn held(&self) -> &'static str {
        if self.prefs.has(Flag::Urgent) {
            "Lời nhắc rơi vào giờ yên lặng thì chờ hết giờ mới hiện, việc sắp tới hạn thì vẫn kêu."
        } else {
            "Lời nhắc rơi vào giờ yên lặng thì chờ hết giờ mới hiện. Việc tới hạn trước lúc đó thì vẫn hiện nhưng không kêu."
        }
    }

    // "Dời … sang thứ ba có trùng gì không", "tuần này có môn nào trùng giờ không".
    fn clashes(&self, q: &Asked) -> Option<String> {
        // Two reminders at once are no clash.
        if !re!(r"\btrung\b").is_match(&q.t) || re!(r"\bnhac\b").is_match(&q.t) {
            return None;
        }
        let today = self.now.date();
        let moving = re!(r"\b(?:doi|chuyen|sang|qua|them|hoc bu)\b").is_match(&q.t);
        let single = q.courses.len() + q.items.len() == 1;
        let exam = re!(r"\bthi\b|\b(?:giua|cuoi) ky\b").is_match(&q.t);
        let moved = (self.named(q)).filter(|_| single && (moving || !q.items.is_empty()));
        let own = (moved.as_ref().filter(|_| q.when.is_none())).map(|t| When::day(t.date));
        let one = (q.when.as_ref())
            .filter(|w| w.from == w.to)
            .or(own.as_ref());
        if let Some(when) = one {
            let mut list = self.rows(when);
            if let Some(t) = &moved {
                list.retain(|r| r.name != t.name);
            }
            let day = capital(&when_words(when, self.now));
            return Some(if list.is_empty() {
                format!("{day} bạn chưa có gì nên không trùng.")
            } else {
                format!("{day} bạn đã có:\n{}", lines(&list, false))
            });
        }
        let ahead = When::days(today, today + chrono::Days::new(DAYS as u64));
        let when = q.when.as_ref().unwrap_or(&ahead);
        let mut found = vec![];
        let days = when.from.iter_days().take_while(|d| *d <= when.to);
        for day in days.skip_while(|d| *d < today).take(DAYS) {
            let mut list = self.rows(&When::day(day));
            list.retain(|r| !r.work);
            for (i, a) in list.iter().enumerate() {
                for b in &list[i + 1..] {
                    let meet = a.end.map_or(a.start == b.start, |end| b.start < end);
                    let asked = |name: &String| q.courses.contains(name);
                    let wanted = match q.courses.len() {
                        0 => true,
                        1 => asked(&a.name) || asked(&b.name),
                        _ => asked(&a.name) && asked(&b.name),
                    };
                    // An oral exam is often held in the lesson itself.
                    let apart = a.name != b.name || exam && asked(&a.name);
                    if meet && wanted && apart {
                        let day = day_words(day, self.now);
                        found.push(format!("{day}: {} và {}", a.what, b.what));
                    }
                }
            }
        }
        let span = when_words(when, self.now);
        Some(if found.is_empty() {
            let who = match &q.courses[..] {
                [] => "buổi nào".into(),
                list => list.join(" và "),
            };
            format!("Mình không thấy {who} trùng giờ {span}.")
        } else {
            format!("Trùng giờ {span}:\n{}", cut(found))
        })
    }

    // "Mình đã đổi những gì": what the student changed and still holds.
    fn own_changes(&self, q: &Asked) -> Option<String> {
        let asks = re!(concat!(
            r"\b(?:minh|ban) (?:\w+ ){0,4}(?:sua|doi|huy|chinh|dat|lam)\b.*\b(?:gi|nao|nhung|dau)\b|",
            r"\b(?:nhung|cac|danh sach) (?:\w+ ){0,3}(?:thay doi|cho (?:da )?sua)\b.*\bminh\b|",
            r"\b(?:luc|hoi) nay (?:\w+ ){0,3}(?:sua|doi|huy|chinh|dat|lam)\b.*\b(?:gi|nao|nhung)\b|",
            r"\b(?:vua|moi|da) (?:sua|doi|huy|chinh|dat|lam) gi\b"
        ));
        let past = re!(r"\b(?:da|vua|luc nay|hoi nay|nay gio|tu sua|tu lam)\b");
        let other = re!(r"\b(?:ghi de|dong bo|nhac truoc|bao lau)\b");
        if !asks.is_match(&q.t) || !past.is_match(&q.t) || other.is_match(&q.t) {
            return None;
        }
        let today = self.now.date();
        let mut list: Vec<String> = (self.changes.iter())
            .filter(|a| a.mine() && a.state == State::Applied)
            .filter(|a| a.lasting || last_day(a) >= today)
            .map(|a| format!("{}: {}", a.name, small(&a.summary())))
            .collect();
        let exams = self.exams.listed(self.now).into_iter();
        list.extend(
            exams
                .filter(|e| e.school.is_some())
                .map(|e| format!("Thi {}: {}", e.name, moment(e.at, self.now))),
        );
        for t in self.things() {
            let Some(mark) = self.marks.get(&t.id) else {
                continue;
            };
            if let Some(due) = mark.due.filter(|d| *d > self.now) {
                list.push(format!("{}: mốc của bạn {}", t.name, moment(due, self.now)));
            }
            if let Some(before) = mark.before {
                list.push(format!("{}: nhắc trước {}", t.name, length(before)));
            }
        }
        Some(if list.is_empty() {
            "Mình chưa thấy chỗ nào bạn tự sửa mà còn hiệu lực.".into()
        } else {
            format!(
                "Những chỗ bạn đã sửa và còn hiệu lực:\n{}\nMình không ghi lại giờ sửa. Muốn bỏ lần sửa vừa rồi thì nhắn “hoàn tác”.",
                cut(list)
            )
        })
    }

    // Lessons called off, moved, made up for, or given another room.
    fn lesson_changes(&self, q: &Asked) -> Option<String> {
        let t = re!(r"\b(?:de|suy|ngay|ky) nghi\b|\bnghi (?:le|tet|he|trua|giua|ngoi|phep)\b")
            .replace_all(&q.t, "_");
        let one = !q.courses.is_empty();
        let off = re!(r"\bnghi\b|\bhuy (?:lop|buoi|tiet|hoc|mon)\b|\b(?:da|bi) huy\b").is_match(&t)
            || one && re!(r"\bhuy (?:a|ha|roi|chua|khong|luon)\b|\bhuy$").is_match(&t);
        let room =
            re!(r"\b(?:doi|chuyen) (?:\w+ ){0,8}phong\b|\bphong (?:\w+ ){0,5}(?:doi|chuyen)\b")
                .is_match(&t);
        let moved = !room
            && re!(r"\b(?:doi|chuyen) (?:lich|gio|buoi|ngay|tiet|ca|mon|hoc|qua|sang)\b|\b(?:bi|co|da|ai|vua|moi|khong|duoc|thay|nao) doi\b|\bthay doi\b|\b(?:doi|chuyen) roi\b|\bbi sua\b")
                .is_match(&t)
            || one && re!(r"\bhoc (?:online|truc tuyen|tu xa)\b").is_match(&t);
        let makeup = re!(r"\b(?:hoc|day) bu\b").is_match(&t);
        if !(off || room || moved || makeup)
            // The whole school, the app itself, or what might be.
            || off && re!(r"\b(?:truong|le|tet)\b").is_match(&q.t)
            || re!(r"\b(?:nhac|han|deadline|nen|mau|mat khau|neu|lo|gia su|gia bo|vi du|theo|(?:trong|tren) (?:app|ung dung)|(?:app|ung dung) (?:co|tu|se))\b")
                .is_match(&t)
        {
            return None;
        }
        if q.courses.is_empty() {
            if !q.items.is_empty() {
                return self.thing(q);
            }
            if stranger(&t) {
                return Some(
                    "Mình không thấy môn đó trong lịch của bạn nên chưa biết có đổi không.".into(),
                );
            }
        }
        let exam =
            re!(r"\b(?:lich|ca|ngay|buoi|gio|phong) thi\b|\b(?:van dap|giua ky|cuoi ky)\b|^thi\b")
                .is_match(&t);
        let today = self.now.date();
        let wanted = |a: &Adjust| match a.kind {
            What::Exam => exam,
            What::Look => exam || off || moved || room,
            _ if exam => false,
            What::Off => off || moved,
            What::Makeup => makeup || moved,
            What::Room => room || moved,
            // A lesson moved to another room as well.
            What::Move => {
                moved
                    || room
                        && !a.room.is_empty()
                        && self
                            .classes
                            .iter()
                            .any(|c| c.code == a.code && c.room != a.room)
            }
            What::Due => false,
        };
        let past = re!(r"\b(?:nhieu nhat|tong|gan day|gan nhat|tu dau|may (?:buoi|bua|lan|hom)|bao nhieu|da (?:nghi|huy|doi|hoc))\b|\broi$")
            .is_match(&t);
        let (from, to) = match &q.when {
            Some(w) => (w.from, w.to),
            None if past => (NaiveDate::MIN, NaiveDate::MAX),
            None => (today, NaiveDate::MAX),
        };
        let mut found: Vec<&Adjust> = (self.changes.iter())
            .filter(|a| wanted(a) && (q.courses.is_empty() || q.courses.contains(&a.name)))
            .filter(|a| a.date <= to && (a.lasting || last_day(a) >= from))
            .collect();
        found.sort_by_key(|a| a.date);
        let (done, waiting): (Vec<&Adjust>, Vec<&Adjust>) = (found.into_iter())
            .filter(|a| a.state == State::Applied || a.state == State::Pending && a.date >= today)
            .partition(|a| a.state == State::Applied);
        let verb = match (off, room, makeup) {
            _ if exam => "đổi lịch thi",
            (true, false, false) if !moved => "nghỉ",
            (false, true, false) => "đổi phòng",
            (false, false, true) if !moved => "học bù",
            _ => "thay đổi lịch",
        };
        let when = match &q.when {
            Some(w) => format!(" {}", when_words(w, self.now)),
            None if past => String::new(),
            None => " sắp tới".into(),
        };
        if re!(r"\bnhieu nhat\b").is_match(&t) && !done.is_empty() {
            let mut count = BTreeMap::<&str, usize>::new();
            for a in &done {
                *count.entry(&a.name).or_default() += 1;
            }
            let mut count: Vec<_> = count.into_iter().collect();
            count.sort_by_key(|(name, n)| (std::cmp::Reverse(*n), *name));
            let list = count.iter().map(|(name, n)| format!("{name}: {n} lần"));
            return Some(format!(
                "Số lần {verb} mà Lumus ghi nhận:\n{}",
                cut(list.collect())
            ));
        }
        let say = |list: &[&Adjust]| {
            let mut list: Vec<String> = (list.iter())
                .map(|a| {
                    let mine = if a.mine() { " (bạn tự sửa)" } else { "" };
                    format!("{}: {}{mine}", a.name, small(&a.summary()))
                })
                .collect();
            list.dedup();
            list
        };
        let list = say(&done);
        let mut answer = if list.is_empty() {
            let subject = match &q.courses[..] {
                [one] => one.as_str(),
                _ => "môn nào",
            };
            let still = self.still(q, exam);
            let mut none = format!("Mình chưa thấy {subject} {verb}{when}.");
            if !still.is_empty() {
                none.push_str(&format!("\nLịch đang có:\n{}", lines(&still, true)));
            }
            none
        } else {
            let n = list.len();
            format!("Lumus ghi nhận {n} lần {verb}{when}:\n{}", cut(list))
        };
        if !waiting.is_empty() {
            let waiting = cut(say(&waiting));
            answer.push_str(&format!("\nĐang chờ bạn xác nhận:\n{waiting}"));
        }
        Some(answer)
    }
    // What goes on as planned when nothing changed: only for one course or one day.
    fn still(&self, q: &Asked, exam: bool) -> Vec<Row> {
        let today = self.now.date();
        if exam {
            return (self.exams.listed(self.now).into_iter())
                .filter(|e| q.courses.iter().any(|c| same(c, &e.name)))
                .map(exam_row)
                .collect();
        }
        let mut list = match &q.when {
            Some(w) if !q.courses.is_empty() || w.from == w.to => self.lesson_rows(w, &q.courses),
            None if !q.courses.is_empty() => self.next_lesson(&q.courses),
            _ => vec![],
        };
        list.retain(|r| r.day >= today);
        list
    }

    fn reminders(&self, q: &Asked) -> Option<String> {
        if !re!(r"\bnhac\b").is_match(&q.t)
            || re!(r"^nhac (?:minh|giup|ho)\b|^lo\b|\b(?:neu|gia su|vi du)\b").is_match(&q.t)
        {
            return None;
        }
        let p = &self.prefs;
        let on = p.has(Flag::Enabled);
        if on
            && re!(r"\b(?:khong (?:\w+ )?(?:thay|nhan|duoc|co)|chua|quen) (?:\w+ ){0,3}nhac\b")
                .is_match(&q.t)
        {
            let quiet = if p.has(Flag::Quiet) {
                format!(
                    "Giờ yên lặng đang bật từ {:02}:00 đến {:02}:00. {} ",
                    p.start,
                    p.end,
                    self.held()
                )
            } else {
                String::new()
            };
            return Some(format!(
                "{quiet}Bạn kiểm tra quyền thông báo của máy và chế độ nhắc trong {ALERTS}."
            ));
        }
        if !on {
            return Some(format!(
                "Thông báo đang tắt nên Lumus không nhắc. Bạn bật lại trong {ALERTS}."
            ));
        }
        let hours = |set: &std::collections::BTreeSet<i64>| {
            let words: Vec<_> = set.iter().map(|h| length(*h as u32 * 60)).collect();
            words.join(" và ")
        };
        if let Some(t) = self.named(q) {
            let set = match t.kind {
                _ if let Some(before) = self.marks.get(&t.id).and_then(|m| m.before) => {
                    return Some(format!("{}: nhắc trước {}.", t.name, length(before)));
                }
                Kind::Lesson => return Some(format!("{} chưa có nhắc riêng.", t.name)),
                Kind::Exam => &p.exam_hours,
                Kind::Task | Kind::Deadline => &p.task_hours,
            };
            return Some(format!(
                "{} chưa có nhắc riêng, Lumus nhắc theo mốc chung: trước {}.",
                t.name,
                hours(set)
            ));
        }
        if stranger(&q.t) {
            return Some("Mình không thấy mục đó trong lịch của bạn.".into());
        }
        if q.when.is_some() && !re!(r"\bmay gio\b").is_match(&q.t) {
            return self.days(q);
        }
        let mut answer = format!(
            "Lumus đang nhắc deadline trước {}, ca thi trước {}. Buổi học chỉ nhắc khi bạn đặt riêng, từ 5 phút đến 7 ngày trước.",
            hours(&p.task_hours),
            hours(&p.exam_hours)
        );
        let own: Vec<String> = (self.things().into_iter())
            .filter(|t| !t.done)
            .filter_map(|t| {
                let before = self.marks.get(&t.id)?.before?;
                Some(format!("{}: trước {}", t.name, length(before)))
            })
            .collect();
        if !own.is_empty() {
            answer.push_str(&format!("\nNhắc riêng:\n{}", cut(own)));
        }
        Some(format!("{answer}\nMuốn đổi thì vào {ALERTS}."))
    }

    // The piece of work, exam or lesson a sentence names.
    fn named(&self, q: &Asked) -> Option<Thing> {
        let mut things = self.things().into_iter();
        if let Some(id) = q.items.first() {
            return things.find(|t| t.id == *id);
        }
        let course = q.courses.first()?;
        let exam = re!(r"\bthi\b").is_match(&q.t);
        let kind = if exam { Kind::Exam } else { Kind::Lesson };
        things.find(|t| t.kind == kind && !t.done && same(course, &t.course))
    }

    // "Khám răng ngày mấy", "Wireshark xong chưa", "bơi mấy giờ".
    fn thing(&self, q: &Asked) -> Option<String> {
        let asks = re!(r"\b(?:may gio|luc (?:nao|may)|khi nao|bao gio|(?:hom|ngay|bua|buoi|toi|thu|tuan) (?:nao|may)|(?:xong|nop|ghi|lam|tick|co) (?:\w+ )?chua|chua$|chua (?:hay|ta|nhi|ha|vay|the|a|troi)|hay (?:sang|trua|chieu|toi)|con .*khong|co .*khong|(?:thu|ngay) .*hay (?:thu|ngay)|het han|bat dau|ket thuc|kip|lich)\b")
            .is_match(&q.t);
        let things = self.things();
        let found: Vec<_> = (q.items.iter())
            .filter_map(|id| things.iter().find(|t| t.id == *id))
            .take(3)
            .collect();
        if !found.is_empty() {
            let words = |s: &str| s.split_whitespace().count();
            let short = found.iter().any(|t| words(&t.name) + 1 >= words(&q.t));
            let list = found.iter().map(|t| {
                let at = t.date.and_time(t.start.unwrap_or_default());
                let state = if t.done { "đã xong" } else { "chưa xong" };
                format!("{}: {}, {state}.", t.name, moment(at, self.now))
            });
            return (asks || short).then(|| cut(list.collect()));
        }
        if re!(r"\b(?:ghi|them|luu) chua$").is_match(&q.t) {
            return Some("Mình không thấy việc đó trong danh sách của bạn.".into());
        }
        if re!(r"^(?:buoi|mon|lop|tiet|ca) (?:hoc )?(?:tiep theo|ke tiep|ke|sap toi)$")
            .is_match(&q.t)
        {
            let next = self.next_lesson(&[]);
            return (!next.is_empty()).then(|| format!("Buổi tới:\n{}", lines(&next, true)));
        }
        let [course] = &q.courses[..] else {
            return None;
        };
        let counting = re!(r"\b(?:may|bao nhieu) (?:buoi|tiet|bua)\b").is_match(&q.t);
        // A count needs an end, and "từ nay tới Tết" has none this calendar knows.
        if counting && re!(r"\b(?:tu nay|den|toi|het) (?:toi )?(?:tet|ky|thi|nay)\b").is_match(&q.t)
        {
            return None;
        }
        let Some(when) = &q.when else {
            let next = self.next_lesson(&q.courses);
            return (asks && !counting && !next.is_empty())
                .then(|| format!("Buổi {course} tới:\n{}", lines(&next, true)));
        };
        let list = self.lesson_rows(when, &q.courses);
        let span = when_words(when, self.now);
        Some(if list.is_empty() {
            format!("Mình không thấy buổi {course} nào {span}.")
        } else {
            format!(
                "{} có {} buổi {course}:\n{}",
                capital(&span),
                list.len(),
                lines(&list, when.from != when.to)
            )
        })
    }

    // "Ngày 15/1 có gì", "chiều thứ ba", "tóm tắt tuần này".
    fn days(&self, q: &Asked) -> Option<String> {
        let when = q.when.as_ref()?;
        let asks = re!(
            r"\bco (?:\w+ ){0,3}gi\b|\bban (?:gi|khong|ron)\b|\b(?:vuong|hen|ranh|tong cong|nhac|tom tat|tinh hinh)\b|\b(?:viec|mon) gi\b|\b(?:len|den|vao|tan) truong\b|\b(?:buoi|ca|tiet) (?:\w+ ){0,2}nao\b|\bnghe giang\b|\bcon gi\b|\b(?:phai|can) lam (?:nhung )?gi\b|\bday som\b"
        );
        let other = re!(
            r"\b(?:ai|thong bao|moi|(?:gan|nhieu|it|dau|som|muon|tre|nhanh|ron) nhat|mua|an|choi|phim|thoi tiet)\b|\btruong (?:dang|co|cho|dong|nghi|minh)\b|\bdang (?:gi|tin|bai)\b"
        );
        if !(when.alone || asks.is_match(&q.t)) || other.is_match(&q.t) {
            return None;
        }
        let today = self.now.date();
        let mut list = self.rows(when);
        if when.from < today && when.to >= today {
            list.retain(|r| r.day.and_time(r.end.unwrap_or(r.start)) >= self.now);
        }
        list.retain(|r| !q.except.contains(&r.name));
        let span = when_words(when, self.now);
        Some(if list.is_empty() {
            format!("Mình không thấy lịch học, lịch thi hay hạn nộp nào {span}.")
        } else {
            let list = lines(&list, when.from != when.to);
            format!("{} bạn có:\n{list}", capital(&span))
        })
    }

    fn lesson_rows(&self, when: &When, courses: &[String]) -> Vec<Row> {
        let mut list = vec![];
        for day in when.from.iter_days().take_while(|d| *d <= when.to).take(62) {
            for l in self.lessons(day) {
                let wanted = courses.is_empty() || courses.iter().any(|c| c == l.name);
                if !l.off && wanted && when.holds(day, l.start) {
                    list.push(Row {
                        day,
                        start: l.start,
                        end: Some(l.end),
                        name: l.name.into(),
                        what: placed(l.name, l.room),
                        work: false,
                    });
                }
            }
        }
        list
    }
    fn next_lesson(&self, courses: &[String]) -> Vec<Row> {
        let today = self.now.date();
        let ahead = When::days(today, today + chrono::Days::new(DAYS as u64));
        let list = self.lesson_rows(&ahead, courses).into_iter();
        let ends = |r: &Row| r.end.map(|end| r.day.and_time(end));
        list.filter(|r| ends(r) > Some(self.now)).take(1).collect()
    }
    // Everything of those days: lessons, exams, and work not done yet.
    fn rows(&self, when: &When) -> Vec<Row> {
        let mut list = self.lesson_rows(when, &[]);
        list.extend(self.exams.listed(self.now).into_iter().map(exam_row));
        for t in self.things() {
            let what = match t.kind {
                Kind::Task => t.name.clone(),
                Kind::Deadline => format!("hạn nộp {}", t.name),
                Kind::Lesson | Kind::Exam => continue,
            };
            if !t.done {
                list.push(Row {
                    day: t.date,
                    start: t.start.unwrap_or_default(),
                    end: None,
                    name: t.name,
                    what,
                    work: true,
                });
            }
        }
        list.retain(|r| when.holds(r.day, r.start));
        list.sort_by_key(|r| (r.day, r.start));
        list
    }
}

fn placed(name: &str, room: &str) -> String {
    match portal::room_words(room) {
        room if room.is_empty() => name.into(),
        room => format!("{name}, {room}"),
    }
}
fn exam_row(e: exams::Listed) -> Row {
    let kind = match e.kind.as_str() {
        "" => String::new(),
        kind => format!(" ({})", kind.to_lowercase()),
    };
    Row {
        day: e.at.date(),
        start: e.at.time(),
        end: None,
        what: placed(&format!("thi {}{kind}", e.name), &e.place),
        name: e.name,
        work: false,
    }
}
fn last_day(a: &Adjust) -> NaiveDate {
    a.to.unwrap_or(a.date).max(a.date)
}
// An exam is often named after the class: "Sinh học phân tử - CNTN2024".
fn same(course: &str, exam: &str) -> bool {
    let (a, b) = (normalize(course), normalize(exam));
    a == b || b.starts_with(&format!("{a} ")) || a.starts_with(&format!("{b} "))
}
// Whether a sentence names a course by a word of its own: "lớp bóng đá", not "buổi nào".
fn stranger(t: &str) -> bool {
    const COMMON: &str = "nao nay hoc do kia gi mai sang chieu toi hom thu tuan ngay thang may co duoc bi khong ke sau truoc tiep nua cua minh thi bu roi di o da se doi nghi huy va voi thay chuyen chua bua dau cuoi thuc ly het moi mot hai ba trong vao luc nhieu bat la tu gan sap dang con cho a ha vay";
    re!(r"\b(?:lop|mon|buoi) (?:hoc )?([a-z]\w+)")
        .captures_iter(t)
        .any(|c| {
            let weekday = re!(r"^t\d$").is_match(&c[1]);
            !weekday && !COMMON.split(' ').any(|w| *w == c[1])
        })
}
fn small(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(char::to_lowercase);
    first.into_iter().flatten().chain(chars).collect()
}
fn moment(at: NaiveDateTime, now: NaiveDateTime) -> String {
    format!(
        "{} lúc {}",
        small(&day_words(at.date(), now)),
        hm(at.time())
    )
}
// "chiều thứ Ba, 05/01", "tuần này", "tháng 1", "từ 05/01 đến 07/01".
fn when_words(when: &When, now: NaiveDateTime) -> String {
    let (from, to) = (when.from, when.to);
    if from == to {
        return format!("{}{}", when.part(), small(&day_words(from, now)));
    }
    let today = now.date();
    let monday = today - chrono::Days::new(today.weekday().num_days_from_monday().into());
    if (to - from).num_days() == 6 {
        match (from - monday).num_days() {
            0 => return format!("{}tuần này", when.part()),
            7 => return format!("{}tuần sau", when.part()),
            14 => return format!("{}tuần sau nữa", when.part()),
            -7 => return format!("{}tuần trước", when.part()),
            _ => {}
        }
    }
    if from.day() == 1 && to == from + chrono::Months::new(1) - chrono::Days::new(1) {
        return format!("tháng {}", from.month());
    }
    format!("từ {} đến {}", from.format("%d/%m"), to.format("%d/%m"))
}
fn lines(list: &[Row], dated: bool) -> String {
    let line = |r: &Row| {
        let time = hours(r.start, r.end);
        if dated {
            let day = r.day.format("%d/%m");
            format!("{}, {day}, {time}: {}", weekday(r.day), r.what)
        } else {
            format!("{time}: {}", r.what)
        }
    };
    cut(list.iter().map(line).collect())
}
fn cut(mut list: Vec<String>) -> String {
    if list.len() > MANY {
        let more = list.len() - MANY;
        list.truncate(MANY);
        list.push(format!("Và {more} mục nữa."));
    }
    list.join("\n")
}
