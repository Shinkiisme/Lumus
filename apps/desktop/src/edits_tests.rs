use super::form::Change;
use super::*;
use crate::command::{Place, Reply};

fn at(text: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M").unwrap()
}
fn day(text: &str) -> NaiveDate {
    text.parse().unwrap()
}
fn hour(h: u32, m: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(h, m, 0).unwrap()
}
const WORK: &str = "d:courses:7";
const EXAM: &str = "forum-MTH-202701200730";

// Thursday 7 January 2027, 8:00: a lesson at 9:30, an exam on the 20th, work due on the 10th.
fn book() -> Book {
    let class = portal::Class {
        term: "26-27/1".into(),
        code: "PHY".into(),
        name: "Quang học".into(),
        group: "24_1".into(),
        kind: "LT".into(),
        room: "F102".into(),
        day: 3,
        start: hour(9, 30),
        end: hour(12, 0),
        from: day("2027-01-04"),
        until: day("2027-02-28"),
    };
    let exam = portal::Exam {
        term: "26-27/1".into(),
        code: "MTH".into(),
        name: "Giải tích".into(),
        class: "24_1".into(),
        mid: true,
        at: at("2027-01-20 07:30"),
        room: "F203".into(),
        place: String::new(),
    };
    let mut exams = exams::State::default();
    exams.forum = vec![("Vấn đáp".into(), exam)];
    exams.merge_portal();
    let item = Item {
        team: false,
        site: crate::SITES[0],
        id: 7,
        title: "Bài tập 3".into(),
        course: "Quang học".into(),
        due: at("2027-01-10 23:59"),
        real: None,
        status: Status::Open,
        description: String::new().into(),
        page: String::new(),
        links: vec![],
    };
    Book {
        now: at("2027-01-07 08:00"),
        classes: vec![class],
        ended: Default::default(),
        changes: vec![],
        exams,
        marks: Marks::new(),
        completed: Completed::new(),
        tasks: vec![Entry::new("Mua sách", "", at("2027-01-09 12:00"))],
        items: vec![item],
        prefs: Preferences::default(),
        taken: Ok([
            ("Quang học", "PHY"),
            ("Giải tích", "MTH"),
            ("Giải tích 2", "MTH2"),
            ("Cơ sở trí tuệ nhân tạo", "CSC14003"),
            ("Lịch sử cách mạng", "HIS"),
        ]
        .map(|(name, code)| subjects::Taken {
            name: name.into(),
            keys: vec![("26-27/1".into(), code.into())],
        })
        .into()),
        here: None,
    }
}
fn id(book: &Book, kind: Kind) -> String {
    book.things()
        .into_iter()
        .find(|t| t.kind == kind)
        .unwrap()
        .id
}
fn card(act: Act, target: &str) -> Card {
    Card {
        act,
        targets: vec![target.into()],
        date: None,
        time: None,
        until: None,
        room: None,
        shift: None,
        lasting: false,
        text: None,
        course: None,
        minutes: None,
        blank: None,
        p: 1.,
    }
}

#[test]
fn every_edit_is_undone_exactly() {
    let before = book();
    let lesson = id(&before, Kind::Lesson);
    let (own, work) = (id(&before, Kind::Task), id(&before, Kind::Deadline));
    let edits = [
        Edit::Lesson(LessonEdit {
            id: lesson.trim_start_matches("l:").into(),
            day: day("2027-01-08"),
            start: hour(13, 0),
            end: hour(15, 30),
            room: "E1".into(),
            lasting: false,
        }),
        Edit::Exam {
            key: EXAM.into(),
            at: at("2027-01-21 09:00"),
            room: "F203".into(),
        },
        Edit::Due {
            key: work.clone(),
            due: Some(at("2027-01-09 20:00")),
        },
        Edit::Due {
            key: own.clone(),
            due: Some(at("2027-01-08 20:00")),
        },
        Edit::Done {
            key: own,
            done: true,
        },
        Edit::Done {
            key: work.clone(),
            done: true,
        },
        Edit::Add {
            title: "In bài".into(),
            course: String::new(),
            due: at("2027-01-08 09:00"),
            before: Some(60),
        },
        Edit::Remind {
            key: Some(lesson),
            minutes: Some(30),
        },
        Edit::Quiet(Some((22, 6))),
    ];
    let mut after = before.clone();
    let undo = after.apply(&edits).unwrap();
    assert_eq!(after.items[0].due, at("2027-01-09 20:00"));
    assert_eq!(after.items[0].real, Some(at("2027-01-10 23:59")));
    assert_eq!(after.tasks.len(), 2);
    assert!(after.completed.contains(&work));
    assert_eq!(after.exams.listed(after.now)[0].at, at("2027-01-21 09:00"));
    after.undo(&undo);
    // Nothing is left to save: every part is what it was.
    assert_eq!(after.since(&before), Undo::default());
    assert_eq!(after.things(), before.things());
}

#[test]
fn one_wrong_edit_changes_nothing() {
    let mut b = book();
    let work = id(&b, Kind::Deadline);
    let edits = [
        Edit::Done {
            key: work.clone(),
            done: true,
        },
        Edit::Due {
            key: work,
            due: Some(at("2027-01-07 07:00")),
        },
    ];
    assert!(b.apply(&edits).is_err());
    assert!(b.completed.is_empty());
}

