use super::*;
use crate::{ENGLISH, FACULTIES, STANDARD, Studies};

fn day(s: &str) -> NaiveDate {
    s.parse().unwrap()
}
fn class(code: &str, name: &str, group: &str, kind: &str, at: (u32, u32, u32), on: &str) -> Class {
    let (start, end) = portal::hours("cs2:E101", at.1, at.2)
        .unwrap_or_else(|| panic!("no periods {} to {}", at.1, at.2));
    Class {
        term: "26-27/1".into(),
        code: code.into(),
        name: name.into(),
        group: group.into(),
        kind: kind.into(),
        room: "cs2:E101".into(),
        day: at.0,
        start,
        end,
        from: day(on) - chrono::Days::new(60),
        until: day(on) + chrono::Days::new(120),
    }
}
fn student(origin: &str, program: &str) -> Studies {
    let key = if origin == "ctda" { "cntt" } else { origin };
    Studies {
        faculty: FACULTIES
            .iter()
            .find(|f| f.key == key)
            .or(FACULTIES.iter().find(|f| f.key == "cntt"))
            .copied(),
        major: None,
        program: Some(if program == "clc" { ENGLISH } else { STANDARD }),
    }
}
fn say(a: &Adjust) -> String {
    format!(
        "{} {:?} {} {} {} {}",
        a.name,
        a.kind,
        a.date,
        a.scope.as_ref().map_or("", |s| &s.kind),
        a.scope
            .as_ref()
            .map_or(String::new(), |s| s.start.format("%H:%M").to_string()),
        a.summary()
    )
}

// What a notice changes for a student of 2024, "code kind days", one line for each lesson.
fn changes(
    (origin, title, text, posted): (&str, &str, &str, &str),
    program: &str,
    classes: &[Class],
) -> Vec<String> {
    let html: String = text
        .lines()
        .map(|l| format!("<p>{}</p>", l.trim()))
        .collect();
    let html = format!("<div class=\"entry-content\">{html}</div>");
    let post = news::sample_post(origin, title, &html, "https://hcmus.edu.vn/tin", posted);
    let mut list: Vec<String> = read(
        &post,
        &Student {
            classes,
            exams: &[exam()],
            studies: &student(origin, program),
            year: Some(2024),
            today: day(posted),
        },
    )
    .iter()
    .inspect(|a| assert!(a.state == State::Pending && !a.auto))
    .map(|a| format!("{} {}", a.code, a.summary()).trim().to_owned())
    .collect();
    list.sort();
    list
}
fn exam() -> portal::Exam {
    portal::Exam {
        term: "26-27/1".into(),
        code: "MTH10417".into(),
        name: "Tôpô".into(),
        class: "24TTH-TN".into(),
        mid: false,
        at: day("2027-01-12").and_hms_opt(7, 30, 0).unwrap(),
        room: "cs1:C32".into(),
        place: String::new(),
    }
}
// Monday morning theory, Monday afternoon and Saturday morning practice, Friday morning theory.
fn week(on: &str) -> Vec<Class> {
    vec![
        class("MTH10417", "Tôpô", "24TTH-TN", "LT", (0, 1, 3), on),
        class(
            "CSC00004",
            "Hệ quản trị cơ sở dữ liệu",
            "24TTH1",
            "LT",
            (0, 6, 8),
            on,
        ),
        class(
            "CSC00004",
            "Hệ quản trị cơ sở dữ liệu",
            "24TTH1",
            "TH",
            (5, 3, 4),
            on,
        ),
        class(
            "PHY00002",
            "Vật lý đại cương 2",
            "24TTH1",
            "LT",
            (4, 1, 3),
            on,
        ),
    ]
}

