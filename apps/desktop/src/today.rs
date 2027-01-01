// The Today page: the date, the classes still to come as blocks under the time marker, then the
// work due today and tomorrow. It only rearranges data the other sections already hold.
use super::*;
use chrono::NaiveTime;
use iced::widget::{column, row};
use planner::{Block, Kind};

// A deadline before 05:00 belongs to the night before, as the timeline already says.
fn study_day(at: NaiveDateTime) -> NaiveDate {
    if at.hour() < 5 {
        at.date() - chrono::Days::new(1)
    } else {
        at.date()
    }
}

pub(super) fn keep(item: &Item, now: NaiveDateTime) -> bool {
    item.due > now
        || ((item.site == agenda::PERSONAL || item.status != Status::Submitted)
            && study_day(item.due) == study_day(now))
}
#[derive(Default)]
pub(super) struct Plan<'a> {
    // Not submitted, due today, including ones already past.
    pub(super) today: Vec<&'a Item>,
    pub(super) tomorrow: Vec<&'a Item>,
}

pub(super) fn plan<'a>(items: impl Iterator<Item = &'a Item>, now: NaiveDateTime) -> Plan<'a> {
    // Days follow the calendar, so after midnight Ngày mai still means the date shown beside
    // it. Last night's deadlines (before 05:00) stay in Today until morning.
    let today = now.date();
    let night = study_day(now);
    let mut open: Vec<&Item> = items.filter(|i| i.status != Status::Submitted).collect();
    open.sort_by_key(|i| i.due);
    let mut plan = Plan::default();
    for i in open {
        let day = study_day(i.due);
        if day == today || day == night {
            plan.today.push(i);
        } else if day == today + chrono::Days::new(1) {
            plan.tomorrow.push(i);
        }
    }
    plan
}

// A row of a list: nothing under it until chosen, or under the pointer where the list has no
// ground of its own that flows.
pub(super) fn row_style(
    p: Colors,
    chosen: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: if chosen {
            Some(p.soft.into())
        } else {
            (matches!(status, button::Status::Hovered | button::Status::Pressed)
                && !controls::flowing())
            .then(|| p.soft.scale_alpha(0.6).into())
        },
        text_color: p.ink,
        border: border::rounded(15),
        ..Default::default()
    }
}

// What fits on three lines broken between words: a longer name would push the room out of its block.
fn three_lines(s: &str, per_line: usize) -> String {
    let (mut lines, mut used, mut kept) = (1, 0, 0);
    for word in s.split_inclusive(' ') {
        let n = word.trim_end().chars().count();
        if used > 0 && used + n > per_line {
            lines += 1;
            used = 0;
        }
        if lines > 3 {
            return format!("{}…", s[..kept].trim_end());
        }
        used += word.chars().count();
        kept += word.len();
    }
    s.to_owned()
}

// Cuts long text at a word and marks the cut.
pub(super) fn shorten(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_owned();
    }
    let cut: String = s.chars().take(max.saturating_sub(1)).collect();
    let end = cut
        .rfind(' ')
        .filter(|&n| n > cut.len() / 2)
        .unwrap_or(cut.len());
    format!("{}…", cut[..end].trim_end_matches([' ', ',', ':']))
}

// The words of the time marker before or during a class, and how far the wait (the last hour)
// or the class has gone, 0 to 1.
pub(super) fn countdown(
    start: NaiveDateTime,
    end: NaiveDateTime,
    now: NaiveDateTime,
) -> (String, f32) {
    let minutes = |to: NaiveDateTime| ((to - now).num_seconds() + 59) / 60;
    let (left, progress) = if now < start {
        let left = minutes(start);
        (left, 1. - left as f32 / 60.)
    } else {
        let length = (end - start).num_seconds().max(1);
        (
            minutes(end),
            (now - start).num_seconds() as f32 / length as f32,
        )
    };
    let words = match (left / 60, left % 60) {
        (0, m) => format!("Còn {m} phút"),
        (h, 0) => format!("Còn {h} giờ"),
        (h, m) => format!("Còn {h} giờ {m} phút"),
    };
    (words, progress.clamp(0., 1.))
}

// Between two blocks of a day, and between the tracks of the page.
const GAP: f32 = 12.;

// Where the second of two columns starts and how wide a column is.
// How wide the details of a pressed lesson may get, so its close button stays by the name.
const DETAIL: f32 = 520.;

fn two_columns(window: f32, width: f32) -> (f32, f32) {
    let gap = if window >= 1060. { 72. } else { 48. };
    let column = ((width - gap) / 2.).floor();
    (column + gap, column)
}

// The widths of the day's blocks. The first is the large one, and the later ones line up with
// the columns below.
pub(super) fn widths(n: usize, window: f32, width: f32) -> Vec<f32> {
    if n == 0 {
        return vec![];
    }
    let gaps = GAP * (n - 1) as f32;
    let first = if n == 1 {
        width
    } else if window >= 1300. {
        let third = ((width - 144.) / 3.).floor();
        (if n == 2 { 2. } else { 1. }) * (third + 72.) - GAP
    } else if window >= 900. && n < 5 {
        two_columns(window, width).0 - GAP
    } else {
        ((width - gaps) * 2. / (2. + 1.3 * (n - 1) as f32)).round()
    };
    let rest = (width - first - gaps) / (n - 1).max(1) as f32;
    (0..n).map(|i| if i == 0 { first } else { rest }).collect()
}

// Classes and exams not yet ended, in start order.
fn to_come(mut blocks: Vec<Block>, day: NaiveDate, now: NaiveDateTime) -> Vec<Block> {
    blocks.retain(|b| day.and_time(b.end) > now);
    blocks.sort_by_key(|b| b.start);
    blocks
}

// About how many characters of the design's type fit a line.
fn chars(width: f32, size: f32) -> usize {
    (width / (size * 0.54)).max(4.) as usize
}

fn hm(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

// A heading over a column, with what stands at its right end.
pub(super) fn heading<'a>(p: Colors, words: String, end: Option<El<'a>>) -> El<'a> {
    let mut line = row![
        sized(words, 18., p.ink)
            .font(BOLD)
            .wrapping(text::Wrapping::None)
            .width(Fill)
    ]
    .align_y(Center)
    .height(36);
    if let Some(end) = end {
        line = line.push(end);
    }
    container(line).padding([0, 12]).into()
}

// The round blue plus of a list of work; `today` starts the new task on today's date.
pub(super) fn add_button(p: Colors, today: bool) -> El<'static> {
    let msg = Msg::Personal(personal::Action::New(today));
    let plus = controls::lively("plus", 19, p.on_blue, 34., false, (0., 0.));
    let face = control(plus)
        .padding(0)
        .on_press(msg.clone())
        .style(move |_, status| button::Style {
            background: Some(
                match status {
                    button::Status::Hovered | button::Status::Pressed => mix(p.blue, p.ink, 0.15),
                    _ => p.blue,
                }
                .into(),
            ),
            border: border::rounded(17),
            ..Default::default()
        });
    let (live, alpha) = (true, p.ink.a);
    let face = controls::with(face, controls::Wings { live, alpha });
    hatch::focusable(p, p.tip(face, "Thêm việc"), msg, 17.)
}

