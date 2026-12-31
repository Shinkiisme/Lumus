// Synthetic calendars only. Replay each choice on a fresh copy, through the
// same previews and checked edits as the apps. Never call Book::write.
use super::*;
use serde_json::{Value, json};
use std::io::BufRead;

type Keys = BTreeMap<String, String>;

fn fixture(row: &Value) -> (Book, Keys) {
    let mut b = book();
    b.now = row["now"].as_str().unwrap().parse().unwrap();
    let mut class = b.classes.pop().unwrap();
    let mut item = b.items.pop().unwrap();
    let mut exam = b.exams.forum.pop().unwrap().1;
    b.exams = exams::State::default();
    b.tasks.clear();
    let mut ids = Keys::new();
    for (index, line) in row["calendar"].as_str().unwrap().lines().enumerate() {
        let v: Value = serde_json::from_str(line).unwrap();
        let get = |k: &str| v[k].as_str().unwrap_or_default();
        let date = day(get("date"));
        let time = get("start").parse().unwrap_or(hour(23, 59));
        let due = date.and_time(time);
        let done = v["done"].as_bool().unwrap_or(false);
        let number = index as u64 + 1;
        let key = match get("kind") {
            "lesson" => {
                class.name = get("course").into();
                class.code = format!("L{number}");
                class.room = get("room").into();
                class.from = date;
                class.until = date;
                class.day = date.weekday().num_days_from_monday();
                class.start = time;
                class.end = get("end").parse().unwrap();
                b.classes.push(class.clone());
                format!(
                    "l:{}",
                    b.lessons(date)
                        .into_iter()
                        .find(|l| l.code == class.code)
                        .unwrap()
                        .id
                )
            }
            "exam" => {
                exam.name = get("course").into();
                exam.code = format!("X{number}");
                exam.room = get("room").into();
                exam.at = due;
                b.exams.forum.push((get("name").into(), exam.clone()));
                format!("x:forum-{}-{}", exam.code, due.format("%Y%m%d%H%M"))
            }
            "deadline" => {
                item.id = number;
                item.title = get("title").into();
                item.course = get("course").into();
                item.due = due;
                item.status = if done {
                    Status::Submitted
                } else {
                    Status::Open
                };
                b.items.push(item.clone());
                item.completion_key()
            }
            "task" => {
                let entry = Entry::new(get("title"), get("course"), due);
                let mut data = json!(entry);
                data["id"] = json!(number);
                data["done"] = json!(done);
                b.tasks.push(serde_json::from_value(data).unwrap());
                format!("d:personal:{number}")
            }
            _ => panic!("unknown calendar row"),
        };
        assert!(ids.insert(key, get("id").into()).is_none());
    }
    b.exams.merge_portal();
    assert!(b.things().iter().all(|thing| ids.contains_key(&thing.id)));
    (b, ids)
}

fn changes(old: &Book, new: &Book, ids: &Keys) -> Vec<Value> {
    let mut result = Vec::new();
    for (key, id) in ids {
        let Some(a) = old.form(key) else { continue };
        let Some(b) = new.form(key) else {
            result.push(if a.kind == Kind::Task {
                json!({"id":id,"delete":true})
            } else {
                json!({"other":"missing"})
            });
            continue;
        };
        let mut diff = json!({});
        if a.day != b.day {
            diff["date"] = json!(b.day);
        }
        if a.start != b.start {
            diff["time"] = json!(b.start.map(form::hm));
        }
        if a.room != b.room {
            diff["room"] = json!(b.room);
        }
        if a.off != b.off {
            diff["off"] = json!(b.off);
        }
        if a.before != b.before {
            diff["remind"] = json!(b.before);
        }
        if Baseline::done(old, key) != Baseline::done(new, key) {
            diff["done"] = json!(Baseline::done(new, key));
        }
        if diff != json!({}) {
            diff["id"] = json!(id);
            result.push(diff);
        }
    }
    for task in &new.tasks {
        let key = format!("d:personal:{}", task.id());
        if !ids.contains_key(&key) {
            let f = new.form(&key).unwrap();
            result.push(json!({"new":{"title":f.name,"date":f.day,"time":f.start.map(form::hm),"remind":f.before}}));
        }
    }
    if old.prefs != new.prefs {
        result.push(json!({"other":"preferences"}));
    }
    result
}

fn simulate(mut t: Talk, mut answer: Answer, original: &Book, ids: &Keys) -> Vec<Value> {
    let mut b = original.clone();
    let mut extra = vec![];
    loop {
        match answer {
            Answer::Question | Answer::Closed => break,
            Answer::Look(view) if !view.question.is_empty() => {
                extra.push(json!({"ask":match view.question {
                    "Việc gì?" => "what",
                    "Hạn lúc nào?" => "day",
                    "Đổi sang lúc nào?" | "Nhắc trước bao lâu?" => "time",
                    _ => "target",
                }}));
                break;
            }
            Answer::Look(view) if !view.edits.is_empty() => {
                if b.apply_checked(t.before.as_ref().unwrap(), &view.edits)
                    .is_err()
                {
                    extra.push(json!({"other":"invalid"}));
                    break;
                }
                t.agreed();
                answer = t.show(&b);
            }
            _ => {
                extra.push(json!({"other":"unsupported"}));
                break;
            }
        }
    }
    extra.extend(changes(original, &b, ids));
    extra
}

#[test]
#[ignore = "synthetic JSONL from compare_e5.py --book"]
fn compare_book() {
    for line in std::io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let (b, ids) = fixture(&row);
        let mut t = Talk::default();
        let answer = t.say(row["text"].as_str().unwrap(), &b, None);
        let ways = match answer {
            Answer::Look(v) if v.unsure() => (0..v.choices.len())
                .map(|i| {
                    let mut turn = t.clone();
                    let a = turn.pick(i, &b);
                    simulate(turn, a, &b, &ids)
                })
                .collect(),
            Answer::Problem("Chưa đọc được câu lệnh. Lịch của bạn vẫn giữ nguyên.") =>
            {
                panic!("reader unavailable")
            }
            Answer::Problem(_) => vec![],
            a => vec![simulate(t, a, &b, &ids)],
        };
        println!("RESULT {}", json!({"effects":ways}));
    }
}

#[test]
fn simulated_confirmation_measures_the_saved_effect() {
    let mut b = book();
    let id = id(&b, Kind::Task);
    let ids = Keys::from([(id.clone(), "fixture".into())]);
    b.items.clear();
    let mut t = Talk::default();
    let a = t.hear(Reply::Cards(vec![vec![card(Act::Delete, &id)]]), &b);
    assert_eq!(
        simulate(t, a, &b, &ids),
        [json!({"id":"fixture","delete":true})]
    );
    assert_eq!(b.tasks.len(), 1);
}