#[test]
fn the_real_deadline_stays_next_to_the_students_mark() {
    let mut b = book();
    let work = id(&b, Kind::Deadline);
    let mut f = b.form(&work).unwrap();
    assert_eq!(f.school, None);
    (f.day, f.start) = (Some(day("2027-01-09")), Some(hour(20, 0)));
    assert_eq!(b.warning(&f), "");
    let edits = b.save_form(&f).unwrap();
    b.apply(&edits).unwrap();
    let f = b.form(&work).unwrap();
    assert_eq!(f.start, Some(hour(20, 0)));
    assert_eq!(
        f.school.as_ref().map(|s| (s.0, s.1)),
        Some((day("2027-01-10"), hour(23, 59)))
    );
    // The lecturer moves the deadline: the mark stays and says so.
    b.items[0].real = Some(at("2027-01-12 23:59"));
    assert!(b.form(&work).unwrap().moved);
    // Past the real deadline is allowed, but not without a word.
    let mut late = f.clone();
    late.day = Some(day("2027-01-13"));
    assert!(b.warning(&late).starts_with("Trễ hơn hạn thật"));
    // Going back to the real one forgets the mark.
    let edits = b
        .save_form(&b.school_form(&b.form(&work).unwrap()))
        .unwrap();
    b.apply(&edits).unwrap();
    assert!(b.marks.is_empty());
    assert_eq!(
        (b.items[0].due, b.items[0].real),
        (at("2027-01-12 23:59"), None)
    );
}

#[test]
fn an_exam_edited_by_the_student_notices_the_school_moving_it() {
    let mut b = book();
    let key = format!("x:{EXAM}");
    let mut f = b.form(&key).unwrap();
    f.start = Some(hour(9, 0));
    let edits = b.save_form(&f).unwrap();
    b.apply(&edits).unwrap();
    let f = b.form(&key).unwrap();
    assert!(!f.moved);
    assert_eq!((f.start, f.room.as_str()), (Some(hour(9, 0)), "F203"));
    assert_eq!(f.school.as_ref().map(|s| s.1), Some(hour(7, 30)));
    b.exams.forum[0].1.room = "F301".into();
    b.exams.merge_portal();
    let f = b.form(&key).unwrap();
    assert!(f.moved);
    // Saving it as it is means "keep mine", and the notice goes away.
    let edits = b.save_form(&f).unwrap();
    b.apply(&edits).unwrap();
    assert!(!b.form(&key).unwrap().moved);
    let edits = b.save_form(&b.school_form(&b.form(&key).unwrap())).unwrap();
    b.apply(&edits).unwrap();
    let f = b.form(&key).unwrap();
    assert_eq!(
        (f.start, f.room.as_str(), f.school),
        (Some(hour(7, 30)), "F301", None)
    );
}

#[test]
fn saving_an_untouched_form_does_nothing() {
    let b = book();
    for t in b.things() {
        let f = b.form(&t.id).unwrap();
        assert_eq!(b.save_form(&f), Ok(vec![]), "{}", t.name);
    }
}

#[test]
fn a_card_shows_what_changes_and_keeps_the_length_of_a_lesson() {
    let b = book();
    let lesson = id(&b, Kind::Lesson);
    let mut c = card(Act::MoveLesson, &lesson);
    c.time = Some(hour(13, 0));
    let view = b.preview(&c, &[]).unwrap();
    assert_eq!(view.title, "Đổi giờ học");
    assert_eq!(
        view.changes,
        [Change {
            label: "Giờ".into(),
            from: "09:30 đến 12:00".into(),
            to: "13:00 đến 15:30".into(),
        }]
    );
    assert_eq!(view.edits.len(), 1);
    assert_eq!(view.done, "Đã đổi Quang học");
    // "Dời buổi đó" without a time asks, and cannot be agreed to yet.
    let view = b.preview(&card(Act::MoveLesson, &lesson), &[]).unwrap();
    assert_eq!((view.question, view.edits.len()), ("Đổi sang lúc nào?", 0));
    // On top of the exam.
    c.date = Some(day("2027-01-20"));
    c.time = Some(hour(7, 0));
    assert_eq!(
        b.preview(&c, &[]).unwrap().warning,
        "Trùng giờ thi Giải tích"
    );
}

#[test]
fn a_blank_card_offers_answers_that_fill_it() {
    let b = book();
    let mut c = card(Act::MarkDone, "");
    c.targets.clear();
    c.blank = Some(Blank::Target);
    let view = b.preview(&c, &[]).unwrap();
    assert_eq!(view.question, "Việc nào?");
    assert_eq!(view.choices.len(), 2);
    let next = b.preview(&view.choices[0].card, &[]).unwrap();
    assert_eq!((next.question, next.edits.len()), ("", 1));
    let mut c = card(Act::RemindBefore, WORK);
    c.targets = vec![id(&b, Kind::Deadline)];
    let view = b.preview(&c, &[]).unwrap();
    assert_eq!(view.question, "Nhắc trước bao lâu?");
    assert_eq!(view.choices[0].name, "30 phút");
    assert!(b.preview(&card(Act::Open(Place::Today), ""), &[]).is_none());
}

#[test]
fn a_new_task_is_due_at_the_end_of_its_day() {
    let mut b = book();
    let mut c = card(Act::AddTask, "");
    c.targets.clear();
    c.text = Some("In báo cáo".into());
    let view = b.preview(&c, &[]).unwrap();
    assert_eq!((view.question, view.edits.len()), ("Hạn lúc nào?", 0));
    let view = b.preview(&view.choices[1].card, &[]).unwrap();
    b.apply(&view.edits).unwrap();
    let t = b
        .things()
        .into_iter()
        .find(|t| t.name == "In báo cáo")
        .unwrap();
    assert_eq!((t.date, t.start), (day("2027-01-08"), Some(hour(23, 59))));
}