#[test]
fn days_off_follow_the_programme_the_intake_and_the_part_of_the_day() {
    let holiday = (
        "hcmus",
        "Thông báo nghỉ lễ Giỗ Tổ Hùng Vương 10/3 âm lịch, ngày Chiến thắng 30/4 và ngày Quốc tế Lao động 01/5 năm 2026",
        "Theo công văn số 334/TB-KHTN ngày 27 tháng 03 năm 2026 của Trường về việc nghỉ lễ Giỗ Tổ Hùng Vương 10/3 Âm lịch, Phòng Đào tạo thông báo đến sinh viên về việc nghỉ lễ như sau:
        I. ĐỐI VỚI SINH VIÊN CHƯƠNG TRÌNH CHUẨN (CHƯƠNG TRÌNH ĐẠI TRÀ)
        Sinh viên được nghỉ lễ các ngày như sau:
        Thứ Hai ngày 27/4/2026: Nghỉ bù lễ Giỗ Tổ Hùng Vương.
        Thứ Năm ngày 30/04/2026 và Thứ Sáu ngày 01/05/2026: Nghỉ lễ.
        Trường sẽ chuyển hình thức học hoặc dạy bù giờ đối với các học phần trong 03 ngày gồm Thứ Ba, ngày 28/04/2026 và Thứ Bảy ngày 02/05/2026 theo các phương án như sau:
        Phương án 1: Giảng viên có thể chuyển sang hình thức giảng dạy trực tuyến (online).
        Phương án 2: Giảng viên dạy bù trong tuần lễ dự trữ từ 22/06/2026 đến 26/06/2026.
        II. ĐỐI VỚI SINH VIÊN CHƯƠNG TRÌNH TIÊN TIẾN, CHẤT LƯỢNG CAO VÀ TĂNG CƯỜNG TIẾNG ANH
        Trường không xếp lịch thi từ thứ Hai ngày 27/04/2026 đến ngày Chủ nhật ngày 03/05/2026.",
        "2026-03-31",
    );
    assert_eq!(
        changes(holiday, "chuan", &week("2026-03-31")),
        [
            "CSC00004 Nghỉ 27/04",
            "MTH10417 Nghỉ 27/04",
            "PHY00002 Nghỉ 01/05"
        ]
    );
    assert!(changes(holiday, "clc", &week("2026-03-31")).is_empty());

    let title = "Thông báo nghỉ học sáng thứ Hai ngày 14/9 đối với sinh viên Khóa ";
    let text = "Giảng viên sẽ bố trí dạy bù ngày nghỉ như trên cho sinh viên.";
    let of = |year: &str| {
        let title = format!("{title}{year} để dự Lễ chào mừng năm học mới");
        changes(
            ("hcmus", &title, text, "2026-09-08"),
            "chuan",
            &week("2026-09-08"),
        )
    };
    assert_eq!(of("2024"), ["MTH10417 Nghỉ 14/09"]);
    assert!(of("2026").is_empty());
}

#[test]
fn ranges_lists_and_lunar_days_are_read() {
    let of = |text: &str| {
        let post = ("hcmus", "Thông báo nghỉ Tết", text, "2026-12-20");
        changes(post, "chuan", &week("2026-12-20"))
    };
    let both = ["CSC00004 Nghỉ 02/01", "PHY00002 Nghỉ 01/01"];
    assert_eq!(
        of("Sinh viên được nghỉ Tết từ thứ Sáu ngày 01/01/2027 đến hết Chủ nhật ngày 03/01/2027."),
        both
    );
    assert_eq!(
        of("Sinh viên được nghỉ các ngày 01, 02 và 03 tháng 01 năm 2027."),
        both
    );
    assert_eq!(
        of("Thời gian nghỉ: 01/01 – 03/01/2027. Sinh viên đi học lại từ ngày 04/01/2027."),
        both
    );
    assert_eq!(
        of(
            "Sinh viên nghỉ Tết từ ngày 01/02/2027 (nhằm ngày 25/12 âm lịch) đến hết ngày 02/02/2027."
        ),
        ["CSC00004 Nghỉ 01/02", "MTH10417 Nghỉ 01/02"]
    );
    // The lessons of the day off are held on another day.
    assert_eq!(
        of("Sinh viên nghỉ thứ Sáu ngày 01/01/2027, học bù vào thứ Bảy ngày 09/01/2027."),
        ["PHY00002 Buổi 01/01 chuyển sang 09/01, 07:30 đến 10:00"]
    );
}

