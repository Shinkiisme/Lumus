use super::*;
use serde_json::{Value, json};
fn calendar(s: &str) -> Vec<Thing> {
    s.lines()
        .map(|line| {
            let v: Value = serde_json::from_str(line).unwrap();
            let get = |k: &str| v[k].as_str().unwrap_or_default().to_string();
            Thing {
                id: get("id"),
                kind: match get("kind").as_str() {
                    "lesson" => Kind::Lesson,
                    "exam" => Kind::Exam,
                    "deadline" => Kind::Deadline,
                    "task" => Kind::Task,
                    _ => panic!("unknown kind"),
                },
                name: v["title"]
                    .as_str()
                    .unwrap_or_else(|| v["course"].as_str().unwrap_or_default())
                    .into(),
                course: get("course"),
                label: get("name"),
                date: get("date").parse().unwrap(),
                start: get("start").parse().ok(),
                end: get("end").parse().ok(),
                room: get("room"),
                done: v["done"].as_bool().unwrap_or(false),
            }
        })
        .collect()
}

fn world(things: &[Thing]) -> World<'_> {
    World {
        now: "2026-12-31T11:30:00".parse().unwrap(),
        things,
        courses: &[],
        nicknames: &[],
        open: None,
    }
}

fn value(c: &Card) -> Value {
    use Act::*;
    let (tool, v) = match c.act {
        MoveLesson => ("move_lesson", None),
        CancelLesson => ("cancel_lesson", None),
        ChangeExam => ("change_exam", None),
        SetDue => ("set_due", None),
        MarkDone => ("mark_done", Some("done".into())),
        MarkUndone => ("mark_done", Some("undone".into())),
        AddTask => ("add_task", None),
        RemindBefore => (
            "remind_before",
            c.minutes.map(|m| {
                if m % 1440 == 0 {
                    format!("{}d", m / 1440)
                } else if m % 60 == 0 {
                    format!("{}h", m / 60)
                } else {
                    format!("{m}m")
                }
            }),
        ),
        QuietHours => (
            "quiet_hours",
            c.until.map(|t| t.format("%H:%M").to_string()),
        ),
        OpenSubmit => ("open_submit", None),
        GetFiles => ("get_files", c.course.clone()),
        FindNews => ("find_news", None),
        Undo => ("undo", None),
        Open(place) => ("open_screen", Some(format!("{place:?}").to_lowercase())),
        Theme(dark) => (
            "set_theme",
            Some(if dark { "dark" } else { "light" }.to_string()),
        ),
    };
    let mut obj = json!({
        "tool": tool, "targets": c.targets, "new_date": c.date,
        "new_time": c.time.map(|t|t.format("%H:%M").to_string()),
        "new_room": c.room, "missing": c.blank.map(|b|format!("{b:?}").to_lowercase()),
        "title": c.text, "value": v, "p": c.p
    });
    if matches!(c.act, MoveLesson | ChangeExam) {
        obj["scope"] = json!(if c.lasting { "onward" } else { "once" })
    }
    if c.act == CancelLesson && c.targets.len() > 1 {
        obj["value"] = json!("all")
    }
    obj.as_object_mut().unwrap().retain(|_, v| !v.is_null());
    obj
}

fn cards(reply: Reply) -> Vec<Vec<Card>> {
    match reply {
        Reply::Nothing => vec![],
        Reply::Cards(r) => r,
        _ => panic!("unexpected follow-up"),
    }
}

