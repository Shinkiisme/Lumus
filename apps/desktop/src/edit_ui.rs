// The sheet that edits one lesson, exam, deadline or task, and the message that offers to undo.
use super::*;
use crate::command::Kind;
use chrono::{NaiveTime, TimeDelta};
use edits::{Edit, Form};
use iced::widget::{column, row};

const DAY: &str = "%d/%m/%Y";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Field {
    Name,
    Course,
    Date,
    Start,
    End,
    Room,
}

#[derive(Clone, Debug)]
pub(super) enum Action {
    Open(String),
    Type(Field, String),
    Lasting(bool),
    Off,
    Menu,
    Remind(Option<u32>),
    Picker,
    Month(i32),
    Day(NaiveDate),
    Save,
    // Back to the school's time, at once.
    School,
    Close,
    Stay,
    Discard,
    Undo,
    Dismiss,
}

pub(super) struct Sheet {
    form: Form,
    name: String,
    about: String,
    date: String,
    start: String,
    end: String,
    room: String,
    lasting: bool,
    off: bool,
    before: Option<u32>,
    // How long the lesson is, kept while only its start is moved.
    length: Option<TimeDelta>,
    menu: bool,
    month: Option<NaiveDate>,
    error: Option<&'static str>,
    warning: String,
    discard: bool,
    // Opened from a card in Hỏi Lumus.
    card: bool,
}