// A line of the page with one blue action after it.
fn suggestion<'a>(p: Colors, words: &'a str, action: &'static str, msg: Msg) -> El<'a> {
    row![
        sized(words, 15., p.ink),
        p.text_action(sized(action, 15., p.blue).font(BOLD), msg)
    ]
    .spacing(6)
    .align_y(Center)
    .wrap()
    .into()
}

impl App {
    // Work of this student that is neither handed in nor marked done.
    pub(super) fn open_work(&self) -> impl Iterator<Item = &Item> {
        self.items
            .iter()
            .filter(|i| i.site == agenda::PERSONAL || self.uses(i.site))
            .filter(|i| {
                i.status != Status::Submitted && !self.completed.contains(&i.completion_key())
            })
    }

    fn day_blocks(&self, day: NaiveDate) -> Vec<Block> {
        self.blocks(day)
            .into_iter()
            .filter(|b| b.key.is_empty() || !self.completed.contains(&b.key))
            .collect()
    }

    // The first day after today with a class or an exam.
    pub(super) fn next_day_with_blocks(&self) -> Option<(NaiveDate, Block)> {
        let today = self.now.date();
        // An exam may be announced further ahead than two weeks.
        let exams = self.scheduled_exams(None);
        next_day(today, exams.iter().map(|e| e.0.date()), |day| {
            self.day_blocks(day)
        })
    }

    // Whether this term's lessons are spread over both campuses; only then does a block say
    // which one.
    fn two_campuses(&self) -> bool {
        let today = self.now.date();
        let mut seen = self
            .portal
            .classes
            .iter()
            .filter(|c| (c.from..=c.until).contains(&today))
            .filter_map(|c| portal::campus(&c.room));
        seen.next()
            .is_some_and(|first| seen.any(|other| other != first))
    }

    // The room a class is held in, where it was before a change moved it, and its campus.
    pub(super) fn room_of(
        &self,
        day: NaiveDate,
        b: &Block,
    ) -> (String, Option<String>, Option<&'static str>) {
        if b.kind == Kind::Exam {
            return (self.exam_room(day, &b.title, b.start), None, None);
        }
        let Some(l) = self
            .lessons_on(day)
            .into_iter()
            .find(|l| lesson_key(day, l) == b.key)
        else {
            return Default::default();
        };
        let usual = self
            .portal
            .classes
            .iter()
            .find(|c| c.code == l.code && c.on(day) && c.start == l.start);
        let room = portal::room_name(l.room).to_owned();
        let was = usual
            .filter(|_| l.note == Some("Đổi phòng"))
            .map(|c| portal::room_name(&c.room).to_owned())
            .filter(|was| *was != room && !was.is_empty());
        // A change names only the room; the campus stays that of the timetable.
        let campus = portal::campus(l.room).or_else(|| usual.and_then(|c| portal::campus(&c.room)));
        (room, was, campus)
    }