#[test]
fn parity() {
    let old = calendar(include_str!("fixtures/calendar.jsonl"));
    let new = calendar(include_str!("fixtures/calendar3.jsonl"));
    let mut total = 0;
    let mut right = 0;
    for line in include_str!("fixtures/parity.jsonl").lines() {
        let case: Value = serde_json::from_str(line).unwrap();
        let mut w = world(if case["calendar"] == true { &new } else { &old });
        w.open = case["open"].as_str();
        let text = case["text"].as_str().unwrap();
        let got = cards(understand(text, &w));
        for group in &got {
            assert!((1..=4).contains(&group.len()));
            for (i, x) in group.iter().enumerate() {
                assert!((0.0..=1.0).contains(&x.p));
                assert!(group[..i].iter().all(|y| y.p >= x.p
                    && Card {
                        p: x.p,
                        ..y.clone()
                    } != *x));
            }
        }
        let expected = case["cards"].as_array().unwrap();
        total += 1;
        if got.len() == expected.len()
            && got.iter().zip(expected).all(|(r, want)| {
                let mut v = value(&r[0]);
                let p = v["p"].as_f64().unwrap();
                v["p"] = want["p"].clone();
                &v == want && (p - want["p"].as_f64().unwrap()).abs() < 0.001
            })
        {
            right += 1
        } else {
            println!(
                "{text}\nwant {}\ngot {}",
                case["cards"],
                json!(got.iter().map(|r| value(&r[0])).collect::<Vec<_>>())
            );
        }
    }
    println!("parity {right}/{total}");
    assert_eq!(total, 151);
    assert!(right * 100 >= 98 * total);
}

fn same(c: &Card, g: &Value, more: &[Card]) -> bool {
    let p = value(c);
    let tool = g["tool"].as_str().unwrap();
    if p["tool"] != tool {
        return false;
    }
    let targets: Vec<_> = g["targets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let hits = |x: &String| targets.contains(&x.as_str());
    if let Some(missing) = g["missing"].as_str().filter(|s| !s.is_empty()) {
        if missing == "target" {
            let found = more
                .iter()
                .take(4)
                .flat_map(|x| &x.targets)
                .filter(|x| hits(x))
                .collect::<std::collections::HashSet<_>>();
            return c.blank == Some(Blank::Target)
                || c.p < 0.6 && (targets.is_empty() || found.len() > 1);
        }
        if !targets.is_empty() && !c.targets.iter().any(hits) {
            return false;
        }
        return match missing {
            "time" => c.time.is_none() && !(tool == "remind_before" && c.minutes.is_some()),
            "date" => c.date.is_none(),
            "change" => c.date.is_none() && c.time.is_none() && c.room.is_none(),
            _ => panic!("unknown missing field {missing}"),
        };
    }
    if c.blank.is_some()
        || !targets.is_empty() && (c.targets.is_empty() || !c.targets.iter().all(hits))
    {
        return false;
    }
    if tool == "remind_before" && targets.is_empty() != c.targets.is_empty() {
        return false;
    }
    let fields: &[&str] = match tool {
        "move_lesson" => &["new_date", "new_time", "new_room", "scope"],
        "change_exam" => &["new_date", "new_time", "new_room"],
        "set_due" | "add_task" => &["new_date", "new_time"],
        "quiet_hours" => &["new_time", "value"],
        "remind_before" | "get_files" | "mark_done" | "open_screen" | "set_theme" => &["value"],
        _ => &[],
    };
    fields.iter().all(|&k| {
        let normalize = |v: &Value| {
            let s = v[k].as_str().unwrap_or_default();
            if k == "new_room" {
                return flat(s).replace("phong", "").replace([' ', '.'], "");
            }
            if k == "scope" && s.is_empty() {
                return "once".to_string();
            }
            if tool == "remind_before"
                && let Some(m) = re!(r"^(\d+)([mhd])$").captures(s)
            {
                let n = m[1].parse::<u64>().unwrap()
                    * match &m[2] {
                        "d" => 1440,
                        "h" => 60,
                        _ => 1,
                    };
                return if n == 0 { String::new() } else { n.to_string() };
            }
            s.to_owned()
        };
        normalize(&p) == normalize(g)
    })
}

#[derive(Default)]
struct Stats {
    count: usize,
    first: usize,
    three: usize,
    shown: usize,
    sure: usize,
}

fn entry<'a, T: Default>(values: &'a mut Vec<(String, T)>, key: &str) -> &'a mut T {
    let i = values
        .iter()
        .position(|(k, _)| k == key)
        .unwrap_or_else(|| {
            values.push((key.to_owned(), T::default()));
            values.len() - 1
        });
    &mut values[i].1
}

