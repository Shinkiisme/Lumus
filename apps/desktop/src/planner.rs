// The Lịch page: the week by the hour or the whole month, with lessons, exams and deadlines
// together, and what was opened beside it.
use super::*;
use chrono::{Days, NaiveTime};
use iced::widget::{column, row};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Kind {
    Lesson,
    Off,
    Exam,
}
#[derive(Clone, Copy)]
pub(super) enum Mark {
    Deadline,
    Personal,
}

impl Mark {
    pub(super) fn due(item: &Item) -> Self {
        if item.site == agenda::PERSONAL {
            Self::Personal
        } else {
            Self::Deadline
        }
    }

    pub(super) fn view(self, p: Colors) -> El<'static> {
        let color = if matches!(self, Self::Personal) {
            p.muted
        } else {
            p.ink
        };
        container(space())
            .width(9)
            .height(9)
            .style(move |_| container::Style {
                border: border::rounded(5).width(1.5).color(color),
                ..Default::default()
            })
            .into()
    }
}

// One thing that takes time on a day.
#[derive(Debug)]
pub(super) struct Block {
    pub(super) start: NaiveTime,
    pub(super) end: NaiveTime,
    pub(super) kind: Kind,
    pub(super) title: String,
    pub(super) detail: String,
    // Marks a lesson as ended; empty for exams.
    pub(super) key: String,
}

// An exam's end is not known; this is how much of the grid it takes.
const EXAM_HOURS: i64 = 1;