#[test]
fn reminders_asked_for_one_thing_come_once() {
    let mut b = book();
    let lesson = id(&b, Kind::Lesson);
    b.apply(&[Edit::Remind {
        key: Some(lesson.clone()),
        minutes: Some(30),
    }])
    .unwrap();
    let p = Preferences::default();
    let mut sent = Default::default();
    let mut count = |b: &Book| {
        let mut pending = reminders::Pending::default();
        alerts::remind(b, &mut sent, &p, false, &mut pending);
        pending.count()
    };
    assert_eq!(count(&b), 0);
    b.now = at("2027-01-07 09:05");
    assert_eq!(count(&b), 1);
    assert_eq!(count(&b), 0);
    // Moved to the afternoon: it is a new time, so it is said again.
    b.now = at("2027-01-07 12:40");
    let mut f = b.form(&lesson).unwrap();
    (f.start, f.end) = (Some(hour(13, 0)), Some(hour(15, 30)));
    let edits = b.save_form(&f).unwrap();
    b.apply(&edits).unwrap();
    assert_eq!(count(&b), 1);
}

#[test]
fn a_sentence_with_two_requests_is_looked_at_one_by_one() {
    let mut b = book();
    let (work, own) = (id(&b, Kind::Deadline), id(&b, Kind::Task));
    let mut talk = Talk::default();
    let two = Reply::Cards(vec![
        vec![card(Act::MarkDone, &own)],
        vec![card(Act::Open(Place::News), "")],
        vec![card(Act::MarkDone, &work)],
    ]);
    let Answer::Look(first) = talk.hear(two, &b) else {
        panic!("no card")
    };
    assert_eq!(first.about, "Mua sách");
    assert_eq!(talk.hear(Reply::Accept, &b), Answer::Agreed);
    b.apply(&first.edits).unwrap();
    talk.close();
    assert_eq!(talk.show(&b), Answer::Go(Go::Open(Place::News)));
    assert!(matches!(talk.show(&b), Answer::Look(v) if v.about == "Bài tập 3"));
    assert_eq!(talk.hear(Reply::Dismiss, &b), Answer::Closed);
    assert_eq!(talk.hear(Reply::Nothing, &b), Answer::Question);
}

#[test]
fn an_unsure_request_offers_its_ways_and_takes_none() {
    let b = book();
    let mut readings = vec![
        card(Act::MarkDone, &id(&b, Kind::Task)),
        card(Act::MarkDone, &id(&b, Kind::Deadline)),
        card(Act::MarkUndone, &id(&b, Kind::Task)),
    ];
    // The last one is too unlikely to show.
    (readings[0].p, readings[1].p, readings[2].p) = (0.7, 0.2, 0.01);
    let ask = || {
        let mut talk = Talk::default();
        let Answer::Look(view) = talk.hear(Reply::Cards(vec![readings.clone()]), &b) else {
            panic!("no card")
        };
        assert!(view.unsure() && view.edits.is_empty());
        let names: Vec<_> = view.choices.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Mua sách", "Bài tập 3"]);
        talk
    };
    let picked = |answer| match answer {
        Answer::Look(view) => (view.about, view.choices.len(), view.edits.len()),
        other => panic!("{other:?}"),
    };
    assert_eq!(picked(ask().pick(1, &b)), ("Bài tập 3".into(), 0, 1));
    // Typed or spoken, and never two o'clock.
    for second in ["2", "cái thứ hai", "số 2 nha", "Cách 2."] {
        let answer = ask().say(second, &b, None);
        assert_eq!(picked(answer), ("Bài tập 3".into(), 0, 1), "{second}");
    }
    assert_eq!(picked(ask().say("cái đầu tiên", &b, None)).0, "Mua sách");

    // Sure enough, or nothing else is likely: one card as before.
    readings[0].p = 0.8;
    let view = b.preview(&readings[0], &readings[1..]).unwrap();
    assert!(!view.unsure() && view.about == "Mua sách");
    (readings[0].p, readings[1].p) = (0.7, 0.04);
    let view = b.preview(&readings[0], &readings[1..]).unwrap();
    assert!(!view.unsure() && !view.edits.is_empty());
}

#[test]
fn a_later_lesson_of_the_course_is_no_doubt_but_stays_at_hand() {
    let b = book();
    let lessons: Vec<_> = (b.things().into_iter())
        .filter(|t| t.kind == Kind::Lesson)
        .collect();
    let one = &lessons[0];
    let two = (lessons[1..].iter()).find(|t| t.name == one.name).unwrap();
    let moved = |id: &str, p| {
        let mut c = card(Act::MoveLesson, id);
        (c.p, c.date) = (p, Some(day("2027-01-15")));
        c
    };
    // "Dời Toán sang thứ sáu": the next one.
    let (next, after) = (moved(&one.id, 0.4), moved(&two.id, 0.25));
    let view = b.preview(&next, std::slice::from_ref(&after)).unwrap();
    assert!(!view.unsure() && !view.edits.is_empty());
    assert!(
        view.choices[0].name.starts_with("Buổi thứ "),
        "{:?}",
        view.choices
    );
    // An earlier one, or another request, is a real doubt; the same change twice is one way.
    let view = b.preview(&after, &[next.clone(), next.clone()]).unwrap();
    assert!(view.unsure() && view.choices.len() == 2);
    let details: Vec<_> = view.choices.iter().map(|c| c.detail.as_str()).collect();
    assert_ne!(details[0], details[1]);
    assert!(
        details[0].starts_with("Dời buổi học: ") && details[0].contains(" sang "),
        "{details:?}"
    );
}

#[test]
fn one_request_about_several_things_lists_them_all() {
    let mut b = book();
    let mut c = card(Act::MarkDone, &id(&b, Kind::Task));
    c.targets.push(id(&b, Kind::Deadline));
    let view = b.preview(&c, &[]).unwrap();
    assert_eq!((view.about.as_str(), view.changes.len()), ("2 việc", 2));
    // A long list is cut on the card, never in what is saved.
    c.targets = vec![id(&b, Kind::Task); 9];
    let view = b.preview(&c, &[]).unwrap();
    assert_eq!((view.changes.len(), view.edits.len()), (5, 9));
    assert_eq!(view.changes[4].label, "và 5 mục nữa");
    let mut c = card(Act::SetDue, &c.targets[0]);
    c.targets.push(id(&b, Kind::Deadline));
    c.date = Some(day("2027-01-08"));
    let view = b.preview(&c, &[]).unwrap();
    b.apply(&view.edits).unwrap();
    let due: Vec<_> = b
        .things()
        .into_iter()
        .filter(|t| t.kind != Kind::Lesson && t.kind != Kind::Exam)
        .map(|t| t.date)
        .collect();
    assert_eq!(due, [day("2027-01-08"); 2]);
}