fn hm(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

// "30 phút", "2 giờ", "1 ngày".
fn length(minutes: u32) -> String {
    match minutes {
        m if m % 1440 == 0 => format!("{} ngày", m / 1440),
        m if m % 60 == 0 => format!("{} giờ", m / 60),
        m if m > 60 => format!("{} giờ {} phút", m / 60, m % 60),
        m => format!("{m} phút"),
    }
}

fn time(text: &str) -> Result<NaiveTime> {
    NaiveTime::parse_from_str(text, "%H:%M")
        .ok()
        .filter(|_| text.len() == 5)
        .ok_or("Nhập giờ theo hh:mm.")
}

// A start that moves takes the end with it, inside the same day.
fn follow(start: NaiveTime, length: TimeDelta) -> NaiveTime {
    let (end, days) = start.overflowing_add_signed(length);
    if days == 0 {
        end
    } else {
        NaiveTime::from_hms_opt(23, 59, 0).unwrap_or(start)
    }
}

impl Sheet {
    fn new(form: Form, card: bool) -> Self {
        let mut sheet = Self {
            name: form.name.clone(),
            about: form.about.clone(),
            date: String::new(),
            start: String::new(),
            end: String::new(),
            room: String::new(),
            lasting: form.lasting,
            off: form.off,
            before: form.before,
            length: form.start.zip(form.end).map(|(s, e)| e - s),
            menu: false,
            month: None,
            error: None,
            warning: String::new(),
            discard: false,
            card,
            form,
        };
        sheet.fill();
        sheet
    }
    fn fill(&mut self) {
        let f = &self.form;
        self.date = f
            .day
            .map_or_else(String::new, |d| d.format(DAY).to_string());
        self.start = f.start.map_or_else(String::new, hm);
        self.end = f.end.map_or_else(String::new, hm);
        self.room.clone_from(&f.room);
    }
    fn day(&self) -> Result<NaiveDate> {
        NaiveDate::parse_from_str(&self.date, DAY)
            .ok()
            .filter(|_| self.date.len() == 10)
            .ok_or("Nhập ngày theo dd/mm/yyyy.")
    }
    // The form as typed. A lesson that is off needs none of its other fields.
    fn typed(&self) -> Result<Form> {
        let mut f = self.form.clone();
        f.name.clone_from(&self.name);
        f.about.clone_from(&self.about);
        (f.lasting, f.off, f.before) = (self.lasting && !self.off, self.off, self.before);
        if !self.off {
            f.day = Some(self.day()?);
            f.start = Some(time(&self.start)?);
            if f.kind == Kind::Lesson {
                f.end = Some(time(&self.end)?);
            }
            f.room = self.room.trim().to_owned();
        }
        Ok(f)
    }
    fn set(&mut self, field: Field, value: String) {
        self.error = None;
        match field {
            Field::Name => self.name = value.chars().take(150).collect(),
            Field::Course => self.about = value.chars().take(150).collect(),
            Field::Date => self.date = value,
            Field::Start => {
                self.start = value;
                if let (Ok(start), Some(length)) = (time(&self.start), self.length) {
                    self.end = hm(follow(start, length));
                }
            }
            Field::End => {
                self.end = value;
                self.length = None;
            }
            Field::Room => self.room = value.chars().take(60).collect(),
        }
    }
    fn dirty(&self) -> bool {
        let opened = Sheet::new(self.form.clone(), self.card);
        (
            &self.name,
            &self.about,
            &self.date,
            &self.start,
            &self.end,
            &self.room,
        ) != (
            &opened.name,
            &opened.about,
            &opened.date,
            &opened.start,
            &opened.end,
            &opened.room,
        ) || (self.lasting, self.off, self.before) != (opened.lasting, opened.off, opened.before)
    }
}

impl App {
    // Everything that changes the calendar goes through here, so the last one can be undone.
    pub(super) fn apply_tracked(&mut self, edits: &[Edit], command: bool) -> Result<u32> {
        let old = if command {
            Some(
                self.command_baseline()
                    .ok_or("Mục này vừa thay đổi. Hãy mở lại rồi thử lần nữa.")?,
            )
        } else {
            None
        };
        let undo = self.apply_edits(edits, old.as_ref())?;
        self.edits += 1;
        self.undo = Some((self.edits, undo));
        Ok(self.edits)
    }
    pub(super) fn undo_last(&mut self) -> Result<bool> {
        let Some((serial, undo)) = self.undo.take() else {
            return Ok(false);
        };
        if let Err(e) = self.undo_edits(&undo) {
            self.undo = Some((serial, undo));
            return Err(e);
        }
        self.toast = None;
        Ok(true)
    }
    pub(super) fn exam_id(&self, at: NaiveDateTime, name: &str) -> Option<String> {
        (self.exams.listed(self.now).into_iter())
            .find(|e| e.at == at && e.name == name)
            .map(|e| format!("x:{}", e.key))
    }
    // The quiet way into the sheet, from the thing itself.
    pub(super) fn edit_button(&self, p: Colors, words: &'static str, id: String) -> El<'static> {
        let open = Msg::Edit(Action::Open(id));
        hatch::focusable(
            p,
            p.btn(label(words, 15, p.ink).font(MEDIUM), open.clone(), p.soft),
            open,
            18.,
        )
    }
    pub(super) fn open_sheet(&mut self, form: Form, card: bool) {
        self.suggestion = None;
        self.search_open = false;
        self.toast = None;
        self.frame = Instant::now();
        self.popup = appear(self.frame, FADE, Easing::EaseOutCubic);
        let mut sheet = Sheet::new(form, card);
        sheet.warning = self.book().warning(&sheet.form);
        self.sheet = Some(sheet);
    }
    fn close_sheet(&mut self) -> Task<Msg> {
        let card = self.sheet.take().is_some_and(|s| s.card);
        if card && self.chat_available() {
            return widget::operation::focus("ask-lumus");
        }
        Task::none()
    }
    pub(super) fn edit_action(&mut self, action: Action) -> Task<Msg> {
        use Action::*;
        match action {
            Open(id) => {
                if let Some(form) = self.book().form(&id) {
                    self.open_sheet(form, false);
                }
                return Task::none();
            }
            Undo => {
                if let Err(e) = self.undo_last() {
                    self.error = Some(e.into());
                }
                return Task::none();
            }
            Dismiss => {
                self.toast = None;
                return Task::none();
            }
            _ => {}
        }
        let Some(sheet) = &mut self.sheet else {
            return Task::none();
        };
        match action {
            Type(field, value) => sheet.set(field, value),
            Lasting(on) => sheet.lasting = on,
            Off => {
                sheet.off = !sheet.off;
                sheet.error = None;
                sheet.month = None;
            }
            Menu => sheet.menu = !sheet.menu,
            Remind(minutes) => (sheet.before, sheet.menu) = (minutes, false),
            Picker => {
                sheet.month = match sheet.month {
                    Some(_) => None,
                    None => Some(first(sheet.day().unwrap_or(self.now.date()))),
                }
            }
            Month(step) => sheet.month = sheet.month.map(|m| shift_month(m, step)),
            Day(day) => {
                sheet.set(Field::Date, day.format(DAY).to_string());
                sheet.month = None;
            }
            Close => {
                if sheet.month.take().is_some() || std::mem::take(&mut sheet.menu) {
                    return Task::none();
                }
                if sheet.dirty() && !sheet.discard {
                    sheet.discard = true;
                    return Task::none();
                }
                return self.close_sheet();
            }
            Stay => sheet.discard = false,
            Discard => return self.close_sheet(),
            Save => return self.save_sheet(false),
            School => return self.save_sheet(true),
            Open(_) | Undo | Dismiss => {}
        }
        let book = self.book();
        if let Some(sheet) = &mut self.sheet {
            sheet.warning = sheet
                .typed()
                .map_or_else(|_| String::new(), |f| book.warning(&f));
        }
        Task::none()
    }
    fn save_sheet(&mut self, school: bool) -> Task<Msg> {
        let book = self.book();
        let Some(sheet) = &self.sheet else {
            return Task::none();
        };
        let form = if school {
            let mut f = book.school_form(&sheet.form);
            (f.lasting, f.off, f.before) = (false, false, sheet.before);
            Ok(f)
        } else {
            sheet.typed()
        };
        let card = sheet.card;
        let result = form.and_then(|f| {
            let mut edits = book.save_form(&f)?;
            // An exam goes back to following the school, not to a copy of its time.
            if school && f.kind == Kind::Exam {
                for edit in &mut edits {
                    if let Edit::Exam { key, .. } = edit {
                        *edit = Edit::ExamReset(std::mem::take(key));
                    }
                }
            }
            if edits.is_empty() {
                return Ok((None, f.name));
            }
            Ok((Some(self.apply_tracked(&edits, card)?), f.name))
        });
        match result {
            Err(e) => {
                if let Some(sheet) = &mut self.sheet {
                    sheet.error = Some(e);
                }
                Task::none()
            }
            Ok((serial, name)) => {
                let task = self.close_sheet();
                if card {
                    return Task::batch([task, self.card_saved(serial, &name)]);
                }
                self.toast = serial;
                task
            }
        }
    }

    // "Đã lưu" with Hoàn tác, along the bottom of the window.
    pub(super) fn toast_view(&self, p: Colors) -> Option<El<'_>> {
        let serial = self.toast?;
        if self.undo.as_ref().is_none_or(|u| u.0 != serial) {
            return None;
        }
        let pill = container(
            row![
                label("Đã lưu", 14, p.ink),
                p.text_action(
                    label("Hoàn tác", 14, p.blue).font(BOLD),
                    Msg::Edit(Action::Undo)
                ),
                p.tip(p.small_square("close", Msg::Edit(Action::Dismiss)), "Đóng"),
            ]
            .spacing(8)
            .align_y(Center),
        )
        .padding(iced::Padding::new(6.).left(18).right(8))
        .style(move |_| panel(p.paper, 24).border(border::rounded(24).width(1).color(p.line)));
        Some(
            container(opaque(pill))
                .center_x(Fill)
                .align_bottom(Fill)
                .padding(padding::bottom(18))
                .into(),
        )
    }

    pub(super) fn sheet_view<'a>(&'a self, p: Colors, s: &'a Sheet) -> El<'a> {
        let f = &s.form;
        let msg = Msg::Edit;
        let muted = |words: String| label(words, 14, p.muted);
        let title = match f.kind {
            Kind::Deadline => "Mốc của bạn".to_owned(),
            Kind::Task if f.id.is_empty() => "Thêm việc".to_owned(),
            _ => f.name.clone(),
        };
        let mut head = column![
            // On the middle line of the close button.
            container(label(title, 20, p.ink).font(BOLD)).padding(padding::top(7))
        ]
        .spacing(2);
        match f.kind {
            Kind::Deadline => {
                head = head.push(muted(if f.about.is_empty() {
                    f.name.clone()
                } else {
                    format!("{}, {}", f.name, planner::short_name(&f.about))
                }));
                let real = f
                    .school
                    .as_ref()
                    .map(|s| (s.0, s.1))
                    .or_else(|| f.day.zip(f.start));
                if let Some((day, start)) = real {
                    head = head.push(muted(format!(
                        "Hạn thật: {}, {} {}",
                        hm(start),
                        weekday(day),
                        day.format("%d/%m")
                    )));
                }
            }
            Kind::Exam => head = head.push(muted(f.about.clone())),
            _ => {}
        }
        let school = f.school.as_ref().map(|(day, start, _, room)| {
            let mut words = format!("{}, {} {}", hm(*start), weekday(*day), day.format("%d/%m"));
            if !room.is_empty() {
                words = format!("{words}, {room}");
            }
            words
        });
        if let Some(words) = &school
            && f.kind != Kind::Deadline
            && !f.moved
        {
            head = head.push(muted(format!("Trường xếp: {words}")));
        }
        let head = row![
            head.width(Fill),
            p.tip(p.square("close", msg(Action::Close)), "Đóng (Esc)")
        ]
        .spacing(8);

        let mut body = Column::new().spacing(10);
        if f.moved
            && let Some(words) = school.as_ref()
        {
            body = body.push(
                column![
                    label(format!("Trường vừa đổi thành {words}"), 14, self.amber()),
                    row![
                        p.btn(
                            label("Giữ giờ của mình", 14, p.blue),
                            msg(Action::Save),
                            p.soft
                        ),
                        p.btn(
                            label("Dùng giờ của trường", 14, p.blue),
                            msg(Action::School),
                            p.soft
                        ),
                    ]
                    .spacing(8)
                    .wrap()
                    .vertical_spacing(6),
                ]
                .spacing(6),
            );
        }

        let faint = if s.off { p.fade(0.45) } else { p };
        let boxed = |name: &'static str, inside: El<'a>| -> El<'a> {
            container(column![label(name, 13, faint.muted), inside].spacing(2))
                .padding([8, 14])
                .width(Fill)
                .style(move |_| panel(p.soft, 14))
                .into()
        };
        let input = |field: Field, hint: &'static str, value: &'a str| {
            let input = text_input(hint, value)
                .size(16)
                .padding(0)
                .on_submit(msg(Action::Save))
                .style(move |_, _| text_input::Style {
                    background: CLEAR.into(),
                    border: border::width(0),
                    icon: faint.muted,
                    placeholder: faint.muted.scale_alpha(0.9),
                    value: faint.ink,
                    selection: faint.selection,
                });
            let typed = move |v| msg(Action::Type(field, v));
            let layout = match field {
                Field::Date => Some(exams::DATE),
                Field::Start | Field::End => Some(exams::TIME),
                _ => None,
            };
            match layout {
                _ if s.off => input.into(),
                Some(layout) => date_input(input, value, layout, typed),
                None => input.on_input(typed).into(),
            }
        };
        if f.kind == Kind::Task && f.id.is_empty() {
            body = body
                .push(boxed(
                    "Tên việc",
                    input(Field::Name, "Ví dụ: Nộp báo cáo nhóm", &s.name),
                ))
                .push(boxed(
                    "Môn học",
                    input(Field::Course, "Không bắt buộc", &s.about),
                ));
        }
        let weekday_words = s.day().map_or("", weekday);
        let pick = (!s.off).then_some(msg(Action::Picker));
        let date = boxed(
            "Ngày",
            row![
                container(input(Field::Date, "dd/mm/yyyy", &s.date)).width(110),
                label(weekday_words, 16, faint.muted).width(Fill),
                p.tip(
                    control(centered_icon("today", 18, faint.muted, 28.))
                        .padding(0)
                        .on_press_maybe(pick)
                        .style(|_, _| button::Style::default()),
                    "Chọn ngày"
                ),
            ]
            .spacing(8)
            .align_y(Center)
            .into(),
        );
        body = body.push(date);
        if let Some(month) = s.month {
            body = body.push(self.month_grid(p, month, s.day().ok()));
        }
        let start_name = match f.kind {
            Kind::Lesson => "Vào học",
            Kind::Exam => "Giờ thi",
            _ => "Giờ",
        };
        let mut times = row![boxed(start_name, input(Field::Start, "hh:mm", &s.start))].spacing(10);
        if f.kind == Kind::Lesson {
            times = times.push(boxed("Tan học", input(Field::End, "hh:mm", &s.end)));
        }
        if matches!(f.kind, Kind::Lesson | Kind::Exam) {
            times = times.push(boxed("Phòng", input(Field::Room, "Chưa có", &s.room)));
        }
        body = body.push(times);
        if f.kind == Kind::Lesson && f.repeats && !s.off {
            let width = ((self.width - 48.).min(SHEET) as u32 - 56) / 2;
            body = body.push(segmented(
                p,
                width,
                vec![
                    (
                        "Chỉ buổi này".into(),
                        !s.lasting,
                        msg(Action::Lasting(false)),
                    ),
                    (
                        "Từ buổi này trở đi".into(),
                        s.lasting,
                        msg(Action::Lasting(true)),
                    ),
                ],
            ));
        }
        if !f.id.is_empty() {
            // Deadlines and exams keep the reminders from Cài đặt, this one comes on top.
            let (ask, none) = match f.kind {
                Kind::Lesson => ("Nhắc tôi trước", "Không nhắc"),
                _ => ("Nhắc thêm trước", "Không"),
            };
            let words = |m: Option<u32>| m.map_or_else(|| none.to_owned(), length);
            let pill = p.btn(
                row![
                    label(words(s.before), 14, p.ink).font(BOLD),
                    crate::icons::rotated_icon("right", 14, p.muted, 90.)
                ]
                .spacing(6)
                .align_y(Center),
                msg(Action::Menu),
                p.soft,
            );
            body = body.push(row![label(ask, 15, p.ink).width(Fill), pill].align_y(Center));
            if s.menu {
                let mut choices = vec![None, Some(30), Some(60), Some(180), Some(1440)];
                if !choices.contains(&f.before) {
                    choices.push(f.before);
                }
                let mut menu = Row::new().spacing(6);
                for m in choices {
                    let on = m == s.before;
                    menu = menu.push(
                        p.btn(
                            label(words(m), 14, if on { p.blue } else { p.ink }),
                            msg(Action::Remind(m)),
                            if on { p.tint } else { p.soft },
                        )
                        .padding([8, 11]),
                    );
                }
                body = body.push(menu.wrap().vertical_spacing(6));
            }
        }
        if f.kind == Kind::Lesson {
            let row = row![
                label("Nghỉ buổi này", 15, p.ink).width(Fill),
                toggle(p, if s.off { 1. } else { 0. })
            ]
            .align_y(Center);
            body = body.push(hatch::focusable(
                p,
                control(row)
                    .width(Fill)
                    .padding([6, 0])
                    .on_press(msg(Action::Off))
                    .style(move |_, _| button::Style {
                        text_color: p.ink,
                        ..Default::default()
                    }),
                msg(Action::Off),
                10.,
            ));
        }
        if !s.warning.is_empty() {
            body = body.push(self.warning_line(p, s.warning.clone()));
        }
        if let Some(error) = s.error {
            body = body.push(label(error, 14, p.danger));
        }

        let footer: El<'a> = if s.discard {
            row![
                label("Bỏ các thay đổi chưa lưu?", 14, p.ink).width(Fill),
                p.text_action(label("Tiếp tục sửa", 14, p.blue), msg(Action::Stay)),
                p.danger_btn(label("Bỏ thay đổi", 14, p.danger), msg(Action::Discard))
            ]
            .align_y(Center)
            .spacing(8)
            .into()
        } else {
            let back = (school.is_some() && !f.moved).then(|| {
                intelligence_ui::flush(
                    p.text_action(label("Về giờ của trường", 15, p.muted), msg(Action::School)),
                )
            });
            row![
                back,
                gap(),
                submission_ui::primary(p, "Lưu", msg(Action::Save))
            ]
            .align_y(Center)
            .into()
        };
        let room = if self.height < 560. { 170. } else { 210. };
        container(
            column![
                head,
                container(vertical_scroll(
                    p,
                    container(body).padding(padding::right(4))
                ))
                .max_height((self.height - room).max(180.)),
                container(footer).padding(padding::right(4))
            ]
            .spacing(14),
        )
        .max_width(SHEET)
        .padding(if self.height < 560. { 18 } else { 24 })
        .style(move |_| {
            panel(p.paper.scale_alpha(p.ink.a), 22)
                .border(border::rounded(22).color(p.line).width(1))
        })
        .into()
    }

    pub(super) fn warning_line(&self, p: Colors, words: String) -> El<'static> {
        let amber = self.amber().scale_alpha(p.ink.a);
        row![
            icon("clock", 16, amber),
            label(words, 14, amber).width(Fill)
        ]
        .spacing(8)
        .align_y(Center)
        .into()
    }

    fn month_grid(&self, p: Colors, month: NaiveDate, chosen: Option<NaiveDate>) -> El<'static> {
        let msg = Msg::Edit;
        let mut grid = column![
            row![
                p.small_square("left", msg(Action::Month(-1))),
                label(
                    format!("Tháng {}, {}", month.month(), month.year()),
                    14,
                    p.ink
                )
                .font(BOLD)
                .width(Fill)
                .align_x(Center),
                p.small_square("right", msg(Action::Month(1))),
            ]
            .align_y(Center)
        ]
        .spacing(2);
        let mut names = Row::new();
        for name in ["T2", "T3", "T4", "T5", "T6", "T7", "CN"] {
            names = names.push(label(name, 12, p.muted).width(Fill).align_x(Center));
        }
        grid = grid.push(names);
        let start = month - chrono::Days::new(month.weekday().num_days_from_monday().into());
        let mut days = start.iter_days();
        while let Some(monday) = days.next() {
            if monday >= shift_month(month, 1) {
                break;
            }
            let mut week = Row::new();
            for day in std::iter::once(monday).chain(days.by_ref().take(6)) {
                let on = chosen == Some(day);
                let color = if on {
                    p.on_blue
                } else if day.month() != month.month() {
                    p.muted
                } else if day == self.now.date() {
                    p.blue
                } else {
                    p.ink
                };
                week = week.push(
                    p.btn(
                        label(day.day().to_string(), 13, color)
                            .width(Fill)
                            .align_x(Center),
                        msg(Action::Day(day)),
                        if on { p.blue } else { CLEAR },
                    )
                    .padding([3, 0])
                    .width(Fill),
                );
            }
            grid = grid.push(week);
        }
        container(grid)
            .padding(8)
            .width(Fill)
            .style(move |_| panel(p.soft.scale_alpha(0.6), 14))
            .into()
    }
}