// The hours to draw: the usual school day, stretched to whatever falls outside it.
fn span(days: &[Vec<Block>]) -> (u32, u32) {
    let blocks = days.iter().flatten();
    let first = blocks.clone().map(|b| b.start.hour()).min().unwrap_or(7);
    let last = blocks
        .map(|b| b.end.hour() + u32::from(b.end.minute() > 0))
        .max()
        .unwrap_or(17);
    (first.min(7), last.clamp(17, 24))
}
// Blocks that overlap, directly or through another, form a group; only they share the width.
pub(super) fn clusters(blocks: &[Block]) -> Vec<Vec<&Block>> {
    let mut sorted: Vec<&Block> = blocks.iter().collect();
    sorted.sort_by_key(|b| (b.start, b.end));
    let mut groups: Vec<Vec<&Block>> = vec![];
    let mut until = NaiveTime::MIN;
    for b in sorted {
        match groups.last_mut() {
            Some(group) if b.start < until => group.push(b),
            _ => groups.push(vec![b]),
        }
        until = until.max(b.end);
    }
    groups
}
// Within a group each block goes in the first lane free at its start.
fn lanes<'a>(blocks: &[&'a Block]) -> Vec<Vec<&'a Block>> {
    let mut lanes: Vec<Vec<&Block>> = vec![];
    for &b in blocks {
        match lanes
            .iter_mut()
            .find(|l| l.last().is_some_and(|last| last.end <= b.start))
        {
            Some(lane) => lane.push(b),
            None => lanes.push(vec![b]),
        }
    }
    lanes
}
pub(super) fn short_name(name: &str) -> &str {
    match name.rsplit_once(" - ") {
        Some((course, class))
            if !class.contains(' ') && class.chars().any(|c| c.is_ascii_digit()) =>
        {
            course
        }
        _ => name,
    }
}
pub(super) fn subject_key(name: &str) -> String {
    short_name(name).trim().to_lowercase()
}
fn subject_palette_keys(keys: BTreeSet<String>) -> BTreeMap<String, usize> {
    keys.into_iter()
        .enumerate()
        .map(|(idx, key)| (key, idx % hatch::COURSES.len()))
        .collect()
}
#[cfg(test)]
fn subject_palette_from<'a>(names: impl IntoIterator<Item = &'a str>) -> BTreeMap<String, usize> {
    let keys: BTreeSet<String> = names
        .into_iter()
        .map(subject_key)
        .filter(|k| !k.is_empty())
        .collect();
    subject_palette_keys(keys)
}
// How many lines of a day show above its hours; a count of the rest takes as much room as one.
fn lane_lines(total: usize) -> usize {
    if total > 3 { 2 } else { total }
}
// An abbreviation on one line: smaller down to 9px, then cut; never a letter per line.
fn fit(words: &str, width: f32) -> (String, u32) {
    // About how wide a bold capital is, per point of size.
    const GLYPH: f32 = 0.7;
    let n = words.chars().count().max(1);
    let size = (width / (n as f32 * GLYPH)).floor().min(12.);
    if size >= 9. {
        return (words.to_owned(), size as u32);
    }
    let keep = ((width / (9. * GLYPH)) as usize).clamp(n.min(3), n);
    (today::shorten(words, keep), 9)
}
// Which of the ten colours a subject wears.
pub(super) fn subject_index(palette: &BTreeMap<String, usize>, title: &str) -> usize {
    let key = subject_key(title);
    palette.get(&key).copied().unwrap_or_else(|| {
        let mut hash = 2166136261u32;
        for b in key.as_bytes() {
            hash = (hash ^ u32::from(*b)).wrapping_mul(16777619);
        }
        hash as usize % hatch::COURSES.len()
    })
}
#[cfg(test)]
fn subject_accent(p: Colors, palette: &BTreeMap<String, usize>, title: &str) -> Color {
    hatch::paint(subject_index(palette, title), hatch::Kind::Normal, p.dark()).text
}
fn vn_base_upper(ch: char) -> char {
    match ch {
        'a' | 'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'A' | 'À' | 'Á' | 'Ả' | 'Ã' | 'Ạ' => 'A',
        'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'Ă' | 'Ằ' | 'Ắ' | 'Ẳ' | 'Ẵ' | 'Ặ' => {
            'Ă'
        }
        'â' | 'ầ' | 'ấ' | 'ẩ' | 'ẫ' | 'ậ' | 'Â' | 'Ầ' | 'Ấ' | 'Ẩ' | 'Ẫ' | 'Ậ' => {
            'Â'
        }
        'đ' | 'Đ' => 'Đ',
        'e' | 'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'E' | 'È' | 'É' | 'Ẻ' | 'Ẽ' | 'Ẹ' => {
            'E'
        }
        'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' | 'Ê' | 'Ề' | 'Ế' | 'Ể' | 'Ễ' | 'Ệ' => {
            'Ê'
        }
        'i' | 'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' | 'I' | 'Ì' | 'Í' | 'Ỉ' | 'Ĩ' | 'Ị' => 'I',
        'o' | 'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'O' | 'Ò' | 'Ó' | 'Ỏ' | 'Õ' | 'Ọ' => 'O',
        'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'Ô' | 'Ồ' | 'Ố' | 'Ổ' | 'Ỗ' | 'Ộ' => {
            'Ô'
        }
        'ơ' | 'ờ' | 'ớ' | 'ở' | 'ỡ' | 'ợ' | 'Ơ' | 'Ờ' | 'Ớ' | 'Ở' | 'Ỡ' | 'Ợ' => {
            'Ơ'
        }
        'u' | 'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'U' | 'Ù' | 'Ú' | 'Ủ' | 'Ũ' | 'Ụ' => 'U',
        'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' | 'Ư' | 'Ừ' | 'Ứ' | 'Ử' | 'Ữ' | 'Ự' => {
            'Ư'
        }
        'y' | 'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' | 'Y' | 'Ỳ' | 'Ý' | 'Ỷ' | 'Ỹ' | 'Ỵ' => {
            'Y'
        }
        _ => ch.to_uppercase().next().unwrap_or(ch),
    }
}
fn is_short_number_token(t: &str) -> bool {
    let bytes = t.as_bytes();
    if bytes.is_empty() || bytes.len() > 3 {
        return false;
    }
    if bytes.iter().all(u8::is_ascii_digit) {
        return true;
    }
    bytes.len() >= 2
        && bytes[..bytes.len() - 1].iter().all(u8::is_ascii_digit)
        && bytes[bytes.len() - 1].is_ascii_alphabetic()
}
fn abbrev_name(raw: &str) -> String {
    let clean = short_name(raw).trim();
    let tokens: Vec<&str> = clean
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    let Some(&first) = tokens.first() else {
        return String::new();
    };
    if tokens.len() == 1 {
        return if first.chars().count() <= 5 {
            first.to_owned()
        } else {
            first.chars().take(4).collect()
        };
    }
    let last = *tokens.last().unwrap();
    let (main_slice, suffix) =
        if is_short_number_token(last) || matches!(last, "I" | "II" | "III" | "IV" | "V") {
            (&tokens[..tokens.len() - 1], Some(last))
        } else {
            (&tokens[..], None)
        };
    const CONNECTORS: [&str; 13] = [
        "và", "của", "cho", "trong", "với", "về", "các", "từ", "and", "of", "for", "in", "to",
    ];
    let filtered: Vec<&str> = main_slice
        .iter()
        .copied()
        .filter(|t| {
            let lower = t.to_lowercase();
            !CONNECTORS.contains(&lower.as_str())
        })
        .collect();
    let chosen: &[&str] = if filtered.len() >= 2 {
        &filtered
    } else {
        main_slice
    };
    let mut body = String::new();
    for &t in chosen {
        let len = t.chars().count();
        if ((2..=4).contains(&len) && t.chars().all(|c| c.is_ascii_uppercase()))
            || is_short_number_token(t)
        {
            body.push_str(t);
        } else if let Some(ch) = t.chars().next() {
            body.push(vn_base_upper(ch));
        }
    }
    let mut out: String = body.chars().take(6).collect();
    if let Some(s) = suffix {
        out.push_str(s);
    }
    out
}
pub(super) const BRIEF: u32 = 11;
/// A course in a small cell and the size of its letters: whole if it fits on `lines` lines, or two
/// initials and the rest ("LT nâng cao") when it has four words, or else initials alone.
/// `wide` measures words at the size `BRIEF`.
pub(super) fn brief(
    raw: &str,
    width: f32,
    lines: usize,
    wide: impl Fn(&str) -> f32,
) -> (String, u32) {
    let fits = |name: &str| {
        let mut used = 1;
        let mut line = String::new();
        for word in name.split_whitespace() {
            let longer = format!("{line} {word}");
            if !line.is_empty() && wide(&longer) <= width {
                line = longer;
                continue;
            }
            used += usize::from(!line.is_empty());
            line = word.to_owned();
            if wide(word) > width {
                return false;
            }
        }
        used <= lines
    };
    let name = short_name(raw).trim();
    if fits(name) {
        return (name.to_owned(), BRIEF);
    }
    let words: Vec<&str> = name.split_whitespace().collect();
    let numbered = words
        .last()
        .is_some_and(|w| is_short_number_token(w) || matches!(*w, "I" | "II" | "III" | "IV" | "V"));
    let initial = |w: &str| {
        w.chars()
            .next()
            .filter(|_| w.chars().all(char::is_alphabetic))
            .map(vn_base_upper)
    };
    if words.len() - usize::from(numbered) == 4
        && let (Some(a), Some(b)) = (initial(words[0]), initial(words[1]))
    {
        let half = format!("{a}{b} {}", words[2..].join(" "));
        if fits(&half) {
            return (half, BRIEF);
        }
    }
    let initials = abbrev_name(raw);
    let size = largest(wide(&initials), width, 9..=12);
    (initials, size)
}
/// The largest of `sizes` at which words `wide` across at the size `BRIEF` fit, or the smallest.
pub(super) fn largest(wide: f32, width: f32, sizes: std::ops::RangeInclusive<u32>) -> u32 {
    let least = *sizes.start();
    sizes
        .rev()
        .find(|size| wide * *size as f32 / BRIEF as f32 <= width)
        .unwrap_or(least)
}
fn hours_of(t: NaiveTime) -> f32 {
    t.hour() as f32 + t.minute() as f32 / 60.
}
pub(super) fn week_title(start: NaiveDate) -> String {
    let end = start + Days::new(6);
    if start.month() == end.month() {
        format!("{} đến {} tháng {}", start.day(), end.day(), end.month())
    } else {
        format!(
            "{} tháng {} đến {} tháng {}",
            start.day(),
            start.month(),
            end.day(),
            end.month()
        )
    }
}
// What is open beside the Lịch grid.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum CalPick {
    Lesson(NaiveDate, String),
    Exam(NaiveDate, String, NaiveTime),
    Due((Site, u64)),
    Day(NaiveDate),
}
pub(super) const SHORT: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

pub(super) fn palette<'a>(
    today: NaiveDate,
    classes: &'a [portal::Class],
    other: impl Iterator<Item = &'a str>,
    items: &'a [Item],
    preview: bool,
) -> BTreeMap<String, usize> {
    let (from, until) = (today - Days::new(60), today + Days::new(60));
    let current = |c: &portal::Class| c.from <= until && c.until >= from;
    let any_current = classes.iter().any(current);
    let keys: BTreeSet<String> = classes
        .iter()
        .filter(|c| !any_current || current(c))
        .map(|c| c.name.as_str())
        .chain(other)
        .chain(
            items
                .iter()
                .filter(|i| i.site != agenda::PERSONAL)
                .map(|i| i.course.as_str()),
        )
        .map(subject_key)
        .filter(|k| !k.is_empty())
        .collect();
    // Keep the sample colours stable when a scene omits a course.
    if preview {
        let mut palette = BTreeMap::new();
        for name in [
            "Kỹ năng mềm",
            "Cơ sở dữ liệu",
            "Mạng máy tính",
            "Hệ điều hành",
            "Lập trình nâng cao",
            "Cấu trúc dữ liệu",
            "Trí tuệ nhân tạo",
            "Toán rời rạc",
        ] {
            palette.insert(subject_key(name), palette.len());
        }
        for key in keys {
            let index = palette.len() % hatch::COURSES.len();
            palette.entry(key).or_insert(index);
        }
        return palette;
    }
    subject_palette_keys(keys)
}

