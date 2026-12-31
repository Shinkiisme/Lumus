use super::*;

fn day(m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, m, d).unwrap()
}
fn at(h: u32, m: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(h, m, 0).unwrap()
}
// A Thursday class of January and February 2027.
fn class() -> Class {
    Class {
        term: "26-27/1".into(),
        code: "PHY".into(),
        name: "Quang học".into(),
        group: "24_1".into(),
        kind: "LT".into(),
        room: "F102".into(),
        day: 3,
        start: at(9, 30),
        end: at(12, 0),
        from: day(1, 4),
        until: day(2, 28),
    }
}
fn on<'a>(classes: &'a [Class], changes: &'a [Adjust], d: NaiveDate) -> Vec<Lesson<'a>> {
    lessons(classes, changes, d, &Default::default())
}
fn to(l: &Lesson, day: NaiveDate, start: NaiveTime, end: NaiveTime, room: &str) -> LessonEdit {
    LessonEdit {
        id: l.id.clone(),
        day,
        start,
        end,
        room: room.into(),
        lasting: false,
    }
}
fn notice(kind: Kind, date: NaiveDate) -> Adjust {
    let mut a = Adjust::own(kind, format!("https://a|{kind:?}|{date}"), &class(), date);
    a.scope = None;
    a.auto = true;
    a
}

#[test]
fn one_lesson_moves_and_the_others_stay() {
    let classes = [class()];
    let mut changes = vec![];
    let l = &on(&classes, &[], day(1, 7))[0];
    edit(
        &mut changes,
        &classes,
        &to(l, day(1, 8), at(13, 0), at(15, 30), "E204"),
    )
    .unwrap();
    assert!(on(&classes, &changes, day(1, 7)).is_empty());
    let moved = on(&classes, &changes, day(1, 8));
    assert_eq!(
        (moved[0].start, moved[0].end, moved[0].room, moved[0].note),
        (at(13, 0), at(15, 30), "E204", Some("Bạn đã sửa"))
    );
    assert!(!on(&classes, &changes, day(1, 14))[0].mine);
    // The moved lesson keeps its name, so it can be edited again and put back.
    assert_eq!(moved[0].id, l.id);
    let again = to(&moved[0], day(1, 9), at(7, 30), at(10, 0), "E204");
    edit(&mut changes, &classes, &again).unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(on(&classes, &changes, day(1, 9)).len(), 1);
    let school = original(&changes, &classes, &l.id).unwrap();
    edit(&mut changes, &classes, &school).unwrap();
    assert!(changes.is_empty());
    assert!(!on(&classes, &changes, day(1, 7))[0].mine);
}

#[test]
fn from_some_day_on_until_a_single_lesson_differs() {
    let classes = [class()];
    let mut changes = vec![];
    let l = &on(&classes, &[], day(1, 14))[0];
    let mut e = to(l, day(1, 15), at(9, 30), at(12, 0), "F102");
    e.lasting = true;
    edit(&mut changes, &classes, &e).unwrap();
    assert_eq!(on(&classes, &changes, day(1, 7)).len(), 1);
    for d in [15, 22, 29] {
        assert_eq!(on(&classes, &changes, day(1, d)).len(), 1);
        assert!(on(&classes, &changes, day(1, d - 1)).is_empty());
    }
    // One lesson goes back to the school's time.
    let one = on(&classes, &changes, day(1, 22))[0].id.clone();
    let school = original(&changes, &classes, &one).unwrap();
    edit(&mut changes, &classes, &school).unwrap();
    assert!(!on(&classes, &changes, day(1, 21))[0].mine);
    assert!(on(&classes, &changes, day(1, 22)).is_empty());
    assert_eq!(on(&classes, &changes, day(1, 29)).len(), 1);
    // A later rule replaces what came after it, not what came before.
    let l = on(&classes, &changes, day(1, 29))[0].id.clone();
    let mut e = original(&changes, &classes, &l).unwrap();
    e.lasting = true;
    edit(&mut changes, &classes, &e).unwrap();
    assert_eq!(on(&classes, &changes, day(1, 15)).len(), 1);
    assert_eq!(on(&classes, &changes, day(1, 28)).len(), 1);
    assert_eq!(on(&classes, &changes, day(2, 4)).len(), 1);
    e.day = day(2, 10);
    assert!(edit(&mut changes, &classes, &e).is_err());
}