const SHEET: f32 = 440.;

fn shift_month(month: NaiveDate, step: i32) -> NaiveDate {
    let months = Months::new(step.unsigned_abs());
    if step < 0 {
        month - months
    } else {
        month + months
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    #[test]
    fn moving_the_start_keeps_the_length_until_the_end_is_typed() {
        let mut form = Form::task();
        (form.kind, form.start, form.end) = (Kind::Lesson, Some(at(9, 30)), Some(at(12, 0)));
        let mut sheet = Sheet::new(form, false);
        sheet.set(Field::Start, "13:00".into());
        assert_eq!(sheet.end, "15:30");
        sheet.set(Field::Start, "1_:__".into());
        assert_eq!(sheet.end, "15:30");
        sheet.set(Field::Start, "23:00".into());
        assert_eq!(sheet.end, "23:59");
        sheet.set(Field::End, "16:00".into());
        sheet.set(Field::Start, "08:00".into());
        assert_eq!(sheet.end, "16:00");
    }

    #[test]
    fn wrong_values_stay_in_the_form_and_saving_offers_undo() {
        let (mut app, _) = App::new(true);
        let key = app.items[0].completion_key();
        let real = app.items[0].due;
        let _ = app.edit_action(Action::Open(key.clone()));
        let _ = app.edit_action(Action::Type(Field::Date, "99/99/2026".into()));
        let _ = app.edit_action(Action::Save);
        assert!(app.sheet.as_ref().is_some_and(|s| s.error.is_some()));
        let _ = app.edit_action(Action::Close);
        assert!(app.sheet.as_ref().is_some_and(|s| s.discard));
        let day = real.date() + chrono::Days::new(1);
        let _ = app.edit_action(Action::Day(day));
        let _ = app.edit_action(Action::Save);
        assert!(app.sheet.is_none() && app.toast.is_some());
        let item = |app: &App| {
            let i = app.items.iter().find(|i| i.completion_key() == key);
            i.map(|i| (i.due.date(), i.real)).unwrap()
        };
        assert_eq!(item(&app), (day, Some(real)));
        let _ = app.edit_action(Action::Undo);
        assert_eq!(item(&app), (real.date(), None));
    }
}
