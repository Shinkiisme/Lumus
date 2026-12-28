use super::*;

#[test]
fn replay_first_and_copy() {
    crate::intelligence::set_edge_ai_enabled(true);
    let url = "https://www.fit.hcmus.edu.vn/news/123";
    let mut index = Index::default();
    let mut log = vec![];
    let mut tasks = BTreeMap::new();
    let mut run = |hour: i32, revision: i64, forum: bool| {
        let mut p = Pending::default();
        let body = if hour == 17 {
            "Hạn đăng ký 17h ngày 05/01/2099."
        } else {
            "Gia hạn đến 19h ngày 05/01/2099."
        };
        p.details
            .news
            .insert(url.into(), (body.into(), true, true, revision));
        if forum {
            p.queue(
                (
                    revision,
                    super::super::FORUM_NEW.into(),
                    "FIT · Đăng ký HK2".into(),
                    format!("{}/mod/forum/discuss.php?d=552", crate::SITES[0].url),
                    url.into(),
                ),
                false,
            );
        } else {
            p.queue(
                (
                    revision,
                    "Tin trường".into(),
                    "Đăng ký học phần HK2".into(),
                    url.into(),
                    "".into(),
                ),
                false,
            );
        }
        let mut changed = BTreeSet::new();
        let popups = index.prepare_groups(&p, &mut changed);
        index.reconcile(&changed, true, |draft| {
            tasks.insert(draft.group.to_owned(), draft.due.to_owned());
            Ok(1)
        });
        log.extend(p.notices);
        assert_eq!(project(&index, &log).len(), 1);
        index = serde_json::from_slice(&serde_json::to_vec(&index).unwrap()).unwrap();
        (popups.len(), tasks.values().cloned().collect::<Vec<_>>())
    };
    assert_eq!(run(17, 1, false), (1, vec!["17:00 05/01/2099".into()]));
    assert_eq!(run(17, 2, true), (0, vec!["17:00 05/01/2099".into()]));
    assert_eq!(run(19, 3, false), (1, vec!["19:00 05/01/2099".into()]));
    assert_eq!(run(17, 1, false), (0, vec!["19:00 05/01/2099".into()]));
}

#[test]
fn unrelated_and_identical_deadline_titles_do_not_hide_other_courses() {
    let row = |id: i64, name: &str| {
        (
            id,
            super::super::FORUM_NEW.into(),
            format!("FIT · Bài tập 1\n{name} · GV"),
            format!("{}/mod/forum/discuss.php?d={id}", crate::SITES[0].url),
            "Nộp bài 1 trước thứ Sáu".into(),
        )
    };
    let mut p = Pending::default();
    p.queue(row(1, "CSC10001"), false);
    p.queue(row(2, "CSC10002"), false);
    let mut idx = Index::default();
    assert_eq!(idx.prepare(&p).len(), 2);
}

#[test]
fn authoritative_deadline_can_return_to_a_previous_time() {
    let mut idx = Index::default();
    let link = format!("{}/mod/assign/view.php?id=34", crate::SITES[0].url);
    for t in [1000, 2000, 1000, 2000] {
        let mut p = Pending::default();
        p.details
            .assignments
            .insert(link.clone(), ("d:fit:12".into(), t, 24));
        p.queue(
            (
                t,
                "Hạn nộp đã thay đổi".into(),
                "FIT · Bài tập 1".into(),
                link.clone(),
                "".into(),
            ),
            false,
        );
        assert_eq!(idx.prepare(&p).len(), 1);
    }
}

#[test]
fn duplicate_sources_and_same_link_edits_are_distinct() {
    let url = "https://www.fit.hcmus.edu.vn/news/567";
    let mut index = Index::default();
    let mut p = Pending::default();
    let n = (
        1,
        "Tin trường".into(),
        "Đăng ký HK2".into(),
        url.into(),
        "".into(),
    );
    p.details
        .news
        .insert(url.into(), ("".into(), false, false, 1));
    p.queue(n, false);
    assert_eq!(index.prepare(&p).len(), 1);
    let mut changed = BTreeSet::new();
    index.enrich(
        &p.notices[0],
        ("Hạn đăng ký 17h ngày 05/01/2099.".into(), true, true, 1),
        &mut changed,
    );
    assert_eq!(changed.len(), 1);
    assert_eq!(project(&index, &p.notices)[0].1.due, "17:00 05/01/2099");
    assert!(index.prepare(&p).is_empty());
}
