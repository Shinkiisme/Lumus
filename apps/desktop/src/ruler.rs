// The day beside Hôm nay in time order: now, lessons, exams, timed events, deadline marks, and one
// quiet row for each long stretch of free time between them.
use super::planner::{Block, Kind};
use super::*;
use chrono::NaiveTime;
use gcal::RowData;
use iced::widget::{column, row};

const GUTTER: f32 = 40.;
// Shorter pauses are only the walk between two rooms.
const FREE: i64 = 60;

type Span = (NaiveDateTime, NaiveDateTime);

// Something timed on the day. Only a lesson or an event says when it ends, so only after those
// is time known to be free. A deadline is a span of no length.
pub(super) struct Busy {
    pub(super) span: Span,
    pub(super) ends: bool,
}

// Free stretches between merged busy times. One already running counts from now, and is left
// out before a deadline, which states the time left by itself.
pub(super) fn gaps(mut busy: Vec<Busy>, now: Option<NaiveDateTime>) -> Vec<Span> {
    busy.sort_by_key(|b| b.span);
    let mut free = vec![];
    // Where the busy time so far ends, and whether that end is known.
    let mut last: Option<(NaiveDateTime, bool)> = None;
    for Busy {
        span: (from, to),
        ends,
    } in busy
    {
        if let Some((end, known)) = last {
            let running = now.is_some_and(|now| now >= end);
            let start = now.map_or(end, |now| now.max(end));
            let deadline = !ends && from == to;
            if known && !(running && deadline) && (from - start).num_minutes() >= FREE {
                free.push((start, from));
            }
        }
        if last.is_none_or(|(end, known)| to > end || (to == end && ends && !known)) {
            last = Some((to, ends));
        }
    }
    free
}

// Rounded down to the half hour.
pub(super) fn free_words((from, to): Span) -> String {
    let halves = (to - from).num_minutes() / 30;
    let half = if halves % 2 == 1 { " rưỡi" } else { "" };
    format!("Trống {} giờ{half}", halves / 2)
}

// The hours of a Google event on a day; an all-day one takes none.
pub(super) fn event_span(start: &str, end: &str, day: NaiveDate) -> Option<Span> {
    let at = |s: &str| NaiveDateTime::parse_from_str(s.get(..16)?, "%Y-%m-%dT%H:%M").ok();
    let first = day.and_time(NaiveTime::MIN);
    let from = at(start)?.max(first);
    let to = at(end)?.min(first + chrono::Duration::days(1));
    (to >= from).then_some((from, to))
}