// The whole way from a sentence to the calendar, with the reader Lumus ships.
#[test]
fn a_sentence_becomes_a_card_a_short_reply_changes_it_and_yes_saves_it() {
    let mut b = book();
    let mut talk = Talk::default();
    let say = |talk: &mut Talk, b: &Book, text: &str| match talk.say(text, b, None) {
        Answer::Look(view) => view,
        other => panic!("{text}: {other:?}"),
    };
    let view = say(&mut talk, &b, "dời quang học qua thứ sáu 1h chiều");
    assert_eq!(view.title, "Dời buổi học");
    assert_eq!(view.changes[0].to, "Ngày mai, 08/01");
    assert_eq!(view.changes[1].to, "13:00 đến 15:30");
    let view = say(&mut talk, &b, "à 3 giờ cơ");
    assert_eq!(view.changes[1].to, "15:00 đến 17:30");
    assert_eq!(talk.say("ừ", &b, None), Answer::Agreed);
    b.apply(&view.edits).unwrap();
    talk.agreed();
    let moved = &b.things()[0];
    assert_eq!(
        (moved.date, moved.start),
        (day("2027-01-08"), Some(hour(15, 0)))
    );
    // Right after agreeing, a short reply still changes the same lesson, once.
    let view = say(&mut talk, &b, "à 4 giờ cơ");
    assert_eq!(
        (view.about.as_str(), view.changes.len()),
        ("Quang học, Thứ Sáu 08/01", 1)
    );
    assert_eq!(view.changes[0].to, "16:00 đến 18:30");
    talk.close();
    assert_eq!(talk.say("à 5 giờ cơ", &b, None), Answer::Question);
    // A task that was added is moved, not added again.
    let view = say(&mut talk, &b, "thêm việc mua sách tối mai 8h");
    b.apply(&view.edits).unwrap();
    talk.agreed();
    let view = say(&mut talk, &b, "à 9h cơ");
    assert_eq!((view.title, view.about.as_str()), ("Đổi hạn", "Mua sách"));
    talk.close();
    // A new request right after saving is about it too, unless it says otherwise.
    for (text, about) in [
        ("nhắc trước 2 tiếng", "Mua sách"),
        ("xong rồi", "Mua sách"),
        ("nhắc trước mọi deadline 1 ngày", "Mọi hạn nộp và lịch thi"),
        ("đổi hạn bài tập 3 qua thứ sáu", "Bài tập 3"),
    ] {
        talk.last = Some(card(Act::SetDue, &id(&b, Kind::Task)));
        let view = say(&mut talk, &b, text);
        assert_eq!(view.about, about, "{text}");
        talk.close();
    }
    // "Buổi này" is the lesson on screen, also when it is over, and the card says its day.
    let morning = std::mem::replace(&mut b.now, at("2027-01-14 20:00"));
    let over = format!("l:{}", b.lessons(day("2027-01-14"))[0].id);
    let Answer::Look(view) = talk.say("đổi phòng buổi này sang E203", &b, Some(&over))
    else {
        panic!("no card")
    };
    assert_eq!(view.about, "Quang học, Thứ Năm 14/01");
    talk.close();
    b.now = morning;
    // Questions stay with Hỏi Lumus, and an open screen needs no card.
    assert_eq!(talk.say("mai học phòng nào?", &b, None), Answer::Question);
    assert_eq!(
        talk.say("mở lịch thi", &b, None),
        Answer::Go(Go::Open(Place::Exams))
    );
    for text in ["nhắc mình trước bài tập 3 3 tiếng", "xong bài tập 3 rồi"] {
        let view = say(&mut talk, &b, text);
        assert_eq!(
            (view.about.as_str(), view.edits.len()),
            ("Bài tập 3", 1),
            "{text}"
        );
        talk.close();
    }
}

#[test]
fn a_task_is_deleted_in_words_and_undo_brings_it_back() {
    let mut b = book();
    let before = b.clone();
    let own = id(&b, Kind::Task);
    b.apply(&[Edit::Remind {
        key: Some(own.clone()),
        minutes: Some(60),
    }])
    .unwrap();
    let reminded = b.clone();
    let view = b.preview(&card(Act::Delete, &own), &[]).unwrap();
    assert_eq!((view.title, view.about.as_str()), ("Xoá việc", "Mua sách"));
    let undo = b.apply(&view.edits).unwrap();
    assert!(b.tasks.is_empty() && b.marks.is_empty());
    assert!(b.apply(&view.edits).is_err());
    b.undo(&undo);
    assert_eq!(b.since(&reminded), Undo::default());
    // Course work is not the student's to delete.
    let work = id(&before, Kind::Deadline);
    assert!(b.apply(&[Edit::Delete { key: work }]).is_err());
}

