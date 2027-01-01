// A request in words inside Hỏi Lumus: the card it draws, and what agreeing to it does.
use super::*;
use crate::command::{Kind, Place};
use edits::{Answer as Reply, Edit, Go, Preview};
use iced::widget::{column, row};

fn current_turn(sent: (u64, u64), active: (u64, u64)) -> bool {
    sent == active
}
const DROPPED: &str = "Thôi, mình không đổi gì.";
// Other requests of the same sentence come next.
const SKIPPED: &str = "Mình bỏ qua việc này.";
const AGAIN: &str = "Bạn nói lại giúp mình nhé, thêm tên môn hoặc ngày là mình hiểu hơn.";

#[derive(Clone)]
pub(super) enum State {
    // Waiting for Đồng ý, with why the last try failed.
    Open(Box<Preview>, Option<&'static str>),
    // Done, by the edit of that number.
    Done(String, u32),
    Line(String),
}

pub(super) struct CardTurn {
    // What the student said, the follow-ups after the first sentence.
    pub(super) said: Vec<String>,
    pub(super) state: State,
}

impl App {
    pub(in crate::ui) fn command_baseline(&self) -> Option<edits::Baseline> {
        self.insight.talk.before.clone()
    }
    fn open_turn(&mut self) -> Option<&mut CardTurn> {
        (self.insight.chat.iter_mut())
            .filter_map(|t| t.card.as_mut())
            .find(|c| matches!(c.state, State::Open(..)))
    }
    pub(in crate::ui) fn card_view_open(&self) -> Option<&Preview> {
        (self.insight.chat.iter())
            .filter_map(|t| t.card.as_ref())
            .find_map(|c| match &c.state {
                State::Open(view, _) => Some(view.as_ref()),
                _ => None,
            })
    }
    // Changes the open card in place, or starts a new one at the end of the chat.
    fn put_card(&mut self, said: Option<String>, state: State) {
        if let Some(turn) = self.open_turn() {
            turn.said.extend(said);
            turn.state = state;
            return;
        }
        let chat = &mut self.insight.chat;
        if chat.len() >= 20 {
            chat.remove(0);
        }
        chat.push(ChatTurn::card(CardTurn {
            said: said.into_iter().collect(),
            state,
        }));
    }

    // The sentence in the field, when it is something to carry out. None leaves it to the
    // question answering.
    pub(super) fn ask_command(&mut self) -> Option<Task<Msg>> {
        let st = &self.insight;
        if st.mode != Mode::Ask || st.sending.is_some() {
            return None;
        }
        let text = st.question.trim().to_owned();
        if text.is_empty() {
            return self.agreeable().then(|| self.agree(None));
        }
        let mut book = self.book();
        let open = self.on_screen();
        let ending = crate::command::about_ending(&text);
        let known = ending.then(|| self.known_taken()).flatten();
        book.about_courses(known, self.subject_on_screen());
        let mut talk = st.talk.clone();
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let st = &mut self.insight;
        st.invalidate();
        st.command_turn = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let turn = (st.command_turn, st.request);
        st.sending = Some(text.clone());
        st.question.clear();
        let job = move || {
            if ending {
                book.load_courses();
            }
            let answer = talk.say(&text, &book, open.as_deref());
            Ok((talk, answer))
        };
        let done = move |result| msg(Action::CommandReady(turn, Box::new(result)));
        // Unit-test drivers dispatch messages synchronously without an iced executor.
        #[cfg(test)]
        {
            Some(self.update(done(job())))
        }
        #[cfg(not(test))]
        {
            Some(worker(job, done))
        }
    }
    pub(super) fn command_ready(
        &mut self,
        turn: (u64, u64),
        result: Result<(edits::Talk, Reply)>,
    ) -> Task<Msg> {
        let st = &mut self.insight;
        if !current_turn(turn, (st.command_turn, st.request)) {
            return Task::none();
        }
        let Some(text) = st.sending.take() else {
            return Task::none();
        };
        st.command_turn = 0;
        let reply = match result {
            Ok((talk, reply)) => {
                st.talk = talk;
                reply
            }
            Err(_) => {
                st.talk.idle();
                Reply::Problem("Chưa đọc được câu lệnh. Lịch của bạn vẫn giữ nguyên.")
            }
        };
        if reply == Reply::Question {
            let draft = std::mem::replace(&mut st.question, text);
            let task = self.insight(Action::AnswerOnly);
            self.insight.question = draft;
            return task;
        }
        st.invalidate();
        let task = self.heard(reply, Some(text));
        Task::batch([task, widget::operation::focus("ask-lumus"), chat_end()])
    }
    // The thing the student is looking at, for "buổi này" and "bài này".
    fn on_screen(&self) -> Option<String> {
        if let Some(key) = self.detail {
            let item = self.items.iter().find(|i| i.key() == key)?;
            return Some(item.completion_key());
        }
        let lesson = |day: NaiveDate, key: &str| {
            let lessons = self.lessons_on(day);
            let l = lessons.iter().find(|l| today::lesson_key(day, l) == key)?;
            Some(format!("l:{}", l.id))
        };
        match &self.cal_open {
            Some(planner::CalPick::Lesson(day, key)) => lesson(*day, key),
            Some(planner::CalPick::Exam(day, name, start)) => {
                self.exam_id(day.and_time(*start), name)
            }
            Some(planner::CalPick::Due(key)) => {
                let item = self.items.iter().find(|i| i.key() == *key)?;
                Some(item.completion_key())
            }
            _ => {
                let key = self.lesson_open.as_deref()?;
                lesson(key.get(2..12)?.parse().ok()?, key)
            }
        }
    }