enum Entry<'a> {
    Now,
    Free(Span),
    Block(Block),
    Event(&'a RowData),
    Due(&'a Item),
}

impl App {
    // Free time is only claimed from a timetable that is there and up to date.
    fn free_time_known(&self, day: NaiveDate) -> bool {
        (self.preview || !self.portal.terms.is_empty())
            && !(self.portal_busy || self.google_busy || self.exams.unsettled())
            && self.portal_error.is_none()
            && self.google_error.is_none()
            && (self.lessons_on(day).iter().any(|l| !l.off) || !self.exams_on(day).is_empty())
    }

    pub(super) fn ruler<'a>(&'a self, p: Colors, day: NaiveDate, due: &[&'a Item]) -> El<'a> {
        let now = (day == self.now.date()).then_some(self.now);
        let mut busy = vec![];
        let mut entries: Vec<(NaiveDateTime, u8, Entry<'a>)> = vec![];
        if let Some(now) = now {
            entries.push((now, 0, Entry::Now));
        }
        for b in self.blocks(day) {
            if !b.key.is_empty() && self.completed.contains(&b.key) {
                continue;
            }
            let from = day.and_time(b.start);
            if b.kind != Kind::Off {
                busy.push(Busy {
                    span: (from, day.and_time(b.end)),
                    ends: b.kind == Kind::Lesson,
                });
            }
            entries.push((from, 2, Entry::Block(b)));
        }
        for e in self.google_on(day) {
            if let Some(span) = event_span(&e.start, &e.end, day) {
                busy.push(Busy { span, ends: true });
                entries.push((span.0, 2, Entry::Event(e)));
            }
        }
        for &i in due {
            busy.push(Busy {
                span: (i.due, i.due),
                ends: false,
            });
            entries.push((i.due, 2, Entry::Due(i)));
        }
        if self.free_time_known(day) {
            for span in gaps(busy, now) {
                entries.push((span.0, 1, Entry::Free(span)));
            }
        }
        entries.sort_by_key(|e| (e.0, e.1));

        let time = |at: NaiveDateTime, ink: Color| {
            label(at.format("%H:%M").to_string(), 13, ink)
                .font(BOLD)
                .wrapping(text::Wrapping::None)
                .width(GUTTER)
        };
        let mut list = Column::new().spacing(10).width(Fill);
        for (at, _, entry) in entries {
            list = list.push(match entry {
                Entry::Now => row![
                    time(at, p.blue),
                    container(space())
                        .width(Fill)
                        .height(2)
                        .style(move |_| panel(p.blue, 1)),
                ]
                .spacing(14)
                .align_y(Center)
                .into(),
                Entry::Free(span) => {
                    let dashes = column((0..9).map(|_| {
                        container(space())
                            .width(1)
                            .height(4)
                            .style(move |_| panel(p.muted.scale_alpha(0.4), 0))
                            .into()
                    }))
                    .spacing(4);
                    // The line for now already names the time of a gap that is running.
                    let start: El<'a> = if Some(at) == now {
                        space().width(GUTTER).into()
                    } else {
                        time(at, p.muted).into()
                    };
                    entry_row(
                        start,
                        row![dashes, label(free_words(span), 14, p.ink)]
                            .spacing(14)
                            .align_y(Center)
                            .into(),
                    )
                }
                // A lesson that is over is one quiet line.
                Entry::Block(b) if b.kind != Kind::Exam && day.and_time(b.end) <= self.now => {
                    let name = planner::short_name(&b.title);
                    let name = if b.kind == Kind::Off {
                        format!("Nghỉ: {name}")
                    } else if b.detail.starts_with("Đã đổi phòng") {
                        format!("{name}, đã đổi phòng")
                    } else {
                        name.to_owned()
                    };
                    entry_row(
                        time(at, p.muted),
                        due::flat_row(
                            p,
                            label(name, 14, p.muted),
                            Msg::LessonOpen(Some(b.key.clone())),
                            false,
                        )
                        .padding(0)
                        .into(),
                    )
                }
                Entry::Block(b) => entry_row(time(at, p.ink), self.ruler_block(p, day, &b)),
                Entry::Event(e) => entry_row(time(at, p.ink), self.google_chip(p, e)),
                Entry::Due(i) => {
                    let ink = if i.due <= self.now {
                        p.danger
                    } else if now.is_some() {
                        p.due
                    } else {
                        p.ink
                    };
                    // One line; the detail has the whole name.
                    let room = (self.ruler_width() - GUTTER - 14.) / 7.4;
                    let words = label(
                        today::shorten(&format!("Hạn {}", i.title), room as usize),
                        14,
                        p.ink,
                    )
                    .wrapping(text::Wrapping::None);
                    entry_row(
                        time(at, ink),
                        due::flat_row(p, words, Msg::Detail(i.key()), false)
                            .padding(0)
                            .into(),
                    )
                }
            });
        }
        list.into()
    }

    pub(super) fn ruler_width(&self) -> f32 {
        if self.width - self.side_width() < 620. {
            208.
        } else if self.width >= 1280. {
            320.
        } else {
            256.
        }
    }

    fn ruler_block<'a>(&'a self, p: Colors, day: NaiveDate, b: &Block) -> El<'a> {
        let exam = b.kind == Kind::Exam;
        let off = b.kind == Kind::Off;
        // Lessons are shaded; a cancelled one and an exam stay flat.
        let shade = (b.kind == Kind::Lesson).then(|| {
            let palette = self.subject_palette(day, [b.title.as_str()]);
            hatch::tone(planner::subject_accent(LIGHT, &palette, &b.title), p.dark())
        });
        let fill = if exam {
            if p.dark() { color!(0x93302f) } else { p.danger }
        } else if off {
            p.hover.scale_alpha(0.6)
        } else {
            CLEAR
        };
        let (ink, soft) = match shade {
            Some(tone) => (tone.name, p.muted),
            None if exam => (Color::WHITE, Color::WHITE.scale_alpha(0.9)),
            None => (p.muted, p.muted),
        };
        let name = planner::short_name(&b.title);
        let title = match b.kind {
            Kind::Off => format!("Nghỉ: {name}"),
            Kind::Exam => format!("Thi: {name}"),
            Kind::Lesson => name.to_owned(),
        };
        let until = format!("Đến {}", b.end.format("%H:%M"));
        let about = [(!exam).then_some(until), Some(b.detail.clone())]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let mut words = column![label(title, 16, ink).font(BOLD)];
        if !about.is_empty() {
            words = words.push(label(about, 13, soft));
        }
        let card = container(words.spacing(2)).padding([12, 14]).width(Fill);
        let msg = if exam {
            Msg::Section(EXAMS)
        } else {
            Msg::LessonOpen(Some(b.key.clone()))
        };
        let press = button(card)
            .padding(0)
            .width(Fill)
            .on_press(msg)
            .style(move |_, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: Some(
                        if hovered && exam {
                            mix(fill, Color::BLACK, 0.1)
                        } else if hovered && off {
                            p.hover
                        } else {
                            fill
                        }
                        .into(),
                    ),
                    text_color: ink,
                    border: border::rounded(8),
                    ..Default::default()
                }
            });
        match shade {
            Some(tone) => hatch::hatched(press, tone),
            None => press.into(),
        }
    }
}