#[test]
fn a_passing_mention_of_days_off_changes_nothing() {
    for text in [
        "Sinh viên xin nghỉ học tạm thời trước ngày 28/12/2026 nộp đơn tại Phòng Đào tạo.",
        "Nếu được nghỉ học ngày 28/12/2026, giảng viên sẽ báo sau.",
        "Sinh viên không được nghỉ học ngày 28/12/2026.",
        "Số buổi nghỉ học tính đến ngày 28/12/2026 không quá 20%.",
        "Dự kiến sinh viên được nghỉ học ngày 28/12/2026.",
        "Thầy Nam nghỉ dạy ngày 28/12/2026.",
        "Viên chức, người lao động được nghỉ làm việc ngày 28/12/2026.",
    ] {
        let post = ("hcmus", "Thông báo học bổng", text, "2026-12-20");
        assert_eq!(
            changes(post, "chuan", &week("2026-12-20")),
            [""; 0],
            "{text}"
        );
    }
}

#[test]
fn a_new_room_goes_to_the_named_course_and_class() {
    let of = |title: &str, text: &str| {
        changes(
            ("toan", title, text, "2026-09-22"),
            "chuan",
            &week("2026-09-22"),
        )
    };
    let title = "Thông báo thay đổi phòng học học phần MTH10417 - Tôpô HK1/2026-2027";
    let text = |group: &str| {
        format!("Khoa thông báo về việc thay đổi phòng học của học phần MTH10417 - Tôpô, mã lớp {group} trong HK1/2026-2027 như sau:
        Phòng học mới: E308
        Phòng học mới sẽ áp dụng từ tuần 21/9/2026.")
    };
    // The lesson of that week is over, so the next one is the first to move.
    assert_eq!(
        of(title, &text("24TTH-TN")),
        ["MTH10417 Đổi phòng từ 28/09, phòng E308"]
    );
    assert!(of(title, &text("23TTH-TN")).is_empty());

    let title = "Thông báo đổi phòng thực hành";
    let own = "Hệ quản trị cơ sở dữ liệu";
    assert_eq!(
        of(
            title,
            &format!(
                "Học phần {own}: Ca thực hành Thứ Bảy, tiết 3–4 chuyển từ phòng F201 sang phòng F209."
            )
        ),
        ["CSC00004 Đổi phòng từ 26/09, phòng F209"]
    );
    assert_eq!(
        of(
            title,
            &format!("Học phần {own} lớp 24TTH1,2 học tại phòng F209 ngày 28/9.")
        ),
        ["CSC00004 Đổi phòng ngày 28/09, phòng F209"]
    );
    // A longer or a different name is another course.
    assert!(of(title, "Học phần Vật lý đại cương 1 chuyển sang phòng F209.").is_empty());
    assert!(
        of(
            title,
            "Học phần Thực tập Tôpô ứng dụng chuyển sang phòng F209."
        )
        .is_empty()
    );
}

#[test]
fn a_lesson_moves_to_another_day_or_goes_online() {
    let of = |text: &str| {
        let post = ("toan", "Thông báo điều chỉnh lịch học", text, "2026-09-12");
        changes(post, "chuan", &week("2026-09-12"))
    };
    let name = "Học phần Hệ quản trị cơ sở dữ liệu";
    assert_eq!(
        of(&format!(
            "- {name}: điều chỉnh lịch lý thuyết từ chiều Thứ Hai (tiết 6–8) sang sáng Thứ Sáu (tiết 1–3); phòng học sẽ được cập nhật sau."
        )),
        ["CSC00004 Các buổi từ 14/09 chuyển sang thứ sáu, 07:30 đến 10:00"]
    );
    assert_eq!(
        of(
            &format!("{name}: dời buổi học ngày 14/9 sang ngày 16/9 (tiết 1-3, phòng E205).")
                .replace("dời", "đổi")
        ),
        ["CSC00004 Buổi 14/09 chuyển sang 16/09, 07:30 đến 10:00, phòng E205"]
    );
    // The new half of the day without its hour cannot be put in the calendar.
    assert_eq!(
        of(&format!(
            "{name}: chuyển lịch lý thuyết từ chiều Thứ Hai sang sáng Thứ Sáu."
        )),
        ["Lịch học có thể thay đổi, bạn mở thông báo để xem"]
    );
    assert_eq!(
        of("Từ ngày 14/9/2026 Trường điều chỉnh hình thức giảng dạy như sau:
        1) Đối với các học phần lý thuyết: chuyển hình thức giảng dạy trực tiếp tại Trường sang hình thức giảng dạy trực tuyến (online)."),
        [
            "CSC00004 Học trực tuyến từ 14/09",
            "MTH10417 Học trực tuyến từ 14/09",
            "PHY00002 Học trực tuyến từ 18/09"
        ]
    );
    assert_eq!(
        of("Ngày mai, thứ 2 (14/09) Trường sẽ bắt đầu triển khai học trực tuyến ở các lớp.").len(),
        4
    );
    // Back on campus is not online.
    assert_eq!(
        of("Các lớp chuyển từ học trực tuyến sang học tập trung từ ngày 14/9/2026."),
        ["Lịch học có thể thay đổi, bạn mở thông báo để xem"]
    );
}

#[test]
fn an_exam_keeps_what_the_notice_does_not_change() {
    let of = |text: &str| {
        let post = ("toan", "Thông báo điều chỉnh lịch thi", text, "2026-12-20");
        changes(post, "chuan", &week("2026-12-20"))
    };
    assert_eq!(
        of("Lịch thi cuối kỳ học phần MTH10417 đổi từ ngày 12/01/2027 sang ngày 15/01/2027."),
        ["MTH10417 Thi cuối kỳ 15/01, 07:30, phòng C32 (NVC)"]
    );
    assert_eq!(
        of("Ca thi cuối kỳ học phần Tôpô chuyển sang phòng E401."),
        ["MTH10417 Thi cuối kỳ 12/01, 07:30, phòng E401"]
    );
    // One line for each fact.
    assert_eq!(
        of("Phòng thi môn Tôpô thay đổi như sau:
        Ngày thi: 12/01/2027 (Thứ 3); Ca thi: 13g30
        Phòng thi: B11A chuyển lên thi tại phòng C22"),
        ["MTH10417 Thi cuối kỳ 12/01, 13:30, phòng C22"]
    );
    // A sitting that is not in the official list, unless it is only paperwork.
    let of_new = |text: &str| {
        let post = ("toan", "Thông báo", text, "2026-12-20");
        changes(post, "chuan", &week("2026-12-20"))
    };
    let new = "Sinh viên thi thực hành học phần CSC00004 ngày 28/12 lúc 8h.";
    assert_eq!(of_new(new), ["CSC00004 Thi 28/12, 08:00"]);
    assert!(of_new(&new.replace("thi thực hành", "đăng ký thi lại")).is_empty());
    assert!(of_new(&new.replace("CSC00004", "MTH10417")).is_empty());
    // The whole period moves: only the official list knows each sitting.
    let look = ["Lịch thi có thể thay đổi, bạn mở thông báo để xem"];
    assert_eq!(
        of("Thời gian thi HK1 được điều chỉnh từ ngày 18/01 – 23/01/2027."),
        look
    );
}

#[test]
fn words_that_only_look_alike_change_nothing() {
    let of = |title: &str, text: &str| {
        let post = ("hcmus", title, text, "2026-09-12");
        changes(post, "chuan", &week("2026-09-12"))
    };
    for text in [
        "Trường chuyển đổi số, nâng cấp phòng thí nghiệm.",
        "Sinh viên theo dõi lịch thi trên website.",
        "Bạn là đội trưởng, buổi thi cuối cùng rất hay.",
    ] {
        assert!(of("Tin của Trường", text).is_empty(), "{text}");
    }
    // "một số điều" is not some of the courses, "có" is not a teacher.
    let off = ["MTH10417 Nghỉ 14/09", "CSC00004 Nghỉ 14/09"];
    let mut found = of(
        "Kế hoạch học tập",
        "Khoa có nhận được thông báo nghỉ lễ và lưu ý một số điều như sau:
        – Nghỉ lễ: 14/9/2026",
    );
    found.reverse();
    assert_eq!(found, off);
    // Nor what is said to another year: this student is in the third.
    let years = |who: &str| {
        of(
            "Kế hoạch học tập",
            &format!("Sinh viên {who} nghỉ học ngày 14/9/2026."),
        )
        .len()
    };
    assert_eq!(
        [
            "năm 3 và 4",
            "năm thứ 2 trở lên",
            "năm 1",
            "năm 1 và 2",
            "năm 4"
        ]
        .map(years),
        [2, 2, 0, 0, 0]
    );
    // The part for another level is not the student's.
    assert!(
        of(
            "Kế hoạch học tập",
            "Đối với sinh viên chương trình liên thông đại học:
            – Nghỉ lễ: 14/9/2026"
        )
        .is_empty()
    );
}

#[test]
fn a_notice_without_details_only_asks_to_be_read() {
    let look = ["Lịch học có thể thay đổi, bạn mở thông báo để xem"];
    let of = |title: &str, text: &str, classes: &[Class]| {
        changes(("hcmus", title, text, "2026-09-12"), "chuan", classes)
    };
    let title = "Thông báo thay đổi lịch học, phòng học tại CS2 từ ngày 29/9/2026";
    let list = "Thay đổi phòng học môn Tôpô, Triết học.
        Áp dụng từ ngày 29/09/2026 như link đính kèm";
    let classes = week("2026-09-12");
    assert_eq!(of(title, list, &classes), look);
    assert_eq!(of(title, "", &classes), look);
    for title in [
        "Quy định mới v/v thay đổi giờ của tiết học",
        "Thông báo thời gian nghỉ Tết",
    ] {
        let tet = "Sinh viên được nghỉ Tết trễ nhất từ ngày 20/09/2026.";
        let text = if title.contains("Tết") { tet } else { "" };
        assert_eq!(of(title, text, &classes), look);
    }
    let listed = "Danh sách lớp nghỉ học tuần 14/9/2026";
    assert_eq!(of(listed, "", &classes), look);
    // Not when none of the named courses is the student's.
    assert!(of(title, list, &classes[1..]).is_empty());
    assert!(of("Thông báo dời lịch thi đánh giá năng lực", "", &classes).is_empty());
    assert!(of("Lịch trực cố vấn học tập", "", &classes).is_empty());
}

#[test]
fn news_waits_for_the_student_and_is_read_again_once_its_text_arrives() {
    let mut prefs = crate::alerts::Preferences::default();
    prefs.flags.insert(crate::alerts::Flag::LessonsAuto);
    let on = "2026-09-22";
    let classes = week(on);
    let me = Student {
        classes: &classes,
        exams: &[],
        studies: &student("toan", "chuan"),
        year: Some(2024),
        today: day(on),
    };
    let mut scanned = Default::default();
    let mut list = vec![];
    let mut scan = |html: &str, link: &str| {
        let title = "Thông báo thay đổi phòng học học phần MTH10417";
        let post = news::sample_post("toan", title, html, link, on);
        let now = day(on).and_hms_opt(8, 0, 0).unwrap();
        let (mut fresh, edited) = discover(&prefs, &[], &[post], &me, [], now, &mut scanned);
        reconcile(&mut list, &fresh, &edited);
        retain_new(&list, &mut fresh);
        list.extend(fresh.iter().cloned());
        fresh
    };
    let html = r#"<div class="entry-content"><p>Phòng học mới: E308 từ ngày 28/9.</p></div>"#;
    assert_eq!(scan("", "https://hcmus.edu.vn/a")[0].kind, Kind::Look);
    let found = scan(html, "https://hcmus.edu.vn/a");
    assert_eq!(
        (found[0].kind, found[0].state),
        (Kind::Room, State::Pending)
    );
    assert!(scan(html, "https://hcmus.edu.vn/a").is_empty());
    // The same news on another page of the school is not asked again.
    assert!(scan(html, "https://hcmus.edu.vn/b").is_empty());
    assert_eq!(list.len(), 1);
}

// Scores the reader against labels made without seeing it. LUMUS_NOTICES and LUMUS_LABELS name
// the files; notices and labels go by their place in date and link order.
#[test]
#[ignore = "needs a file of labelled notices"]
fn score_notices() {
    let load = |name: &str| -> Vec<serde_json::Value> {
        serde_json::from_slice(&fs::read(std::env::var(name).unwrap()).unwrap()).unwrap()
    };
    let mut rows = load("LUMUS_NOTICES");
    rows.retain(|r| r["half"] == "hold");
    rows.sort_by_key(|r| (r["date"].to_string(), r["link"].to_string()));
    let labels = load("LUMUS_LABELS");
    assert_eq!(rows.len(), labels.len());
    // Lessons right, missed and wrong; cards to read right, missed and wrong.
    let (mut lessons_score, mut looks) = ([0; 3], [0; 3]);
    let mut exact = [0; 2];
    for (row, label) in rows.iter().zip(&labels) {
        let get = |k: &str| row[k].as_str().unwrap_or_default();
        let on = &get("date")[..10];
        let posted = day(on);
        let post = news::sample_post(get("source"), get("title"), get("html"), get("link"), on);
        let mut classes = vec![];
        for d in 0..6 {
            classes.push(class(
                &format!("AAA0000{d}"),
                &format!("Môn sáng {d}"),
                "",
                "LT",
                (d, 1, 3),
                on,
            ));
            classes.push(class(
                &format!("BBB0000{d}"),
                &format!("Môn chiều {d}"),
                "",
                "TH",
                (d, 7, 9),
                on,
            ));
        }
        let run = |classes: &[Class], exams: &[portal::Exam], program: &str| {
            let mut found = read(
                &post,
                &Student {
                    classes,
                    exams,
                    studies: &student(get("source"), program),
                    year: Some(posted.year() - 2),
                    today: posted,
                },
            );
            found.iter_mut().for_each(|a| a.state = State::Applied);
            found
        };
        for program in ["chuan", "clc"] {
            let found = run(&classes, &[], program);
            let expected = &label[program];
            let mut want = BTreeSet::new();
            let kinds = |v: &serde_json::Value| -> Vec<&str> {
                let part = v["part"].as_str().unwrap_or("all");
                let kind = v["kind"].as_str().unwrap_or("all");
                ["LT", "TH"]
                    .into_iter()
                    .filter(|k| kind == "all" || kind == *k)
                    .filter(|k| part == "all" || (part == "sang") == (*k == "LT"))
                    .collect()
            };
            let end = posted + chrono::Days::new(100);
            let school =
                |d: NaiveDate| d >= posted && d <= end && d.weekday() != chrono::Weekday::Sun;
            for v in expected["off"].as_array().unwrap() {
                let d = day(v["date"].as_str().unwrap());
                want.extend(
                    kinds(v)
                        .into_iter()
                        .filter(|_| school(d))
                        .map(|k| (d, k.to_owned(), "off")),
                );
            }
            for v in expected["online"].as_array().unwrap() {
                let from = day(v["from"].as_str().unwrap());
                let to = v["to"].as_str().map_or(end, day);
                for d in from
                    .iter_days()
                    .take_while(|d| *d <= to)
                    .filter(|d| school(*d))
                {
                    want.extend(kinds(v).into_iter().map(|k| (d, k.to_owned(), "online")));
                }
            }
            let mut got = BTreeSet::new();
            for d in posted.iter_days().take_while(|d| *d <= end) {
                for l in lessons(&classes, &found, d, &Default::default()) {
                    if l.off {
                        got.insert((d, l.kind.to_owned(), "off"));
                    } else if l.room == ONLINE_ROOM {
                        got.insert((d, l.kind.to_owned(), "online"));
                    }
                }
            }
            let look = found.iter().any(|a| a.kind == Kind::Look);
            let wanted = expected["look"] == true;
            let counts = [
                want.intersection(&got).count(),
                want.difference(&got).count(),
                got.difference(&want).count(),
            ];
            for i in 0..3 {
                lessons_score[i] += counts[i];
            }
            looks[0] += usize::from(look && wanted);
            looks[1] += usize::from(!look && wanted);
            looks[2] += usize::from(look && !wanted);
            let right = counts[1..] == [0, 0] && look == wanted;
            exact[usize::from(right)] += 1;
            if !right || !want.is_empty() || wanted {
                println!(
                    "{} {} {program} {on} {} | lessons {counts:?} look {look} wanted {wanted} | {}",
                    if right { "OK " } else { "BAD" },
                    label["id"],
                    get("title"),
                    label["note"].as_str().unwrap_or_default()
                );
                if !right {
                    println!(
                        "     missed {:?}",
                        want.difference(&got).take(4).collect::<Vec<_>>()
                    );
                    println!(
                        "     wrong {:?}",
                        got.difference(&want).take(4).collect::<Vec<_>>()
                    );
                }
            }
        }
        for v in label["courses"].as_array().unwrap() {
            let text = |k: &str| v[k].as_str().unwrap_or_default().to_owned();
            let date = v["date"].as_str().map(day);
            let at = v["from_weekday"]
                .as_u64()
                .map(|d| d as u32)
                .or(date.map(|d| d.weekday().num_days_from_monday()))
                .unwrap_or(0);
            let periods = |k: &str| {
                let p = v[k].as_array()?;
                let p = (p[0].as_u64()? as u32, p[1].as_u64()? as u32);
                portal::hours("cs2:E101", p.0, p.1).map(|_| p)
            };
            let (a, b) = periods("from_periods").unwrap_or((1, 3));
            let code = Some(text("code"))
                .filter(|c| !c.is_empty())
                .unwrap_or("ZZZ00001".into());
            let group = Some(text("group"))
                .filter(|c| !c.is_empty())
                .unwrap_or("24ZZ1".into());
            let kind = Some(text("kind"))
                .filter(|c| !c.is_empty())
                .unwrap_or("LT".into());
            let mut own = classes.clone();
            own.push(class(&code, &text("name"), &group, &kind, (at, a, b), on));
            for program in ["chuan", "clc"] {
                // The official sitting is the day before, unless the notice only moves the room.
                let to = v["to_date"].as_str().map(day);
                let exams: Vec<_> = (text("what") == "exam")
                    .then(|| portal::Exam {
                        code: code.clone(),
                        name: text("name"),
                        at: to
                            .map(|d| d - chrono::Days::new(1))
                            .or(date)
                            .unwrap_or(posted + chrono::Days::new(3))
                            .and_hms_opt(13, 30, 0)
                            .unwrap(),
                        ..exam()
                    })
                    .into_iter()
                    .collect();
                let found = run(&own, &exams, program);
                let said: Vec<_> = found
                    .iter()
                    .filter(|a| a.code == code || a.kind == Kind::Look)
                    .map(Adjust::summary)
                    .collect();
                println!("COURSE {} {program} {v}\n     {said:?}", label["id"]);
            }
        }
    }
    println!("lessons right, missed, wrong: {lessons_score:?}");
    println!("cards to read right, missed, wrong: {looks:?}");
    println!("notices for a student wrong, right: {exact:?}");
}

// Prints what every notice of a file would suggest to a student with a lesson every morning and
// a practice every afternoon. LUMUS_NOTICES names the file; LUMUS_HALF keeps one half of it.
#[test]
#[ignore = "needs a file of real notices"]
fn print_notices() {
    let rows: Vec<serde_json::Value> =
        serde_json::from_slice(&fs::read(std::env::var("LUMUS_NOTICES").unwrap()).unwrap())
            .unwrap();
    let half = std::env::var("LUMUS_HALF").unwrap_or_default();
    let (part, of): (usize, usize) = std::env::var("LUMUS_PART")
        .ok()
        .and_then(|p| {
            Some((
                p.split_once('/')?.0.parse().ok()?,
                p.split_once('/')?.1.parse().ok()?,
            ))
        })
        .unwrap_or((0, 1));
    let mut counts = (0, 0);
    for row in rows.iter().skip(part).step_by(of) {
        let get = |k: &str| row[k].as_str().unwrap_or_default();
        if !half.is_empty() && get("half") != half {
            continue;
        }
        counts.0 += 1;
        let on = &get("date")[..10];
        let post = news::sample_post(get("source"), get("title"), get("html"), get("link"), on);
        let mut classes = vec![];
        for d in 0..6 {
            classes.push(class(
                &format!("AAA0000{d}"),
                &format!("Môn sáng {d}"),
                "24CTT1",
                "LT",
                (d, 1, 3),
                on,
            ));
            classes.push(class(
                &format!("BBB0000{d}"),
                &format!("Môn chiều {d}"),
                "24CTT1",
                "TH",
                (d, 7, 9),
                on,
            ));
        }
        for program in ["chuan", "clc"] {
            let found = read(
                &post,
                &Student {
                    classes: &classes,
                    exams: &[],
                    studies: &student(get("source"), program),
                    year: Some(day(on).year() - 2),
                    today: day(on),
                },
            );
            if found.is_empty() {
                continue;
            }
            counts.1 += 1;
            println!("== {program} {} {on} {}", get("source"), get("title"));
            let lines: Vec<_> = found.iter().map(say).collect();
            for l in lines.iter().take(8) {
                println!("   {l}");
            }
            println!("   {} in all; {}", lines.len(), found[0].quote);
        }
    }
    println!("{counts:?}");
}