fn score(rows: &[Value], things: &[Thing], name: &str) {
    let mut groups: Vec<(String, Stats)> = vec![];
    let mut tools: Vec<(String, (usize, usize))> = vec![];
    let mut ms = vec![];
    let (mut sure, mut correct) = (0, 0);
    for row in rows {
        let mut w = world(things);
        w.open = row["open"].as_str();
        let text = row["text"].as_str().unwrap();
        let start = std::time::Instant::now();
        let reply = understand(text, &w);
        ms.push(start.elapsed().as_secs_f64() * 1000.);
        let r = cards(reply);
        let (label, g) = if let Some(a) = row["acts"].as_array() {
            (row["label"].as_str().unwrap(), a.as_slice())
        } else {
            match row["tool"].as_str().unwrap() {
                k @ ("question" | "none") => (k, &[][..]),
                _ => ("command", std::slice::from_ref(row)),
            }
        };
        let ok = r.len() == g.len() && r.iter().zip(g).all(|(x, y)| same(&x[0], y, x));
        let ok3 =
            ok || g.len() == 1 && r.len() == 1 && r[0].iter().take(3).any(|x| same(x, &g[0], &[]));
        let confident = !r.is_empty() && r.iter().all(|x| x[0].p >= 0.6 && x[0].blank.is_none());
        let s = entry(&mut groups, label);
        s.count += 1;
        s.first += ok as usize;
        s.three += ok3 as usize;
        s.shown += (!r.is_empty()) as usize;
        s.sure += confident as usize;
        if confident {
            sure += 1;
            correct += ok as usize
        }
        for act in g {
            let t = entry(&mut tools, act["tool"].as_str().unwrap());
            t.0 += ok as usize;
            t.1 += 1;
        }
    }
    let n = rows.len();
    println!("{name} n {n}");
    for (k, s) in groups {
        let Stats {
            count: n,
            first,
            three,
            shown,
            sure,
        } = s;
        let silent = n - shown;
        let pct = |v| 100. * (v as f64 / n as f64);
        if matches!(k.as_str(), "negated" | "question" | "outside") {
            println!(
                "  {k:9} {n:3}: did nothing {silent}, card shown {shown}, of them confident {sure}"
            );
        } else {
            println!(
                "  {k:9} {n:3}: right first {first} ({:.0}%), within 3 {three} ({:.0}%), silent {silent}, confident {sure}",
                pct(first),
                pct(three)
            );
        }
    }
    ms.sort_by(f64::total_cmp);
    let median = (ms[(n - 1) / 2] + ms[n / 2]) / 2.;
    println!(
        "  confident cards right {correct}/{sure} = {:.1}% | {median:.3} ms, slowest {:.3}",
        100. * correct as f64 / sure as f64,
        ms[n - 1]
    );
    println!(
        "   {{{}}}",
        tools
            .into_iter()
            .map(|(k, (v, n))| format!("'{k}': '{v}/{n}'"))
            .collect::<Vec<_>>()
            .join(", ")
    );
}

#[test]
#[ignore = "set LUMUS_COMMAND_TEST to the folder containing the evaluation and calendar files"]
fn score_folder() {
    let dir = std::path::PathBuf::from(
        std::env::var_os("LUMUS_COMMAND_TEST").expect("set LUMUS_COMMAND_TEST"),
    );
    let rss = || {
        std::fs::read_to_string("/proc/self/status")
            .ok()?
            .lines()
            .find(|s| s.starts_with("VmRSS:"))?
            .split_whitespace()
            .nth(1)?
            .parse::<i64>()
            .ok()
    };
    let before = rss();
    let start = std::time::Instant::now();
    model::preload();
    let ms = start.elapsed().as_secs_f64() * 1000.;
    let memory = before
        .zip(rss())
        .map_or_else(|| "unavailable".into(), |(a, b)| format!("{} KiB", b - a));
    println!("load {ms:.3} ms, RSS change {memory}");
    let path = dir.join("calendar.jsonl");
    let things = if path.exists() {
        calendar(&std::fs::read_to_string(path).unwrap())
    } else {
        calendar(include_str!("fixtures/calendar.jsonl"))
    };
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.extension().is_some_and(|e| e == "jsonl")
                && p.file_name().unwrap() != "calendar.jsonl"
        })
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no evaluation files found");
    for path in files {
        let rows: Vec<Value> = std::fs::read_to_string(&path)
            .unwrap()
            .lines()
            .filter(|s| !s.trim().is_empty())
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        if !rows.is_empty() {
            score(&rows, &things, &path.display().to_string())
        }
    }
}