    fn heard(&mut self, reply: Reply, said: Option<String>) -> Task<Msg> {
        match reply {
            // Nothing left of the request.
            Reply::Question => {}
            Reply::Problem(msg) => self.put_card(said, State::Line(msg.into())),
            Reply::Look(view) => {
                if self.card_view_open().is_some() {
                    self.animate(Change::Card);
                }
                self.put_card(said, State::Open(view, None));
            }
            Reply::Go(go) => {
                let (line, task) = self.go(go);
                self.put_card(said, State::Line(line));
                let book = self.book();
                let next = self.insight.talk.show(&book);
                return Task::batch([task, self.heard(next, None)]);
            }
            Reply::Agreed => return self.agree(said),
            Reply::Closed => {
                if self.open_turn().is_some() {
                    self.put_card(said, State::Line(DROPPED.into()));
                }
            }
        }
        Task::none()
    }
    // What `Talk` has after the card on screen is done with.
    fn next_card(&mut self, saved: bool) -> Task<Msg> {
        if saved {
            self.insight.talk.agreed();
        } else {
            self.insight.talk.close();
        }
        let book = self.book();
        let next = self.insight.talk.show(&book);
        let task = if next == Reply::Closed {
            Task::none()
        } else {
            self.heard(next, None)
        };
        // The tap that answered took the cursor away; the student types the next thing.
        let typing = widget::operation::focus("ask-lumus");
        Task::batch([task, typing, chat_end()])
    }
    // Enter with an empty field means Đồng ý, only when there is something to agree to.
    pub(in crate::ui) fn agreeable(&self) -> bool {
        self.insight.question.trim().is_empty()
            && self.card_view_open().is_some_and(|v| !v.edits.is_empty())
    }
    pub(super) fn agree(&mut self, said: Option<String>) -> Task<Msg> {
        let Some(view) = self.card_view_open().cloned() else {
            return Task::none();
        };
        if view.unsure() {
            let ask = "Bạn bấm vào một cách nhé.";
            self.put_card(said, State::Open(Box::new(view), Some(ask)));
            return chat_end();
        }
        if view.edits.is_empty() {
            self.put_card(said, State::Line(DROPPED.into()));
            return self.next_card(false);
        }
        match self.apply_tracked(&view.edits, true) {
            Ok(serial) => {
                self.put_card(said, State::Done(view.done, serial));
                self.next_card(true)
            }
            Err(e) => {
                self.put_card(said, State::Open(Box::new(view), Some(e)));
                chat_end()
            }
        }
    }
    // Thôi.
    pub(in crate::ui) fn drop_card(&mut self) -> Task<Msg> {
        if self.insight.command_turn != 0 {
            self.insight.invalidate();
        }
        let Some(view) = self.card_view_open() else {
            return Task::none();
        };
        let line = if view.unsure() {
            AGAIN
        } else if self.insight.talk.more() {
            SKIPPED
        } else {
            DROPPED
        };
        self.put_card(None, State::Line(line.into()));
        self.next_card(false)
    }
    pub(super) fn choose_card(&mut self, choice: usize) -> Task<Msg> {
        let book = self.book();
        let unsure = self.card_view_open().is_some_and(Preview::unsure);
        let reply = self.insight.talk.pick(choice, &book);
        // The way itself said what it would do, so the tap is the agreement, unless there is a
        // clash to look at first.
        let clear = matches!(&reply, Reply::Look(v) if !v.edits.is_empty() && v.warning.is_empty());
        let task = self.heard(reply, None);
        if unsure && clear && self.insight.talk.single_change() {
            return Task::batch([task, self.agree(None)]);
        }
        Task::batch([task, chat_end()])
    }
    // Sửa: the same sheet as editing by hand, filled with what the card says.
    pub(super) fn change_card(&mut self) -> Task<Msg> {
        if let Some(form) = self.card_view_open().and_then(|v| v.form.clone()) {
            self.open_sheet(form, true);
        }
        Task::none()
    }
    // The sheet opened from the card was saved; no serial is nothing changed.
    pub(in crate::ui) fn card_saved(&mut self, serial: Option<u32>, name: &str) -> Task<Msg> {
        let state = match serial {
            Some(serial) => {
                let done = match self.card_view_open() {
                    // The name may have been typed in the sheet.
                    Some(v) if v.form.as_ref().is_some_and(|f| f.id.is_empty()) => {
                        format!("Đã thêm {name}")
                    }
                    Some(v) if !v.done.is_empty() => v.done.clone(),
                    _ => format!("Đã đổi {name}"),
                };
                State::Done(done, serial)
            }
            None => State::Line(DROPPED.into()),
        };
        self.put_card(None, state);
        self.next_card(serial.is_some())
    }
    pub(super) fn undo_card(&mut self) -> Task<Msg> {
        let serial = self.undo.as_ref().map(|u| u.0);
        match self.undo_last() {
            Ok(true) => {
                for turn in self.insight.chat.iter_mut().filter_map(|t| t.card.as_mut()) {
                    if matches!(turn.state, State::Done(_, s) if Some(s) == serial) {
                        turn.state = State::Line("Đã hoàn tác.".into());
                    }
                }
            }
            Ok(false) => {}
            Err(e) => self.insight.note = e.into(),
        }
        Task::batch([widget::operation::focus("ask-lumus"), chat_end()])
    }