#[test]
fn one_card_moves_reminds_and_adds() {
    let mut b = book();
    let (own, work) = (id(&b, Kind::Task), id(&b, Kind::Deadline));
    let times = |b: &Book| -> Vec<_> {
        let of = |id: &String| b.form(id).map(|f| (f.day.unwrap(), f.start.unwrap()));
        [&own, &work].into_iter().filter_map(of).collect()
    };
    let mut c = card(Act::SetDue, &own);
    c.targets.push(work.clone());
    c.shift = Some(-13 * 60);
    let view = b.preview(&c, &[]).unwrap();
    b.apply(&view.edits).unwrap();
    // Each from its own time, over midnight too.
    let want = [
        (day("2027-01-08"), hour(23, 0)),
        (day("2027-01-10"), hour(10, 59)),
    ];
    assert_eq!(times(&b), want);

    let mut c = card(Act::RemindBefore, &own);
    c.targets.push(work.clone());
    c.minutes = Some(60);
    let view = b.preview(&c, &[]).unwrap();
    assert_eq!((view.about.as_str(), view.changes.len()), ("2 mục", 3));
    b.apply(&view.edits).unwrap();
    assert_eq!(b.form(&work).unwrap().before, Some(60));

    let mut c = card(Act::AddTask, "");
    c.targets.clear();
    c.text = Some("họp nhóm".into());
    (c.date, c.time, c.minutes) = (Some(day("2027-01-08")), Some(hour(20, 0)), Some(30));
    let view = b.preview(&c, &[]).unwrap();
    b.apply(&view.edits).unwrap();
    let new = b
        .things()
        .into_iter()
        .find(|t| t.name == "Họp nhóm")
        .unwrap();
    assert_eq!(b.form(&new.id).unwrap().before, Some(30));
}

#[test]
fn alternatives_keep_their_own_tail() {
    use crate::command::Way;
    let b = book();
    let mut t = Talk::default();
    let way = |minutes| {
        let mut r = card(Act::RemindBefore, &id(&b, Kind::Deadline));
        r.minutes = Some(minutes);
        Way {
            cards: vec![card(Act::MarkDone, &id(&b, Kind::Deadline)), r],
            p: 0.5,
        }
    };
    assert!(
        matches!(t.hear(Reply::Ways(vec![way(30),way(60)]),&b),Answer::Look(v) if v.unsure()&&v.choices.len()==2)
    );
    let _ = t.pick(1, &b);
    t.agreed();
    assert_eq!(t.pending_minutes(), Some(60));
}

#[test]
fn synced_change_invalidates_preview() {
    let mut b = book();
    let key = id(&b, Kind::Deadline);
    let before = Baseline::capture(&b, std::slice::from_ref(&key));
    assert!(before.matches(&b));
    b.items[0].due = at("2027-01-11 12:00");
    assert!(!before.matches(&b));
    assert!(
        b.apply_checked(&before, &[Edit::Done { key, done: true }])
            .is_err()
    );
    assert_eq!(b.items[0].due, at("2027-01-11 12:00"));
    assert!(b.completed.is_empty());
    b.items.clear();
    assert!(!before.matches(&b));
}

#[test]
fn syncing_personal_completion_blocks_pending_delete() {
    let mut b = book();
    let key = id(&b, Kind::Task);
    let before = Baseline::capture(&b, std::slice::from_ref(&key));
    let delete = b.preview(&card(Act::Delete, &key), &[]).unwrap();
    b.apply(&[Edit::Done { key, done: true }]).unwrap();
    assert!(b.apply_checked(&before, &delete.edits).is_err());
    assert_eq!(b.tasks.len(), 1);
}

#[test]
fn partial_add_keeps_time_and_global_reminders_are_not_rounded() {
    let b = book();
    let mut t = Talk::default();
    let Answer::Look(view) = t.say("thêm việc mua sách lúc 8h", &b, None) else {
        panic!()
    };
    assert!(!view.question.is_empty());
    let Answer::Look(selected) = t.pick(1, &b) else {
        panic!()
    };
    assert_eq!(selected.form.unwrap().start, Some(hour(8, 0)));
    t.idle();
    assert!(matches!(
        t.say("nhắc mọi deadline trước 30 phút", &b, None),
        Answer::Problem(_)
    ));
    assert!(matches!(
        t.say(
            &format!("{} thôi đừng", "xoá việc mua sách ".repeat(20)),
            &b,
            None
        ),
        Answer::Problem(_)
    ));
}

#[test]
fn recurring_room_change_continues_beyond_visible_calendar() {
    let mut b = book();
    let mut t = Talk::default();
    let Answer::Look(view) = t.say("từ giờ đổi phòng Quang học sang B1-305", &b, None)
    else {
        panic!()
    };
    assert!(view.form.as_ref().unwrap().lasting);
    b.apply(&view.edits).unwrap();
    assert_eq!(b.lessons(day("2027-02-18"))[0].room, "B1-305");
}

#[test]
fn recurring_confirmation_preserves_later_changes() {
    for recurring in [true, false] {
        let mut b = book();
        let mut t = Talk::default();
        let mut change = card(Act::MoveLesson, &id(&b, Kind::Lesson));
        change.lasting = recurring;
        change.room = Some("B1-305".into());
        let Answer::Look(view) = t.hear(Reply::Cards(vec![vec![change]]), &b) else {
            panic!()
        };
        let before = t.before.as_ref().unwrap();
        let mut form = view.form.unwrap();
        assert_eq!(form.lasting, recurring);
        form.lasting = true;
        let edits = b.save_form(&form).unwrap();
        assert!(b.clone().apply_checked(before, &edits).is_ok());
        let next = day("2027-01-14");
        let mut later =
            lesson_edits::original(&b.changes, &b.classes, &b.lessons(next)[0].id).unwrap();
        later.room = "E202".into();
        b.apply(&[Edit::Lesson(later)]).unwrap();
        assert!(b.apply_checked(before, &edits).is_err());
        assert_eq!(b.lessons(next)[0].room, "E202");
        assert_eq!(b.lessons(day("2027-01-07"))[0].room, "F102");
    }
}

#[path = "compare_book.rs"]
mod comparison;