fn lesson(id: &str, course: &str, date: &str) -> Thing {
    Thing {
        id: id.into(),
        kind: Kind::Lesson,
        name: course.into(),
        course: course.into(),
        label: String::new(),
        date: date.parse().unwrap(),
        start: "08:00".parse().ok(),
        end: "10:00".parse().ok(),
        room: "E103".into(),
        done: false,
    }
}

#[test]
fn follow_up() {
    let things = [
        lesson("past", "Quang học", "2026-12-31"),
        lesson("one", "Vi tích phân", "2027-01-04"),
        lesson("two", "Vi tích phân", "2027-01-07"),
        lesson("three", "Quang học", "2027-01-04"),
    ];
    let mut w = world(&things);
    let nicknames = [("ánh sáng".into(), "Quang học".into())];
    w.nicknames = &nicknames;
    let mut card = Card::new(Act::MoveLesson);
    card.targets.push("one".into());
    card.time = "14:30".parse().ok();
    card.room = Some("e207".into());
    card.p = 0.93;
    let check = |from: &Card, texts: &[&str], want: Reply| {
        for &s in texts {
            assert_eq!(refine(s, from, &w), want, "{s}")
        }
    };
    check(
        &card,
        &[
            "ừ",
            "u",
            "ừm",
            "ok",
            "OK!",
            "đồng ý",
            "dong y",
            "đúng rồi",
            "dung roi",
            "làm đi",
            "lam di",
            "được",
            "duoc",
        ],
        Reply::Accept,
    );
    check(
        &card,
        &[
            "thôi",
            "thoi",
            "huỷ",
            "hủy",
            "huy",
            "không cần nữa",
            "khong can nua",
            "bỏ đi",
            "bo di",
            "thôi bỏ đi",
        ],
        Reply::Dismiss,
    );
    check(
        &card,
        &[
            "ừ?",
            "ok không",
            "đúng rồi à?",
            "mấy giờ",
            "khi nao",
            "thứ 5 hả",
            "3h?",
            "có chắc không",
            "mai học gì?",
        ],
        Reply::Nothing,
    );
    for s in [
        "ừ nhưng mà",
        "ok, 3h",
        "đồng ý không nhỉ",
        "được 🤔",
        "ủy",
        "đừng làm đi",
        "ok / huỷ",
    ] {
        assert_ne!(refine(s, &card, &w), Reply::Accept, "{s}");
    }
    let mut changed = card.clone();
    changed.time = "15:00".parse().ok();
    check(
        &card,
        &[
            "à 3 giờ cơ",
            "a 3 gio co",
            "không, 3h",
            "khong, 3h",
            "3h chiều",
            "ba giờ chiều",
            "lúc 15:00",
        ],
        Reply::Change(changed),
    );
    let mut changed = card.clone();
    changed.room = Some("e204".into());
    check(
        &card,
        &["phòng E204", "phong e204", "E204", "à phòng E204 cơ"],
        Reply::Change(changed),
    );
    let mut changed = card.clone();
    changed.lasting = true;
    check(
        &card,
        &[
            "từ tuần này luôn",
            "tu tuan nay luon",
            "từ nay trở đi",
            "hang tuan",
            "mỗi tuần",
        ],
        Reply::Change(changed.clone()),
    );
    check(
        &changed,
        &[
            "buổi này thôi",
            "buoi nay thoi",
            "chỉ buổi này",
            "một lần thôi",
            "tuan nay thoi",
        ],
        Reply::Change(card.clone()),
    );
    let mut changed = card.clone();
    changed.targets = vec!["three".into()];
    check(
        &card,
        &[
            "ý là môn Quang học",
            "y la mon quang hoc",
            "Quang học",
            "môn ánh sáng",
            "mon anh sang",
        ],
        Reply::Change(changed),
    );
    let mut changed = card.clone();
    changed.targets = vec!["two".into()];
    check(
        &card,
        &["buổi thứ 5 cơ", "buoi thu nam co", "ca t5"],
        Reply::Change(changed),
    );
    let mut changed = card.clone();
    changed.date = "2027-01-07".parse().ok();
    check(
        &card,
        &["thứ 5 cơ", "thu nam co", "T5", "à thứ năm"],
        Reply::Change(changed.clone()),
    );
    let mut dated = card.clone();
    dated.date = "2027-01-05".parse().ok();
    check(
        &dated,
        &["buổi thứ 5 cơ", "buoi thu nam co"],
        Reply::Change(changed),
    );
    let mut blank = Card::new(Act::MoveLesson);
    blank.targets = vec!["one".into()];
    blank.blank = Some(Blank::Change);
    let mut changed = blank.clone();
    changed.date = "2027-01-07".parse().ok();
    changed.blank = None;
    check(
        &blank,
        &["buổi thứ 5 cơ", "thu nam"],
        Reply::Change(changed),
    );
    let mut reminder = Card::new(Act::RemindBefore);
    reminder.blank = Some(Blank::Time);
    reminder.targets = vec!["one".into()];
    let mut changed = reminder.clone();
    changed.minutes = Some(30);
    changed.blank = None;
    check(
        &reminder,
        &[
            "30",
            "30 phút",
            "30p",
            "trước 30 phút",
            "truoc 30 phut",
            "nửa tiếng",
            "nua gio",
            "ba mươi phút",
        ],
        Reply::Change(changed),
    );
    let mut task = Card::new(Act::AddTask);
    task.text = Some("cũ".into());
    task.date = "2027-01-01".parse().ok();
    let mut changed = task.clone();
    changed.text = Some("mua sách".into());
    check(
        &task,
        &[
            "mua sách",
            "tên là mua sách",
            "tiêu đề mua sách",
            "ý là mua sách",
        ],
        Reply::Change(changed),
    );
    let mut changed = task.clone();
    changed.text = Some("mua sach".into());
    check(
        &task,
        &["mua sach", "ten la mua sach", "tieu de mua sach"],
        Reply::Change(changed),
    );
    for s in [
        "mở lịch hôm nay",
        "mo cai dat",
        "dời buổi quang học qua 3h chiều",
        "thêm việc mua sách lúc 3h",
        "nhac truoc 30 phut",
        "nhắc ba phút",
        "hủy buổi thứ hai",
        "bật chế độ tối",
    ] {
        check(&card, &[s], understand(s, &w));
        check(&task, &[s], understand(s, &w));
        check(&reminder, &[s], understand(s, &w));
    }
}

