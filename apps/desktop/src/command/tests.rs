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
        Delete => ("delete", None),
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
        EndCourse => ("end_course", None),
        ReopenCourse => ("reopen_course", None),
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
        Reply::Nothing | Reply::Problem(_) => vec![],
        Reply::Ways(ways) => ways
            .into_iter()
            .next()
            .unwrap()
            .cards
            .into_iter()
            .map(|c| vec![c])
            .collect(),
        Reply::Cards(r) => r,
        _ => panic!("unexpected follow-up"),
    }
}

#[test]
fn kept() {
    let old = calendar(include_str!("fixtures/calendar.jsonl"));
    let new = calendar(include_str!("fixtures/calendar3.jsonl"));
    // The old fixture is a snapshot of the retired reader, not human labels.
    // Keep all 139 comparisons. Pin each changed output separately so no new
    // difference (or change to a known difference) can pass by trading scores.
    let mut differences: std::collections::BTreeMap<String, Value> =
        serde_json::from_str(include_str!("fixtures/reader-differences.json")).unwrap();
    let mut total = 0;
    let mut right = 0;
    for line in include_str!("fixtures/kept.jsonl").lines() {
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
                v["p"] = want["p"].clone();
                &v == want
            })
        {
            right += 1
        } else {
            let actual: Vec<_> = got
                .iter()
                .map(|r| {
                    let mut v = value(&r[0]);
                    v.as_object_mut().unwrap().remove("p");
                    v
                })
                .collect();
            assert_eq!(differences.remove(text), Some(json!(actual)), "{text}");
        }
    }
    // ARM rounds a little differently and reads one of these like the previous reader did.
    let spare = usize::from(cfg!(target_arch = "aarch64"));
    assert!(
        differences.len() <= spare,
        "Recheck the snapshot: {differences:?}"
    );
    println!("{right}/{total} match the previous reader");
    assert_eq!(total, 139);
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
        && !(tool == "add_task" && c.blank == Some(Blank::Date) && g.get("new_date").is_none())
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
        w.now = "2026-12-31T10:00:00".parse().unwrap();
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
        if !ok && std::env::var_os("LUMUS_COMMAND_SHOW").is_some() {
            let got: Vec<_> = r.iter().map(|x| value(&x[0])).collect();
            println!(
                "  - {label}: {text} [{}]\n    want {}\n    got  {}",
                row["open"],
                json!(g),
                json!(got)
            );
        }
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

fn card(v: &Value) -> Card {
    let get = |k: &str| v[k].as_str().filter(|s| !s.is_empty());
    let said = get("value").unwrap_or_default();
    let tool = match (v["tool"].as_str().unwrap(), said) {
        ("mark_done", "undone") => "mark_undone",
        ("set_theme", "dark") => "theme_dark",
        ("set_theme", _) => "theme_light",
        (tool, _) => tool,
    };
    let mut c = Card::new(Act::from_label(tool).unwrap_or(Act::Undo));
    c.targets = (v["targets"].as_array().into_iter().flatten())
        .map(|x| x.as_str().unwrap().to_owned())
        .collect();
    c.date = get("new_date").and_then(|s| s.parse().ok());
    c.time = get("new_time").and_then(|s| s.parse().ok());
    c.room = get("new_room").map(str::to_owned);
    c.lasting = get("scope") == Some("onward");
    c.text = get("title").map(str::to_owned);
    match c.act {
        Act::QuietHours => c.until = said.parse().ok(),
        Act::GetFiles => c.course = get("value").map(str::to_owned),
        Act::RemindBefore => {
            c.minutes = re!(r"^(\d+)([mhd])$").captures(said).map(|m| {
                let n: u32 = m[1].parse().unwrap();
                n * match &m[2] {
                    "d" => 1440,
                    "h" => 60,
                    _ => 1,
                }
            })
        }
        _ => {}
    }
    c.blank = match get("missing") {
        Some("target") => Some(Blank::Target),
        Some(_) => c.change_missing(),
        None => None,
    };
    c.p = 1.;
    c
}