fn entry_row<'a>(time: impl Into<El<'a>>, content: El<'a>) -> El<'a> {
    row![time.into(), container(content).width(Fill)]
        .spacing(14)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hour: u32, minute: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 14)
            .unwrap()
            .and_hms_opt(hour, minute, 0)
            .unwrap()
    }

    fn lesson(from: u32, to: u32) -> Busy {
        Busy {
            span: (at(from, 0), at(to, 0)),
            ends: true,
        }
    }

    fn deadline(hour: u32) -> Busy {
        Busy {
            span: (at(hour, 0), at(hour, 0)),
            ends: false,
        }
    }

    #[test]
    fn overlapping_and_touching_times_make_no_false_gap() {
        let busy = vec![lesson(13, 15), lesson(7, 11), lesson(8, 9), lesson(11, 13)];
        assert_eq!(gaps(busy, None), []);
    }

    #[test]
    fn free_time_follows_only_a_lesson_or_an_event() {
        let busy = vec![lesson(7, 9), lesson(10, 11), deadline(21), deadline(23)];
        assert_eq!(
            gaps(busy, None),
            [(at(9, 0), at(10, 0)), (at(11, 0), at(21, 0))]
        );
        assert_eq!(gaps(vec![deadline(18), deadline(23)], None), []);
        assert_eq!(gaps(vec![deadline(9), lesson(14, 15)], None), []);
        // An exam's end is not known.
        let exam = Busy {
            span: (at(9, 0), at(10, 0)),
            ends: false,
        };
        assert_eq!(gaps(vec![exam, lesson(14, 15)], None), []);
        // Nothing is claimed before the first item or after the last.
        assert_eq!(gaps(vec![lesson(12, 13)], Some(at(6, 0))), []);
    }

    #[test]
    fn a_running_gap_counts_from_now_and_leaves_deadlines_to_speak() {
        let now = Some(at(12, 40));
        assert_eq!(
            gaps(vec![lesson(7, 9), lesson(15, 16)], now),
            [(at(12, 40), at(15, 0))]
        );
        assert_eq!(gaps(vec![lesson(7, 9), deadline(21)], now), []);
        assert_eq!(
            gaps(vec![lesson(7, 9), lesson(15, 16)], Some(at(14, 30))),
            []
        );
    }

    #[test]
    fn free_time_is_rounded_down_to_the_half_hour() {
        assert_eq!(free_words((at(15, 30), at(21, 0))), "Trống 5 giờ rưỡi");
        assert_eq!(free_words((at(9, 0), at(11, 0))), "Trống 2 giờ");
        assert_eq!(free_words((at(12, 40), at(15, 0))), "Trống 2 giờ");
        assert_eq!(free_words((at(12, 1), at(15, 0))), "Trống 2 giờ rưỡi");
    }

    #[test]
    fn a_failing_source_claims_no_free_time() {
        let (mut app, _) = App::new(true);
        assert!(app.free_time_known(app.now.date() + chrono::Days::new(1)));
        app.portal_error = Some("lỗi");
        assert!(!app.free_time_known(app.now.date() + chrono::Days::new(1)));
    }

    #[test]
    fn only_timed_google_events_take_time() {
        let day = at(0, 0).date();
        let span = |a, b| event_span(a, b, day);
        assert_eq!(span("2026-12-14", "2026-12-15"), None);
        assert_eq!(
            span("2026-12-14T09:00:00", "2026-12-14T10:30:00"),
            Some((at(9, 0), at(10, 30)))
        );
        // One that runs over midnight is cut to the day.
        assert_eq!(
            span("2026-12-13T22:00:00", "2026-12-14T01:00:00"),
            Some((at(0, 0), at(1, 0)))
        );
    }

    #[test]
    fn a_cancelled_lesson_or_a_missing_source_claims_no_free_time() {
        let (mut app, _) = App::new(true);
        let day = app.now.date() + chrono::Days::new(1);
        assert!(app.free_time_known(day));
        app.portal_busy = true;
        assert!(!app.free_time_known(day));
        app.portal_busy = false;
        app.google_error = Some("lỗi");
        assert!(!app.free_time_known(day));
    }
}