#[test]
fn empty_and_unusual_input() {
    let w = world(&[]);
    for s in [
        "",
        "  ",
        "... !!!",
        "?",
        "🎓🗓️",
        "99h99",
        "31/2",
        "thêm việc lúc 99h99 ngày 31/2",
        "9999999999999999999999 phút",
        &"a".repeat(2000),
    ] {
        let _ = cards(understand(s, &w));
        let _ = refine(s, &Card::new(Act::MoveLesson), &w);
    }
    assert_eq!(understand("", &w), Reply::Nothing);
    assert_eq!(understand("!!!", &w), Reply::Nothing);
}

#[test]
fn calendar_context() {
    let things = [
        lesson("ended", "Quang học", "2028-02-28"),
        lesson("next", "Quang học", "2028-03-06"),
    ];
    let mut w = world(&things);
    w.now = "2028-02-28T10:00:00".parse().unwrap();
    let nicknames = [("tia sáng".into(), "Quang học".into())];
    w.nicknames = &nicknames;
    let reply = cards(understand(
        "dời buổi tia sáng qua ngày mai lúc 3h chiều",
        &w,
    ));
    let first = &reply[0][0];
    assert_eq!(first.targets, ["next"]);
    assert_eq!(first.date, "2028-02-29".parse().ok());
    assert_eq!(first.time, "15:00".parse().ok());
    assert!(
        reply[0]
            .iter()
            .all(|c| !c.targets.iter().any(|id| id == "ended"))
    );
}
