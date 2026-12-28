// The calendar laid out by the hour: the small week beside the lists, and the planner that opens
// over the page with the whole week or month, lessons, exams and deadlines together.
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
    Lesson,
    Deadline,
    Exam,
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
            Self::Lesson => (9, 4, 2, p.blue),
            Self::Exam => (7, 7, 1, p.danger),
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

pub(super) fn marks(
    p: Colors,
    lesson: bool,
    exam: bool,
    due: &[&Item],
    google: bool,
) -> Row<'static, Msg> {
    row![
        lesson.then(|| Mark::Lesson.view(p)),
        due.iter()
            .any(|i| i.site != agenda::PERSONAL)
            .then(|| Mark::Deadline.view(p)),
        exam.then(|| Mark::Exam.view(p)),
        (google || due.iter().any(|i| i.site == agenda::PERSONAL)).then(|| Mark::Personal.view(p))
    ]
    .spacing(3)
    .height(8)
    .align_y(Center)
}

fn week_marks(p: Colors, blocks: &[Block], due: &[&Item], google: bool) -> Row<'static, Msg> {
    marks(
        p,
        blocks.iter().any(|b| b.kind == Kind::Lesson),
        blocks.iter().any(|b| b.kind == Kind::Exam),
        due,
        google,
    )
}