    // One tall block of the day: name and time at the top, the room large at the bottom.
    fn tall_block(
        &self,
        p: Colors,
        day: NaiveDate,
        b: &Block,
        next: bool,
        width: f32,
    ) -> El<'static> {
        let height = if self.width >= 1300. { 184. } else { 160. };
        let narrow = width < 210.;
        let x = if narrow { 14. } else { 18. };
        let shape = if narrow {
            hatch::shape(16., 0.60, 0.66)
        } else {
            hatch::shape(16., 0.47, 0.74)
        };
        let kind = match b.kind {
            Kind::Exam => hatch::Kind::Exam,
            _ if next => hatch::Kind::Next,
            _ => hatch::Kind::Normal,
        };
        let paint = self.course_paint(p, &b.title, kind);
        let name = planner::short_name(&b.title);
        let title = match b.kind {
            Kind::Exam => format!("Thi {name}"),
            _ => name.to_owned(),
        };
        let running = day == self.now.date() && self.now.time() >= b.start;
        let (room, was, campus) = self.room_of(day, b);
        let mut time = if width < 132. || b.kind == Kind::Exam {
            hm(b.start)
        } else if running {
            format!("Đang học, đến {}", hm(b.end))
        } else {
            format!("{} đến {}", hm(b.start), hm(b.end))
        };
        if let Some(campus) = campus.filter(|_| width >= 132. && self.two_campuses()) {
            time = format!("{time}, cơ sở {campus}");
        }
        let room_width = width - 2. * x + 6.;
        let top = column![
            sized(
                // Bold type, and a column that wraps early: a little less than the estimate.
                three_lines(&title, chars(room_width - 8., 17.5)),
                17.5,
                paint.text
            )
            .font(BOLD)
            .line_height(text::LineHeight::Relative(1.24)),
            space().height(2),
            sized(time, 14.5, paint.text.scale_alpha(hatch::QUIET)),
        ];
        let mut bottom = Column::new();
        if let Some(was) = was {
            bottom = bottom.push(sized(
                format!("đổi từ {was}"),
                14.,
                paint.text.scale_alpha(hatch::QUIET),
            ));
        }
        bottom = bottom.push(
            sized(shorten(&room, chars(room_width, 26.)), 26., paint.text)
                .font(BOLD)
                .line_height(text::LineHeight::Relative(1.2))
                .wrapping(text::Wrapping::None),
        );
        let content = column![top, space().height(Fill), bottom].padding(iced::Padding {
            top: 13.,
            right: x - 5.,
            bottom: 11.,
            left: x,
        });
        let msg = if b.kind == Kind::Exam {
            Msg::ShowExam(day, b.title.clone(), b.start)
        } else {
            Msg::LessonOpen(Some(b.key.clone()))
        };
        self.press_block(content.into(), paint, shape, width, height, msg)
    }

    // A one-row block: a class or exam of a coming day in its list.
    fn low_block(&self, p: Colors, day: NaiveDate, b: &Block, width: f32) -> El<'static> {
        let kind = match b.kind {
            Kind::Exam => hatch::Kind::Exam,
            _ => hatch::Kind::Normal,
        };
        let paint = self.course_paint(p, &b.title, kind);
        let name = planner::short_name(&b.title);
        let title = match b.kind {
            Kind::Exam => format!("Thi {name}"),
            _ => name.to_owned(),
        };
        let mut about = format!("{} đến {}", hm(b.start), hm(b.end));
        if b.kind == Kind::Exam {
            about = hm(b.start);
        }
        let (room, _, campus) = self.room_of(day, b);
        if !room.is_empty() {
            about = format!("{about}, phòng {room}");
        }
        if let Some(campus) = campus.filter(|_| self.two_campuses()) {
            about = format!("{about}, {campus}");
        }
        let content = container(column![
            sized(shorten(&title, chars(width - 36., 16.5)), 16.5, paint.text)
                .font(BOLD)
                .line_height(text::LineHeight::Relative(1.35))
                .wrapping(text::Wrapping::None),
            sized(
                shorten(&about, chars(width - 36., 14.5)),
                14.5,
                paint.text.scale_alpha(hatch::QUIET)
            )
            .wrapping(text::Wrapping::None),
        ])
        .padding([0, 18])
        .center_y(Fill);
        let msg = if b.kind == Kind::Exam {
            Msg::ShowExam(day, b.title.clone(), b.start)
        } else {
            Msg::LessonOpen(Some(b.key.clone()))
        };
        self.press_block(
            content.into(),
            paint,
            hatch::shape(15., 0.52, 0.95),
            width,
            66.,
            msg,
        )
    }

    fn press_block(
        &self,
        content: El<'static>,
        paint: hatch::Paint,
        shape: hatch::Shape,
        width: f32,
        height: f32,
        msg: Msg,
    ) -> El<'static> {
        let p = if self.dark { DARK } else { LIGHT };
        let open = matches!(&msg, Msg::LessonOpen(key) if *key == self.lesson_open);
        let press = control(content)
            .width(width)
            .height(height)
            .padding(0)
            .clip(true)
            .on_press(msg.clone())
            .style(move |_, s| button::Style {
                text_color: paint.text,
                border: paint.edge(p, shape.radius, open, s),
                ..Default::default()
            });
        hatch::focusable(p, hatch::block(press, paint, shape), msg, shape.radius)
    }

    pub(super) fn course_paint(&self, p: Colors, name: &str, kind: hatch::Kind) -> hatch::Paint {
        hatch::paint(
            planner::subject_index(&self.palette(), name),
            kind,
            p.dark(),
        )
    }

    // The date, and at the right end what is being fetched and the exam coming soon.
    fn title_row(&self, p: Colors) -> El<'_> {
        let today = self.now.date();
        let title = format!(
            "{}, {} tháng {}",
            weekday(today),
            today.day(),
            today.month()
        );
        let mut line = row![
            sized(title, 28., p.ink)
                .font(BOLD)
                .line_height(text::LineHeight::Relative(1.24))
                .width(Fill)
        ]
        .spacing(16)
        .align_y(Center)
        .height(42);
        if !self.preview && (self.busy || self.classroom.busy()) {
            line = line.push(sized("Đang cập nhật", 14.5, p.muted));
        } else if let Some(message) = self.error.as_deref() {
            line = line.push(
                row![
                    sized(shorten(message, 48), 14.5, p.danger),
                    p.text_action(sized("Thử lại", 14.5, p.blue).font(BOLD), Msg::Reload)
                ]
                .align_y(Center)
                .spacing(4),
            );
        }
        let soon = (1..=7)
            .map(|n| today + chrono::Days::new(n))
            .find_map(|day| {
                let (at, name, _) = self.exams_on(day).into_iter().next()?;
                Some((at, name.to_owned()))
            });
        if self.width >= 700.
            && let Some((at, name)) = soon
        {
            let left = exams::countdown(at.date(), today).to_lowercase();
            let words = row![
                sized(format!("Thi {}", planner::short_name(&name)), 15.5, p.muted),
                sized(left, 15.5, p.ink).font(BOLD)
            ]
            .spacing(8);
            line = line.push(
                container(p.text_action(words, Msg::ShowExam(at.date(), name, at.time())))
                    // The words end with the page, not their ground.
                    .padding(padding::right(-10.)),
            );
        }
        container(line).padding([0, 12]).into()
    }

    // The marker and the blocks: today's classes still to come, or the next day's first one.
    fn day_strip(&self, p: Colors, width: f32) -> El<'_> {
        let now = self.now;
        let today = now.date();
        let blocks = to_come(self.day_blocks(today), today, now);
        let pad = |e: El<'static>| -> El<'static> { container(e).padding([0, 12]).into() };
        if !blocks.is_empty() {
            let sizes = widths(blocks.len(), self.width, width);
            let b = &blocks[0];
            let (words, progress) = countdown(today.and_time(b.start), today.and_time(b.end), now);
            let mut line = Row::new().spacing(GAP);
            for (n, (b, &w)) in blocks.iter().zip(&sizes).enumerate() {
                line = line.push(self.tall_block(p, today, b, n == 0, w));
            }
            return column![
                pad(hatch::marker(p, words, progress, sizes[0])),
                space().height(10),
                pad(line.into()),
            ]
            .push(blocks.iter().enumerate().find_map(|(n, b)| {
                let left: f32 = sizes[..n].iter().map(|w| w + GAP).sum();
                let left = left.min((width - DETAIL).max(0.));
                let detail = self.opened_lesson(p, today, b)?;
                Some(container(detail).padding(padding::left(12. + left).top(16)))
            }))
            .into();
        }
        let headline = day_over(
            self.lessons_on(today).iter().any(|l| !l.off),
            !self.exams_on(today).is_empty(),
        );
        let mut words = column![
            sized(headline, 22., p.ink)
                .font(BOLD)
                .line_height(text::LineHeight::Relative(1.24))
        ]
        .spacing(4);
        let Some((day, b)) = self.next_day_with_blocks() else {
            return container(words).padding([0, 12]).into();
        };
        let name = match (day - today).num_days() {
            1 => "ngày mai".to_owned(),
            n if n < 7 => weekday(day).to_owned(),
            _ => format!("{} tháng {}", day.day(), day.month()),
        };
        words = words.push(sized(
            coming_up(b.kind == Kind::Exam, &hm(b.start), &name),
            16.,
            p.muted,
        ));
        let mut label = name;
        if let Some(first) = label.chars().next() {
            label.replace_range(..first.len_utf8(), &first.to_uppercase().to_string());
        }
        let (second, column_width) = if self.narrow() {
            (0., width)
        } else {
            two_columns(self.width, width)
        };
        let coming = column![
            hatch::marker(p, label, 0., column_width),
            space().height(10),
            self.tall_block(p, day, &b, true, column_width),
        ]
        .push(
            self.opened_lesson(p, day, &b)
                .map(|e| container(e).padding(padding::top(16))),
        );
        if self.narrow() {
            // Room for Đóm, who stands on the line and would cover the words.
            column![words, space().height(44), coming]
                .padding([0, 12])
                .into()
        } else {
            row![
                container(words).width(second).padding(padding::top(46)),
                coming
            ]
            .padding([0, 12])
            .into()
        }
    }

    // One work to hand in: its circle, its name, its course and the time.
    pub(super) fn work_row<'a>(
        &'a self,
        p: Colors,
        i: &'a Item,
        height: f32,
        selected: bool,
        msg: Msg,
        width: f32,
    ) -> El<'a> {
        let course = if !i.course.is_empty() {
            planner::short_name(&i.course).to_owned()
        } else if i.site == agenda::PERSONAL {
            "Việc riêng".to_owned()
        } else {
            i.site.name.to_owned()
        };
        let mut second = course;
        if i.site == agenda::CLASSROOM {
            second.push_str(", Classroom");
        }
        let classroom = self.classroom.status(i);
        if let Some(state) = classroom.filter(|s| *s == "Đã huỷ nộp") {
            second = format!("{second}, {}", state.to_lowercase());
        } else if i.status == Status::Draft {
            second.push_str(", có bản nháp");
        } else if i.status != Status::Open && i.status != Status::Submitted {
            second = format!("{second}, {}", task_label(i).1.to_lowercase());
        }
        if let Some(note) = night_note(i.due) {
            second = format!("{second}, {}", note.to_lowercase());
        }
        let late = i.status != Status::Submitted && i.due <= self.now;
        let when = if late {
            "Quá hạn".to_owned()
        } else {
            hm(i.due.time())
        };
        // The circle's target, the space after it, the time and the edges.
        let room = width - 4. - 40. - 8. - 72. - 12.;
        let words = column![
            sized(shorten(&i.title, chars(room, 16.5)), 16.5, p.ink)
                .font(BOLD)
                .line_height(text::LineHeight::Relative(1.35))
                .wrapping(text::Wrapping::None),
            sized(shorten(&second, chars(room, 14.5)), 14.5, p.muted)
                .wrapping(text::Wrapping::None),
        ]
        .width(Fill)
        .clip(true);
        let content = row![
            self.circle(p, i),
            words,
            sized(when, 16.5, if late { p.danger } else { p.ink })
                .font(BOLD)
                .wrapping(text::Wrapping::None),
        ]
        .spacing(8)
        .align_y(Center)
        .height(Fill);
        let row = control(content)
            .width(Fill)
            .height(height)
            .padding(iced::Padding::new(0.).left(4).right(12))
            .on_press(msg)
            .style(row_style(p, selected));
        controls::row_of_flow(row)
    }

    // A list of work, with one ground that flows to the row under the pointer.
    pub(super) fn work_list<'a>(&self, p: Colors, rows: Column<'a, Msg>) -> El<'a> {
        let (color, radius) = (p.soft.scale_alpha(0.6), 15.);
        controls::with(rows, controls::Flow { color, radius })
    }

    pub(super) fn circle_course(&self, i: &Item) -> Option<usize> {
        (!i.course.is_empty() || i.site != agenda::PERSONAL)
            .then(|| planner::subject_index(&self.palette(), &i.course))
    }

    pub(super) fn circle(&self, p: Colors, i: &Item) -> El<'static> {
        let done = self.display_status(i) == Status::Submitted;
        let course = self.circle_course(i);
        let hint = if done {
            "Đã xong"
        } else if i.site == agenda::PERSONAL {
            "Đánh dấu đã xong"
        } else {
            "Đánh dấu đã nộp trong Lumus"
        };
        hatch::tick(p, course, done, Msg::HandIn(i.key()), hint)
    }

    // Changes waiting for an answer: the first as a block, the rest behind one button.
    fn confirm_section(&self, p: Colors, width: f32) -> Option<El<'_>> {
        let waiting: Vec<_> = self
            .changes_to_show()
            .into_iter()
            .filter(|(_, a)| a.state == adjust::State::Pending)
            .collect();
        let pending = adjust::school_news::leads(&waiting);
        if pending.is_empty() {
            return None;
        }
        let all = self.change_open.as_deref() == Some("*");
        let shown = if all { pending.len() } else { 1 };
        let mut section = column![
            heading(p, "Cần bạn xác nhận".into(), None),
            space().height(8)
        ];
        for &(n, a) in pending.iter().take(shown) {
            let whole: Vec<_> = waiting
                .iter()
                .map(|w| w.1)
                .filter(|b| a.same_card(b))
                .collect();
            section = section
                .push(container(self.confirm_block(p, n, a, &whole, width)).padding([0, 12]));
            if self.change_open.as_deref() == Some(a.id.as_str()) {
                section = section.push(container(self.change_source(p, a)).padding([4, 12]));
            }
            section = section.push(space().height(6));
        }
        if pending.len() > 1 {
            let (words, to) = if all {
                ("Thu gọn".to_owned(), None)
            } else {
                (
                    format!("Xem cả {} thay đổi", pending.len()),
                    Some("*".to_owned()),
                )
            };
            section = section.push(
                container(p.text_action(sized(words, 15., p.blue).font(BOLD), Msg::ChangeOpen(to)))
                    .padding([0, 2]),
            );
        }
        Some(section.into())
    }

    fn confirm_block<'a>(
        &self,
        p: Colors,
        n: usize,
        a: &'a adjust::Adjust,
        whole: &[&adjust::Adjust],
        width: f32,
    ) -> El<'a> {
        let look = a.kind == adjust::Kind::Look;
        // A notice about several courses has no colour of its own.
        let several = look || whole.iter().any(|b| b.name != a.name);
        let mut paint = self.course_paint(p, &a.name, hatch::Kind::Normal);
        if several {
            paint.text = p.ink;
        }
        let name = planner::short_name(&a.name);
        let (title, about) = if look || whole.len() > 1 {
            const SHOWN: usize = 4;
            let (title, mut lines) = adjust::school_news::card(whole);
            // Opening the card lists the rest.
            if lines.len() > SHOWN + 1 && self.change_open.as_deref() != Some(a.id.as_str()) {
                let rest = lines.len() - SHOWN;
                lines.truncate(SHOWN);
                lines.push(format!("và {rest} mục nữa"));
            }
            (title, lines.join("\n"))
        } else if a.kind == adjust::Kind::Makeup {
            let mut about = format!(
                "{}, {} tháng {}",
                weekday(a.date),
                a.date.day(),
                a.date.month()
            );
            if (a.date - self.now.date()).num_days() < 7 {
                about = weekday(a.date).to_owned();
            }
            if let (Some(start), Some(end)) = (a.start, a.end) {
                about = format!("{about}, {} đến {}", hm(start), hm(end));
            }
            let room = portal::room_words(portal::room_name(&a.room));
            if !room.is_empty() {
                about = format!("{about}, {room}");
            }
            (format!("Học bù {name}"), about)
        } else {
            (name.to_owned(), a.summary())
        };
        let room = chars(width - 36., 16.5);
        let words = column![
            sized(shorten(&title, room), 16.5, paint.text)
                .font(BOLD)
                .line_height(text::LineHeight::Relative(1.35)),
            sized(about, 14.5, paint.text.scale_alpha(hatch::QUIET)),
        ];
        // The words open the sentence they were read from.
        let open = self.change_open.as_deref() == Some(a.id.as_str());
        let words = control(words)
            .padding(0)
            .on_press(Msg::ChangeOpen((!open).then(|| a.id.clone())))
            .style(move |_, _| button::Style {
                text_color: paint.text,
                ..Default::default()
            });
        let pill = |name: &'static str, filled: bool, msg: Msg| {
            control(
                container(sized(name, 15., if filled { p.on_blue } else { paint.text }).font(BOLD))
                    .center_y(38),
            )
            .padding([0, if filled { 17 } else { 12 }])
            .on_press(msg)
            .style(move |_, status| {
                let over = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: if filled {
                        Some(mix(p.blue, p.ink, if over { 0.15 } else { 0. }).into())
                    } else {
                        over.then(|| paint.text.scale_alpha(0.08).into())
                    },
                    border: border::rounded(19),
                    ..Default::default()
                }
            })
        };
        let mut actions = row![].spacing(8).align_y(Center);
        let needs_time = a.kind == adjust::Kind::Due && a.missing_time();
        if needs_time {
            actions = actions.push(self.change_time_input(p, n, a));
        }
        if look {
            actions = actions.push(pill("Mở thông báo", true, Msg::Open(a.link.clone())));
        } else if !a.missing_time() || needs_time {
            actions = actions.push(pill(
                "Thêm vào lịch",
                true,
                Msg::Adjust(adjust::Action::Accept(n)),
            ));
        }
        actions = actions.push(pill(
            if look { "Đã xem" } else { "Bỏ qua" },
            false,
            Msg::Adjust(adjust::Action::Dismiss(n)),
        ));
        let content = container(column![words, space().height(12), actions])
            .padding([15, 18])
            .width(width);
        if several {
            return content
                .style(move |_| container::Style {
                    background: Some(p.soft.into()),
                    border: border::rounded(16),
                    ..Default::default()
                })
                .into();
        }
        hatch::block(content, paint, hatch::shape(16., 0.6, 0.95))
    }

    // Under the blocks: what was applied on its own for another day, the student's own timed
    // tasks of today, and today's Google events.
    fn day_lines(&self, p: Colors) -> Vec<El<'_>> {
        let today = self.now.date();
        let lessons = self.lessons_on(today);
        let applied: Vec<_> = self
            .changes_to_show()
            .into_iter()
            .filter(|(_, a)| a.state != adjust::State::Pending)
            .filter(|(_, a)| !lessons.iter().any(|l| !l.off && a.on_lesson(today, l)))
            .collect();
        let mut lines: Vec<El<'_>> = adjust::school_news::leads(&applied)
            .into_iter()
            .map(|(n, a)| {
                let whole: Vec<_> = applied
                    .iter()
                    .map(|w| w.1)
                    .filter(|b| a.same_card(b))
                    .collect();
                // The last button brings 8 of its own.
                container(self.change_row(p, n, a, &whole))
                    .padding(padding::right(4.))
                    .into()
            })
            .collect();
        let mut own: Vec<&Item> = self
            .open_work()
            .filter(|i| i.site == agenda::PERSONAL && study_day(i.due) == study_day(self.now))
            .collect();
        own.sort_by_key(|i| i.due);
        for i in own {
            let late = i.due <= self.now;
            let content = row![
                self.circle(p, i),
                sized(
                    if late {
                        "Quá hạn".into()
                    } else {
                        hm(i.due.time())
                    },
                    15.,
                    if late { p.danger } else { p.ink }
                )
                .font(BOLD),
                sized(i.title.as_str(), 15., p.ink).width(Fill),
                sized("Việc riêng", 14.5, p.muted),
            ]
            .spacing(8)
            .align_y(Center);
            lines.push(
                control(content)
                    .width(Fill)
                    .padding(iced::Padding::new(0.).left(4).right(12))
                    .on_press(Msg::Detail(i.key()))
                    .style(row_style(p, false))
                    .into(),
            );
        }
        for e in self.google_on(today) {
            lines.push(container(self.google_chip(p, e)).padding([2, 12]).into());
        }
        lines
    }

    pub(super) fn today_page(&self, colors: Colors, t: f32) -> Column<'_, Msg> {
        let p = colors.entrance(stage(t, 0));
        let now = self.now;
        let today = now.date();
        let width = (self.width - 2. * self.gutter()).min(BODY_MAX);
        // Before any source answered, nothing may claim there is nothing due.
        let connected = self.has_work_source();
        let timetable =
            self.preview || !self.portal.terms.is_empty() || !self.scheduled_exams(None).is_empty();
        let plan = plan(self.open_work(), now);

        let mut page = column![
            self.title_row(p),
            self.remind_prompt(p),
            self.after_report(p),
            // Room for Đóm to stand on the line without covering the date.
            space().height(26)
        ]
        .width(Fill);
        let pad = |e| container(e).padding([0, 12]);
        if let Some(editor) = self.google_editor(p) {
            page = page.push(pad(editor)).push(space().height(16));
        }
        if self.personal_error {
            page = page
                .push(pad(
                    self.notice(p, "Không đọc được việc cá nhân đã lưu trên máy.")
                ))
                .push(space().height(16));
        }
        if !connected {
            page = page.push(pad(self.no_data(p))).push(space().height(24));
            let after = |n| today + chrono::Days::new(n);
            // Three empty columns would only say the same thing again.
            if self.open_work().next().is_none()
                && (0..3).all(|n| self.day_blocks(after(n)).is_empty())
            {
                return page;
            }
        } else if timetable {
            page = page.push(self.day_strip(p, width));
        } else {
            page = page.push(pad(suggestion(
                p,
                "Chưa có thời khoá biểu.",
                "Lấy từ Portal",
                Msg::SyncHub(sync_ui::Action::Open(sync_ui::Modal::Source(
                    sync_ui::Source::Portal,
                ))),
            )));
        }
        let lines = self.day_lines(p);
        if !lines.is_empty() {
            page = page
                .push(space().height(12))
                .push(self.work_list(p, Column::with_children(lines).spacing(4)));
        }
        // At most one suggestion, the most pressing first.
        if connected
            && !self.classroom.connected()
            && SITES.into_iter().any(|site| self.waiting(site))
        {
            let buttons = Row::with_children(self.connect_buttons(p))
                .spacing(8)
                .wrap();
            page = page.push(space().height(16)).push(pad(buttons.into()));
        } else if !self.insight.active()
            && let Some(panel) = self.insight_panel(p)
        {
            page = page.push(space().height(16)).push(pad(panel));
        }
        page = page.push(space().height(if self.narrow() {
            24
        } else if self.width >= 1300. {
            32
        } else {
            28
        }));

        // Columns: two from 900, a third from 1300; one below that.
        let count = if self.width >= 1300. {
            3
        } else if self.width >= 900. {
            2
        } else {
            1
        };
        let gap = if count == 1 {
            0.
        } else if self.width >= 1060. {
            72.
        } else {
            48.
        };
        let each = ((width - gap * (count - 1) as f32) / count as f32).floor();

        let mut first = column![
            heading(p, "Cần nộp hôm nay".into(), Some(add_button(p, true))),
            space().height(6)
        ]
        .width(each + 24.);
        let due: Vec<&Item> = plan
            .today
            .iter()
            .copied()
            .filter(|i| i.site != agenda::PERSONAL)
            .collect();
        for &i in &due {
            first = first.push(self.work_row(p, i, 64., false, Msg::Detail(i.key()), each));
        }
        if due.is_empty() {
            if connected {
                first = first.push(self.all_done(p, today));
            } else {
                first = first.push(pad(sized("Chưa có dữ liệu", 14.5, p.muted).into()));
            }
        }

        let mut second = Column::new().width(each + 24.);
        if let Some(section) = self.confirm_section(p, each) {
            second = second.push(section).push(space().height(12));
        }
        let ranh = to_come(self.day_blocks(today), today, now).is_empty();
        let next = today + chrono::Days::new(1);
        // Once today has no class left, tomorrow's first one is already shown above.
        second = self.later_day(
            p,
            second,
            next,
            if ranh {
                "Cần nộp ngày mai"
            } else {
                "Ngày mai"
            }
            .into(),
            !ranh,
            each,
        );
        let mut columns = vec![self.work_list(p, first), self.work_list(p, second)];
        if count == 3 {
            let after = today + chrono::Days::new(2);
            let title = format!(
                "{}, {} tháng {}",
                weekday(after),
                after.day(),
                after.month()
            );
            let third =
                self.later_day(p, Column::new().width(each + 24.), after, title, true, each);
            columns.push(self.work_list(p, third));
        }
        if count == 1 {
            let mut columns = columns.into_iter();
            page = page.extend(columns.next());
            page = page.push(space().height(14)).extend(columns);
        } else {
            page = page.push(Row::with_children(columns).spacing(gap - 24.));
        }

        let finished = self.done_section(colors, Column::new(), today);
        page.push(space().height(16)).push(pad(finished.into()))
    }

    // Nothing left to hand in today, and when the next one is.
    fn all_done(&self, p: Colors, today: NaiveDate) -> El<'_> {
        let next = self
            .open_work()
            .filter(|i| i.due > self.now && study_day(i.due) != study_day(self.now))
            .min_by_key(|i| i.due);
        let when = next.map(|i| {
            let day = match (study_day(i.due) - today).num_days() {
                1 => "ngày mai".to_owned(),
                _ => format!("ngày {} tháng {}", i.due.day(), i.due.month()),
            };
            format!("Bài gần nhất là {} {day}", hm(i.due.time()))
        });
        let mark = centered_icon("tick", 15, p.on_blue, 24.).style(move |_| panel(p.blue, 12));
        let words = column![sized("Bạn đã nộp hết", 16.5, p.ink).font(BOLD)]
            .extend(when.map(|w| sized(w, 14.5, p.muted).into()));
        row![container(mark).center_x(40), words]
            .spacing(8)
            .align_y(Center)
            .height(64)
            .padding(padding::left(4))
            .into()
    }

    pub(in crate::ui) fn has_work_source(&self) -> bool {
        (self.preview && self.disconnected.is_empty())
            || self.synced.is_some()
            || self.classroom.connected()
    }

    // A coming day: its classes as low blocks, then its work.
    fn later_day<'a>(
        &'a self,
        p: Colors,
        mut column: Column<'a, Msg>,
        day: NaiveDate,
        title: String,
        blocks: bool,
        width: f32,
    ) -> Column<'a, Msg> {
        column = column.push(heading(p, title, None)).push(space().height(8));
        let mut empty = true;
        if blocks {
            let mut list = self.day_blocks(day);
            list.sort_by_key(|b| b.start);
            for b in &list {
                empty = false;
                column = column
                    .push(container(self.low_block(p, day, b, width)).padding([0, 12]))
                    .push(self.opened_lesson(p, day, b).map(|e| {
                        container(e)
                            .width(width + 12.)
                            .padding(iced::Padding::new(12.).left(30))
                    }))
                    .push(space().height(6));
            }
        }
        let mut work: Vec<&Item> = self
            .open_work()
            .filter(|i| study_day(i.due) == day && study_day(i.due) != study_day(self.now))
            .collect();
        work.sort_by_key(|i| i.due);
        for i in work {
            empty = false;
            column = column.push(self.work_row(p, i, 64., false, Msg::Detail(i.key()), width));
        }
        if empty {
            let status = if self.has_work_source() {
                "Chưa có gì"
            } else {
                "Chưa có dữ liệu"
            };
            column = column.push(container(sized(status, 14.5, p.muted)).padding([0, 12]));
        }
        column
    }

    fn done_section<'a>(
        &'a self,
        colors: Colors,
        mut left: Column<'a, Msg>,
        day: NaiveDate,
    ) -> Column<'a, Msg> {
        let finished: Vec<&Item> = self
            .items
            .iter()
            .filter(|i| {
                (i.site == agenda::PERSONAL || self.uses(i.site))
                    && self.display_status(i) == Status::Submitted
            })
            .collect();
        let ended: Vec<_> = self
            .lessons_on(day)
            .into_iter()
            .filter(|l| self.completed.contains(&lesson_key(day, l)))
            .collect();
        let count = finished.len() + ended.len();
        if count == 0 {
            return left;
        }
        left = left.push(Colors::outset(self.done_toggle(colors, count)));
        if !self.show_done {
            return left;
        }
        for l in ended {
            left = left.push(Colors::outset(completed_row(
                colors,
                l.name.to_string(),
                format!(
                    "Buổi học, {} đến {}",
                    l.start.format("%H:%M"),
                    l.end.format("%H:%M")
                ),
                None,
                Some(Msg::Complete(lesson_key(day, &l), false)),
            )));
        }
        for i in finished {
            left = left.push(Colors::outset(completed_task(
                colors,
                i,
                true,
                self.classroom.status(i),
            )));
        }
        left
    }

    fn no_data(&self, p: Colors) -> El<'_> {
        let (words, action): (&str, Option<El<'_>>) =
            if !self.preview && !self.classroom.connected() && !SITES.iter().any(|s| self.uses(*s))
            {
                (
                    "Bạn đã tắt đồng bộ Courses",
                    Some(submission_ui::primary(p, "Mở Cài đặt", Msg::Settings).into()),
                )
            } else if self.busy {
                return column![
                    label("Đang lấy deadline từ Courses…", 14, p.muted),
                    space().height(8),
                    self.skeleton(p)
                ]
                .into();
            } else {
                (
                    "Đăng nhập Courses để xem deadline của bạn",
                    Some(
                        Row::with_children(self.sign_in_buttons(p))
                            .spacing(8)
                            .wrap()
                            .into(),
                    ),
                )
            };
        column![label(words, 22, p.ink).font(BOLD)]
            .extend(action)
            .spacing(16)
            .into()
    }

    // A change read from a school notice on one line; opening it shows the sentence it came
    // from.
    fn change_row<'a>(
        &self,
        p: Colors,
        n: usize,
        a: &'a adjust::Adjust,
        whole: &[&adjust::Adjust],
    ) -> El<'a> {
        let open = self.change_open.as_deref() == Some(a.id.as_str());
        let mut words = a.summary();
        if let Some(first) = words.chars().next() {
            words.replace_range(..first.len_utf8(), &first.to_lowercase().to_string());
        }
        words = format!("{} {words}", a.name);
        let mut each = vec![];
        if whole.len() > 1 {
            (words, each) = adjust::school_news::card(whole);
        }
        let toggle = (!open).then(|| a.id.clone());
        let head = row![
            p.settings_btn(label(words, 14, p.ink), Msg::ChangeOpen(toggle))
                .padding([8, 12])
                .width(Fill),
            self.change_actions(p, n, a),
        ]
        .spacing(8)
        .align_y(Center);
        let mut block = column![head];
        if open {
            let mut more = Column::new();
            for line in each {
                more = more.push(label(line, 14, p.ink));
            }
            more = more.push(self.change_source(p, a)).push(space().height(8));
            block = block.push(container(more).padding(padding::left(12)));
        }
        block.into()
    }

    // The new day is known; only the student can say the hour.
    fn change_time_input(&self, p: Colors, n: usize, a: &adjust::Adjust) -> El<'static> {
        let id = a.id.clone();
        let value = if self.change_time.0 == a.id {
            self.change_time.1.clone()
        } else {
            String::new()
        };
        date_input(
            text_input("hh:mm", &value)
                .on_submit(Msg::Adjust(adjust::Action::Accept(n)))
                .padding(8)
                .size(14)
                .width(72)
                .style(p.input_style(false)),
            &value,
            exams::TIME,
            move |v| Msg::ChangeTime(id.clone(), v),
        )
    }

    fn change_actions(&self, p: Colors, n: usize, a: &adjust::Adjust) -> El<'static> {
        let act = |name: &'static str, ink: Color, action: adjust::Action| {
            p.text_action(label(name, 14, ink).font(BOLD), Msg::Adjust(action))
                .padding([6, 8])
        };
        let skip = act("Bỏ qua", p.muted, adjust::Action::Dismiss(n));
        if a.state != adjust::State::Pending {
            row![
                act("Đã hiểu", p.blue, adjust::Action::Acknowledge(n)),
                act("Hoàn tác", p.muted, adjust::Action::Dismiss(n))
            ]
        } else if a.kind == adjust::Kind::Due && a.missing_time() {
            row![
                self.change_time_input(p, n, a),
                act("Áp dụng", p.blue, adjust::Action::Accept(n)),
                skip
            ]
            .align_y(Center)
        } else if a.missing_time() {
            row![skip]
        } else {
            row![act("Áp dụng", p.blue, adjust::Action::Accept(n)), skip]
        }
        .spacing(4)
        .into()
    }

    // The sentence the change came from, and where to read it.
    fn change_source<'a>(&self, p: Colors, a: &'a adjust::Adjust) -> El<'a> {
        let mut block = Column::new().spacing(4);
        if a.missing_time() {
            let hint = if a.kind == adjust::Kind::Due {
                "Tin chỉ ghi ngày. Nhập giờ nộp rồi bấm áp dụng."
            } else {
                "Thiếu giờ cụ thể, xem bài gốc."
            };
            block = block.push(label(hint, 13, p.muted));
        }
        if !a.quote.is_empty() {
            block = block.push(label(format!("“{}”", a.quote), 13, p.muted));
        }
        if !a.link.is_empty() {
            block = block.push(intelligence_ui::flush(
                p.text_action(
                    row![label("Bài gốc", 13, p.blue), icon("open", 13, p.blue)]
                        .spacing(5)
                        .align_y(Center),
                    Msg::Open(a.link.clone()),
                )
                .padding([4, 10]),
            ));
        }
        block
            .push(self.reports.view(p, ResultInfo::change(a)))
            .into()
    }

    // Shown right under the block that was pressed.
    fn opened_lesson(&self, p: Colors, day: NaiveDate, b: &Block) -> Option<El<'_>> {
        if b.kind == Kind::Exam || self.lesson_open.as_deref() != Some(b.key.as_str()) {
            return None;
        }
        let lessons = self.lessons_on(day);
        let l = lessons.iter().find(|l| lesson_key(day, l) == b.key)?;
        Some(self.lesson_detail(p, day, l))
    }

    pub(super) fn lesson_detail<'a>(
        &'a self,
        p: Colors,
        day: NaiveDate,
        l: &adjust::Lesson<'_>,
    ) -> El<'a> {
        let mut room = portal::room_words(portal::room_name(l.room));
        let campus = portal::campus(l.room).or_else(|| {
            self.portal
                .classes
                .iter()
                .find(|c| c.code == l.code && c.start == l.start)
                .and_then(|c| portal::campus(&c.room))
        });
        if let Some(campus) = campus.filter(|_| !room.is_empty()) {
            room = format!("{room}, cơ sở {campus}");
        }
        // It starts its own line here.
        room = room.replacen("phòng", "Phòng", 1);
        let time = format!("{} đến {}", l.start.format("%H:%M"), l.end.format("%H:%M"));
        let about = [
            match l.note.unwrap_or("") {
                "Đổi phòng" => "Đã đổi phòng",
                note => note,
            },
            lesson_kind(l.kind),
            l.group,
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
        let mut block = column![
            row![
                label(l.name.to_owned(), 20, p.ink).font(BOLD).width(Fill),
                p.tip(p.small_square("close", Msg::LessonOpen(None)), "Đóng")
            ]
            .align_y(Center),
            label(time, 16, p.ink).font(MEDIUM),
            (!room.is_empty()).then(|| label(room, 16, p.ink)),
            (!about.is_empty()).then(|| label(about, 15, p.muted))
        ]
        .spacing(4)
        .max_width(DETAIL);
        let mut actions =
            Row::new()
                .spacing(8)
                .push(self.edit_button(p, "Sửa", format!("l:{}", l.id)));
        if !l.off {
            let done = Msg::Complete(lesson_key(day, l), true);
            actions = actions.push(hatch::focusable(
                p,
                p.btn(
                    label("Đánh dấu đã kết thúc", 15, p.ink).font(MEDIUM),
                    done.clone(),
                    p.soft,
                ),
                done,
                18.,
            ));
        }
        block = block
            .push(space().height(6))
            .push(actions.wrap().vertical_spacing(6));
        for (n, a) in self.changes_to_show() {
            if a.on_lesson(day, l) {
                block = block
                    .push(space().height(8))
                    .push(label(a.summary(), 14, p.ink))
                    .push(self.change_source(p, a))
                    .push(self.change_actions(p, n, a));
            }
        }
        block.padding([12, 0]).into()
    }
}