#[test]
fn refusing_one_request_keeps_the_others() {
    let mut b = book();
    let (work, own) = (id(&b, Kind::Deadline), id(&b, Kind::Task));
    let three = || {
        Reply::Cards(vec![
            vec![card(Act::MarkDone, &own)],
            vec![card(Act::Delete, &own)],
            vec![card(Act::MarkDone, &work)],
        ])
    };
    let mut talk = Talk::default();
    assert!(matches!(talk.hear(three(), &b), Answer::Look(_)) && talk.more());
    assert!(matches!(talk.say("thôi", &b, None), Answer::Look(v) if v.done.contains("xoá")));
    talk.close();
    let Answer::Look(last) = talk.show(&b) else {
        panic!("the last request is gone")
    };
    assert!(last.about == "Bài tập 3" && !talk.more());
    b.apply(&last.edits).unwrap();
    assert_eq!(talk.hear(Reply::Dismiss, &b), Answer::Closed);

    let mut talk = Talk::default();
    talk.hear(three(), &b);
    assert_eq!(talk.say("thôi bỏ hết đi", &b, None), Answer::Closed);
    assert_eq!(talk.show(&b), Answer::Closed);
}

// Hỏi Lumus from the calendar itself, without a card and without changing anything.
#[test]
fn questions_about_the_calendar_get_an_answer() {
    let mut b = book();
    let lesson = |b: &Book, d: &str| {
        let all = b.lessons(day(d));
        all[0].id.clone()
    };
    let says = |b: &Book, text: &str, parts: &[&str]| {
        let answer = b.tell(text).unwrap_or_else(|| panic!("nothing for {text}"));
        for part in parts {
            assert!(answer.contains(part), "{text}: {answer}");
        }
    };
    says(
        &b,
        "tuần sau Quang học có nghỉ không",
        &["chưa thấy Quang học nghỉ tuần sau", "14/01, 09:30"],
    );
    says(&b, "mình đã đổi những gì", &["chưa thấy chỗ nào"]);
    let edits = [
        Edit::LessonOff {
            id: lesson(&b, "2027-01-14"),
            off: true,
        },
        Edit::Lesson(LessonEdit {
            id: lesson(&b, "2027-01-21"),
            day: day("2027-01-20"),
            start: hour(7, 0),
            end: hour(9, 30),
            room: "E302".into(),
            lasting: false,
        }),
        Edit::Remind {
            key: Some(id(&b, Kind::Deadline)),
            minutes: Some(120),
        },
    ];
    b.apply(&edits).unwrap();
    says(
        &b,
        "tuần sau có nghỉ buổi nào không",
        &["1 lần nghỉ tuần sau", "Quang học: nghỉ 14/01"],
    );
    says(&b, "tuan sau co nghi buoi nao ko", &["nghỉ 14/01"]);
    says(&b, "môn nào đổi phòng", &["20/01", "phòng E302"]);
    says(
        &b,
        "mình vừa đổi gì vậy",
        &["nghỉ 14/01", "Bài tập 3: nhắc trước 2 giờ"],
    );
    // The moved lesson now meets the exam of that morning.
    says(
        &b,
        "có buổi nào trùng giờ không",
        &["20/01", "Quang học", "thi Giải tích"],
    );
    says(
        &b,
        "dời Quang học sang tối thứ bảy có trùng gì không",
        &["Tối thứ Bảy, 09/01", "chưa có gì"],
    );
    says(
        &b,
        "dời Quang học sang thứ bảy có trùng gì không",
        &["12:00: Mua sách"],
    );
    // Only what the named course meets; a reminder is no lesson.
    says(
        &b,
        "thi Giải tích với Quang học có đè nhau không",
        &["20/01", "thi Giải tích"],
    );
    says(
        &b,
        "có nhắc nào trùng nhau không",
        &["Nhắc riêng", "trước 2 giờ"],
    );
    // Said on a Thursday.
    says(
        &b,
        "thứ năm tới ngoài Quang học còn gì khác không",
        &["không thấy", "thứ Năm, 14/01"],
    );
    says(
        &b,
        "cuối tuần này phải làm gì",
        &["Cuối tuần này", "Mua sách"],
    );
    says(
        &b,
        "giờ yên lặng có nhắc không",
        &["Giờ yên lặng", "chờ hết giờ"],
    );
    says(
        &b,
        "mua sách ngày mấy",
        &["thứ Bảy, 09/01 lúc 12:00, chưa xong"],
    );
    says(
        &b,
        "hôm nay có gì",
        &["Hôm nay, 07/01", "09:30 đến 12:00: Quang học, phòng F102"],
    );
    says(
        &b,
        "ngày 20/1 có những gì",
        &["thi Giải tích (vấn đáp), phòng F203"],
    );
    says(&b, "nhắc bài tập 3 trước bao lâu", &["nhắc trước 2 giờ"]);
    says(&b, "giờ yên lặng là từ mấy giờ", &["đang tắt"]);
    b.apply(&[Edit::Quiet(Some((22, 6)))]).unwrap();
    says(&b, "giờ yên lặng là từ mấy giờ", &["từ 22:00 đến 06:00"]);
    says(
        &b,
        "lớp bóng đá thứ bảy có dời không",
        &["không thấy môn đó"],
    );
    says(&b, "học phí đóng khi nào", &["tìm tin học phí"]);
    // Not about the calendar, or better listed by the chat's own search.
    for text in [
        "mai mua gì",
        "tuần này còn bài nào chưa nộp",
        "file code phải có comment à",
        "mai học gì",
        "tìm thông báo hội nghị khoa học",
    ] {
        assert_eq!(b.tell(text), None, "{text}");
    }
}