pub(super) fn legend(p: Colors) -> El<'static> {
    let mut row = Row::new().spacing(14).align_y(Center);
    for (mark, name) in [
        (Mark::Lesson, "Học"),
        (Mark::Deadline, "Deadline"),
        (Mark::Exam, "Thi"),
        (Mark::Personal, "Việc riêng"),
    ] {
        row = row.push(
            row![mark.view(p), label(name, 12, p.muted)]
                .spacing(5)
                .align_y(Center),
        );
    }
    row.wrap().vertical_spacing(4).into()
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
// Blocks that overlap sit side by side: each goes in the first lane free at its start.
pub(super) fn lanes(blocks: &[Block]) -> Vec<Vec<&Block>> {
    let mut sorted: Vec<&Block> = blocks.iter().collect();
    sorted.sort_by_key(|b| (b.start, b.end));
    let mut lanes: Vec<Vec<&Block>> = vec![];
    for b in sorted {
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
const SUBJECT_LIGHT: [Color; 10] = [
    color!(0x1d5fbf), // cobalt blue
    color!(0x0d8a6a), // emerald teal
    color!(0x7048c6), // violet
    color!(0xb86b00), // amber ochre
    color!(0x0284a8), // sky cyan
    color!(0xb03a7e), // plum magenta
    color!(0x4f8419), // moss green
    color!(0x3f51b5), // indigo
    color!(0xb4532a), // terracotta bronze
    color!(0x3b7a8c), // steel teal
];
const SUBJECT_DARK: [Color; 10] = [
    color!(0x7eb4ff),
    color!(0x5ad6b2),
    color!(0xb69bff),
    color!(0xf2b65e),
    color!(0x5ccbe8),
    color!(0xea8fc4),
    color!(0x9ed16b),
    color!(0x92a0f8),
    color!(0xe89c78),
    color!(0x83bfd0),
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
pub(super) fn subject_accent(p: Colors, palette: &BTreeMap<String, usize>, title: &str) -> Color {
    let colors = if p.dark() {
        &SUBJECT_DARK
    } else {
        &SUBJECT_LIGHT
    };
    let key = subject_key(title);
    let idx = palette.get(&key).copied().unwrap_or_else(|| {
        let mut hash = 2166136261u32;
        for b in key.as_bytes() {
            hash ^= u32::from(*b);
            hash = hash.wrapping_mul(16777619);
        }
        hash as usize % colors.len()
    });
    colors[idx % colors.len()]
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
const SHORT: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

impl App {
    pub(super) fn subject_palette<'b>(
        &self,
        ref_day: NaiveDate,
        extra: impl IntoIterator<Item = &'b str>,
    ) -> BTreeMap<String, usize> {
        let win_start = ref_day - Days::new(45);
        let win_end = ref_day + Days::new(45);
        let mut keys = BTreeSet::new();
        let insert = |keys: &mut BTreeSet<String>, name: &str| {
            let key = subject_key(name);
            if !key.is_empty() {
                keys.insert(key);
            }
        };
        for c in self
            .portal
            .classes
            .iter()
            .filter(|c| c.from <= win_end && c.until >= win_start)
        {
            insert(&mut keys, &c.name);
        }
        if keys.is_empty() {
            for c in &self.portal.classes {
                insert(&mut keys, &c.name);
            }
        }
        for name in extra {
            insert(&mut keys, name);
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
    // The hours of one day: hour lines, its lessons and exams in lanes, and the time now.
    #[allow(clippy::too_many_arguments)]
    fn day_column<'a>(
        &self,
        p: Colors,
        day: NaiveDate,
        blocks: &[Block],
        span: (u32, u32),
        hour: f32,
        big: bool,
        palette: &BTreeMap<String, usize>,
        day_width: f32,
    ) -> El<'a> {
        let (from, to) = span;
        let height = (to - from) as f32 * hour;
        let stack_h = height + f32::from(big);
        let y = |t: NaiveTime| ((hours_of(t) - from as f32) * hour).clamp(0., height);
        let mut lines = Column::new().width(Fill);
        for _ in from..to {
            lines = lines
                .push(line(p.line.scale_alpha(if big { 0.9 } else { 0.7 })))
                .push(space().height(hour - 1.));
        }
        if big {
            lines = lines.push(line(p.line.scale_alpha(0.9)));
        }
        let lanes = lanes(blocks);
        let lane_w = if lanes.is_empty() {
            day_width
        } else {
            day_width / lanes.len() as f32
        };
        let abbreviate = !big || lane_w < 104.;
        let mut lanes_row = Row::new().spacing(2).height(stack_h).width(Fill);
        for lane in lanes {
            let mut stack = widget::Stack::new().width(Fill).height(stack_h);
            for b in lane {
                let top = y(b.start);
                let min_h = if big { 22. } else { 6. };
                let h = (y(b.end) - top).max(min_h).min((height - top).max(min_h));
                stack = stack.push(column![
                    space().height(top),
                    self.block(p, b, h, big, palette, abbreviate)
                ]);
            }
            lanes_row = lanes_row.push(stack);
        }
        let mut layers = widget::Stack::new()
            .width(Fill)
            .height(stack_h)
            .push(lines)
            .push(container(lanes_row).padding([0, if big { 3 } else { 1 }]));
        let now = self.now;
        if day == now.date() && (from as f32..to as f32).contains(&hours_of(now.time())) {
            let mark = container(space())
                .width(Fill)
                .height(2)
                .style(move |_| panel(p.danger, 1));
            layers = layers.push(column![space().height((y(now.time()) - 1.).max(0.)), mark]);
        }
        layers.into()
    }
    fn block<'a>(
        &self,
        p: Colors,
        b: &Block,
        height: f32,
        big: bool,
        palette: &BTreeMap<String, usize>,
        abbreviate: bool,
    ) -> El<'a> {
        // Solid fills, so the hour lines stop at a block instead of running through it.
        let base = if big { p.paper } else { p.sky }.scale_alpha(p.ink.a);
        let soft_lesson = if p.dark() {
            p.muted
        } else {
            mix(p.ink, p.muted, 0.55)
        };
        let accent = subject_accent(p, palette, &b.title);
        let (bg, edge, ink, soft) = match b.kind {
            Kind::Lesson => {
                let fill_k = if big {
                    if p.dark() { 0.20 } else { 0.15 }
                } else if p.dark() {
                    0.26
                } else {
                    0.20
                };
                let edge_k = if p.dark() { 0.52 } else { 0.45 };
                let ink = if !big && !p.dark() {
                    mix(p.ink, accent, 0.35)
                } else {
                    p.ink
                };
                (
                    mix(base, accent, fill_k),
                    mix(base, accent, edge_k),
                    ink,
                    soft_lesson,
                )
            }
            Kind::Off => (base, p.rule.scale_alpha(0.6), p.muted, p.muted),
            Kind::Exam => (
                mix(base, p.danger, 0.15),
                mix(base, p.danger, 0.55),
                p.ink,
                p.danger,
            ),
        };
        let time = format!(
            "{}–{}",
            b.start.format("%H:%M"),
            if b.kind == Kind::Exam {
                String::new()
            } else {
                b.end.format("%H:%M").to_string()
            }
        );
        let time = time.trim_end_matches('–').to_owned();
        let name = short_name(&b.title);
        let abbrev = abbrev_name(name);
        let shown = if abbreviate && !abbrev.is_empty() {
            abbrev.as_str()
        } else {
            name
        };
        let title = match b.kind {
            Kind::Off => format!("Nghỉ: {shown}"),
            Kind::Exam => format!("Thi: {shown}"),
            Kind::Lesson => shown.to_owned(),
        };
        let full_title = match b.kind {
            Kind::Off => format!("Nghỉ: {}", b.title),
            Kind::Exam => format!("Thi: {}", b.title),
            Kind::Lesson => b.title.clone(),
        };
        let mut about = time.clone();
        if !b.detail.is_empty() {
            about.push_str(", ");
            about.push_str(&b.detail);
        }
        let style = move |_: &Theme| {
            panel(bg, if big { 6 } else { 3 }).border(
                border::rounded(if big { 6 } else { 3 })
                    .color(edge)
                    .width(1),
            )
        };
        let body: El = if big {
            // As much as the block has room for: the name, then when and where, then all of it.
            let one = text::Wrapping::None;
            let words = if height < 30. {
                column![label(title.clone(), 11, ink).font(BOLD).wrapping(one)]
            } else if height < 50. {
                column![
                    label(title.clone(), 12, ink).font(BOLD).wrapping(one),
                    label(about.clone(), 11, soft).wrapping(one)
                ]
            } else {
                let mut words = column![
                    label(title.clone(), 12, ink).font(BOLD),
                    label(time, 11, soft)
                ];
                if !b.detail.is_empty() {
                    words = words.push(label(b.detail.clone(), 11, soft));
                }
                words
            }
            .spacing(1);
            let card = container(words)
                .padding([if height < 30. { 2 } else { 3 }, 6])
                .width(Fill)
                .height(height)
                .clip(true);
            if b.kind == Kind::Exam {
                button(card)
                    .on_press(Msg::PlannerExams)
                    .padding(0)
                    .width(Fill)
                    .style(move |_, s| button::Style {
                        background: Some(
                            if matches!(s, button::Status::Hovered | button::Status::Pressed) {
                                mix(base, p.danger, 0.24)
                            } else {
                                bg
                            }
                            .into(),
                        ),
                        border: border::rounded(6).color(edge).width(1),
                        text_color: ink,
                        ..Default::default()
                    })
                    .into()
            } else {
                card.style(style).into()
            }
        } else if height >= 14. && !abbrev.is_empty() {
            let size = if abbrev.chars().count() <= 4 && height >= 18. {
                10
            } else {
                9
            };
            container(
                label(abbrev, size, ink)
                    .font(BOLD)
                    .wrapping(text::Wrapping::None),
            )
            .center_x(Fill)
            .center_y(height)
            .padding([0, 1])
            .clip(true)
            .style(style)
            .into()
        } else {
            container(space())
                .width(Fill)
                .height(height)
                .style(style)
                .into()
        };
        let caption = container(column![
            label(full_title, 13, p.ink).font(BOLD),
            label(about, 12, p.muted)
        ])
        .padding([6, 10])
        .max_width(260)
        .style(move |_| p.surface(8));
        // Screenshots for the README must not catch a tooltip under the resting pointer.
        #[cfg(debug_assertions)]
        if self.shots.is_some() {
            return body;
        }
        widget::tooltip(body, caption, widget::tooltip::Position::Top)
            .gap(4)
            .into()
    }
    // The small week beside the lists: the timetable at a glance, event types above it.
    pub(super) fn mini_week<'a>(&self, p: Colors, items: &[&'a Item]) -> El<'a> {
        const GUTTER: f32 = 18.;
        const HOUR: f32 = 13.;
        let days = self.week_days();
        let blocks: Vec<Vec<Block>> = days.iter().map(|&d| self.blocks(d)).collect();
        let palette =
            self.subject_palette(days[0], blocks.iter().flatten().map(|b| b.title.as_str()));
        let (from, to) = span(&blocks);
        let mut head = Row::new().push(space().width(GUTTER));
        let mut dots = Row::new().push(space().width(GUTTER)).height(8);
        let mut grid = Row::new().width(Fill);
        let mut gutter = Column::new().width(GUTTER);
        for h in from..to {
            let mark = if h % 2 == 1 || h == from {
                label(h.to_string(), 10, p.muted)
            } else {
                label("", 10, p.muted)
            };
            gutter = gutter.push(container(mark).height(HOUR).align_top(HOUR));
        }
        grid = grid.push(gutter);
        for (n, &day) in days.iter().enumerate() {
            let today = day == self.now.date();
            let selected = self.day == Some(day);
            let number = label(
                day.day().to_string(),
                13,
                if today { p.paper } else { p.ink },
            )
            .font(BOLD);
            let pill = container(number).center(24).style(move |_| {
                let base = panel(if today { p.blue } else { CLEAR }, 12);
                if today && selected {
                    base.border(border::rounded(12).width(2).color(p.ink))
                } else {
                    base
                }
            });
            let cell = column![label(SHORT[n], 11, p.muted), pill]
                .spacing(2)
                .align_x(Center);
            head = head.push(
                button(container(cell).center_x(Fill))
                    .width(Fill)
                    .padding([4, 0])
                    .on_press(Msg::Day(day))
                    .style(move |_, s| button::Style {
                        background: Some(
                            if s == button::Status::Pressed {
                                p.tint
                            } else if s == button::Status::Hovered || selected {
                                p.hover
                            } else {
                                CLEAR
                            }
                            .into(),
                        ),
                        border: border::rounded(8),
                        ..Default::default()
                    }),
            );
            let due = Self::due_on(items, day);
            dots = dots.push(
                container(week_marks(
                    p,
                    &blocks[n],
                    &due,
                    !self.google_on(day).is_empty(),
                ))
                .center_x(Fill),
            );
            grid = grid.push(
                container(self.day_column(
                    p,
                    day,
                    &blocks[n],
                    (from, to),
                    HOUR,
                    false,
                    &palette,
                    0.,
                ))
                .padding([0, 1]),
            );
        }
        column![
            head,
            space().height(4),
            dots,
            space().height(8),
            grid,
            container(legend(p))
                .padding(padding::top(10))
                .center_x(Fill)
        ]
        .width(Fill)
        .into()
    }

    // The planner over the page: a week by the hour, or the whole month with what each day holds.
    pub(super) fn planner_view(&self, p: Colors, width: f32, height: f32) -> El<'_> {
        let week = self.calendar_week;
        let compact = width < 760.;
        let days = self.week_days();
        let items: Vec<&Item> = self
            .items
            .iter()
            .filter(|i| i.site == agenda::PERSONAL || self.uses(i.site))
            .collect();
        let (title, summary) = if week {
            let mut lessons = 0;
            let mut exams = 0;
            for &d in &days {
                for b in self.blocks(d) {
                    match b.kind {
                        Kind::Lesson => lessons += 1,
                        Kind::Exam => exams += 1,
                        Kind::Off => {}
                    }
                }
            }
            let due: Vec<_> = items
                .iter()
                .filter(|i| days.contains(&i.due.date()))
                .collect();
            let google: usize = days.iter().map(|&d| self.google_on(d).len()).sum();
            let personal = due.iter().filter(|i| i.site == agenda::PERSONAL).count();
            let mut summary = day_summary(lessons, due.len() - personal, exams, personal + google);
            if summary.is_empty() {
                summary = "Tuần này chưa có việc nào".into();
            }
            (format!("Tuần {}", week_title(days[0])), summary)
        } else {
            let m = first(self.calendar_date);
            let title = if m.year() == self.now.year() {
                format!("Tháng {}", m.month())
            } else {
                format!("Tháng {}/{}", m.month(), m.year())
            };
            (title, String::new())
        };
        let away = if week {
            !days.contains(&self.now.date())
        } else {
            first(self.calendar_date) != first(self.now.date())
        };
        let views = segmented(
            p,
            if compact { 48 } else { 60 },
            vec![
                ("Tuần".into(), week, Msg::CalendarView(true)),
                ("Tháng".into(), !week, Msg::CalendarView(false)),
            ],
        );
        let mut words =
            column![label(title, if compact { 18 } else { 22 }, p.ink).font(BOLD)].spacing(2);
        if !summary.is_empty() {
            words = words.push(label(summary, 13, p.muted));
        }
        let today_btn =
            away.then(|| p.text_action(label("Hôm nay", 14, p.blue), Msg::PlannerToday));
        let prev_btn = p.tip(
            p.square("left", Msg::Shift(-1)),
            if week {
                "Tuần trước"
            } else {
                "Tháng trước"
            },
        );
        let next_btn = p.tip(
            p.square("right", Msg::Shift(1)),
            if week { "Tuần sau" } else { "Tháng sau" },
        );
        let ctda_btn = (!self.preview && self.studies.is_fit_ctda()).then(|| {
            p.text_action(
                row![label("TKB (PDF)", 14, p.blue), icon("file", 14, p.blue)]
                    .spacing(4)
                    .align_y(Center),
                school::Kind::Timetable.open(),
            )
        });
        let add_btn = self
            .google
            .as_ref()
            .filter(|s| !s.calendar.is_empty())
            .map(|_| {
                p.text_action(
                    label("+ Sự kiện", 14, p.blue),
                    Msg::Google(gcal::Action::Edit(String::new())),
                )
            });
        let close_btn = p.tip(p.square("close", Msg::Close), "Đóng (Esc)");
        let header: El<'_> = if compact {
            column![
                row![words.width(Fill), close_btn]
                    .spacing(6)
                    .align_y(Center),
                row![
                    views,
                    gap(),
                    today_btn,
                    prev_btn,
                    next_btn,
                    ctda_btn,
                    add_btn
                ]
                .spacing(4)
                .align_y(Center),
            ]
            .spacing(8)
            .into()
        } else {
            row![
                words.width(Fill),
                today_btn,
                prev_btn,
                next_btn,
                ctda_btn,
                add_btn,
                views,
                close_btn
            ]
            .spacing(4)
            .align_y(Center)
            .into()
        };
        // Moving by a week or a month fades the new days in, as the small calendar does.
        let q = if matches!(self.change, Some(Change::Calendar(_))) {
            p.entrance(self.changed_alpha())
        } else {
            p
        };
        let editor = self.google_editor(p);
        let body = if editor.is_some() && height < 560. {
            space().height(Fill).into()
        } else if week {
            self.planner_week(q, &items, compact)
        } else {
            let reserve = if editor.is_some() { 260. } else { 0. };
            self.planner_month(q, &items, (height - 142. - reserve).max(160.), compact)
        };
        let mut content = column![header];
        if let Some(editor) = editor {
            content = content.push(editor);
        }
        content = content.push(body).push(container(legend(p)).center_x(Fill));
        container(content.spacing(12))
            .padding(if compact { 14 } else { 20 })
            .width(width)
            .height(height)
            .style(move |_| {
                panel(p.paper.scale_alpha(p.ink.a), 16)
                    .border(border::rounded(16).color(p.line).width(1))
            })
            .into()
    }
    fn planner_week<'a>(&'a self, p: Colors, items: &[&'a Item], compact: bool) -> El<'a> {
        let gutter_w: f32 = if compact { 34. } else { 52. };
        let days = self.week_days();
        let blocks: Vec<Vec<Block>> = days.iter().map(|&d| self.blocks(d)).collect();
        let palette =
            self.subject_palette(days[0], blocks.iter().flatten().map(|b| b.title.as_str()));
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
            head = head.push(rule().height(64)).push(
                p.btn(
                    container(
                        column![
                            label(name, 12, if today { p.blue } else { p.muted }),
                            pill,
                            week_marks(p, &blocks[n], due, !google.is_empty())
                        ]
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
                    chips = chips.push(self.due_chip(p, i, compact, false));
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
                    chips = chips.push(self.due_chip(p, i, compact, false));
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
                let tint = if day == self.now.date() {
                    p.blue.scale_alpha(0.035)
                } else {
                    CLEAR
                };
                grid = grid.push(rule().height(grid_h + 1.)).push(
                    container(
                        self.day_column(p, day, &blocks[n], span, hour, true, &palette, day_width),
                    )
                    .width(Fill)
                    .style(move |_| panel(tint, 0)),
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
    fn due_chip<'a>(&self, p: Colors, i: &'a Item, compact: bool, wrap: bool) -> El<'a> {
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
                Msg::Detail(i.key()),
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
        let palette = self.subject_palette(
            m,
            (0..weeks * 7).flat_map(|d| {
                self.lessons_on(start + Days::new(d as u64))
                    .into_iter()
                    .map(|l| l.name)
            }),
        );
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
                let has_exam = !exams.is_empty();
                for (at, name, _) in exams {
                    let name = short_name(name);
                    let words = if compact {
                        name.to_owned()
                    } else {
                        format!("{} {name}", at.format("%H:%M"))
                    };
                    let exam_bg = mix(p.paper, p.danger, 0.15).scale_alpha(p.ink.a);
                    let exam_edge = mix(p.paper, p.danger, 0.55).scale_alpha(p.ink.a);
                    lines.push(
                        button(
                            container(label(words, 11, p.ink).font(BOLD).wrapping(wrap))
                                .width(Fill)
                                .clip(true),
                        )
                        .on_press(Msg::PlannerExams)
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
                            border: border::rounded(4).width(1).color(exam_edge),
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
                    lines.push(self.due_chip(p, i, compact, !compact));
                }
                let lessons: Vec<_> = self
                    .lessons_on(day)
                    .into_iter()
                    .filter(|l| !l.off)
                    .collect();
                let held = lessons.len();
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
                let top = row![
                    number,
                    marks(p, held > 0, has_exam, &due, !self.google_on(day).is_empty())
                ]
                .align_y(Center)
                .spacing(6);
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
        vertical_scroll(p, container(grid).padding(padding::right(10)))
            .height(Fill)
            .into()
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
    fn overlapping_lessons_sit_side_by_side() {
        let day = vec![
            block(at(7, 30), at(9, 50)),
            block(at(9, 0), at(11, 0)),
            block(at(10, 0), at(11, 30)),
        ];
        let lanes = lanes(&day);
        let starts: Vec<Vec<u32>> = lanes
            .iter()
            .map(|l| l.iter().map(|b| b.start.hour()).collect())
            .collect();
        assert_eq!(starts, [vec![7, 10], vec![9]]);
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