fn lesson_kind(kind: &str) -> &str {
    match kind {
        "LT" => "Lý thuyết",
        "TH" => "Thực hành",
        _ => kind,
    }
}

pub(super) fn today_remaining(i: &Item, now: NaiveDateTime) -> String {
    let text = remaining(i, now);
    if i.status == Status::Submitted || !text.is_empty() {
        return text;
    }
    let delta = i.due - now;
    if delta.num_hours() < 48 {
        format!("Còn {} giờ", ((delta.num_minutes() + 30) / 60).max(1))
    } else {
        exams::countdown(study_day(i.due), now.date())
    }
}

pub(super) fn lesson_key(day: NaiveDate, l: &adjust::Lesson<'_>) -> String {
    format!("l:{day}:{}:{}:{}:{}", l.start, l.kind, l.group, l.name)
}

pub(super) fn next_day(
    today: NaiveDate,
    exams: impl Iterator<Item = NaiveDate>,
    blocks: impl Fn(NaiveDate) -> Vec<Block>,
) -> Option<(NaiveDate, Block)> {
    (1..=14)
        .map(|n| today + chrono::Days::new(n))
        .chain(exams.filter(|day| *day > today))
        .find_map(|day| {
            let mut blocks = blocks(day);
            blocks.sort_by_key(|b| b.start);
            blocks.into_iter().next().map(|b| (day, b))
        })
}