#[test]
fn notices_still_change_what_the_student_did_not() {
    let classes = [class()];
    let mut room = notice(Kind::Room, day(1, 7));
    room.room = "I42".into();
    let mut changes = vec![room];
    let l = &on(&classes, &changes, day(1, 7))[0];
    assert_eq!((l.room, l.note, l.mine), ("I42", Some("Đổi phòng"), false));
    let e = to(l, day(1, 7), at(10, 0), at(12, 0), "I42");
    edit(&mut changes, &classes, &e).unwrap();
    assert_eq!(changes[1].room, "");
    assert_eq!(on(&classes, &changes, day(1, 7))[0].room, "I42");
    // What comes in later about that lesson is asked about, not applied.
    let mut fresh = vec![notice(Kind::Off, day(1, 7)), notice(Kind::Off, day(1, 14))];
    retain_new(&changes, &mut fresh);
    assert_eq!(fresh[0].state, State::Pending);
    assert_eq!(fresh[1].state, State::Applied);
}

#[test]
fn a_cancelled_lesson_comes_back() {
    let classes = [class()];
    let mut changes = vec![notice(Kind::Off, day(1, 14))];
    let id = |d| lesson_id(&classes[0], d);
    set_off(&mut changes, &classes, &id(day(1, 7)), true).unwrap();
    assert!(on(&classes, &changes, day(1, 7))[0].off);
    set_off(&mut changes, &classes, &id(day(1, 7)), true).unwrap();
    assert_eq!(changes.len(), 2);
    set_off(&mut changes, &classes, &id(day(1, 7)), false).unwrap();
    set_off(&mut changes, &classes, &id(day(1, 14)), false).unwrap();
    assert!(!on(&classes, &changes, day(1, 7))[0].off);
    assert!(!on(&classes, &changes, day(1, 14))[0].off);
    assert!(set_off(&mut changes, &classes, "x|2027-01-08", true).is_err());
}

#[test]
fn a_makeup_lesson_from_a_notice_is_edited_and_put_back() {
    let classes = [class()];
    let mut makeup = notice(Kind::Makeup, day(1, 9));
    (makeup.start, makeup.end) = (Some(at(7, 30)), Some(at(10, 0)));
    let mut changes = vec![makeup.clone()];
    let l = &on(&classes, &changes, day(1, 9))[0];
    let e = to(l, day(1, 10), at(8, 0), at(10, 0), "B1");
    edit(&mut changes, &classes, &e).unwrap();
    assert!(on(&classes, &changes, day(1, 9)).is_empty());
    let l = &on(&classes, &changes, day(1, 10))[0];
    assert!(l.mine);
    let school = original(&changes, &classes, &l.id).unwrap();
    assert_eq!((school.day, school.start), (day(1, 9), at(7, 30)));
    edit(&mut changes, &classes, &school).unwrap();
    assert_eq!(changes, [makeup]);
}

#[test]
fn undo_puts_back_only_what_the_edit_touched() {
    let classes = [class()];
    let l = lesson_id(&classes[0], day(1, 7));
    let mut changes = vec![];
    let first = LessonEdit {
        id: l.clone(),
        day: day(1, 7),
        start: at(10, 0),
        end: at(12, 0),
        room: "F102".into(),
        lasting: false,
    };
    edit(&mut changes, &classes, &first).unwrap();
    let old = changes.clone();
    let second = LessonEdit {
        start: at(8, 0),
        ..first
    };
    edit(&mut changes, &classes, &second).unwrap();
    let before = compare(&old, &changes);
    changes.push(notice(Kind::Off, day(1, 21)));
    restore(&mut changes, &before);
    assert_eq!(on(&classes, &changes, day(1, 7))[0].start, at(10, 0));
    assert!(on(&classes, &changes, day(1, 21))[0].off);
}

#[test]
fn an_edit_of_a_lesson_the_school_dropped_is_said_once() {
    let mut classes = [class()];
    let mut changes = vec![];
    let l = &on(&classes, &[], day(1, 7))[0];
    let e = to(l, day(1, 7), at(10, 0), at(12, 0), "F102");
    edit(&mut changes, &classes, &e).unwrap();
    assert!(!flag_lost(&mut changes, &classes));
    classes[0].start = at(7, 30);
    // An empty timetable proves nothing.
    assert!(!flag_lost(&mut changes, &[]));
    assert!(flag_lost(&mut changes, &classes));
    assert!(!flag_lost(&mut changes, &classes));
    assert!(changes[0].auto && !on(&classes, &changes, day(1, 7))[0].mine);
}

#[test]
fn a_clash_names_the_other_lesson() {
    let mut other = class();
    (other.code, other.name) = ("MTH".into(), "Giải tích số".into());
    (other.start, other.end) = (at(12, 30), at(15, 0));
    let classes = [class(), other];
    let list = on(&classes, &[], day(1, 7));
    assert_eq!(
        clash(&list, &list[0].id, at(12, 0), at(13, 0)),
        Some("Giải tích số")
    );
    assert_eq!(clash(&list, &list[0].id, at(9, 0), at(12, 30)), None);
}