    // Harmless things happen at once, and one line says what.
    fn go(&mut self, go: Go) -> (String, Task<Msg>) {
        match go {
            Go::Open(place) => {
                let (name, section) = match place {
                    Place::Today => ("Hôm nay", TODAY),
                    Place::Calendar => ("Lịch", EXAMS),
                    Place::Deadlines => ("Deadline", ASSIGNMENTS),
                    Place::Exams => ("lịch thi", EXAMS),
                    Place::News => ("Tin trường", NEWS),
                    Place::Courses => ("Môn học", SUBJECTS),
                    Place::Settings => {
                        let task = if self.page == Page::Settings {
                            Task::none()
                        } else {
                            self.update(Msg::Settings)
                        };
                        return ("Mình đã mở Cài đặt.".into(), task);
                    }
                };
                let mut task = self.update(Msg::Section(section));
                if place == Place::Exams {
                    task = Task::batch([task, self.update(Msg::ExamList(true))]);
                }
                (format!("Mình đã mở {name}."), task)
            }
            Go::Dark(dark) => {
                let line = if dark {
                    "Mình đã chuyển sang chế độ tối."
                } else {
                    "Mình đã chuyển sang chế độ sáng."
                };
                let task = if self.dark == dark {
                    Task::none()
                } else {
                    // The fade starts from a picture of the window, so the chat has to be redrawn
                    // with this answer first; its words were missing from the picture.
                    worker(
                        || {
                            std::thread::sleep(std::time::Duration::from_millis(60));
                            Ok(())
                        },
                        |_| Msg::Toggle,
                    )
                };
                (line.into(), task)
            }
            Go::Undo => {
                let line = match self.undo_last() {
                    Ok(true) => "Đã hoàn tác.",
                    Ok(false) => "Chưa có gì để hoàn tác.",
                    Err(e) => e,
                };
                (line.into(), Task::none())
            }
            Go::Submit(key) => {
                let found = self.items.iter().find(|i| i.completion_key() == key);
                let Some((id, assignment)) = found.map(|i| (i.key(), i.assignment())) else {
                    return ("Mình không còn thấy bài này.".into(), Task::none());
                };
                let section = self.update(Msg::Section(ASSIGNMENTS));
                self.clear_popup();
                let detail = self.update(Msg::Frost(Overlay::Detail(id), None));
                let mut tasks = vec![section, detail];
                if assignment {
                    tasks.push(self.update(Msg::Submit(submission_ui::Action::Start(id))));
                }
                ("Mình đã mở bài để bạn nộp.".into(), Task::batch(tasks))
            }
            Go::Files { course, text } => {
                let section = self.update(Msg::Section(SUBJECTS));
                let found = self.subject_id(&course);
                let line = if found.is_some() {
                    format!("Mình đã mở tài liệu môn {}.", planner::short_name(&course))
                } else {
                    "Mình đã mở Môn học.".into()
                };
                let open = found.map_or_else(Task::none, |id| {
                    self.subject_action(subjects::Action::Select(id))
                });
                self.query = text;
                (line, Task::batch([section, open]))
            }
            Go::News(text) => {
                let task = self.update(Msg::Section(NEWS));
                let line = if text.is_empty() {
                    "Mình đã mở Tin trường.".into()
                } else {
                    format!("Mình đã tìm “{text}” trong Tin trường.")
                };
                self.query = text;
                (line, task)
            }
        }
    }