#[test]
fn questions_about_the_app_get_an_answer() {
    for (text, part) in [
        ("cách đổi nền tối", "bật chế độ tối"),
        ("nen toi o dau", "bật chế độ tối"),
        ("làm sao để dời buổi học", "Mở buổi học"),
        ("hoàn tác kiểu gì", "lần sửa gần nhất"),
        ("mất mạng có dùng được không", "Mất mạng"),
        ("app làm được gì", "dời Toán"),
        ("nghỉ quá mấy buổi thì bị cấm thi", "điểm danh"),
        ("ai dạy môn này", "giảng viên"),
        ("dữ liệu lưu ở đâu", "trên máy của bạn"),
        ("làm sao đánh dấu môn đã kết thúc", "mở Môn học"),
        ("đổi qua đt mới thì lịch còn không", "đăng nhập lại"),
        ("bo danh dau xong kieu gi", "Đã xong"),
    ] {
        let answer = how::how(text).unwrap_or_else(|| panic!("nothing for {text}"));
        assert!(answer.contains(part), "{text}: {answer}");
        assert!(!answer.contains('{'), "{answer}");
    }
    for text in [
        "mai học gì",
        "môn mạng máy tính học ở đâu",
        "tìm tài liệu ôn thi ở đâu",
    ] {
        assert_eq!(how::how(text), None, "{text}");
    }
}

#[test]
fn a_question_with_nothing_to_choose_says_so() {
    let mut b = book();
    b.items.clear();
    b.tasks.clear();
    let mut c = card(Act::MarkDone, "");
    c.targets.clear();
    c.blank = Some(Blank::Target);
    let mut talk = Talk::default();
    assert_eq!(
        talk.hear(Reply::Cards(vec![vec![c]]), &b),
        Answer::Problem("Bạn không còn bài hay việc nào chưa xong.")
    );
}

// The names of the courses on a card, or what was said instead.
fn ended_by(text: &str, b: &Book) -> std::result::Result<(Act, Vec<String>), String> {
    let mut talk = Talk::default();
    match talk.say(text, b, None) {
        Answer::Look(v) if v.unsure() => Err(v
            .choices
            .iter()
            .map(|c| c.name.clone())
            .collect::<Vec<_>>()
            .join("|")),
        Answer::Look(v) if matches!(v.edits.first(), Some(Edit::Course { .. })) => {
            let end = matches!(v.edits[0], Edit::Course { ended: true, .. });
            let names = match v.edits.len() {
                1 => vec![v.about],
                n => v.changes[..n].iter().map(|c| c.label.clone()).collect(),
            };
            Ok((
                if end {
                    Act::EndCourse
                } else {
                    Act::ReopenCourse
                },
                names,
            ))
        }
        other => Err(format!("{other:?}")),
    }
}

#[test]
fn courses_end_when_asked_in_many_words() {
    let b = book();
    let all = [
        "Quang học",
        "Giải tích",
        "Giải tích 2",
        "Cơ sở trí tuệ nhân tạo",
        "Lịch sử cách mạng",
    ];
    for (text, names) in [
        ("đánh dấu tất cả các môn đã kết thúc", &all[..]),
        ("kết thúc hết các môn giúp mình", &all),
        ("đánh dấu hết học phần đã kết thúc", &all),
        ("danh dau het cac mon da ket thuc di", &all),
        ("lumus ơi kết thúc toàn bộ môn học luôn nha", &all),
        ("đánh dấu tất cả các môn đã kết thúc được không", &all),
        (
            "kết thúc tất cả các môn trừ giải tích",
            &[
                "Quang học",
                "Giải tích 2",
                "Cơ sở trí tuệ nhân tạo",
                "Lịch sử cách mạng",
            ],
        ),
        (
            "đánh dấu hết các môn kết thúc, còn quang học thì chưa",
            &all[1..],
        ),
        ("kết thúc môn quang học", &["Quang học"]),
        ("đánh dấu môn quang học đã kết thúc", &["Quang học"]),
        ("đánh dấu quang học kết thúc rồi nhé", &["Quang học"]),
        ("cho môn giải tích 2 kết thúc đi", &["Giải tích 2"]),
        (
            "ket thuc mon quang hoc voi giai tich giup minh",
            &["Quang học", "Giải tích"],
        ),
        (
            "đánh dấu môn trí tuệ nhân tạo đã học xong",
            &["Cơ sở trí tuệ nhân tạo"],
        ),
        ("kết thúc môn lịch sử cách mạng", &["Lịch sử cách mạng"]),
        ("môn quang học nghỉ luôn rồi", &["Quang học"]),
        ("môn quang học không còn buổi nào nữa", &["Quang học"]),
        ("mình không còn học môn giải tích 2 nữa", &["Giải tích 2"]),
        ("môn quang học hết học rồi bỏ điiii", &["Quang học"]),
        (
            "môn lịch sử cách mạng hết buổi học rồi",
            &["Lịch sử cách mạng"],
        ),
    ] {
        let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        assert_eq!(ended_by(text, &b), Ok((Act::EndCourse, names)), "{text}");
    }
    // A name of several courses is asked about.
    let mut two = b.clone();
    two.taken.as_mut().unwrap().remove(1);
    let more = subjects::Taken {
        name: "Giải tích 3".into(),
        keys: vec![("26-27/1".into(), "MTH3".into())],
    };
    two.taken.as_mut().unwrap().push(more);
    two.classes.clear();
    assert_eq!(
        ended_by("kết thúc môn giải tích", &two),
        Err("Giải tích 2|Giải tích 3".into())
    );
    // Asking, refusing, telling and other things that end.
    for text in [
        "làm sao để đánh dấu môn đã kết thúc",
        "khi nào kết thúc môn quang học",
        "môn nào đã kết thúc rồi",
        "môn quang học kết thúc chưa",
        "đừng đánh dấu môn quang học đã kết thúc",
        "môn quang học kết thúc rồi",
        "nhắc mình khi kết thúc môn quang học",
        "đánh dấu buổi quang học hôm nay đã kết thúc",
        "cho môn quang học kết thúc lúc 11 giờ",
        "kết thúc các môn kỳ trước",
        "mở lại môn quang học",
        "môn quang học nghỉ luôn chưa",
        "môn quang học còn buổi nào không",
        "buổi quang học hôm nay nghỉ rồi",
        "môn quang học hết học phí chưa",
        "đóng hết học phí môn quang học rồi",
        "môn quang học hết học kỳ này mới thi",
        "môn quang học tuần này nghỉ rồi",
    ] {
        assert!(
            ended_by(text, &b).is_err_and(|e| !e.contains("tên môn")),
            "{text}"
        );
    }
    // Nothing is guessed when the course is not clear.
    for text in [
        "đánh dấu môn đã kết thúc",
        "kết thúc môn nấu ăn",
        "kết thúc hết các môn trừ môn nấu ăn",
    ] {
        assert!(
            ended_by(text, &b)
                .unwrap_err()
                .contains("Bạn nói rõ tên môn"),
            "{text}"
        );
    }
}