pub(super) fn blocks<'a>(
    day: NaiveDate,
    lessons: Vec<adjust::Lesson<'_>>,
    show_off: bool,
    exams: impl IntoIterator<Item = (NaiveDateTime, &'a str, String)>,
) -> Vec<Block> {
    let mut list: Vec<Block> = lessons
        .into_iter()
        .filter(|l| !l.off || show_off)
        .map(|l| {
            let room = portal::room_words(l.room);
            let note = match l.note.filter(|_| !l.off).unwrap_or("") {
                "Đổi phòng" => "Đã đổi phòng",
                note => note,
            };
            let detail = [note, room.as_str()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            Block {
                key: today::lesson_key(day, &l),
                start: l.start,
                end: l.end,
                kind: if l.off { Kind::Off } else { Kind::Lesson },
                title: l.name.to_owned(),
                detail,
            }
        })
        .collect();
    for (at, name, details) in exams {
        let end = at + chrono::Duration::hours(EXAM_HOURS);
        list.push(Block {
            key: String::new(),
            start: at.time(),
            end: if end.date() == day {
                end.time()
            } else {
                NaiveTime::from_hms_opt(23, 59, 0).unwrap()
            },
            kind: Kind::Exam,
            title: name.to_owned(),
            detail: details,
        });
    }
    list
}

impl Block {
    pub(super) fn pick(&self, day: NaiveDate) -> CalPick {
        if self.kind == Kind::Exam {
            CalPick::Exam(day, self.title.clone(), self.start)
        } else {
            CalPick::Lesson(day, self.key.clone())
        }
    }
}
impl App {
    // Every subject known for the current term, so one subject keeps one colour on every screen.
    pub(super) fn palette(&self) -> BTreeMap<String, usize> {
        palette(
            self.now.date(),
            &self.portal.classes,
            self.subjects
                .chat_courses()
                .map(|c| c.0)
                .chain(self.scheduled_exams(None).into_iter().map(|e| e.1)),
            &self.items,
            self.preview,
        )
    }
    pub(super) fn blocks(&self, day: NaiveDate) -> Vec<Block> {
        blocks(day, self.lessons_on(day), self.show_off, self.exams_on(day))
    }
    fn week_days(&self) -> [NaiveDate; 7] {
        let start = self.week_start();
        std::array::from_fn(|d| start + Days::new(d as u64))
    }
    // Deadlines of a day, soonest first.
    pub(super) fn due_on<'a>(items: &[&'a Item], day: NaiveDate) -> Vec<&'a Item> {
        let mut list: Vec<&Item> = items
            .iter()
            .copied()
            .filter(|i| i.due.date() == day)
            .collect();
        list.sort_by_key(|i| i.due);
        list
    }
    // The hours of one day: hour lines, its lessons and exams side by side where they overlap,
    // and the time now.
    #[allow(clippy::too_many_arguments)]
    fn day_column<'a>(
        &self,
        p: Colors,
        day: NaiveDate,
        blocks: &[Block],
        span: (u32, u32),
        hour: f32,
        palette: &BTreeMap<String, usize>,
        day_width: f32,
    ) -> El<'a> {
        let (from, to) = span;
        let height = (to - from) as f32 * hour;
        let y = |t: NaiveTime| ((hours_of(t) - from as f32) * hour).clamp(0., height);
        let mut layers = widget::Stack::new()
            .width(Fill)
            .height(height + 1.)
            .push(space().width(Fill).height(Fill));
        let inner = (day_width - 8.).max(20.);
        let place = |start: NaiveTime, end: NaiveTime, x: f32, body: &dyn Fn(f32) -> El<'a>| {
            let top = y(start);
            let h = (y(end) - top).max(22.).min((height - top).max(22.));
            column![
                space().height(top + 1.),
                row![space().width(4. + x), body(h - 2.)]
            ]
        };
        for group in clusters(blocks) {
            let lanes = lanes(&group);
            // Three or more at once do not fit: the first one, and the rest behind a count.
            let crowded = lanes.len() >= 3;
            let n = lanes.len().min(2) as f32;
            let w = (inner - 2. * (n - 1.)) / n;
            if crowded {
                let first = group[0];
                layers = layers.push(place(first.start, first.end, 0., &|h| {
                    self.block(p, day, first, w, h, palette)
                }));
                let end = group.iter().map(|b| b.end).max().unwrap_or(first.end);
                let more = group.len() - 1;
                layers = layers.push(place(first.start, end, w + 2., &|h| {
                    control(
                        container(label(format!("+{more}"), 12, p.blue).font(BOLD)).center(Fill),
                    )
                    .padding(0)
                    .width(w)
                    .height(h)
                    .on_press(Msg::CalOpen(Some(CalPick::Day(day))))
                    .style(move |_, s| button::Style {
                        background: Some(
                            if matches!(s, button::Status::Hovered | button::Status::Pressed) {
                                p.tint
                            } else {
                                p.hover
                            }
                            .into(),
                        ),
                        border: border::rounded(8),
                        ..Default::default()
                    })
                    .into()
                }));
            } else {
                for (k, lane) in lanes.iter().enumerate() {
                    for &b in lane {
                        layers = layers.push(place(b.start, b.end, k as f32 * (w + 2.), &|h| {
                            self.block(p, day, b, w, h, palette)
                        }));
                    }
                }
            }
        }
        let now = self.now;
        if day == now.date() && (from as f32..to as f32).contains(&hours_of(now.time())) {
            let mark = row![
                container(space())
                    .width(10)
                    .height(10)
                    .style(move |_| panel(p.blue, 5)),
                container(space())
                    .width(Fill)
                    .height(2)
                    .style(move |_| panel(p.blue, 1))
            ]
            .align_y(Center);
            layers = layers.push(column![space().height((y(now.time()) - 5.).max(0.)), mark]);
        }
        layers.into()
    }
    // One lesson or exam in the grid; pressing it opens its details.
    fn block<'a>(
        &self,
        p: Colors,
        day: NaiveDate,
        b: &Block,
        width: f32,
        height: f32,
        palette: &BTreeMap<String, usize>,
    ) -> El<'a> {
        let kind = if b.kind == Kind::Off || day.and_time(b.end) <= self.now {
            hatch::Kind::Finished
        } else if b.kind == Kind::Exam {
            hatch::Kind::Exam
        } else {
            hatch::Kind::Normal
        };
        let tone = hatch::paint(subject_index(palette, &b.title), kind, p.dark());
        let ink = tone.text;
        let time = if b.kind == Kind::Exam {
            b.start.format("%H:%M").to_string()
        } else {
            format!("{} đến {}", b.start.format("%H:%M"), b.end.format("%H:%M"))
        };
        let name = short_name(&b.title);
        let prefix = match b.kind {
            Kind::Off => "Nghỉ: ",
            Kind::Exam => "Thi ",
            Kind::Lesson => "",
        };
        let pad = if width < 80. {
            4.
        } else if width < 112. {
            7.
        } else {
            12.
        };
        let vertical = if height > 80. {
            9.
        } else if height > 56. {
            6.
        } else {
            2.
        };
        let full = width >= 102. && height >= 60.;
        // The name takes the height the room leaves.
        let title: El<'_> = if full {
            fitted(format!("{prefix}{name}"), 14.5, 1.26, BOLD, ink).into()
        } else {
            let (words, size) = fit(&format!("{prefix}{}", abbrev_name(name)), width - 2. * pad);
            label(words, size, ink)
                .wrapping(text::Wrapping::None)
                .font(BOLD)
                .line_height(text::LineHeight::Relative(1.26))
                .into()
        };
        let mut words = column![title];
        if height >= 40. && width >= 54. && b.kind != Kind::Off {
            let room = self.room_of(day, b).0;
            words = words.push((!full).then(|| space().height(Fill))).push(
                sized(room, if height > 72. { 17.5 } else { 14. }, ink)
                    .font(BOLD)
                    .line_height(text::LineHeight::Relative(1.2))
                    .wrapping(text::Wrapping::None),
            );
        }
        let card = container(words)
            .padding(iced::Padding::new(vertical).left(pad).right(pad / 2.))
            .width(width)
            .height(height)
            .clip(true);
        let pick = b.pick(day);
        let open = self.cal_open.as_ref() == Some(&pick);
        let msg = Msg::CalOpen(Some(pick));
        let press = control(card)
            .padding(0)
            .on_press(msg.clone())
            .style(move |_, s| button::Style {
                text_color: ink,
                border: tone.edge(p, 13., open, s),
                ..Default::default()
            });
        let body = hatch::focusable(
            p,
            hatch::block(
                press,
                tone,
                hatch::Shape {
                    cach: 5.,
                    day: 1.8,
                    ..hatch::shape(13., 0.6, 0.66)
                },
            ),
            msg,
            13.,
        );
        // Screenshots for the README must not catch a tooltip under the resting pointer.
        #[cfg(debug_assertions)]
        if self.shots.is_some() {
            return body;
        }
        // Said already on a block with room for its name.
        if full {
            return body;
        }
        let about = [time, b.detail.clone()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let caption = container(column![
            label(format!("{prefix}{}", b.title), 13, p.ink).font(BOLD),
            label(about, 12, p.muted)
        ])
        .padding([6, 10])
        .max_width(260)
        .style(move |_| panel(p.bar, 8).border(border::rounded(8).color(p.line).width(1)));
        widget::tooltip(body, caption, widget::tooltip::Position::Top)
            .gap(4)
            .into()
    }

    pub(super) fn calendar_shown(&self) -> bool {
        self.page == Page::Agenda
            && self.section == EXAMS
            && !self.exam_list_open
            && (self.preview || self.ready())
    }
    // The Lịch page: the week or month, the next exams under it, and what was opened beside it.
    pub(super) fn calendar_page<'a>(&'a self, p: Colors, t: f32) -> El<'a> {
        let week = self.calendar_week;
        let compact = self.narrow();
        let days = self.week_days();
        let items: Vec<&Item> = self
            .items
            .iter()
            .filter(|i| i.site == agenda::PERSONAL || self.uses(i.site))
            .collect();
        let month = first(self.calendar_date);
        let title = if week {
            week_title(days[0])
        } else if month.year() == self.now.year() {
            format!("Tháng {}", month.month())
        } else {
            format!("Tháng {}/{}", month.month(), month.year())
        };
        let away = if week {
            !days.contains(&self.now.date())
        } else {
            month != first(self.now.date())
        };
        let inspector = self.inspector(p);
        let side = if compact {
            0.
        } else if inspector.is_some() {
            340.
        } else {
            0.
        };
        let room = self.width - 2. * self.gutter() - side;
        let view = |name: &'static str, on: bool, month: bool| {
            let drawn = if on { p.blue } else { p.muted };
            row![
                controls::pieces(month, on, drawn),
                label(name, 15, if on { p.ink } else { p.muted }).font(if on {
                    BOLD
                } else {
                    FONT
                })
            ]
            .spacing(8)
            .align_y(Center)
            .into()
        };
        let views = segments(
            p,
            98,
            vec![
                (view("Tuần", week, false), week, Msg::CalendarView(true)),
                (view("Tháng", !week, true), !week, Msg::CalendarView(false)),
            ],
        );
        let today_btn =
            away.then(|| p.text_action(label("Hôm nay", 14, p.blue), Msg::PlannerToday));
        let prev = p.tip(
            p.rounded_btn(
                controls::lively("left", 18, p.ink, 40., false, (0., 0.)),
                Msg::Shift(-1),
                p.hover,
                20,
            )
            .padding(0),
            if week {
                "Tuần trước"
            } else {
                "Tháng trước"
            },
        );
        let next = p.tip(
            p.rounded_btn(
                controls::lively("right", 18, p.ink, 40., false, (0., 0.)),
                Msg::Shift(1),
                p.hover,
                20,
            )
            .padding(0),
            if week { "Tuần sau" } else { "Tháng sau" },
        );
        let pdf = (!self.preview && self.studies.is_fit_ctda()).then(|| {
            p.text_action(
                row![label("TKB (PDF)", 14, p.blue), icon("file", 14, p.blue)]
                    .spacing(4)
                    .align_y(Center),
                school::Kind::Timetable.open(),
            )
        });
        let add = self
            .google
            .as_ref()
            .filter(|s| !s.calendar.is_empty())
            .map(|_| {
                p.text_action(
                    label("+ Sự kiện", 14, p.blue),
                    Msg::Google(gcal::Action::Edit(String::new())),
                )
            });
        // What the week holds, said once under its title.
        let summary = week.then(|| {
            let blocks: Vec<Block> = days.iter().flat_map(|&d| self.blocks(d)).collect();
            let due: Vec<_> = items
                .iter()
                .filter(|i| days.contains(&i.due.date()))
                .collect();
            let personal = due.iter().filter(|i| i.site == agenda::PERSONAL).count();
            day_summary(
                blocks.iter().filter(|b| b.kind == Kind::Lesson).count(),
                due.len() - personal,
                blocks.iter().filter(|b| b.kind == Kind::Exam).count(),
                personal + days.iter().map(|&d| self.google_on(d).len()).sum::<usize>(),
            )
        });
        let name = container(
            sized(title, if compact { 22. } else { 28. }, p.ink)
                .font(BOLD)
                .line_height(text::LineHeight::Relative(1.24)),
        )
        .center_y(42);
        let off = days.iter().flat_map(|&d| self.lessons_on(d));
        let off = off.filter(|l| l.off && week).count();
        let hidden = (off > 0).then(|| {
            let words = if self.show_off { "Ẩn" } else { "Hiện" };
            p.text_action(
                label(format!("{words} {off} buổi nghỉ"), 14, p.blue),
                Msg::ShowOff(!self.show_off),
            )
        });
        let tools = row![
            hidden,
            today_btn,
            pdf,
            add,
            prev,
            next,
            space().width(6),
            views
        ]
        .spacing(8)
        .align_y(Center);
        // Title and controls share a line only where the longest title leaves them room.
        let header: El<'a> = if room < 700. {
            column![name, tools.wrap().vertical_spacing(6)]
                .spacing(8)
                .into()
        } else {
            row![name.width(Fill), tools].align_y(Center).into()
        };
        let q = if matches!(self.change, Some(Change::Calendar(_))) {
            p.entrance(self.changed_alpha())
        } else {
            p
        };
        // The week fills the window but leaves the next exams in sight; a month fits it whole.
        let grid_h = (self.height - 150.).max(500.)
            + if week
                && (items.iter().any(|i| days.contains(&i.due.date()))
                    || days.iter().any(|d| !self.google_on(*d).is_empty()))
            {
                36.
            } else {
                0.
            };
        // Iced cuts no text short, so deadline titles are shortened to about their column.
        let grid: El<'a> = if week {
            container(self.planner_week(q, &items, room < 620.))
                .height(grid_h)
                .into()
        } else {
            self.planner_month(q, &items, grid_h - 30., room < 620.)
        };
        let mut page = column![header, space().height(20)].width(Fill);
        if let Some(note) = self.term_notice(p) {
            page = page.push(note).push(space().height(12));
        }
        if let Some(tip) = self.current_tip(p) {
            page = page.push(tip).push(space().height(12));
        }
        if let Some(editor) = self.google_editor(p) {
            page = page.push(editor).push(space().height(12));
        }
        if !self.preview && self.synced.is_none() && !self.classroom.connected() {
            page = page
                .push(label(
                    "Chưa có nguồn nào trả dữ liệu nên lịch có thể còn thiếu.",
                    14,
                    p.muted,
                ))
                .push(space().height(12));
        }
        page = page
            .push(grid)
            .push(space().height(28))
            .push(self.next_exams(p.entrance(stage(t, 0))));
        if let Some(summary) = summary.filter(|s| !s.is_empty()) {
            page = page.push(label(summary, 14, p.muted));
        }
        let main = scroll_with_fade(
            p.paper,
            20.,
            container(page).padding(
                iced::Padding::new(0.)
                    .top(self.book_top() + self.page_offset())
                    .bottom(48.)
                    .horizontal(self.gutter()),
            ),
        )
        // The week's own hours can scroll too, so this one stays near the edge, or on the line
        // before the details.
        .thread(if inspector.is_some() && !compact {
            0.
        } else if self.narrow() {
            -9.
        } else {
            -16.
        })
        .id("book")
        .width(Fill)
        .height(Fill);
        let Some(inspector) = inspector else {
            return main.into();
        };
        let panel_view = vertical_scroll(
            p,
            container(inspector)
                .padding([self.book_top(), if compact { self.gutter() } else { 20. }]),
        )
        .thread(-10.)
        .id("side")
        .height(Fill);
        // A narrow window has no room beside the grid, so the details take its place.
        if compact {
            panel_view.width(Fill).into()
        } else {
            row![
                main,
                container(space())
                    .width(1)
                    .height(Fill)
                    .style(move |_| panel(p.line, 0)),
                panel_view.width(340)
            ]
            .into()
        }
    }
    fn next_exams<'a>(&'a self, p: Colors) -> El<'a> {
        let today = self.now.date();
        let mut list = column![label("Ca thi sắp tới", 18, p.ink).font(BOLD)].width(Fill);
        let mut exams = self.scheduled_exams(None);
        exams.retain(|e| e.0 >= self.now);
        exams.sort_by_key(|e| e.0);
        if exams.is_empty() {
            let words = if self.preview || self.exams.fetched() {
                "Chưa có ca thi nào sắp tới."
            } else {
                "Chưa tải được lịch thi."
            };
            list = list.push(space().height(8)).push(label(words, 14, p.muted));
        }
        for (at, name, details, _) in exams.into_iter().take(4) {
            let paint = self.course_paint(p, name, hatch::Kind::Exam);
            let p = paint.on(p);
            list = list.push(space().height(10));
            let when = column![
                label(format!("{}/{}", at.day(), at.month()), 15, p.ink).font(BOLD),
                label(at.format("%H:%M").to_string(), 13, p.muted)
            ]
            .width(64);
            let words = column![
                label(short_name(name).to_owned(), 15, p.ink).font(BOLD),
                label(details, 13, p.muted)
            ]
            .width(Fill);
            let left = label(exams::countdown(at.date(), today), 13, p.muted);
            let pick = CalPick::Exam(at.date(), name.to_owned(), at.time());
            list = list.push(hatch::block(
                p.btn(
                    row![when, words, left].spacing(12).align_y(Center),
                    Msg::CalOpen(Some(pick)),
                    CLEAR,
                )
                .padding([12, 16])
                .width(Fill),
                paint,
                hatch::shape(14., 0.6, 0.8),
            ));
        }
        list.push(space().height(8))
            .push(p.text_action(label("Xem tất cả ca thi", 14, p.blue), Msg::ExamList(true)))
            .max_width(760)
            .into()
    }
    // What was opened in the grid; nothing when it is no longer there.
    pub(super) fn inspector<'a>(&'a self, p: Colors) -> Option<Column<'a, Msg>> {
        let close = || p.tip(p.small_square("close", Msg::CalOpen(None)), "Đóng (Esc)");
        let dated = |day: NaiveDate| format!("{}, {}/{}", weekday(day), day.day(), day.month());
        let top =
            |words: String| row![label(words, 14, p.muted).width(Fill), close()].align_y(Center);
        match self.cal_open.as_ref()? {
            CalPick::Lesson(day, key) => {
                let lessons = self.lessons_on(*day);
                let lesson = lessons
                    .iter()
                    .find(|l| today::lesson_key(*day, l) == *key)?;
                Some(column![
                    label(dated(*day), 14, p.muted),
                    self.lesson_detail(p, *day, lesson)
                ])
            }
            CalPick::Exam(day, name, start) => {
                let (at, name, details, _) = self
                    .scheduled_exams(Some(*day))
                    .into_iter()
                    .find(|e| e.1 == name && e.0.time() == *start)?;
                Some(
                    column![
                        top(dated(*day)),
                        label(name.to_owned(), 20, p.ink).font(BOLD),
                        label(
                            format!(
                                "Thi lúc {}, {}",
                                at.format("%H:%M"),
                                exams::countdown(*day, self.now.date()).to_lowercase()
                            ),
                            15,
                            p.danger
                        )
                        .font(BOLD),
                        label(details, 14, p.muted),
                        self.exam_id(at, name).map(|id| {
                            let edited = (self.exams.listed(self.now).iter())
                                .any(|e| format!("x:{}", e.key) == id && e.school.is_some());
                            column![
                                edited.then(|| label("Bạn đã sửa", 14, p.muted)),
                                self.edit_button(p, "Sửa", id)
                            ]
                            .spacing(6)
                        }),
                        space().height(8),
                        p.text_action(
                            label("Mở trong danh sách ca thi", 14, p.blue),
                            Msg::ExamList(true)
                        )
                    ]
                    .spacing(4),
                )
            }
            CalPick::Due(key) => {
                let item = self.items.iter().find(|i| i.key() == *key)?;
                Some(column![
                    row![space().width(Fill), close()],
                    self.due_detail(p, item)
                ])
            }
            CalPick::Day(day) => {
                let day = *day;
                let mut list = Column::new().spacing(4);
                let line_of = |words: String, about: String, pick: CalPick| {
                    let mut text = column![label(words, 14, p.ink).font(BOLD)].width(Fill);
                    if !about.is_empty() {
                        text = text.push(label(about, 13, p.muted));
                    }
                    p.settings_btn(text, Msg::CalOpen(Some(pick)))
                        .padding([8, 12])
                        .width(Fill)
                };
                for b in self.blocks(day) {
                    let pick = b.pick(day);
                    let prefix = match b.kind {
                        Kind::Off => "Nghỉ: ",
                        Kind::Exam => "Thi ",
                        Kind::Lesson => "",
                    };
                    list = list.push(line_of(
                        format!("{prefix}{}", short_name(&b.title)),
                        format!("{}, {}", b.start.format("%H:%M"), b.detail),
                        pick,
                    ));
                }
                for i in self.items.iter().filter(|i| i.due.date() == day) {
                    list = list.push(line_of(
                        i.title.clone(),
                        format!("Hạn {}", i.due.format("%H:%M")),
                        CalPick::Due(i.key()),
                    ));
                }
                Some(column![top(dated(day)), Colors::outset(p.flow(list))].spacing(4))
            }
        }
    }
    fn planner_week<'a>(&'a self, p: Colors, items: &[&'a Item], compact: bool) -> El<'a> {
        let gutter_w: f32 = if compact { 34. } else { 54. };
        let days = self.week_days();
        let blocks: Vec<Vec<Block>> = days
            .iter()
            .map(|&d| {
                let mut blocks = self.blocks(d);
                // Only the start is known. Give the exam room to show its name in the week grid.
                for b in &mut blocks {
                    if b.kind == Kind::Exam {
                        let end = d.and_time(b.start) + chrono::Duration::minutes(150);
                        if end.date() == d {
                            b.end = end.time();
                        }
                    }
                }
                blocks
            })
            .collect();
        let palette = self.palette();
        let span = span(&blocks);
        let day_due: Vec<Vec<&Item>> = days.iter().map(|&d| Self::due_on(items, d)).collect();
        let day_google: Vec<Vec<_>> = days.iter().map(|&d| self.google_on(d)).collect();
        let has_lane =
            day_due.iter().any(|d| !d.is_empty()) || day_google.iter().any(|g| !g.is_empty());
        let all = self.planner_due_expanded;
        let mut head = Row::new().push(space().width(gutter_w));
        let mut lane = Row::new().push(space().width(gutter_w));
        for (n, &day) in days.iter().enumerate() {
            let today = day == self.now.date();
            let name = SHORT[n];
            let pill = container(
                label(
                    day.day().to_string(),
                    17,
                    if today { p.paper } else { p.ink },
                )
                .font(BOLD),
            )
            .center(34)
            .style(move |_| panel(if today { p.blue } else { CLEAR }, 18));
            let due = &day_due[n];
            let google = &day_google[n];
            head = head.push(
                p.btn(
                    container(
                        column![label(name, 13, p.muted), pill]
                            .spacing(1)
                            .align_x(Center),
                    )
                    .center_x(Fill),
                    Msg::PlannerDay(day),
                    CLEAR,
                )
                .padding(padding::top(3).bottom(6))
                .width(Fill),
            );
            let mut chips = Column::new().spacing(2).width(Fill).padding([0, 3]);
            // What is left to hand in comes first, so a short day hides only the rest.
            let done = |i: &&&Item| i.status == Status::Submitted;
            let open = due.iter().filter(|i| !done(i));
            let lines: Vec<El<'_>> = open
                .map(|&i| self.due_chip(p, i, compact))
                .chain(google.iter().map(|&e| self.google_chip_compact(p, e)))
                .chain(
                    due.iter()
                        .filter(done)
                        .map(|&i| self.due_chip(p, i, compact)),
                )
                .collect();
            let (total, shown) = (lines.len(), lane_lines(lines.len()));
            chips = chips.extend(lines.into_iter().take(if all { total } else { shown }));
            if total > shown {
                let words = if all {
                    "Thu gọn".to_owned()
                } else {
                    format!("+{} nữa", total - shown)
                };
                chips = chips.push(
                    p.btn(
                        label(words, 12, p.blue).font(BOLD),
                        Msg::PlannerToggleDue,
                        CLEAR,
                    )
                    .padding([2, 8]),
                );
            }
            lane = lane.push(chips);
        }
        let lane_section: Option<El<'_>> = has_lane.then(|| {
            if all {
                container(vertical_scroll(p, lane).thread(8.).width(Fill))
                    .max_height(180.)
                    .into()
            } else {
                lane.into()
            }
        });
        // The hours share whatever height is left, so the week fits without scrolling
        // until an hour would be too thin to read.
        let grid = widget::responsive(move |size| {
            let (from, to) = span;
            let hours_count = (to - from) as f32;
            let fit = (size.height - 22.) / (hours_count + 0.7);
            let hour = fit.max(30.);
            let total_h = hours_count * hour + 22.;
            let starts: BTreeSet<_> = blocks.iter().flatten().map(|b| b.start).collect();
            let mut lines = stack![space().height(total_h).width(Fill)];
            let mut last = -20.;
            for start in starts {
                let y = (hours_of(start) - from as f32) * hour;
                if y - last < 18. {
                    continue;
                }
                last = y;
                lines = lines.push(column![
                    space().height(y),
                    row![
                        container(label(
                            start.format("%H:%M").to_string(),
                            if compact { 10 } else { 13 },
                            p.muted
                        ))
                        .width(gutter_w)
                        .center_y(20),
                        line(p.line)
                    ]
                    .align_y(Center)
                ]);
            }
            let mut grid = Row::new().width(Fill).push(space().width(gutter_w));
            let day_width = ((size.width - gutter_w) / 7.).max(0.);
            for (n, &day) in days.iter().enumerate() {
                grid = grid.push(
                    container(self.day_column(p, day, &blocks[n], span, hour, &palette, day_width))
                        .width(Fill),
                );
            }
            let grid = lines.push(column![space().height(10), grid]);
            if hour > fit {
                let below = if self.planner_above == 0. && self.planner_below == 0. {
                    (total_h - size.height).max(0.)
                } else {
                    self.planner_below
                };
                stack![
                    scroller(p.dark(), grid)
                        .thread(8.)
                        .height(Fill)
                        .on_scroll(|v| Msg::PlannerScroll(
                            v.absolute_offset().y,
                            v.absolute_offset_reversed().y,
                        )),
                    scroll_fades(p.paper, self.planner_above, below)
                ]
                .into()
            } else {
                grid.into()
            }
        });
        let mut col = column![head];
        if let Some(lane) = lane_section {
            col = col.push(container(lane).padding(padding::top(6)));
        }
        col.push(grid).into()
    }
    // A deadline as a line that opens the work. In the week there is room to wrap the title.
    fn due_chip<'a>(&self, p: Colors, i: &'a Item, compact: bool) -> El<'a> {
        let done = i.status == Status::Submitted;
        let mark: El = if done {
            icon("tick", 11, p.muted).into()
        } else {
            Mark::due(i).view(p)
        };
        let full = format!("{} {}", i.due.format("%H:%M"), i.title);
        let words = fitted(
            if compact { &i.title } else { &full },
            12.,
            1.3,
            FONT,
            if done { p.muted } else { p.ink },
        )
        .height(16);
        let btn = p
            .btn(
                row![container(mark).center_y(16), words]
                    .spacing(5)
                    .align_y(Center),
                Msg::CalOpen(Some(CalPick::Due(i.key()))),
                CLEAR,
            )
            .padding([3, 8])
            .width(Fill);
        #[cfg(debug_assertions)]
        if self.shots.is_some() {
            return btn.into();
        }
        p.tip(btn, full)
    }
    fn planner_month<'a>(&self, p: Colors, items: &[&'a Item], room: f32, compact: bool) -> El<'a> {
        let m = first(self.calendar_date);
        let start = m - Days::new(m.weekday().num_days_from_monday() as u64);
        let next = m.checked_add_months(Months::new(1)).unwrap_or(m);
        let weeks = ((next - start).num_days() + 6) / 7;
        let palette = self.palette();
        let cell = (room / weeks as f32 - 1.).max(if compact { 64. } else { 84. });
        // One line each, and a count of the rest, so that the whole month stays in sight.
        let lines_fit = (((cell - 34.) / 21.).floor() as usize).max(1);
        let mut names = Row::new();
        for (n, short) in SHORT.iter().enumerate() {
            let name = if compact {
                *short
            } else {
                weekday(start + Days::new(n as u64))
            };
            names = names.push(
                container(label(name, 12, p.muted))
                    .width(Fill)
                    .padding([0, 8]),
            );
        }
        let mut grid = column![names, space().height(6), line(p.line)];
        for w in 0..weeks {
            let mut row_ = Row::new().width(Fill);
            let mut ground = Row::new().width(Fill).height(Fill);
            for d in 0..7 {
                let day = start + Days::new((w * 7 + d) as u64);
                let inside = day.month() == m.month();
                let today = day == self.now.date();
                let number = container(
                    label(
                        day.day().to_string(),
                        13,
                        if today {
                            p.paper
                        } else if inside {
                            p.ink
                        } else {
                            p.muted.scale_alpha(if p.dark() { 0.85 } else { 0.9 })
                        },
                    )
                    .font(BOLD),
                )
                .center(24)
                .style(move |_| panel(if today { p.blue } else { CLEAR }, 12));
                let mut entries = Column::new().spacing(1).width(Fill);
                let mut lines = vec![];
                let exams = self.exams_on(day);
                for (at, full, _) in exams {
                    let name = short_name(full);
                    let words = if compact {
                        name.to_owned()
                    } else {
                        format!("{} Thi {name}", at.format("%H:%M"))
                    };
                    let paint = hatch::paint(
                        subject_index(&palette, full),
                        if at < self.now {
                            hatch::Kind::Finished
                        } else {
                            hatch::Kind::Exam
                        },
                        p.dark(),
                    );
                    let msg = Msg::CalOpen(Some(CalPick::Exam(day, full.to_owned(), at.time())));
                    let press = paint
                        .on(p)
                        .btn(
                            fitted(words, 12., 1.3, BOLD, paint.text).height(16),
                            msg.clone(),
                            CLEAR,
                        )
                        .padding([2, 6])
                        .width(Fill);
                    lines.push(hatch::focusable(
                        p,
                        hatch::block(press, paint, hatch::shape(6., 0.6, 0.66)),
                        msg,
                        6.,
                    ));
                }
                let due = Self::due_on(items, day);
                for e in self.google_on(day) {
                    lines.push(self.google_chip(p, e));
                }
                for i in &due {
                    lines.push(self.due_chip(p, i, compact));
                }
                let lessons: Vec<_> = self
                    .lessons_on(day)
                    .into_iter()
                    .filter(|l| !l.off)
                    .collect();
                // In a wide cell each lesson is named, in the lesson wash, after what is due.
                if !compact {
                    for l in &lessons {
                        let paint = hatch::paint(
                            subject_index(&palette, l.name),
                            if day.and_time(l.end) < self.now {
                                hatch::Kind::Finished
                            } else {
                                hatch::Kind::Normal
                            },
                            p.dark(),
                        );
                        let words = format!("{} {}", l.start.format("%H:%M"), short_name(l.name));
                        lines.push(hatch::block(
                            container(fitted(words, 12., 1.3, FONT, paint.text).height(16))
                                .padding([2, 6]),
                            paint,
                            hatch::shape(6., 0.6, 0.66),
                        ));
                    }
                }
                let total = lines.len();
                let shown = if total > lines_fit {
                    lines_fit - 1
                } else {
                    total
                };
                for l in lines.into_iter().take(shown) {
                    entries = entries.push(l);
                }
                if total > shown {
                    entries = entries.push(
                        container(label(format!("+{} nữa", total - shown), 12, p.blue).font(BOLD))
                            .padding([1, 6]),
                    );
                }
                let top = number;
                row_ = row_.push(
                    row![
                        space().height(cell),
                        column![top, entries].spacing(4).padding([5, 5]).width(Fill)
                    ]
                    .width(Fill),
                );
                // The day's ground sits under its contents and stretches to the week's height.
                let faded = if inside { 1. } else { 0.55 };
                ground = ground.push(
                    control(space())
                        .width(Fill)
                        .height(Fill)
                        .padding(0)
                        .on_press(Msg::PlannerWeek(day))
                        .style(move |_, s| button::Style {
                            background: Some(
                                if s == button::Status::Hovered {
                                    p.hover.scale_alpha(0.6)
                                } else if s == button::Status::Pressed {
                                    p.tint.scale_alpha(0.6)
                                } else if inside {
                                    CLEAR
                                } else {
                                    p.sky.scale_alpha(0.5 * faded)
                                }
                                .into(),
                            ),
                            border: border::rounded(0).color(p.line).width(0.5),
                            text_color: p.ink,
                            ..Default::default()
                        }),
                );
            }
            grid = grid.push(
                widget::Stack::new()
                    .width(Fill)
                    .push(row_)
                    .push_under(ground),
            );
        }
        grid.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }
    fn block(start: NaiveTime, end: NaiveTime) -> Block {
        Block {
            start,
            end,
            kind: Kind::Lesson,
            title: String::new(),
            detail: String::new(),
            key: String::new(),
        }
    }
    #[test]
    fn the_grid_covers_the_school_day_and_what_falls_outside_it() {
        assert_eq!(span(&[]), (7, 17));
        let late = vec![
            vec![block(at(17, 30), at(20, 15))],
            vec![block(at(6, 45), at(9, 0))],
        ];
        assert_eq!(span(&late), (6, 21));
    }
    #[test]
    fn the_class_code_is_dropped_from_a_course_name() {
        assert_eq!(short_name("Cơ sở dữ liệu - CQ2024/21"), "Cơ sở dữ liệu");
        assert_eq!(short_name("Kỹ năng mềm"), "Kỹ năng mềm");
        assert_eq!(
            short_name("Toán - Tin học ứng dụng"),
            "Toán - Tin học ứng dụng"
        );
    }
    #[test]
    fn only_lessons_that_overlap_share_the_width() {
        let day = vec![
            block(at(7, 30), at(9, 50)),
            block(at(9, 0), at(11, 0)),
            block(at(10, 0), at(11, 30)),
            block(at(12, 30), at(14, 0)),
            block(at(14, 0), at(15, 0)),
        ];
        let groups: Vec<Vec<u32>> = clusters(&day)
            .iter()
            .map(|g| g.iter().map(|b| b.start.hour()).collect())
            .collect();
        assert_eq!(groups, [vec![7, 9, 10], vec![12], vec![14]]);
    }
    #[test]
    fn an_abbreviation_stays_on_one_line() {
        assert_eq!([0, 2, 3, 4, 9].map(lane_lines), [0, 2, 3, 2, 2]);
        assert_eq!(fit("LT", 8.), ("LT".into(), 9));
        assert_eq!(fit("CSDL", 100.), ("CSDL".into(), 12));
        assert_eq!(fit("CTDLGT", 40.), ("CTDLGT".into(), 9));
        let (words, size) = fit("CTDLGT", 20.);
        assert!(words.chars().count() >= 3 && size == 9);
    }
    #[test]
    fn up_to_ten_subjects_never_share_a_colour() {
        let names: Vec<String> = (0..10).map(|n| format!("Môn {n}")).collect();
        let palette = subject_palette_from(names.iter().map(String::as_str));
        for colors in [LIGHT, DARK] {
            for (i, a) in names.iter().enumerate() {
                for b in &names[i + 1..] {
                    assert_ne!(
                        subject_accent(colors, &palette, a),
                        subject_accent(colors, &palette, b)
                    );
                }
            }
        }
    }
    #[test]
    fn a_subject_keeps_its_colour_on_every_screen() {
        let (app, _) = App::new(true);
        let palette = app.palette();
        assert!(!palette.is_empty() && palette.len() <= 10);
        let used: BTreeSet<usize> = palette.values().copied().collect();
        assert_eq!(used.len(), palette.len());
        for name in app
            .blocks(app.now.date() + Days::new(1))
            .iter()
            .map(|b| &b.title)
        {
            assert!(palette.contains_key(&subject_key(name)), "{name}");
        }
    }
    #[test]
    fn abbreviates_vietnamese_and_numbered_course_names() {
        assert_eq!(abbrev_name("Hệ điều hành"), "HĐH");
        assert_eq!(abbrev_name("Cơ sở dữ liệu - CQ2024/21"), "CSDL");
        assert_eq!(abbrev_name("Lập trình hướng đối tượng"), "LTHĐT");
        assert_eq!(abbrev_name("Toán ứng dụng và thống kê"), "TƯDTK");
        assert_eq!(abbrev_name("Cấu trúc dữ liệu và giải thuật"), "CTDLGT");
        assert_eq!(abbrev_name("Xử lý ảnh"), "XLA");
        assert_eq!(abbrev_name("Giải tích 2"), "GT2");
        assert_eq!(abbrev_name("Giải tích II"), "GTII");
        assert_eq!(abbrev_name("Cơ sở AI"), "CSAI");
        assert_eq!(abbrev_name("Linux"), "Linux");
    }
    #[test]
    fn a_course_in_a_small_cell_keeps_as_much_of_its_name_as_fits() {
        let brief = |name, lines| brief(name, 50., lines, |s| s.chars().count() as f32 * 6.);
        for (name, seen) in [
            ("Mạng máy tính", "Mạng máy tính"),
            ("Cơ sở dữ liệu - CQ2024/21", "Cơ sở dữ liệu"),
            ("Lập trình nâng cao", "LT nâng cao"),
            ("Vật lý đại cương 1", "VL đại cương 1"),
            ("Cấu trúc dữ liệu và giải thuật", "CTDLGT"),
            ("Electromagnetism", "Elec"),
            ("", ""),
        ] {
            assert_eq!(brief(name, 2).0, seen);
        }
        assert_eq!(brief("Mạng máy tính", 1), ("MMT".into(), 12));
        assert_eq!(brief("Nhập môn công nghệ phần mềm 12", 2).1, 11);
    }
    #[test]
    fn distinct_subjects_receive_distinct_colors_and_same_subject_matches() {
        let palette = subject_palette_from([
            "Hệ điều hành - CQ2024/1",
            "Hệ điều hành - CQ2024/2",
            "Cơ sở dữ liệu",
            "Mạng máy tính",
            "Lập trình hướng đối tượng",
            "Toán ứng dụng và thống kê",
        ]);
        let same_a = subject_accent(LIGHT, &palette, "Hệ điều hành - CQ2024/1");
        let same_b = subject_accent(LIGHT, &palette, "Hệ điều hành");
        assert_eq!(same_a, same_b);
        let accents: Vec<Color> = [
            "Hệ điều hành",
            "Cơ sở dữ liệu",
            "Mạng máy tính",
            "Lập trình hướng đối tượng",
            "Toán ứng dụng và thống kê",
        ]
        .into_iter()
        .map(|name| subject_accent(LIGHT, &palette, name))
        .collect();
        for i in 0..accents.len() {
            for j in (i + 1)..accents.len() {
                assert_ne!(accents[i], accents[j]);
            }
        }
    }
}