    // The course whose colour the card wears.
    fn card_course(&self, view: &Preview) -> Option<String> {
        let of = |f: edits::Form| match f.kind {
            Kind::Lesson | Kind::Exam => f.name,
            Kind::Deadline | Kind::Task => f.about,
        };
        let course = match &view.form {
            Some(f) => of(f.clone()),
            None => {
                let id = match view.edits.first()? {
                    Edit::Course { .. } => {
                        return (view.edits.len() == 1).then(|| view.about.clone());
                    }
                    Edit::LessonOff { id, .. } => format!("l:{id}"),
                    Edit::Done { key, .. } | Edit::Delete { key } => key.clone(),
                    Edit::Remind { key: Some(key), .. } => key.clone(),
                    _ => return None,
                };
                of(self.book().form(&id)?)
            }
        };
        (!course.is_empty()).then_some(course)
    }

    pub(super) fn card_turn<'a>(&'a self, p: Colors, turn: &'a CardTurn) -> El<'a> {
        match &turn.state {
            State::Line(words) => label(words.as_str(), 14, p.ink).into(),
            State::Done(words, serial) => {
                let undo = self.undo.as_ref().is_some_and(|u| u.0 == *serial);
                row![
                    label(words.as_str(), 14, p.ink).width(Fill),
                    undo.then(|| p
                        .text_action(label("Hoàn tác", 14, p.blue).font(BOLD), msg(Action::Undo)))
                ]
                .spacing(8)
                .align_y(Center)
                .into()
            }
            State::Open(view, error) => self.open_card(p, view, *error),
        }
    }

