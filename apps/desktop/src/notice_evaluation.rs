use super::*;
use crate::{alerts, intelligence, reminders::grouping::Index};
use serde_json::{Value, json};
use std::{cell::RefCell, env, io::Write, path::PathBuf};

thread_local! {
    static CACHE: RefCell<Option<HashMap<String, String>>> = const { RefCell::new(None) };
}

pub(super) fn response(url: &str, limit: usize) -> Option<Option<(u16, String)>> {
    CACHE.with_borrow(|cache| {
        cache
            .as_ref()
            .map(|c| decode_response_body(c.get(url)?.as_bytes(), false, limit).map(|s| (200, s)))
    })
}

#[test]
#[ignore = "requires an isolated data directory, publication clock and public feed fixtures"]
fn replay_public_posts() {
    let input = PathBuf::from(env::var_os("NOTICE_REPLAY").unwrap());
    let clock = PathBuf::from(env::var_os("REPLAY_CLOCK").unwrap());
    let dir = platform::data_dir();
    assert!(dir.starts_with(clock.parent().unwrap()) && !dir.exists());
    fs::create_dir_all(&dir).unwrap();
    let data: Value = serde_json::from_slice(&fs::read(input).unwrap()).unwrap();
    let mut output = fs::File::create_new(dir.join("results.jsonl")).unwrap();
    let studies = Studies::saved();
    assert!(studies.faculty.is_some());
    let year = data["year"].as_i64().unwrap() as i32;
    fs::write(intake_path(), year.to_string()).unwrap();
    let classes: Vec<portal::Class> = serde_json::from_value(data["classes"].clone()).unwrap();
    let mut prefs = alerts::Preferences::default();
    prefs.preset(alerts::Mode::Full);
    prefs.flags.remove(&alerts::Flag::AllStudents);
    let enabled = data["enabled"].as_bool().unwrap();
    intelligence::set_edge_ai_enabled(enabled);
    assert_eq!(intelligence::notices_enabled(), enabled);
    let feeds = specs_for(&studies);
    let specs: Vec<_> = crate::FACULTIES
        .iter()
        .flat_map(|&faculty| {
            [STANDARD, ENGLISH].into_iter().flat_map(move |program| {
                specs_for(&Studies {
                    faculty: Some(faculty),
                    program: Some(program),
                    major: None,
                })
            })
        })
        .collect();
    let mut scanned = Default::default();
    let mut changes = vec![];
    let mut index = Index::default();
    let mut previous = HashMap::new();
    for pass in 1..=2 {
        for row in data["rows"].as_array().unwrap() {
            assert_ne!(row["split"], "holdout");
            fs::write(&clock, row["epoch"].to_string()).unwrap();
            let now = Local::now();
            assert_eq!(now.timestamp(), row["epoch"].as_i64().unwrap());
            let spec = *specs.iter().find(|s| s.url == row["feed"]).unwrap();
            CACHE.set(Some(serde_json::from_value(row["cache"].clone()).unwrap()));
            let (items, _) = fetch_spec_cursor(spec, &SourceCursor::Initial).unwrap();
            let (mut post, dated) = items
                .into_iter()
                .find(|(p, _)| p.link == row["link"])
                .unwrap_or_else(|| panic!("missing post {}", row["id"]));
            enrich_one(&mut post, dated, &[], now.timestamp());
            assert_eq!(post.date, now.date_naive());
            let subscribed = feeds.contains(&spec);
            let wanted = wanted(&post, &prefs, &studies, Some(year));
            let mut log = json!({"id":row["id"],"pass":pass,"subscribed":subscribed,"wanted":wanted,"complete":post.complete,"length":post.source.chars().count()});
            if pass == 1 {
                let mut hints = personal::deadlines(&post.title, &post.source, now.naive_local());
                if hints.is_empty() {
                    hints = pdf::replay_hints(row["docs"].clone(), now.naive_local());
                }
                log["hints"] = json!(
                    hints
                        .iter()
                        .map(|h| (&h.date, &h.time, &h.quote, h.expired, &h.source))
                        .collect::<Vec<_>>()
                );
            }
            if subscribed || data["all"] == true {
                log["changes"] = json!(adjust::replay_changes(
                    &prefs,
                    &post,
                    &classes,
                    &mut scanned,
                    &mut changes
                ));
                if wanted || data["all"] == true {
                    let mut pending = reminders::Pending::default();
                    let evidence = post.evidence(&studies, Some(year));
                    log["targeted"] = json!(evidence.2);
                    pending.details.news.insert(post.link.clone(), evidence);
                    pending.queue(
                        (
                            now.timestamp(),
                            "Tin trường".into(),
                            format!(
                                "{}\n{} · {}",
                                post.title,
                                post.topic,
                                post.date.format("%d/%m/%Y")
                            ),
                            post.link.clone(),
                            "Mở bài gốc để xem nội dung và tệp đính kèm.".into(),
                        ),
                        false,
                    );
                    log["popups"] = json!(index.replay_post(&pending, &prefs));
                    log["tasks"] = json!(personal::load().unwrap());
                }
            }
            if pass == 1 {
                if let Some(id) = row["prior"].as_u64() {
                    let old: &Post = &previous[&id];
                    let pair = [old.change_source(), post.change_source()];
                    log["manual_probe"] = json!(adjust::due_change(
                        (
                            id,
                            &old.title,
                            row["before"].as_str().unwrap(),
                            &old.link,
                            &old.title
                        ),
                        &pair,
                        now.naive_local()
                    ));
                }
                previous.insert(row["id"].as_u64().unwrap(), post);
            }
            writeln!(output, "{log}").unwrap();
        }
        index.save(&dir).unwrap();
        fs::copy(
            dir.join("notice-groups.json"),
            dir.join(format!("pass-{pass}.json")),
        )
        .unwrap();
        index = Index::load(&dir).unwrap();
    }
}