#[test]
fn an_ended_course_leaves_the_calendar_and_comes_back() {
    let mut b = book();
    let mut talk = Talk::default();
    let Answer::Look(view) = talk.say("kết thúc môn quang học", &b, None) else {
        panic!()
    };
    assert_eq!(view.changes[0].to, "8 buổi từ hôm nay");
    let before = talk.before.clone().unwrap();
    let undo = b.apply_checked(&before, &view.edits).unwrap();
    assert!(b.things().iter().all(|t| t.kind != Kind::Lesson));
    // Exams and deadlines stay.
    assert!(b.things().iter().any(|t| t.kind == Kind::Exam));
    assert!(b.things().iter().any(|t| t.kind == Kind::Deadline));
    // The card on another screen is out of date now.
    assert!(!before.matches(&b));
    assert_eq!(
        Talk::default().say("kết thúc môn quang học", &b, None),
        Answer::Problem("Môn này đã được đánh dấu kết thúc rồi.")
    );
    for text in [
        "mở lại môn quang học",
        "bỏ đánh dấu kết thúc môn quang học",
        "bỏ đánh dấu môn quang học đã kết thúc",
    ] {
        assert_eq!(
            ended_by(text, &b),
            Ok((Act::ReopenCourse, vec!["Quang học".into()])),
            "{text}"
        );
    }
    b.undo(&undo);
    assert!(b.things().iter().any(|t| t.kind == Kind::Lesson));

    // "Môn này" is the one on screen.
    b.taken.as_mut().unwrap()[0].name = "Quang học - CNTN2024".into();
    let lesson = id(&b, Kind::Lesson);
    for text in [
        "đánh dấu môn này kết thúc",
        "môn này hết học rồi bỏ đi",
        "môn này hết học rồi bỏ diiii",
    ] {
        let Answer::Look(view) = Talk::default().say(text, &b, Some(&lesson)) else {
            panic!("{text}")
        };
        assert_eq!(view.about, "Quang học - CNTN2024");
    }
    let both = ended_by("kết thúc môn quang học và giải tích", &b)
        .unwrap()
        .1;
    assert_eq!(both, ["Quang học - CNTN2024", "Giải tích"]);
    // Without the list only some courses would be ended, so nothing is.
    b.taken = Err(subjects::NO_LIST);
    assert_eq!(
        Talk::default().say("kết thúc tất cả các môn", &b, None),
        Answer::Problem(subjects::NO_LIST)
    );
}

// The window checks a change against the saved files, so it has to look at the file it saves to.
// A child process, so the real profile stays out of reach.
#[cfg(all(target_os = "linux", not(lumus_mobile)))]
#[test]
fn a_course_deadline_can_be_changed_in_the_real_window() {
    const CHILD: &str = "LUMUS_TEST_EDIT_DIR";
    if let Some(root) = std::env::var_os(CHILD) {
        let root = std::path::PathBuf::from(root);
        assert!(platform::data_dir().starts_with(&root));
        let b = book();
        let mut app = crate::ui::App::new(true).0;
        app.preview = false;
        app.items = b.items.clone();
        app.completed = Default::default();
        app.marks = Default::default();
        app.now = b.now;
        fs::create_dir_all(platform::data_dir()).unwrap();
        let saved = crate::agenda::pack(b.now, &b.items);
        fs::write(platform::data_dir().join("items.json"), saved).unwrap();
        let key = id(&b, Kind::Deadline);
        let before = Baseline::capture(&app.book(), std::slice::from_ref(&key));
        let remind = Edit::Remind {
            key: Some(key.clone()),
            minutes: Some(120),
        };
        app.apply_edits(&[remind], Some(&before)).unwrap();
        // The background check reads the same files to send it.
        let read = Book::read(b.now).unwrap();
        assert!(read.things().iter().any(|t| t.id == key));
        assert_eq!(read.marks[&key].before, Some(120));
        // Ending a course is saved, and undoing it too.
        let keys = vec![("26-27/1".to_owned(), "PHY".to_owned())];
        let end = Edit::Course {
            keys: keys.clone(),
            ended: true,
        };
        let undo = app.apply_edits(&[end], None).unwrap();
        assert!(subjects::Ended::load().unwrap().all(&keys) && app.ended.all(&keys));
        app.undo_edits(&undo).unwrap();
        assert!(!subjects::Ended::load().unwrap().all(&keys) && !app.ended.all(&keys));
        fs::write(root.join("verified"), b"ok").unwrap();
        return;
    }
    let root = std::env::temp_dir().join(format!("lumus-edit-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "ui::edits::tests::a_course_deadline_can_be_changed_in_the_real_window",
        ])
        .env(CHILD, &root)
        .env("HOME", &root)
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_RUNTIME_DIR", &root)
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
        .status()
        .unwrap();
    let verified = root.join("verified").exists();
    fs::remove_dir_all(root).unwrap();
    assert!(status.success() && verified);
}