    fn open_card<'a>(
        &'a self,
        p: Colors,
        view: &'a Preview,
        error: Option<&'static str>,
    ) -> El<'a> {
        if view.unsure() {
            return self.ways(p, view, error);
        }
        let paint = self
            .card_course(view)
            .map(|c| self.course_paint(p, &c, hatch::Kind::Normal));
        let ink = paint.map_or(p.ink, |paint| paint.text);
        let quiet = paint.map_or(p.muted, |paint| paint.text.scale_alpha(hatch::QUIET));
        // New values come in quietly when a follow-up changes them.
        let new = if self.change == Some(Change::Card) {
            ink.scale_alpha(self.changed_alpha())
        } else {
            ink
        };
        let mut head = column![label(view.title, 14, quiet)].spacing(2);
        if !view.about.is_empty() {
            head = head.push(label(view.about.as_str(), 18, ink).font(BOLD));
        }
        let mut card = column![head].spacing(14);
        if !view.changes.is_empty() {
            // Old values share one column and new values another.
            let widest = (view.changes.iter())
                .map(|c| {
                    let old = if c.from.is_empty() { &c.label } else { &c.from };
                    old.chars().count()
                })
                .max()
                .unwrap_or(0);
            let width = (widest as f32 * 7.8 + 2.).clamp(44., 150.);
            let mut rows = Column::new().spacing(6);
            for c in &view.changes {
                let named = !["Ngày", "Giờ", "Phòng"].contains(&c.label.as_str());
                if named && !c.from.is_empty() {
                    rows = rows.push(label(c.label.as_str(), 13, quiet));
                }
                let arrow: El<'_> = if c.from.is_empty() {
                    space().width(14).into()
                } else {
                    icon("right", 14, quiet).into()
                };
                let old = if c.from.is_empty() {
                    c.label.as_str()
                } else {
                    c.from.as_str()
                };
                rows = rows.push(
                    row![
                        label(old, 14, quiet).width(width),
                        arrow,
                        label(c.to.as_str(), 14, new).font(BOLD).width(Fill)
                    ]
                    .spacing(8)
                    .align_y(Center),
                );
            }
            card = card.push(rows);
        }
        let inside = container(card).padding([14, 18]).width(Fill);
        let block: El<'_> = match paint {
            Some(paint) => hatch::block(inside, paint, hatch::shape(18., 0.55, 0.82)),
            None => inside.style(move |_| panel(p.soft, 18)).into(),
        };
        let mut all = column![block].spacing(8);
        if !view.warning.is_empty() {
            all = all.push(self.warning_line(p, view.warning.clone()));
        }
        if let Some(error) = error {
            all = all.push(label(error, 14, p.danger));
        }
        let choices = || {
            view.choices.iter().enumerate().map(|(i, c)| {
                El::from(p.btn(
                    label(c.name.as_str(), 14, p.ink),
                    msg(Action::Choose(i)),
                    p.soft,
                ))
            })
        };
        let mut buttons = Row::new().spacing(8).align_y(Center);
        if !view.question.is_empty() {
            all = all.push(label(view.question, 15, p.ink).font(BOLD));
            if !view.choices.is_empty() {
                all = all.push(Row::with_children(choices()).spacing(6).wrap());
            }
        } else if !view.edits.is_empty() {
            buttons = buttons.push(submission_ui::primary(p, "Đồng ý", msg(Action::Agree)));
        }
        if view.form.is_some() {
            buttons = buttons.push(
                p.btn(
                    label("Sửa", 14, p.ink).font(BOLD),
                    msg(Action::Change),
                    p.soft,
                )
                .padding([10, 16]),
            );
        }
        buttons = buttons.push(
            p.text_action(label("Thôi", 14, p.muted), msg(Action::Drop))
                .padding([10, 12]),
        );
        all = all.push(buttons);
        if view.question.is_empty() && !view.choices.is_empty() {
            all = all
                .push(label("Hay là", 13, p.muted))
                .push(Row::with_children(choices()).spacing(6).wrap());
        }
        all.into()
    }

    // The ways a request can be understood, one below the other. A tap does it.
    fn ways<'a>(&'a self, p: Colors, view: &'a Preview, error: Option<&'static str>) -> El<'a> {
        let book = self.book();
        let course = |c: &edits::Choice| {
            let id = c.card.targets.first()?;
            let f = book.form(id)?;
            let name = match f.kind {
                Kind::Lesson | Kind::Exam => f.name,
                Kind::Deadline | Kind::Task => f.about,
            };
            (!name.is_empty()).then_some(name)
        };
        // In a low window everything has to fit without hiding the first, likeliest way.
        let low = self.height < 560.;
        let none = || {
            p.text_action(
                label("Không phải mấy cái này", 14, p.muted),
                msg(Action::Drop),
            )
        };
        let question = label(view.question, 15, p.ink).font(BOLD).width(Fill);
        let mut all = column![row![question, low.then(|| none().padding([2, 8]))].align_y(Center)]
            .spacing(if low { 5 } else { 8 });
        let pad = [if low { 4 } else { 10 }, 16];
        for (i, c) in view.choices.iter().enumerate() {
            let paint = course(c).map(|name| self.course_paint(p, &name, hatch::Kind::Normal));
            let ink = paint.map_or(p.ink, |paint| paint.text);
            let quiet = paint.map_or(p.muted, |paint| paint.text.scale_alpha(hatch::QUIET));
            let words = row![
                label(format!("{}", i + 1), 15, quiet).font(BOLD).width(14),
                column![
                    label(c.name.as_str(), 15, ink).font(BOLD),
                    label(c.detail.as_str(), 14, quiet),
                ]
                .spacing(2)
                .width(Fill)
            ]
            .spacing(8);
            let choose = msg(Action::Choose(i));
            let shape = hatch::shape(16., 0.55, 0.82);
            let way: El<'_> = match paint {
                Some(paint) => {
                    let press = control(words)
                        .padding(pad)
                        .width(Fill)
                        .on_press(choose.clone())
                        .style(move |_, s| button::Style {
                            text_color: paint.text,
                            border: paint.edge(p, shape.radius, false, s),
                            ..Default::default()
                        });
                    hatch::block(press, paint, shape)
                }
                None => (p.rounded_btn(words, choose.clone(), p.soft, 16))
                    .padding(pad)
                    .width(Fill)
                    .into(),
            };
            all = all.push(hatch::focusable(p, way, choose, shape.radius));
        }
        if let Some(error) = error {
            all = all.push(label(error, 14, p.muted));
        }
        if !low {
            all = all.push(none().padding([10, 12]));
        }
        all.into()
    }

    // Two requests made from the student's own calendar, as (shown, sent).
    pub(in crate::ui) fn examples(&self) -> Vec<(&'static str, String, String)> {
        let things = self.book().things();
        let mut list = vec![];
        if let Some(lesson) = things.iter().find(|t| t.kind == Kind::Lesson && !t.done) {
            let day = if lesson.date.weekday() == chrono::Weekday::Fri {
                "thứ bảy"
            } else {
                "thứ sáu"
            };
            let words = |name: &str| format!("Dời {name} sang {day}");
            let name = planner::short_name(&lesson.name);
            list.push(("today", words(&today::shorten(name, 26)), words(name)));
        }
        let due = things
            .iter()
            .filter(|t| matches!(t.kind, Kind::Deadline | Kind::Task) && !t.done)
            .filter_map(|t| Some((t.date.and_time(t.start?), t)))
            .filter(|(at, _)| *at > self.now + chrono::Duration::hours(3))
            .min_by_key(|(at, _)| *at);
        if let Some((_, work)) = due {
            let words = |name: &str| format!("Nhắc mình trước {name} 3 giờ");
            list.push((
                "bell",
                words(&today::shorten(&work.name, 18)),
                words(&work.name),
            ));
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asking() -> App {
        let (mut app, _) = App::new(true);
        app.design_week(12, 28, 12, 20);
        app.studies.faculty = Some(crate::FACULTIES[0]);
        let _ = app.insight(Action::Mode(Mode::Ask));
        app
    }
    fn send(app: &mut App, text: &str) {
        let _ = app.update(msg(Action::Send(text.into())));
    }

    #[test]
    fn the_examples_on_the_empty_chat_draw_a_card() {
        let mut app = asking();
        let examples = app.examples();
        assert_eq!(examples.len(), 2);
        for (_, _, sentence) in examples {
            let _ = app.insight(Action::NewQuestion);
            send(&mut app, &sentence);
            let view = app.card_view_open();
            assert!(view.is_some_and(|v| !v.edits.is_empty()), "{sentence}");
        }
    }

    #[test]
    fn enter_agrees_and_escape_drops_the_card_before_the_panel() {
        let mut app = asking();
        let sentence = app.examples()[0].2.clone();
        send(&mut app, &sentence);
        // Enter in the field with nothing typed.
        let _ = app.update(msg(Action::Ask));
        assert!(app.card_view_open().is_none() && app.undo.is_some());
        let _ = app.update(msg(Action::Undo));
        assert!(app.undo.is_none());

        send(&mut app, &sentence);
        // Enter with the field not focused.
        let _ = app.update(Msg::ChooseSuggestion);
        assert!(app.card_view_open().is_none() && app.undo.is_some());

        for escape in [Msg::Escape, Msg::Unfocus] {
            send(&mut app, &sentence);
            assert!(app.card_view_open().is_some());
            let _ = app.update(escape);
            assert!(app.card_view_open().is_none() && app.insight.asking());
        }
        let _ = app.update(Msg::Escape);
        assert!(!app.insight.asking());
        // Ctrl+K, from any screen, and away again.
        let _ = app.update(Msg::Settings);
        let _ = app.update(Msg::AskLumus);
        assert!(app.insight.asking() && app.page != Page::Settings);
        let _ = app.update(Msg::AskLumus);
        assert!(!app.insight.asking());
    }

    #[test]
    fn tapping_one_of_the_ways_does_it_at_once() {
        let mut app = asking();
        let unsure = |app: &mut App| {
            let _ = app.insight(Action::NewQuestion);
            send(app, shots::UNSURE);
            assert!(app.card_view_open().is_some_and(Preview::unsure));
        };
        // Neither Enter nor "ừ" picks one for the student.
        unsure(&mut app);
        let _ = app.update(msg(Action::Ask));
        send(&mut app, "ừ");
        assert!(app.card_view_open().is_some_and(Preview::unsure) && app.undo.is_none());
        let _ = app.update(msg(Action::Choose(1)));
        assert!(app.card_view_open().is_none() && app.undo.is_some());
        let _ = app.update(msg(Action::Undo));

        unsure(&mut app);
        let _ = app.update(msg(Action::Drop));
        assert!(app.undo.is_none());
        let last = app.insight.chat.last().and_then(|t| t.card.as_ref());
        assert!(matches!(last.map(|c| &c.state), Some(State::Line(l)) if l == AGAIN));
    }

    #[test]
    fn harmless_requests_open_their_screen_and_keep_the_panel() {
        let mut app = asking();
        for (place, section) in [
            (Place::Today, TODAY),
            (Place::Calendar, EXAMS),
            (Place::Deadlines, ASSIGNMENTS),
            (Place::Exams, EXAMS),
            (Place::News, NEWS),
            (Place::Courses, SUBJECTS),
        ] {
            let _ = app.go(Go::Open(place));
            assert!(app.section == section && app.insight.asking(), "{place:?}");
            assert_eq!(app.exam_list_open, place == Place::Exams);
        }
        let _ = app.go(Go::News("học bổng".into()));
        assert!(app.section == NEWS && app.query == "học bổng" && app.suggestion.is_none());
        let key = app.items[0].completion_key();
        let _ = app.go(Go::Submit(key));
        assert!(app.detail == Some(app.items[0].key()) && app.submission.is_some());
    }

    #[test]
    fn answers_keep_the_course_deadline_and_name_the_mark() {
        let mut app = asking();
        let (key, real) = (app.items[0].completion_key(), app.items[0].due);
        let due = Some(real + chrono::Duration::days(1));
        let _ = app.apply_tracked(&[Edit::Due { key, due }], false);
        let (fact, answer) = (app.chat_data("open", "", None).into_iter())
            .find(|(_, a)| a.title.contains("mốc của bạn"))
            .unwrap();
        assert_eq!(fact.date, real.date().to_string());
        assert!(answer.title.contains("mốc của bạn"));
    }

    #[test]
    fn questions_are_still_answered() {
        let mut app = asking();
        for question in [
            "Tuần này còn deadline nào?",
            "Mai học phòng nào?",
            "Tuần sau thi môn gì?",
            "Có tin học bổng nào?",
        ] {
            let _ = app.insight(Action::NewQuestion);
            send(&mut app, question);
            assert!(app.card_view_open().is_none(), "{question}");
            assert!(app.insight.sending.is_some(), "{question}");
        }
    }
}

#[test]
fn current_turn_requires_session_and_request() {
    assert!(!current_turn((1, 3), (2, 3)));
    assert!(!current_turn((1, 3), (1, 4)));
    assert!(current_turn((1, 3), (1, 3)));
}