pub(super) fn day_over(lessons: bool, exams: bool) -> &'static str {
    match (lessons, exams) {
        (true, _) => "Hôm nay hết tiết rồi",
        (_, true) => "Hôm nay thi xong rồi",
        _ => "Hôm nay không có tiết",
    }
}

pub(super) fn coming_up(exam: bool, time: &str, day: &str) -> String {
    if exam {
        format!("Kế tiếp là ca thi lúc {time} {day}")
    } else {
        format!("Tiết kế tiếp là {time} {day}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exam_is_not_called_a_lesson() {
        assert_eq!(
            coming_up(true, "09:55", "12 tháng 1"),
            "Kế tiếp là ca thi lúc 09:55 12 tháng 1"
        );
        assert!(coming_up(false, "07:30", "ngày mai").starts_with("Tiết"));
        assert_eq!(day_over(false, true), "Hôm nay thi xong rồi");
        assert_eq!(day_over(true, true), "Hôm nay hết tiết rồi");
    }

    fn item(id: u64, due: &str, status: Status) -> Item {
        Item {
            team: false,
            site: SITES[0],
            id,
            title: format!("Bài {id}"),
            course: "Môn".into(),
            due: NaiveDateTime::parse_from_str(due, "%Y-%m-%d %H:%M").unwrap(),
            real: None,
            status,
            description: String::new().into(),
            page: String::new(),
            links: vec![],
        }
    }

    #[test]
    fn today_remaining_covers_status_hours_and_study_days() {
        let now = item(0, "2026-12-01 12:00", Status::Open).due;
        let text = |due, status| today_remaining(&item(1, due, status), now);
        assert_eq!(text("2026-12-01 11:00", Status::Submitted), "");
        assert_eq!(text("2026-12-01 12:00", Status::Open), "Đã quá hạn");
        assert_eq!(text("2026-12-01 13:15", Status::Open), "Còn 1 giờ 15 phút");
        assert_eq!(text("2026-12-02 13:30", Status::Open), "Còn 26 giờ");
        assert_eq!(text("2026-12-03 12:00", Status::Open), "Còn 2 ngày");
        assert_eq!(text("2026-12-04 01:00", Status::Open), "Còn 2 ngày");
    }

    #[test]
    fn completing_one_lesson_does_not_hide_another_session() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let mut l = adjust::Lesson {
            id: String::new(),
            mine: false,
            code: "MTH10001",
            name: "Toán",
            group: "A",
            kind: "LT",
            room: "",
            start: "07:30:00".parse().unwrap(),
            end: "09:00:00".parse().unwrap(),
            off: false,
            note: None,
        };
        let key = lesson_key(day, &l);
        assert_ne!(key, lesson_key(day + chrono::Days::new(7), &l));
        l.kind = "TH";
        assert_ne!(key, lesson_key(day, &l));
    }

    #[test]
    fn lesson_kind_expands_known_abbreviations() {
        assert_eq!(lesson_kind("LT"), "Lý thuyết");
        assert_eq!(lesson_kind("TH"), "Thực hành");
        assert_eq!(lesson_kind("Seminar"), "Seminar");
    }

    #[test]
    fn today_splits_at_the_study_day_and_skips_submitted() {
        let now = NaiveDateTime::parse_from_str("2026-12-15 18:00", "%Y-%m-%d %H:%M").unwrap();
        let items = [
            item(1, "2026-12-15 23:59", Status::Draft),
            item(2, "2026-12-15 09:00", Status::Open),
            item(3, "2026-12-15 21:00", Status::Submitted),
            // Midnight still counts as tonight.
            item(4, "2026-12-16 00:00", Status::Open),
            item(5, "2026-12-16 17:00", Status::Unknown),
            item(6, "2026-12-17 09:00", Status::Open),
            item(7, "2026-12-14 23:00", Status::Open),
        ];
        let plan = plan(items.iter(), now);
        let ids = |rows: &[&Item]| rows.iter().map(|i| i.id).collect::<Vec<_>>();
        assert_eq!(ids(&plan.today), [2, 1, 4]);
        assert_eq!(ids(&plan.tomorrow), [5]);
    }

    #[test]
    fn after_midnight_tomorrow_is_the_next_calendar_day() {
        let now = NaiveDateTime::parse_from_str("2026-12-20 01:55", "%Y-%m-%d %H:%M").unwrap();
        let items = [
            // Last night's work stays in Today until 05:00.
            item(1, "2026-12-19 20:00", Status::Open),
            item(2, "2026-12-20 00:30", Status::Open),
            // Due this evening: Today, not Ngày mai.
            item(3, "2026-12-20 21:00", Status::Open),
            item(4, "2026-12-21 09:00", Status::Open),
            item(5, "2026-12-22 12:00", Status::Open),
        ];
        let plan = plan(items.iter(), now);
        let ids = |rows: &[&Item]| rows.iter().map(|i| i.id).collect::<Vec<_>>();
        assert_eq!(ids(&plan.today), [1, 2, 3]);
        assert_eq!(ids(&plan.tomorrow), [4]);
        assert_eq!(today_remaining(&items[4], now), "Còn 2 ngày");
    }

    #[test]
    fn the_marker_counts_down_to_a_class_and_through_it() {
        let at = |h, m| {
            NaiveDate::from_ymd_opt(2026, 12, 28)
                .unwrap()
                .and_hms_opt(h, m, 0)
                .unwrap()
        };
        let (start, end) = (at(13, 0), at(15, 30));
        assert_eq!(
            countdown(start, end, at(12, 40)),
            ("Còn 20 phút".into(), 1. - 20. / 60.)
        );
        assert_eq!(
            countdown(start, end, at(11, 55)),
            ("Còn 1 giờ 5 phút".into(), 0.)
        );
        assert_eq!(countdown(start, end, at(12, 0)).0, "Còn 1 giờ");
        let (words, progress) = countdown(start, end, at(14, 10));
        assert_eq!(words, "Còn 1 giờ 20 phút");
        assert!((progress - 70. / 150.).abs() < 1e-3);
    }

    #[test]
    fn a_long_name_stops_after_three_lines() {
        assert_eq!(three_lines("Kỹ năng mềm", 8), "Kỹ năng mềm");
        assert_eq!(
            three_lines("Nhập môn công nghệ phần mềm", 8),
            "Nhập môn công nghệ…"
        );
        assert_eq!(three_lines("", 8), "");
    }

    #[test]
    fn block_widths_follow_the_design() {
        // 1080 wide: the second block lines up with the right column.
        assert_eq!(widths(1, 1080., 984.), [984.]);
        assert_eq!(widths(2, 1080., 984.), [516., 456.]);
        assert_eq!(widths(3, 1080., 984.), [516., 222., 222.]);
        // Five or more share by weight; a narrow window does too.
        let five = widths(5, 1080., 984.);
        assert_eq!(five[0], (936f32 * 2. / 7.2).round());
        assert!((five.iter().sum::<f32>() + 48. - 984.).abs() < 0.01);
        assert_eq!(widths(2, 768., 712.)[0], 424.);
        assert!(widths(0, 1080., 984.).is_empty());
    }

    #[test]
    fn only_blocks_not_yet_ended_are_shown_in_start_order() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        let block = |start: u32, end: u32| Block {
            start: NaiveTime::from_hms_opt(start, 0, 0).unwrap(),
            end: NaiveTime::from_hms_opt(end, 0, 0).unwrap(),
            kind: Kind::Lesson,
            title: format!("{start}"),
            detail: String::new(),
            key: String::new(),
        };
        let list = vec![block(15, 17), block(7, 10), block(12, 14)];
        let left = to_come(list, day, day.and_hms_opt(13, 0, 0).unwrap());
        let names: Vec<_> = left.iter().map(|b| b.title.as_str()).collect();
        assert_eq!(names, ["12", "15"]);
    }

    #[test]
    fn a_block_names_the_campus_only_when_the_term_uses_both() {
        let (mut app, _) = App::new(true);
        assert!(!app.two_campuses());
        app.portal.classes[0].room = "cs1:I.41".into();
        assert!(app.two_campuses());
        assert_eq!(portal::room_name("cs2:F206"), "F206");
        assert_eq!(portal::room_name("E202"), "E202");
        assert_eq!(portal::campus("cs1:I.41"), Some("Nguyễn Văn Cừ"));
    }

    #[test]
    fn long_names_are_cut_at_a_word() {
        assert_eq!(shorten("Cây tìm kiếm", 20), "Cây tìm kiếm");
        assert_eq!(
            shorten("Cây tìm kiếm nhị phân cân bằng", 16),
            "Cây tìm kiếm…"
        );
        assert_eq!(shorten("Abcdefghijklmnop", 8), "Abcdefg…");
    }
}