fn score_replies(rows: &[Value], things: &[Thing]) {
    let mut w = world(things);
    w.now = "2026-12-31T10:00:00".parse().unwrap();
    let mut stats: Vec<(String, (usize, usize))> = vec![];
    let mut kept = 0;
    for row in rows {
        let (text, from) = (row["text"].as_str().unwrap(), card(&row["card"]));
        let got = refine(text, &from, &w);
        let want = row["want"].as_str().unwrap_or("change");
        let ok = match (&got, want) {
            (Reply::Accept, "accept") | (Reply::Dismiss, "dismiss") => true,
            (Reply::Nothing, "nothing") => true,
            (Reply::Change(c), "change") => {
                // Everything else must have stayed.
                let plain = |c: &Card| {
                    let mut v = value(c);
                    v["p"] = Value::Null;
                    v["new_room"] = json!(c.room.as_ref().map(|r| flat(r).replace(' ', "")));
                    v["title"] = json!(c.text.as_ref().map(|r| flat(r)));
                    v["targets"] = Value::Null;
                    v["missing"] = Value::Null;
                    v
                };
                let other = plain(c) == plain(&card(&row["want"]));
                let ok = other && same(c, &row["want"], &[]);
                kept += ok as usize;
                ok
            }
            _ => false,
        };
        if !ok && std::env::var_os("LUMUS_COMMAND_SHOW").is_some() {
            let got = match &got {
                Reply::Change(c) => value(c).to_string(),
                other => format!("{other:?}"),
            };
            println!(
                "  - {text}\n    card {}\n    want {}\n    got  {got}",
                row["card"], row["want"]
            );
        }
        let s = entry(&mut stats, want);
        s.0 += ok as usize;
        s.1 += 1;
    }
    println!("replies {stats:?}, changes with everything else kept {kept}");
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
    let _ = understand("mở lịch", &world(&[]));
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
        if rows.first().is_some_and(|r| r["want"].is_null()) {
            score(&rows, &things, &path.display().to_string())
        } else {
            score_replies(&rows, &things)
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
    card.room = Some("E207".into());
    card.p = 0.93;
    let wrong = std::cell::RefCell::new(vec![]);
    let check = |from: &Card, texts: &[&str], want: Reply| {
        for &s in texts {
            let got = refine(s, from, &w);
            if got != want {
                wrong
                    .borrow_mut()
                    .push(format!("{s}\n  got  {got:?}\n  want {want:?}"))
            }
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
            "ừ làm đi",
            "ok luôn nha",
            "chuẩn rồi đó",
            "đúng rồi, lưu đi",
            "ừ như vậy đi",
            "chốt luôn",
            "ừ dời đi",
            "ok lưu giùm mình",
            "chính xác",
            "có",
            "thế cũng được",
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
            "đừng làm",
            "dung lam",
            "dừng lại",
            "không làm nữa",
            "không được",
            "thôi khỏi nha",
            "để sau đi",
            "ok bỏ đi",
            "thôi mình không cần nữa",
            "khỏi lưu",
            "không đồng ý",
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
            "dung",
            "được không",
            "ừ thôi được",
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
            "thôi 3 giờ đi",
            "ừ nhưng mà 3 giờ nha",
            "sửa lại thành 3 giờ",
            "đổi thành 3h chiều đi",
        ],
        Reply::Change(changed),
    );
    let mut changed = card.clone();
    changed.room = Some("E204".into());
    check(
        &card,
        &["phòng E204", "phong e204", "E204", "à phòng E204 cơ"],
        Reply::Change(changed),
    );
    let mut changed = card.clone();
    changed.date = "2027-01-01".parse().ok();
    changed.time = "15:00".parse().ok();
    changed.room = Some("E204".into());
    check(
        &card,
        &[
            "thứ sáu 3 giờ phòng E204 nha",
            "thu sau 3h phong e204",
            "à phòng E204, chiều thứ sáu lúc 3 giờ cơ",
            "qua thứ sáu 3 giờ ở E204",
        ],
        Reply::Change(changed.clone()),
    );
    changed.time = "19:00".parse().ok();
    changed.room = card.room.clone();
    check(
        &card,
        &["tối thứ sáu 7 giờ", "tối thứ sáu, 7 giờ nha"],
        Reply::Change(changed.clone()),
    );
    changed.time = "07:00".parse().ok();
    changed.lasting = true;
    check(
        &card,
        &["thứ sáu tới 7 giờ, từ tuần này luôn"],
        Reply::Change(changed),
    );
    let mut quiet = Card::new(Act::QuietHours);
    quiet.time = "22:00".parse().ok();
    quiet.until = "07:00".parse().ok();
    let mut changed = quiet.clone();
    changed.time = "23:00".parse().ok();
    check(
        &quiet,
        &["11 giờ", "à 11h đêm cơ"],
        Reply::Change(changed.clone()),
    );
    changed.until = "06:00".parse().ok();
    check(
        &quiet,
        &["từ 11 giờ đến 6 giờ", "11h tới 6h sáng"],
        Reply::Change(changed.clone()),
    );
    changed.time = quiet.time;
    check(
        &quiet,
        &["đến 6 giờ sáng thôi", "tới 6h sáng cơ"],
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
            "nhắc trước 30 phút thôi",
            "30p là được",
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
        "hủy buổi thứ hai",
        "bật chế độ tối",
    ] {
        check(&card, &[s], understand(s, &w));
        check(&task, &[s], understand(s, &w));
        check(&reminder, &[s], understand(s, &w));
    }
    let wrong = wrong.into_inner();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn scrambled_input_never_panics() {
    let things = calendar(include_str!("fixtures/calendar.jsonl"));
    let w = world(&things);
    let parts: Vec<&str> = "dời|nghỉ|đổi|nhắc|xong|thêm|lab 05|cơ sở dữ liệu|csdl|thi|buổi|này|kia|đó|và|rồi|à|ừ|đừng|không|\
        sang|qua|từ|đến|trước|sau|thứ|thứ 2|thứ 8|t7|cn|tuần sau nữa|mai|mốt|tháng|ngày|đầu|cuối|30/2|31/12/9999|0/0|-1/-1|\
        1/1/0001|7h|25h|24:00|0h|7h60|12h rưỡi|kém 15|3 tiếng|99999999999 ngày|0 phút|phòng|E204|e.2.0.4|phòng 7h|sáng|tối|đêm|\
        ,|.|?|!|/|:|-|\"|🎓|👩‍🎓|\u{0301}|\u{200d}|\u{a0}|e\u{0323}\u{0302}|Đ|İ|ß|ﬁ|日本|\t|\n|１２|٣|½"
        .split('|')
        .map(|p| p.trim_matches(' '))
        .collect();
    let mut seed = 7u64;
    let mut next = |n: usize| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for _ in 0..400 {
        let mut s = String::new();
        for _ in 0..=next(9) {
            s += parts[next(parts.len())];
            s += ["", " ", " ", " "][next(4)];
        }
        let mut found = vec![Card::new(Act::MoveLesson)];
        found.extend(cards(understand(&s, &w)).into_iter().flatten());
        for c in &found {
            refine(&s, c, &w);
        }
    }
}

#[test]
fn a_time_is_no_name() {
    let w = world(&[]);
    let mut card = Card::new(Act::AddTask);
    card.text = Some("nộp đơn".into());
    card.date = "2027-01-04".parse().ok();
    card.time = "10:00".parse().ok();
    let name = |s: &str| match refine(s, &card, &w) {
        Reply::Change(c) => c.text.unwrap(),
        _ => "nộp đơn".into(),
    };
    // Said twice: the second time there is nothing new in it.
    for s in ["à 10h cơ", "a 10h co", "thứ hai nha"] {
        assert_eq!(name(s), "nộp đơn", "{s}");
    }
    assert_eq!(name("đóng tiền nhà"), "đóng tiền nhà");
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
fn spoken_rooms() {
    for (said, room) in [
        ("đổi qua phòng E bốn lẻ bốn", "e404"),
        ("phòng e hai trăm linh tư nha", "e204"),
        ("học ở C ba mươi hai", "c32"),
        ("phòng I bốn mươi hai", "i42"),
        ("F một trăm mười hai", "f112"),
    ] {
        let (words, _) = read::tokens(said);
        assert!(words.iter().any(|w| w == room), "{said}: {words:?}");
    }
    let (words, _) = read::tokens("dời à ba giờ hai mươi");
    assert!(words.contains(&"ba".into()), "{words:?}");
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

const LEFT_ALONE: &str = "đừng dời buổi Quang học nha
đừng đổi phòng Sinh thái học
khỏi dời Vi tích phân đâu
không cần nhắc trước bài lab 04 đâu
thôi khỏi, để nguyên vậy đi
chưa nghỉ Quang học đâu
ai bảo nghỉ Sinh thái học
Quang học thứ hai có nghỉ đâu
đâu có dời lịch thi Xử lý ảnh
đừng huỷ buổi Thống kê toán
đừng có mà xoá buổi Quang học
dời làm gì, cứ để vậy
nghỉ gì mà nghỉ
không đổi giờ Quang học nữa
đừng bật nền tối
khoi nhac bai lab 03
dung doi buoi quang hoc
dung huy tiet sinh thai
khong can doi lich thi dau
chua doi dau
đừng mở tin trường
không dời nữa, giữ nguyên nha
thầy không cho nghỉ Quang học
đừng thêm việc gì hết
Vi tích phân không nghỉ nha
ai kêu đổi phòng Sinh thái học vậy
khỏi đánh dấu xong lab 03
đừng đánh dấu xong bài lọc nhiễu ảnh nha
không có chuyện dời lịch thi đâu
đừng đặt nhắc gì cho đồ án
khỏi tải tài liệu Quang học
chẳng cần đổi gì đâu
đừng chuyển Thống kê toán qua thứ sáu
không phải dời gì hết
hong can nhac dau
ủa có ai nói nghỉ đâu
đừng sửa lịch của mình
thi cuối kỳ Quang học có dời đâu
khỏi mở phần nộp bài
lớp Sinh thái đâu có đổi phòng";

#[test]
fn refusals() {
    let mut things = calendar(include_str!("fixtures/calendar3.jsonl"));
    for x in &mut things {
        x.done = matches!(x.id.as_str(), "D:1" | "D:5")
    }
    let w = world(&things);
    let mut wrong = vec![];
    for s in LEFT_ALONE.lines() {
        let got = cards(understand(s, &w));
        if !got.is_empty() {
            wrong.push(format!("{s}: {}", value(&got[0][0])))
        }
    }
    // What is left to do beside or inside the refusal.
    let real = [
        ("đừng dời nữa, trả về như cũ", r#"{"tool":"undo"}"#),
        (
            "đừng nhắc sau 11 giờ đêm",
            r#"{"tool":"quiet_hours","new_time":"23:00"}"#,
        ),
        (
            "đừng quên nhắc mình trước lab 04 3 tiếng",
            r#"{"tool":"remind_before","targets":["D:4"],"value":"3h"}"#,
        ),
        (
            "khỏi học Quang học thứ hai",
            r#"{"tool":"cancel_lesson","targets":["L:qh:2027-01-04"]}"#,
        ),
        (
            "mai không học Xử lý ảnh",
            r#"{"tool":"cancel_lesson","targets":["L:xla:2027-01-01"]}"#,
        ),
        (
            "không phải đi học Sinh thái ngày mai",
            r#"{"tool":"cancel_lesson","targets":["L:sth:2027-01-01"]}"#,
        ),
        (
            "đừng dời Quang học, dời Sinh thái học qua thứ bảy tuần sau",
            r#"{"tool":"move_lesson","targets":["L:sth:2027-01-01","L:sth:2027-01-08"],"new_date":"2027-01-09"}"#,
        ),
        (
            "chưa nộp lab 03 đâu nha",
            r#"{"tool":"mark_done","targets":["D:1"],"value":"undone"}"#,
        ),
        (
            "bài lọc nhiễu ảnh chưa xong",
            r#"{"tool":"mark_done","targets":["D:6"],"value":"undone"}"#,
        ),
        (
            "đừng để sáng quá, bật nền tối đi",
            r#"{"tool":"set_theme","value":"dark"}"#,
        ),
        (
            "đừng báo gì sau 10 giờ tối",
            r#"{"tool":"quiet_hours","new_time":"22:00"}"#,
        ),
        (
            "dung nhac sau 11h dem",
            r#"{"tool":"quiet_hours","new_time":"23:00"}"#,
        ),
        (
            "mai khoi hoc xu ly anh",
            r#"{"tool":"cancel_lesson","targets":["L:xla:2027-01-01"]}"#,
        ),
        (
            "Quang học không học thứ hai mà học thứ tư",
            r#"{"tool":"move_lesson","targets":["L:qh:2027-01-04"],"new_date":"2027-01-06"}"#,
        ),
        (
            "dời Quang học qua thứ ba chứ không phải thứ tư",
            r#"{"tool":"move_lesson","targets":["L:qh:2027-01-04"],"new_date":"2027-01-05"}"#,
        ),
        (
            "Thống kê toán không nghỉ mà chuyển qua thứ sáu",
            r#"{"tool":"move_lesson","targets":["L:tkt:2027-01-06"],"new_date":"2027-01-01"}"#,
        ),
        ("đừng quên thêm việc mua vé xe", r#"{"tool":"add_task"}"#),
        (
            "không có lớp Sinh thái ngày mai",
            r#"{"tool":"cancel_lesson","targets":["L:sth:2027-01-01"]}"#,
        ),
        (
            "đừng đổi giờ, chỉ đổi phòng Quang học sang F201",
            r#"{"tool":"move_lesson","targets":["L:qh:2027-01-04"],"new_room":"F201"}"#,
        ),
        (
            "cô cho nghỉ Quang học thứ hai, khỏi lên lớp",
            r#"{"tool":"cancel_lesson","targets":["L:qh:2027-01-04"]}"#,
        ),
        (
            "chưa làm xong lab 04, bỏ đánh dấu đi",
            r#"{"tool":"mark_done","targets":["D:4"],"value":"undone"}"#,
        ),
        ("thôi đừng, trả lại như cũ đi", r#"{"tool":"undo"}"#),
        (
            "không kịp nộp lab 04, nhắc mình trước 5 tiếng",
            r#"{"tool":"remind_before","targets":["D:4"],"value":"5h"}"#,
        ),
        (
            "đừng dời Quang học qua thứ năm, qua thứ sáu đi",
            r#"{"tool":"move_lesson","targets":["L:qh:2027-01-04"],"new_date":"2027-01-01"}"#,
        ),
        (
            "khỏi mở lịch, mở deadline đi",
            r#"{"tool":"open_screen","value":"deadlines"}"#,
        ),
        (
            "Thống kê toán khỏi học thứ tư",
            r#"{"tool":"cancel_lesson","targets":["L:tkt:2027-01-06"]}"#,
        ),
        (
            "dung quen nhac minh nop lab 03 truoc 2 tieng",
            r#"{"tool":"remind_before","targets":["D:1"],"value":"2h"}"#,
        ),
        (
            "không cần tới lớp Kỹ năng thuyết trình thứ bảy này",
            r#"{"tool":"cancel_lesson","targets":["L:ktt:2027-01-02"]}"#,
        ),
        (
            "đừng làm phiền mình từ 11 giờ tới 6 giờ sáng",
            r#"{"tool":"quiet_hours","new_time":"23:00","value":"06:00"}"#,
        ),
        (
            "thứ hai này không có tiết Quang học",
            r#"{"tool":"cancel_lesson","targets":["L:qh:2027-01-04"]}"#,
        ),
        (
            "đừng nhắc trước 1 tiếng, nhắc trước 3 tiếng bài lab 04",
            r#"{"tool":"remind_before","targets":["D:4"],"value":"3h"}"#,
        ),
        (
            "thi cuối kỳ Quang học không thi ngày 26 nữa mà dời qua 28/1",
            r#"{"tool":"change_exam","targets":["X:qh:ck"],"new_date":"2027-01-28"}"#,
        ),
        (
            "tắt thông báo sau 11 giờ đêm",
            r#"{"tool":"quiet_hours","new_time":"23:00"}"#,
        ),
        (
            "không thích nền tối nữa, chuyển nền sáng",
            r#"{"tool":"set_theme","value":"light"}"#,
        ),
        (
            "mai không phải học Xử lý ảnh, thầy bận",
            r#"{"tool":"cancel_lesson","targets":["L:xla:2027-01-01"]}"#,
        ),
        ("đừng xoá, hoàn tác đi", r#"{"tool":"undo"}"#),
        (
            "mình chưa nộp báo cáo rừng ngập mặn",
            r#"{"tool":"mark_done","targets":["D:5"],"value":"undone"}"#,
        ),
        (
            "không nhớ lịch thi, mở lịch thi đi",
            r#"{"tool":"open_screen","value":"exams"}"#,
        ),
        (
            "mai khỏi lên lớp xử lý ảnh",
            r#"{"tool":"cancel_lesson","targets":["L:xla:2027-01-01"]}"#,
        ),
        (
            "không dời Sinh thái học nữa, dời Quang học qua thứ sáu",
            r#"{"tool":"move_lesson","targets":["L:qh:2027-01-04"],"new_date":"2027-01-01"}"#,
        ),
    ];
    assert_eq!((LEFT_ALONE.lines().count(), real.len()), (40, 40));
    for (s, want) in real {
        let got = cards(understand(s, &w));
        let want: Value = serde_json::from_str(want).unwrap();
        if got.len() != 1 || !same(&got[0][0], &want, &got[0]) {
            let got: Vec<_> = got.iter().map(|r| value(&r[0])).collect();
            wrong.push(format!("{s}: {}", json!(got)))
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

// A reminder without "how long before" asks for it.
#[test]
fn reminder_without_time() {
    let things = calendar(include_str!("fixtures/calendar3.jsonl"));
    let w = world(&things);
    for (s, id) in [
        ("nhắc mình trước lab 04", "D:4"),
        ("nhắc tôi nộp báo cáo rừng ngập mặn", "D:5"),
        ("nhac minh truoc lab 03", "D:1"),
        ("nhớ nhắc mình đồ án bệnh viện nha", "D:3"),
    ] {
        let got = cards(understand(s, &w));
        let c = &got[0][0];
        assert_eq!(
            (c.act, c.blank),
            (Act::RemindBefore, Some(Blank::Time)),
            "{s}"
        );
        assert_eq!(c.targets, [id], "{s}");
    }
}

const COURSES: &str = "Giải tích 1B|Giải tích 2A|Đại số tuyến tính|Đại số B1|Vi tích phân 2B|Xác suất thống kê B|Toán rời rạc|Lý thuyết đồ thị|Phương pháp tính|Giải tích hàm|Vật lý đại cương 1|Thực hành Vật lý đại cương|Cơ học lượng tử|Điện từ học|Nhiệt động lực học|Quang học ứng dụng|Hoá đại cương 1|Hoá hữu cơ 2|Hoá phân tích|Hoá lý 1|Thực hành Hoá vô cơ|Sinh học đại cương 1|Sinh học tế bào|Di truyền học|Vi sinh học|Thực vật học|Sinh lý động vật|Địa chất đại cương|Khoáng vật học|Trắc địa đại cương|Hải dương học đại cương|Khí tượng học|Khoa học môi trường đại cương|Độc học môi trường|Khoa học vật liệu đại cương|Vật liệu nano|Điện tử tương tự|Điện tử số|Xử lý tín hiệu số|Mạch điện|Nhập môn lập trình|Kỹ thuật lập trình|Cấu trúc dữ liệu và giải thuật|Phương pháp lập trình hướng đối tượng|Cơ sở dữ liệu|Hệ điều hành|Mạng máy tính|Kiến trúc máy tính và hợp ngữ|Nhập môn công nghệ phần mềm|Cơ sở trí tuệ nhân tạo|Học máy|Thị giác máy tính|An toàn và bảo mật máy tính|Triết học Mác - Lênin|Kinh tế chính trị Mác - Lênin|Chủ nghĩa xã hội khoa học|Tư tưởng Hồ Chí Minh|Lịch sử Đảng Cộng sản Việt Nam|Pháp luật đại cương|Anh văn 1|Anh văn 4|Tin học cơ sở|Thể dục 1|Bóng chuyền|Giáo dục quốc phòng - An ninh|Tâm lý học đại cương|Kỹ năng mềm|Kinh tế đại cương|Tổ chức công việc theo khoa học và nhân bản|Seminar khoa học";
const TITLES: &str = "Bài tập 3|Bài tập tuần 7|Lab 05: Cây tìm kiếm nhị phân|Lab 1|Quiz tuần 7|Quiz 2|Nộp báo cáo giữa kỳ|Mở rộng đồ thị|Tìm hiểu mạng nơ-ron|Đồ án cuối kỳ|Assignment 4 - Sorting|Homework 6|BTVN chương 2|Bài tập nhóm lần 2|Báo cáo thực hành số 3|Tiểu luận triết học|Nộp file nhóm|Đăng ký đề tài|Bài thu hoạch|Project milestone 1|Thảo luận: đạo đức nghề nghiệp|Kiểm tra trắc nghiệm chương 1|Bài 5.2 trang 40|Case study Vinamilk|Bài tập ngày 5/1|Bài kiểm tra 15 phút|Lab 3 (hạn mới)|Phiếu khảo sát môn học|Nộp ảnh thí nghiệm|Bài viết phản biện|Review paper CNN|Proposal|Final report|Mini test 3|Bài tập lớn OOP|Vẽ sơ đồ ERD|Thêm chỉ mục cho CSDL|Đổi cơ số|Chuyển động thẳng đều|Tóm tắt chương 4";

// The two sentences the empty chat offers are filled with whatever the student has.
#[test]
fn examples() {
    let other = calendar(include_str!("fixtures/calendar3.jsonl"));
    let mut wrong = vec![];
    for name in COURSES.split('|') {
        let mut things = other.clone();
        things.push(lesson("mine", name, "2027-01-05"));
        let got = cards(understand(
            &format!("Dời {name} sang thứ sáu"),
            &world(&things),
        ));
        let ok = got.len() == 1
            && (got[0][0].act, got[0][0].date) == (Act::MoveLesson, "2027-01-01".parse().ok())
            && got[0][0].targets == ["mine"]
            && got[0][0].time.is_none();
        if !ok {
            let got: Vec<_> = got.iter().map(|r| value(&r[0])).collect();
            wrong.push(format!("{name}: {}", json!(got)))
        }
    }
    for title in TITLES.split('|') {
        let mut things = other.clone();
        things.push(Thing {
            id: "mine".into(),
            kind: Kind::Deadline,
            name: title.into(),
            ..lesson("", "Cơ học lượng tử", "2027-01-06")
        });
        let got = cards(understand(
            &format!("Nhắc mình trước {title} 3 giờ"),
            &world(&things),
        ));
        let ok = got.len() == 1
            && (got[0][0].act, got[0][0].minutes) == (Act::RemindBefore, Some(180))
            && got[0][0].targets == ["mine"];
        if !ok {
            let got: Vec<_> = got.iter().map(|r| value(&r[0])).collect();
            wrong.push(format!("{title}: {}", json!(got)))
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn two_requests() {
    let mut things = vec![
        lesson("toan", "Toán cao cấp", "2027-01-04"),
        lesson("ly", "Vật lý đại cương", "2027-01-05"),
        lesson("hoa", "Hoá hữu cơ", "2027-01-06"),
    ];
    for (id, name) in [("lab4", "Lab 4: Con trỏ"), ("lab5", "Lab 5: Danh sách")] {
        let task = Thing {
            id: id.into(),
            name: name.into(),
            kind: Kind::Deadline,
            ..lesson(id, "Lập trình", "2027-01-08")
        };
        things.push(task)
    }
    let w = world(&things);
    let read = |text: &str| -> Vec<String> {
        (cards(understand(text, &w)).iter())
            .map(|c| {
                let c = &c[0];
                let day = c
                    .date
                    .map_or(String::new(), |d| d.format(" %d/%m").to_string());
                let time = c
                    .time
                    .map_or(String::new(), |t| t.format(" %H:%M").to_string());
                let more = c
                    .room
                    .iter()
                    .chain(&c.text)
                    .map(|s| format!(" {s}"))
                    .collect::<String>();
                let before = c.minutes.map_or(String::new(), |m| format!(" {m}p"));
                format!(
                    "{:?} {}{day}{time}{before}{more}",
                    c.act,
                    c.targets.join(" ")
                )
                .replace("  ", " ")
            })
            .collect()
    };
    for (text, want) in [
        (
            "đổi phòng toán với lý qua E201 nha",
            vec!["MoveLesson toan E201", "MoveLesson ly E201"],
        ),
        (
            "nghỉ toán và hoá tuần sau",
            vec!["CancelLesson toan", "CancelLesson hoa"],
        ),
        (
            "tick lab 4 với lab 5 giùm",
            vec!["MarkDone lab4", "MarkDone lab5"],
        ),
        (
            "dời toán qua thứ năm tuần sau rồi nhắc trước 1 tiếng",
            vec!["MoveLesson toan 07/01", "RemindBefore toan 60p"],
        ),
        (
            "huỷ buổi toán, thay vào đó ghi 8h tự học",
            vec!["CancelLesson toan", "AddTask 04/01 08:00 tự học"],
        ),
        (
            "mai 9h họp nhóm với 15h đi khám răng, thêm vào lịch",
            vec![
                "AddTask 01/01 09:00 họp nhóm",
                "AddTask 01/01 15:00 đi khám răng",
            ],
        ),
        // One request, whatever joins its parts.
        (
            "lớp toán đổi phòng E201 rồi, cập nhật với",
            vec!["MoveLesson toan E201"],
        ),
        (
            "mình làm xong lab 4 rồi, mở chỗ nộp giùm",
            vec!["OpenSubmit lab4"],
        ),
    ] {
        assert_eq!(read(text), want, "{text}");
    }
}

// Room codes with a dash, the student's own tasks, and many things or requests in one sentence.
#[test]
fn own_tasks_and_many_things() {
    let task = |id: &str, name: &str, date: &str| Thing {
        name: name.into(),
        kind: Kind::Task,
        ..lesson(id, "", date)
    };
    let things = [
        lesson("toan", "Toán cao cấp", "2027-01-01"),
        lesson("ly", "Vật lý đại cương", "2027-01-01"),
        lesson("hoa", "Hoá hữu cơ", "2027-01-01"),
        lesson("ly2", "Vật lý đại cương", "2027-01-08"),
        task("cho", "Đi chợ", "2027-01-02"),
        task("rang", "Khám răng", "2027-01-03"),
    ];
    let w = world(&things);
    let read = |text: &str| -> Vec<Card> {
        (cards(understand(text, &w)).into_iter())
            .map(|mut c| c.remove(0))
            .collect()
    };
    let one = |text: &str| {
        let mut list = read(text);
        assert_eq!(list.len(), 1, "{text}");
        list.remove(0)
    };
    let c = one("đổi phòng toán ngày mai qua B1-305");
    assert_eq!(c.room.as_deref(), Some("B1-305"));
    let all = cards(understand("doi phong toan mai qua B1-305", &w)).concat();
    assert!(all.iter().all(|c| c.act != Act::SetDue || c.room.is_none()));
    for text in [
        "xoá việc đi chợ",
        "huỷ cái khám răng đi",
        "bỏ việc đi chợ giúp mình",
    ] {
        assert_eq!(one(text).act, Act::Delete, "{text}");
    }
    assert_eq!(one("đi chợ xong rồi").act, Act::MarkDone);
    // Nothing like it is there: never a new task or another screen.
    for text in ["xoá việc đi siêu thị", "huỷ việc mua ghế"] {
        assert!(
            read(text)
                .iter()
                .all(|c| c.act == Act::Delete && c.blank.is_some()),
            "{text}"
        );
    }
    let c = one("them viec di sieu thi toi mai 8h nhac truoc 1 tieng");
    assert_eq!(
        (c.act, c.text.as_deref(), c.minutes),
        (Act::AddTask, Some("di sieu thi"), Some(60))
    );
    let c = one("mai nghỉ hết các lớp trừ lý");
    assert_eq!(
        (c.act, c.targets),
        (Act::CancelLesson, vec!["toan".into(), "hoa".into()])
    );
    // Leaving out something that is not there is not understood.
    assert!(
        read("mai nghỉ hết các lớp trừ xyz")
            .iter()
            .all(|c| c.p < 0.8 || c.targets.len() < 3)
    );
    let acts: Vec<_> = (read("mai nghỉ toán, xoá việc đi chợ rồi nhắc khám răng trước 1 tiếng")
        .iter())
    .map(|c| (c.act, c.targets.join(" ")))
    .collect();
    let want = [
        (Act::CancelLesson, "toan"),
        (Act::Delete, "cho"),
        (Act::RemindBefore, "rang"),
    ];
    assert_eq!(acts, want.map(|(a, t)| (a, t.to_owned())));
}

// Only the calendar and the request cross this boundary. Scoring stays outside Rust.
#[test]
#[ignore = "synthetic JSONL input from scripts/command/compare_e5.py"]
fn compare_e5() {
    use std::io::BufRead;
    fn rss() -> Option<u64> {
        let s = std::fs::read_to_string("/proc/self/status").ok()?;
        s.lines()
            .find_map(|line| line.strip_prefix("VmRSS:"))?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    }
    for line in std::io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let now = row["now"].as_str().unwrap().parse().unwrap();
        let mut things = calendar(row["calendar"].as_str().unwrap());
        things.retain(|t| {
            !matches!(t.kind, Kind::Lesson | Kind::Exam)
                || t.date.and_time(t.end.or(t.start).unwrap()) > now
        });
        let mut courses: Vec<_> = things
            .iter()
            .map(|t| t.course.clone())
            .filter(|s| !s.is_empty())
            .collect();
        courses.sort();
        courses.dedup();
        let w = World {
            now,
            courses: &courses,
            ..world(&things)
        };
        let before = rss();
        let start = std::time::Instant::now();
        let ways: Vec<Vec<Card>> = match understand(row["text"].as_str().unwrap(), &w) {
            Reply::Ways(v) => v.into_iter().map(|w| w.cards).collect(),
            Reply::Cards(v) => vec![v.into_iter().map(|mut g| g.remove(0)).collect()],
            Reply::Nothing => vec![vec![]],
            Reply::Problem("Chưa đọc được câu lệnh. Lịch của bạn vẫn giữ nguyên.") =>
            {
                panic!("reader unavailable")
            }
            Reply::Problem(_) => vec![],
            _ => panic!("unexpected follow-up"),
        };
        let us = start.elapsed().as_micros();
        let after = rss();
        let raw = e5::top_effects(row["text"].as_str().unwrap(), &w);
        println!(
            "RESULT {}",
            json!({"ways":ways, "us":us,"before":before,"after":after,"raw":raw})
        );
    }
}

fn first(text: &str, w: &World) -> Vec<Value> {
    cards(understand(text, w))
        .iter()
        .map(|c| value(&c[0]))
        .collect()
}

#[test]
fn this_one_is_what_is_on_screen() {
    let mut things = vec![
        lesson("l:a|1", "Giải tích số", "2026-12-31"),
        lesson("l:a|2", "Giải tích số", "2027-01-07"),
        lesson("l:b|1", "Mạng máy tính", "2027-01-04"),
    ];
    let work = |id: &str, name: &str| Thing {
        kind: Kind::Deadline,
        name: name.into(),
        ..lesson(id, "Mạng máy tính", "2027-01-05")
    };
    things.push(work("d:1", "Báo cáo Wireshark"));
    things.push(work("d:2", "Lab 5"));
    let mut w = world(&things);
    w.now = "2026-12-31T07:00:00".parse().unwrap();
    w.open = Some("l:a|2");
    for (text, tool) in [
        ("huỷ buổi này", "cancel_lesson"),
        ("huy buoi nay", "cancel_lesson"),
        ("cho buổi này nghỉ", "cancel_lesson"),
        ("xoá buổi này đi", "cancel_lesson"),
        ("đổi buổi này sang phòng E301", "move_lesson"),
        ("doi buoi nay sang phong e301", "move_lesson"),
        ("doi buoi nay sang 9h", "move_lesson"),
        // The two the Android chat offers for a lesson.
        ("Cho buổi này nghỉ", "cancel_lesson"),
        ("Dời buổi này sang thứ sáu", "move_lesson"),
    ] {
        let got = first(text, &w);
        assert!(
            got.len() == 1 && got[0]["tool"] == tool && got[0]["targets"] == json!(["l:a|2"]),
            "{text}: {got:?}"
        );
    }
    // Naming something else is about that, whatever is open.
    let got = first("huỷ buổi mạng máy tính", &w);
    assert_eq!(got[0]["targets"], json!(["l:b|1"]));
    // "Bài này" is not a lesson.
    let got = first("đánh dấu xong bài này", &w);
    assert!(
        got.iter().all(|c| c["targets"] != json!(["l:a|2"])),
        "{got:?}"
    );
    let exam = [
        Thing {
            kind: Kind::Exam,
            ..lesson("x:1", "Giải tích số", "2027-01-12")
        },
        Thing {
            kind: Kind::Exam,
            ..lesson("x:2", "Mạng máy tính", "2027-01-14")
        },
    ];
    let mut e = world(&exam);
    e.open = Some("x:2");
    let got = first("Nhắc mình trước ca thi này 2 giờ", &e);
    assert!(
        got.len() == 1 && got[0]["tool"] == "remind_before" && got[0]["targets"] == json!(["x:2"]),
        "{got:?}"
    );
    w.open = Some("d:2");
    for (text, tool) in [
        ("cái này hoàn thành rồi", "mark_done"),
        ("bỏ dấu xong của bài này", "mark_done"),
        ("bo dau hoan thanh cua bai nay", "mark_done"),
        ("mở chỗ nộp cái này", "open_submit"),
        // The two the Android chat offers for a deadline.
        ("Nhắc mình trước bài này 3 giờ", "remind_before"),
        ("Đánh dấu xong bài này", "mark_done"),
    ] {
        let got = first(text, &w);
        assert!(
            got.len() == 1 && got[0]["tool"] == tool && got[0]["targets"] == json!(["d:2"]),
            "{text}: {got:?}"
        );
    }
}

#[test]
fn only_what_is_said_last_counts() {
    let things = [
        lesson("l:a", "Giải tích số", "2027-01-04"),
        lesson("l:b", "Mạng máy tính", "2027-01-05"),
    ];
    let w = world(&things);
    for text in [
        "huỷ buổi giải tích số, à nhầm, huỷ buổi mạng máy tính",
        "huy lop giai tich so, nham, mang may tinh",
    ] {
        let got = first(text, &w);
        assert!(
            got.len() == 1 && got[0]["targets"] == json!(["l:b"]),
            "{text}: {got:?}"
        );
    }
    let got = first("nhắc trước buổi mạng máy tính 1 tiếng, à thôi 2 tiếng", &w);
    assert!(got.len() == 1 && got[0]["value"] == "2h", "{got:?}");
    let got = first(
        "dời lớp mạng máy tính lên 13h, mình nhớ sai rồi, 14h mới đúng",
        &w,
    );
    assert!(got.len() == 1 && got[0]["new_time"] == "14:00", "{got:?}");
    // Two requests stay two.
    assert_eq!(
        first("huỷ buổi giải tích số và buổi mạng máy tính", &w).len(),
        2
    );
}

#[test]
fn a_polite_question_is_a_request() {
    let things = [lesson("l:b", "Mạng máy tính", "2027-01-05")];
    let w = world(&things);
    for text in [
        "dời lớp mạng máy tính qua 14h giúp mình được không?",
        "bạn dời lớp mạng máy tính sang 14h được chứ?",
        "doi lop mang may tinh qua 14h dc k",
    ] {
        let got = first(text, &w);
        assert!(
            got.len() == 1 && got[0]["new_time"] == "14:00",
            "{text}: {got:?}"
        );
    }
    // There is no card before an undo.
    for text in [
        "hoàn tác được không?",
        "lớp mạng máy tính dời qua 14h rồi hả?",
    ] {
        assert_eq!(understand(text, &w), Reply::Nothing, "{text}");
    }
}

#[test]
fn asking_about_a_change_is_not_asking_for_it() {
    use super::e5::only_asks;
    for text in [
        "lớp mạng có dời sang E405 không nhỉ",
        "lop dai so tuan sau co doi sang thu 5 khong",
        "thứ bảy off hết hả",
        "nếu mình nghỉ buổi hôm nay thì còn được nghỉ mấy buổi nữa",
        "cho mình hỏi lớp mạng đổi phòng nào vậy",
        "bài này qua hạn rồi thì còn mở trang nộp được không?",
        "lich thi mang doi qua chieu roi ha",
    ] {
        assert!(only_asks(text), "{text}");
    }
    for text in [
        "dời lớp mạng qua 3h được không",
        "có thể huỷ giúp mình buổi mai không",
        "doi lop mang qua 3h dc k",
        "dời Toán qua 3h, có trùng lịch không",
        "nhắc mình hỏi thầy có nghỉ không",
        "cô dời lớp mạng qua thứ năm",
        "đổi buổi mạng qua phòng nào cũng được, E301 đi",
        "nếu mai nghỉ thì nhắc mình trước 1 tiếng nhé",
    ] {
        assert!(!only_asks(text), "{text}");
    }
}

#[test]
fn a_question_is_answered_not_carried_out() {
    let things = calendar(include_str!("fixtures/calendar.jsonl"));
    let mut w = world(&things);
    for text in [
        "buổi nào bị nghỉ tuần này",
        "môn nào đổi phòng",
        "mai được nghỉ à",
        "mai nghi ha",
        "cách đổi nền tối",
        "làm sao để thêm việc",
        "nghỉ mấy buổi thì bị cấm thi",
        "dời qua thứ sáu có bị trùng lịch không",
        "nhắc trước mấy tiếng vậy",
        // Answered in the chat, without going to another page.
        "lịch thi",
        "deadline tuần này",
        "tin học phí",
        "có thông báo gì mới từ trường",
        // Neither what to change nor to change it.
        "giờ thi giải tích",
        "phòng học giải tích",
    ] {
        assert_eq!(understand(text, &w), Reply::Nothing, "{text}");
    }
    // With a card open these are no answer to it, and no name for a new task.
    let mut task = Card::new(Act::AddTask);
    task.text = Some("Mua sách".into());
    for text in ["mai học gì", "tuần này còn bài nào chưa nộp"] {
        assert_eq!(refine(text, &task, &w), Reply::Nothing, "{text}");
    }
    w.open = Some("L:gt2:2026-12-31");
    assert_eq!(understand("buổi này ai dạy", &w), Reply::Nothing);
    for text in [
        "buổi này nghỉ nha",
        "mở lịch thi",
        "chuyển nền tối",
        "thêm việc mua sách tối mai 8h được không",
        "tài liệu môn giải tích",
    ] {
        assert!(!cards(understand(text, &w)).is_empty(), "{text}");
    }
}
