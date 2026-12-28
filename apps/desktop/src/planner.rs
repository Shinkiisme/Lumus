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
        let dark = p.paper.r < 0.5;
        let (width, height, radius, color) = match self {
            Self::Personal => (
                4,
                8,
                2,
                if dark {
                    color!(0x69dbbb)
                } else {
                    color!(0x04765f)
                },
            ),
            Self::Deadline => {
                let orange = if dark {
                    color!(0xffbd78)
                } else {
                    color!(0xb45309)
                };
                return svg(svg::Handle::from_memory(
                    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path d="M4 0 8 4 4 8 0 4Z"/></svg>"#.as_slice()
                )).width(8).height(8).opacity(p.ink.a)
                    .style(move |_, _| svg::Style { color: Some(orange) }).into();
            }
        };
        container(space())
            .width(width)
            .height(height)
            .style(move |_| {
                panel(
                    Color {
                        a: p.ink.a,
                        ..color
                    },
                    radius,
                )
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
// Ordered so the first ones differ most once mixed pale into the page.
// The ink of each course on a light page and its paper on a dark one.
const SUBJECT_LIGHT: [Color; 10] = [
    color!(0x0a4535),
    color!(0x0c3a70),
    color!(0x5e3b00),
    color!(0x6f2a0c),
    color!(0x3b2580),
    color!(0x2f4d0c),
    color!(0x6d1440),
    color!(0x07454f),
    color!(0x5a1a66),
    color!(0x4d350f),
];
const SUBJECT_DARK: [Color; 10] = [
    color!(0xcfeee0),
    color!(0xd3e6fb),
    color!(0xfbe3b4),
    color!(0xfbd8c4),
    color!(0xe2dafa),
    color!(0xdcefc4),
    color!(0xfad5e2),
    color!(0xc9ecf2),
    color!(0xefcff3),
    color!(0xe6d8bf),
];

// "Lập trình hướng đối tượng - CQ2024/21" reads as the course; the class code is noise here.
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
fn subject_key(name: &str) -> String {
    short_name(name).trim().to_lowercase()
}
fn subject_palette_keys(keys: BTreeSet<String>) -> BTreeMap<String, usize> {
    keys.into_iter()
        .enumerate()
        .map(|(idx, key)| (key, idx % SUBJECT_LIGHT.len()))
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
// An abbreviation on one line: smaller down to 9px, then cut; never a letter per line.
fn fit(words: &str, width: f32) -> (String, u32) {
    // About how wide a bold capital is, per point of size.
    const GLYPH: f32 = 0.7;
    let n = words.chars().count().max(1);
    let size = (width / (n as f32 * GLYPH)).floor().min(12.);
    if size >= 9. {
        return (words.to_owned(), size as u32);
    }
    let keep = ((width / (9. * GLYPH)) as usize).clamp(3, n);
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
        hash as usize % SUBJECT_LIGHT.len()
    })
}
pub(super) fn subject_accent(p: Colors, palette: &BTreeMap<String, usize>, title: &str) -> Color {
    let colors = if p.dark() {
        &SUBJECT_DARK
    } else {
        &SUBJECT_LIGHT
    };
    colors[subject_index(palette, title)]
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
fn hours_of(t: NaiveTime) -> f32 {
    t.hour() as f32 + t.minute() as f32 / 60.
}
pub(super) fn week_title(start: NaiveDate) -> String {
    let end = start + Days::new(6);
    if start.month() == end.month() {
        format!("{} – {} tháng {}", start.day(), end.day(), end.month())
    } else if start.year() == end.year() {
        format!(
            "{}/{} – {}/{}",
            start.day(),
            start.month(),
            end.day(),
            end.month()
        )
    } else {
        format!(
            "{}/{}/{} – {}/{}/{}",
            start.day(),
            start.month(),
            start.year(),
            end.day(),
            end.month(),
            end.year()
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
const SHORT: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

impl App {
    // Every subject known for the current term, so one subject keeps one colour on every screen.
    pub(super) fn palette(&self) -> BTreeMap<String, usize> {
        let today = self.now.date();
        let (from, until) = (today - Days::new(60), today + Days::new(60));
        let classes = &self.portal.classes;
        let current = |c: &portal::Class| c.from <= until && c.until >= from;
        let any_current = classes.iter().any(current);
        let keys: BTreeSet<String> = classes
            .iter()
            .filter(|c| !any_current || current(c))
            .map(|c| c.name.as_str())
            .chain(self.subjects.chat_courses().map(|c| c.0))
            .chain(self.scheduled_exams(None).into_iter().map(|e| e.1))
            .chain(
                self.items
                    .iter()
                    .filter(|i| i.site != agenda::PERSONAL)
                    .map(|i| i.course.as_str()),
            )
            .map(subject_key)
            .filter(|k| !k.is_empty())
            .collect();
        // Keep the sample colours stable when a scene omits a course.
        if self.preview {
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
                let index = palette.len() % SUBJECT_LIGHT.len();
                palette.entry(key).or_insert(index);
            }
            return palette;
        }
        subject_palette_keys(keys)
    }
    pub(super) fn blocks(&self, day: NaiveDate) -> Vec<Block> {
        let mut list: Vec<Block> = self
            .lessons_on(day)
            .into_iter()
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
        for (at, name, details) in self.exams_on(day) {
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
        let stack_h = height + 1.;
        let y = |t: NaiveTime| ((hours_of(t) - from as f32) * hour).clamp(0., height);
        let mut lines = Column::new().width(Fill);
        for _ in from..to {
            lines = lines
                .push(line(p.line.scale_alpha(0.9)))
                .push(space().height(hour - 1.));
        }
        lines = lines.push(line(p.line.scale_alpha(0.9)));
        let mut layers = widget::Stack::new().width(Fill).height(stack_h).push(lines);
        let inner = (day_width - 6.).max(20.);
        let place = |start: NaiveTime, end: NaiveTime, x: f32, body: &dyn Fn(f32) -> El<'a>| {
            let top = y(start);
            let h = (y(end) - top).max(22.).min((height - top).max(22.));
            column![
                space().height(top),
                row![space().width(3. + x), body(h - 1.)]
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
                    button(container(label(format!("+{more}"), 12, p.blue).font(BOLD)).center(Fill))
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
            let mark = container(space())
                .width(Fill)
                .height(2)
                .style(move |_| panel(p.blue, 1));
            layers = layers.push(column![space().height((y(now.time()) - 1.).max(0.)), mark]);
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
        let tone = (b.kind == Kind::Lesson).then(|| {
            hatch::paint(
                subject_index(palette, &b.title),
                hatch::Kind::Normal,
                p.dark(),
            )
        });
        let fill = match b.kind {
            Kind::Lesson => CLEAR,
            Kind::Off => p.hover,
            Kind::Exam => mix(p.paper, p.danger, if p.dark() { 0.24 } else { 0.13 }),
        };
        let ink = match (b.kind, tone) {
            (_, Some(tone)) => tone.text,
            (Kind::Off, _) => p.muted,
            _ => p.ink,
        };
        let soft = match tone {
            Some(tone) => tone.text.scale_alpha(hatch::QUIET),
            None if b.kind == Kind::Exam => p.danger,
            None => p.muted,
        };
        let time = if b.kind == Kind::Exam {
            b.start.format("%H:%M").to_string()
        } else {
            format!("{} đến {}", b.start.format("%H:%M"), b.end.format("%H:%M"))
        };
        let name = short_name(&b.title);
        let prefix = match b.kind {
            Kind::Off => "Nghỉ: ",
            Kind::Exam => "Thi: ",
            Kind::Lesson => "",
        };
        let pad = if width < 60. { 3. } else { 8. };
        // A wide block has room for the whole name; a narrow one keeps the initials on one line.
        let title = if width >= 112. && height >= 44. {
            label(format!("{prefix}{}", today::shorten(name, 40)), 12, ink)
        } else {
            let (words, size) = fit(&abbrev_name(name), width - 2. * pad);
            label(words, size, ink).wrapping(text::Wrapping::None)
        };
        let mut words = column![title.font(BOLD)].spacing(1);
        if height >= 38. && width >= 76. {
            let at = if width >= 104. {
                time.clone()
            } else {
                b.start.format("%H:%M").to_string()
            };
            words = words.push(label(at, 11, soft).wrapping(text::Wrapping::None));
        }
        if height >= 60. && width >= 96. && !b.detail.is_empty() {
            words = words.push(label(b.detail.clone(), 11, soft));
        }
        let card = container(words)
            .padding([if height < 30. { 2. } else { 5. }, pad])
            .width(width)
            .height(height)
            .clip(true);
        let pick = if b.kind == Kind::Exam {
            CalPick::Exam(day, b.title.clone(), b.start)
        } else {
            CalPick::Lesson(day, b.key.clone())
        };
        let open = self.cal_open.as_ref() == Some(&pick);
        let off = b.kind == Kind::Off;
        let exam = b.kind == Kind::Exam;
        let press = button(card)
            .padding(0)
            .on_press(Msg::CalOpen(Some(pick)))
            .style(move |_, s| {
                let hovered = matches!(s, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(
                        if hovered && exam {
                            mix(fill, p.danger, 0.1)
                        } else if hovered && off {
                            p.tint
                        } else {
                            fill
                        }
                        .into(),
                    ),
                    text_color: ink,
                    border: border::rounded(8)
                        .width(if open { 2 } else { 0 })
                        .color(p.blue),
                    ..Default::default()
                }
            });
        let body: El<'a> = match tone {
            Some(tone) => hatch::block(press, tone, hatch::shape(8., 0.6, 0.66)),
            None => press.into(),
        };
        // Screenshots for the README must not catch a tooltip under the resting pointer.
        #[cfg(debug_assertions)]
        if self.shots.is_some() {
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
        .style(move |_| p.surface(8));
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
            format!("Tuần {}", week_title(days[0]))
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
            300.
        } else {
            0.
        };
        let room = self.width - 2. * self.gutter() - side;
        let views = segmented(
            p,
            60,
            vec![
                ("Tuần".into(), week, Msg::CalendarView(true)),
                ("Tháng".into(), !week, Msg::CalendarView(false)),
            ],
        );
        let today_btn =
            away.then(|| p.text_action(label("Hôm nay", 14, p.blue), Msg::PlannerToday));
        let prev = p.tip(
            p.small_square("left", Msg::Shift(-1)),
            if week {
                "Tuần trước"
            } else {
                "Tháng trước"
            },
        );
        let next = p.tip(
            p.small_square("right", Msg::Shift(1)),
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
        let mut name =
            column![label(title, if compact { 22 } else { 26 }, p.ink).font(BOLD)].spacing(2);
        if let Some(summary) = summary.filter(|s| !s.is_empty()) {
            name = name.push(label(summary, 13, p.muted));
        }
        let tools = row![today_btn, prev, next, pdf, add, views]
            .spacing(6)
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
        // The week fills the window but leaves the next exams in sight; a month is as tall as it needs.
        let grid_h = (self.height - self.book_top() - 300.).max(500.);
        // Iced cuts no text short, so deadline titles are shortened to about their column.
        let fits = (((room - 52.) / 7. - 30.) / 6.6).max(6.) as usize;
        let grid: El<'a> = if week {
            container(self.planner_week(q, &items, room < 620., fits))
                .height(grid_h)
                .into()
        } else {
            self.planner_month(q, &items, grid_h - 30., room < 620.)
        };
        let mut page = column![header, space().height(12)].width(Fill);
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
                panel_view.width(300)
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
        for (n, (at, name, details, _)) in exams.into_iter().take(4).enumerate() {
            if n > 0 {
                list = list.push(line(p.line));
            }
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
            list = list.push(
                p.btn(
                    row![when, words, left].spacing(12).align_y(Center),
                    Msg::CalOpen(Some(pick)),
                    CLEAR,
                )
                .padding([10, 0])
                .width(Fill),
            );
        }
        list.push(space().height(8))
            .push(p.text_action(label("Xem tất cả ca thi", 14, p.blue), Msg::ExamList(true)))
            .max_width(760)
            .into()
    }
    // What was opened in the grid; nothing when it is no longer there.
    fn inspector<'a>(&'a self, p: Colors) -> Option<Column<'a, Msg>> {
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
                let mut list = column![top(dated(day))].spacing(2);
                let line_of = |words: String, about: String, pick: CalPick| {
                    let mut text = column![label(words, 14, p.ink).font(BOLD)].width(Fill);
                    if !about.is_empty() {
                        text = text.push(label(about, 13, p.muted));
                    }
                    p.btn(text, Msg::CalOpen(Some(pick)), CLEAR)
                        .padding([8, 0])
                        .width(Fill)
                };
                for b in self.blocks(day) {
                    let pick = if b.kind == Kind::Exam {
                        CalPick::Exam(day, b.title.clone(), b.start)
                    } else {
                        CalPick::Lesson(day, b.key.clone())
                    };
                    let prefix = match b.kind {
                        Kind::Off => "Nghỉ: ",
                        Kind::Exam => "Thi: ",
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
                Some(list)
            }
        }
    }
    fn planner_week<'a>(
        &'a self,
        p: Colors,
        items: &[&'a Item],
        compact: bool,
        fits: usize,
    ) -> El<'a> {
        let gutter_w: f32 = if compact { 34. } else { 52. };
        let days = self.week_days();
        let blocks: Vec<Vec<Block>> = days.iter().map(|&d| self.blocks(d)).collect();
        let palette = self.palette();
        let span = span(&blocks);
        let rule = move || {
            container(space())
                .width(1)
                .height(Fill)
                .style(move |_| panel(p.line, 0))
        };
        let day_due: Vec<Vec<&Item>> = days.iter().map(|&d| Self::due_on(items, d)).collect();
        let day_google: Vec<Vec<_>> = days.iter().map(|&d| self.google_on(d)).collect();
        let has_lane =
            day_due.iter().any(|d| !d.is_empty()) || day_google.iter().any(|g| !g.is_empty());
        let can_expand = (0..7).any(|n| day_due[n].len() + day_google[n].len() > 2);
        let mut head = Row::new().push(space().width(gutter_w));
        let due_label: El<'static> = if can_expand {
            let arrow = crate::icons::rotated_icon(
                "right",
                11,
                p.muted,
                if self.planner_due_expanded { -90. } else { 90. },
            );
            let btn = p
                .btn(
                    row![label("Hạn", 11, p.muted), arrow]
                        .spacing(2)
                        .align_y(Center),
                    Msg::PlannerToggleDue,
                    CLEAR,
                )
                .padding([2, 0]);
            #[cfg(debug_assertions)]
            let btn: El<'static> = if self.shots.is_some() {
                btn.into()
            } else {
                p.tip(
                    btn,
                    if self.planner_due_expanded {
                        "Thu gọn danh sách hạn"
                    } else {
                        "Mở rộng danh sách hạn"
                    },
                )
            };
            #[cfg(not(debug_assertions))]
            let btn: El<'static> = p.tip(
                btn,
                if self.planner_due_expanded {
                    "Thu gọn danh sách hạn"
                } else {
                    "Mở rộng danh sách hạn"
                },
            );
            btn
        } else {
            label("Hạn", 11, p.muted).into()
        };
        let mut lane = Row::new().push(
            container(due_label)
                .width(gutter_w)
                .padding(padding::top(4)),
        );
        for (n, &day) in days.iter().enumerate() {
            let today = day == self.now.date();
            let name = if compact { SHORT[n] } else { weekday(day) };
            let pill = container(
                label(
                    day.day().to_string(),
                    if compact { 15 } else { 20 },
                    if today { p.paper } else { p.ink },
                )
                .font(BOLD),
            )
            .center(if compact { 28 } else { 36 })
            .style(move |_| panel(if today { p.blue } else { CLEAR }, 18));
            let due = &day_due[n];
            let google = &day_google[n];
            head = head.push(rule().height(52)).push(
                p.btn(
                    container(
                        column![label(name, 12, if today { p.blue } else { p.muted }), pill]
                            .spacing(2)
                            .align_x(Center),
                    )
                    .center_x(Fill),
                    Msg::PlannerDay(day),
                    CLEAR,
                )
                .padding([2, 0])
                .width(Fill),
            );
            let mut chips = Column::new().spacing(2).width(Fill).padding([0, 3]);
            if self.planner_due_expanded {
                for &e in google {
                    chips = chips.push(self.google_chip_compact(p, e));
                }
                for &i in due {
                    chips = chips.push(self.due_chip(p, i, compact, Some(fits)));
                }
            } else {
                let total = google.len() + due.len();
                let show_cap = if total > 2 { 1 } else { 2 };
                let mut shown = 0usize;
                for &e in google.iter().take(show_cap) {
                    chips = chips.push(self.google_chip_compact(p, e));
                    shown += 1;
                }
                for &i in due.iter().take(show_cap.saturating_sub(shown)) {
                    chips = chips.push(self.due_chip(p, i, compact, Some(fits)));
                    shown += 1;
                }
                let hidden_count = total.saturating_sub(shown);
                if hidden_count > 0 {
                    chips = chips.push(
                        p.text_action(
                            label(format!("+{hidden_count} việc"), 11, p.blue),
                            Msg::PlannerToggleDue,
                        )
                        .padding([2, 6]),
                    );
                }
            }
            lane = lane.push(rule().height(Fill)).push(chips);
        }
        let lane_section = has_lane.then(|| {
            let content = container(lane.height(iced::Length::Shrink)).padding([6, 0]);
            if self.planner_due_expanded {
                container(vertical_scroll(p, content).width(Fill)).max_height(180.)
            } else {
                container(content)
            }
        });
        // The hours share whatever height is left, so the week fits without scrolling
        // until an hour would be too thin to read.
        let grid = widget::responsive(move |size| {
            const PAD: f32 = 8.;
            const END_LABEL: f32 = 15.;
            let (from, to) = span;
            let hours_count = (to - from) as f32;
            let fit = ((size.height - 2. * PAD - END_LABEL) / hours_count).floor();
            let hour = fit.max(26.);
            let grid_h = hours_count * hour;
            let total_h = grid_h + 2. * PAD + END_LABEL;
            let mut gutter = Column::new().width(gutter_w);
            for h in from..to {
                gutter = gutter.push(
                    container(label(
                        if compact {
                            format!("{h}")
                        } else {
                            format!("{h:02}:00")
                        },
                        11,
                        p.muted,
                    ))
                    .height(hour),
                );
            }
            gutter = gutter.push(
                container(label(
                    if compact {
                        format!("{to}")
                    } else {
                        format!("{to:02}:00")
                    },
                    11,
                    p.muted,
                ))
                .height(END_LABEL),
            );
            let mut grid = Row::new().width(Fill).push(gutter);
            let day_width = ((size.width - gutter_w - 7.) / 7.).max(0.);
            for (n, &day) in days.iter().enumerate() {
                grid = grid.push(rule().height(grid_h + 1.)).push(
                    container(self.day_column(p, day, &blocks[n], span, hour, &palette, day_width))
                        .width(Fill),
                );
            }
            let grid = container(grid).padding([PAD, 0.]);
            if hour > fit {
                let below = if self.planner_above == 0. && self.planner_below == 0. {
                    (total_h - size.height).max(0.)
                } else {
                    self.planner_below
                };
                stack![
                    hidden_scroll(grid)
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
        let mut col = column![head, line(p.line)];
        if let Some(lane) = lane_section {
            col = col.push(lane).push(line(p.line));
        }
        col.push(space().height(6)).push(grid).into()
    }
    // A deadline as a line that opens the work. In the week there is room to wrap the title.
    // `fits` keeps it on one line of about that many characters; without it the title wraps.
    fn due_chip<'a>(&self, p: Colors, i: &'a Item, compact: bool, fits: Option<usize>) -> El<'a> {
        let wrap = fits.is_none();
        let done = i.status == Status::Submitted;
        let mark: El = if done {
            icon("tick", 11, p.muted).into()
        } else {
            Mark::due(i).view(p)
        };
        let full = format!("{} {}", i.due.format("%H:%M"), i.title);
        let words = if compact {
            i.title.clone()
        } else {
            full.clone()
        };
        let words = match fits {
            Some(fits) => today::shorten(&words, fits),
            None => words,
        };
        let words = label(words, 12, if done { p.muted } else { p.ink }).wrapping(if wrap {
            text::Wrapping::Word
        } else {
            text::Wrapping::None
        });
        let mark = container(mark).center_y(16);
        let btn = p
            .btn(
                container(row![mark, words].spacing(5).align_y(if wrap {
                    iced::Alignment::Start
                } else {
                    Center
                }))
                .clip(true),
                Msg::CalOpen(Some(CalPick::Due(i.key()))),
                CLEAR,
            )
            .padding([3, 4])
            .width(Fill);
        if !wrap {
            #[cfg(debug_assertions)]
            if self.shots.is_some() {
                return btn.into();
            }
            p.tip(btn, full)
        } else {
            btn.into()
        }
    }
    fn planner_month<'a>(&self, p: Colors, items: &[&'a Item], room: f32, compact: bool) -> El<'a> {
        let m = first(self.calendar_date);
        let start = m - Days::new(m.weekday().num_days_from_monday() as u64);
        let next = m.checked_add_months(Months::new(1)).unwrap_or(m);
        let weeks = ((next - start).num_days() + 6) / 7;
        let palette = self.palette();
        let cell = (room / weeks as f32 - 1.).max(if compact { 64. } else { 84. });
        // Wide cells wrap and grow; narrow ones keep one line each and count the rest.
        let lines_fit = (((cell - 30.) / 19.).floor() as usize).max(1);
        let wrap = if compact {
            text::Wrapping::None
        } else {
            text::Wrapping::WordOrGlyph
        };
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
                        format!("{} {name}", at.format("%H:%M"))
                    };
                    let exam_bg = mix(p.paper, p.danger, 0.15).scale_alpha(p.ink.a);
                    lines.push(
                        button(
                            container(label(words, 11, p.ink).font(BOLD).wrapping(wrap))
                                .width(Fill)
                                .clip(true),
                        )
                        .on_press(Msg::CalOpen(Some(CalPick::Exam(
                            day,
                            full.to_owned(),
                            at.time(),
                        ))))
                        .padding([2, 6])
                        .width(Fill)
                        .style(move |_, s| button::Style {
                            background: Some(
                                if matches!(s, button::Status::Hovered | button::Status::Pressed) {
                                    mix(p.paper, p.danger, 0.24).scale_alpha(p.ink.a)
                                } else {
                                    exam_bg
                                }
                                .into(),
                            ),
                            border: border::rounded(4),
                            text_color: p.ink,
                            ..Default::default()
                        })
                        .into(),
                    );
                }
                let due = Self::due_on(items, day);
                for e in self.google_on(day) {
                    lines.push(self.google_chip(p, e));
                }
                for i in &due {
                    lines.push(self.due_chip(p, i, compact, compact.then_some(9)));
                }
                let lessons: Vec<_> = self
                    .lessons_on(day)
                    .into_iter()
                    .filter(|l| !l.off)
                    .collect();
                // In a wide cell each lesson is named, in the lesson wash, after what is due.
                if !compact {
                    for l in &lessons {
                        let accent = subject_accent(p, &palette, l.name);
                        let tint = mix(
                            p.paper.scale_alpha(p.ink.a),
                            accent,
                            if p.dark() { 0.22 } else { 0.16 },
                        );
                        let words = format!("{} {}", l.start.format("%H:%M"), short_name(l.name));
                        lines.push(
                            container(label(words, 11, p.ink).wrapping(wrap))
                                .padding([2, 6])
                                .width(Fill)
                                .style(move |_| panel(tint, 4))
                                .into(),
                        );
                    }
                }
                let total = lines.len();
                let shown = if compact && total > lines_fit {
                    lines_fit - 1
                } else {
                    total
                };
                for l in lines.into_iter().take(shown) {
                    entries = entries.push(l);
                }
                if total > shown {
                    entries = entries.push(label(format!("+{} nữa", total - shown), 11, p.blue));
                }
                let top = number;
                // At least the cell's share of the height; a full day makes its week taller.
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
                    button(space())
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
