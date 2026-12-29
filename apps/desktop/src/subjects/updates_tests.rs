use super::*;
use serde_json::json;

const T: i64 = 1_800_000_000;
const HOUR: i64 = 3600;

struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("lumus-updates-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn file(module: u64, name: &str, revision: u64) -> Value {
    let url = format!(
        "{}/webservice/pluginfile.php/1/mod_resource/content/{revision}/{name}",
        SITES[0].url
    );
    json!({"id":module,"modname":"resource","name":name,"contents":[
        {"type":"file","filename":name,"filepath":"/","filesize":10,"fileurl":url,"timemodified":revision}]})
}
fn url(module: u64, address: &str) -> Value {
    json!({"id":module,"modname":"url","name":"Video","contents":[{"type":"url","fileurl":address}]})
}
fn course(modules: &[Value]) -> Value {
    json!([{"id":1,"name":"Tuần 1","modules":modules}])
}

// One background pass; `contents` maps a course id to what Courses answers.
fn pass(
    dir: &Dir,
    account: u64,
    now: i64,
    notify: bool,
    quiet: bool,
    contents: &[(u64, Result<Value>)],
) -> (Pending, bool) {
    let courses: Vec<_> = contents
        .iter()
        .map(|(id, _)| (*id, format!("Môn {id}")))
        .collect();
    let mut pending = Pending::default();
    let state = check(
        SITES[0],
        &dir.0,
        account,
        &courses,
        |id| contents.iter().find(|c| c.0 == id).unwrap().1.clone(),
        now,
        notify,
        quiet,
        &mut pending,
    )
    .unwrap();
    let ran = state.is_some();
    if let Some((path, bytes)) = state {
        fs::write(path, bytes).unwrap();
    }
    (pending, ran)
}
fn told(pending: &Pending) -> Vec<(&str, &str)> {
    pending
        .queued()
        .0
        .iter()
        .map(|n| (n.2.as_str(), n.4.as_str()))
        .collect()
}
fn subject(account: u64, id: u64) -> Subject {
    Subject {
        site: SITES[0],
        owner: Owner {
            id: account,
            session: [0; 32],
        },
        course: Course {
            id,
            name: format!("Môn {id}"),
            short: String::new(),
            term: None,
        },
    }
}
fn see(dir: &Dir, id: u64, data: &Value, now: i64) -> BTreeMap<String, bool> {
    let docs = documents(SITES[0], data).unwrap();
    open(&dir.0, &subject(7, id), &docs, &links(SITES[0], data), now)
}
fn count(dir: &Dir, ids: &[u64]) -> usize {
    let members: Vec<_> = ids.iter().map(|id| subject(7, *id)).collect();
    Unseen::load(&dir.0, &members).count(&members)
}

#[test]
fn only_what_is_new_or_replaced_is_announced_once() {
    let dir = Dir::new("flow");
    let first = course(&[file(10, "a.pdf", 1)]);
    let (pending, ran) = pass(&dir, 7, T, true, false, &[(1, Ok(first.clone()))]);
    assert!(ran && told(&pending).is_empty());
    // Within half an hour nothing is asked.
    let added = course(&[file(10, "a.pdf", 1), file(11, "b.pdf", 1)]);
    assert!(!pass(&dir, 7, T + 1799, true, false, &[(1, Ok(added.clone()))]).1);

    let (pending, _) = pass(&dir, 7, T + HOUR, true, false, &[(1, Ok(added.clone()))]);
    let notice = pending.queued().0[0].clone();
    assert_eq!(notice.1, MATERIALS_NEW);
    assert_eq!(notice.2, "b.pdf\nMôn 1");
    assert_eq!(notice.3, format!("{}/course/view.php?id=1", SITES[0].url));
    assert_eq!(notice.4.as_str(), "b.pdf\nTuần 1");
    let link = notice.4.parts()[0].1.clone().unwrap();
    assert!(link.contains("/pluginfile.php/") && !link.contains("webservice"));
    assert_eq!(count(&dir, &[1]), 1);
    assert!(told(&pass(&dir, 7, T + 2 * HOUR, true, false, &[(1, Ok(added))]).0).is_empty());

    // A new revision of a file and two new links, in one notice.
    let changed = course(&[
        file(10, "a.pdf", 2),
        file(11, "b.pdf", 1),
        url(12, "https://youtu.be/1"),
        url(13, "https://youtu.be/2"),
    ]);
    let (pending, _) = pass(
        &dir,
        7,
        T + 3 * HOUR,
        true,
        false,
        &[(1, Ok(changed.clone()))],
    );
    assert_eq!(
        told(&pending),
        vec![(
            "3 mục mới: a.pdf, Video…\nMôn 1",
            "a.pdf\nTuần 1, Đã cập nhật\n\nVideo\nTuần 1\n\nVideo\nTuần 1"
        )]
    );
    // Editing only the settings gives the same file a new address: not news.
    let mut settings = changed.clone();
    let contents = &mut settings[0]["modules"][0]["contents"][0];
    contents["fileurl"] = json!(format!(
        "{}/webservice/pluginfile.php/1/mod_resource/content/3/a.pdf",
        SITES[0].url
    ));
    let (pending, _) = pass(
        &dir,
        7,
        T + 3 * HOUR + 1800,
        true,
        false,
        &[(1, Ok(settings))],
    );
    assert!(told(&pending).is_empty());
    // Removed, then back again: not news.
    let gone = course(&[file(11, "b.pdf", 1)]);
    assert!(told(&pass(&dir, 7, T + 4 * HOUR, true, false, &[(1, Ok(gone))]).0).is_empty());
    assert_eq!(count(&dir, &[1]), 1);
    assert!(told(&pass(&dir, 7, T + 5 * HOUR, true, false, &[(1, Ok(changed))]).0).is_empty());
    // A URL module pointed elsewhere is an update.
    let moved = course(&[url(12, "https://youtu.be/3")]);
    let (pending, _) = pass(&dir, 7, T + 6 * HOUR, true, false, &[(1, Ok(moved))]);
    assert_eq!(told(&pending)[0].1, "Video\nTuần 1, Đã cập nhật");
}

#[test]
fn a_failed_course_keeps_its_state_and_hides_no_other() {
    let dir = Dir::new("failed");
    let one = course(&[file(10, "a.pdf", 1)]);
    let two = course(&[file(20, "c.pdf", 1)]);
    pass(
        &dir,
        7,
        T,
        true,
        false,
        &[(1, Ok(one.clone())), (2, Ok(two))],
    );
    let more = course(&[file(20, "c.pdf", 1), file(21, "d.pdf", 1)]);
    let refused = json!({"exception":"x","errorcode":"requireloginerror"});
    let (pending, ran) = pass(
        &dir,
        7,
        T + HOUR,
        true,
        false,
        &[(1, Ok(refused)), (2, Ok(more))],
    );
    assert!(ran);
    assert_eq!(told(&pending)[0].0, "d.pdf\nMôn 2");
    let (pending, _) = pass(&dir, 7, T + 2 * HOUR, true, false, &[(1, Ok(one))]);
    assert!(told(&pending).is_empty());
    // A dead session is the caller's to handle.
    let mut pending = Pending::default();
    let result = check(
        SITES[0],
        &dir.0,
        7,
        &[(1, "Môn 1".into())],
        |_| Err(crate::INVALID_TOKEN),
        T + 3 * HOUR,
        true,
        false,
        &mut pending,
    );
    assert_eq!(result.unwrap_err(), crate::INVALID_TOKEN);
}

#[test]
fn what_the_student_saw_is_not_announced_and_marks_last_one_opening() {
    let dir = Dir::new("seen");
    let first = course(&[file(10, "a.pdf", 1)]);
    // The first opening of a course marks nothing.
    assert!(see(&dir, 1, &first, T).is_empty());
    pass(&dir, 7, T + HOUR, true, false, &[(1, Ok(first))]);
    let added = course(&[file(10, "a.pdf", 1), file(11, "b.pdf", 1)]);
    let marks = see(&dir, 1, &added, T + 2 * HOUR);
    assert_eq!(marks, [("11/b.pdf".to_owned(), false)].into());
    let (pending, _) = pass(
        &dir,
        7,
        T + 3 * HOUR,
        true,
        false,
        &[(1, Ok(added.clone()))],
    );
    assert!(told(&pending).is_empty());
    assert!(see(&dir, 1, &added, T + 4 * HOUR).is_empty());

    let changed = course(&[file(10, "a.pdf", 2), file(11, "b.pdf", 1)]);
    pass(
        &dir,
        7,
        T + 5 * HOUR,
        true,
        false,
        &[(1, Ok(changed.clone()))],
    );
    assert_eq!(count(&dir, &[1]), 1);
    let marks = see(&dir, 1, &changed, T + 6 * HOUR);
    assert_eq!(marks, [("10/a.pdf".to_owned(), true)].into());
    assert_eq!(count(&dir, &[1]), 0);
    assert!(see(&dir, 1, &changed, T + 7 * HOUR).is_empty());
}

#[test]
fn found_before_the_first_opening_is_marked_then() {
    let dir = Dir::new("unopened");
    pass(&dir, 7, T, true, false, &[(1, Ok(course(&[])))]);
    let added = course(&[file(11, "b.pdf", 1)]);
    pass(&dir, 7, T + HOUR, true, false, &[(1, Ok(added.clone()))]);
    assert_eq!(count(&dir, &[1]), 1);
    let marks = see(&dir, 1, &added, T + 2 * HOUR);
    assert_eq!(marks, [("11/b.pdf".to_owned(), false)].into());
}

#[test]
fn quiet_hours_and_the_switch_still_keep_track() {
    let dir = Dir::new("quiet");
    pass(&dir, 7, T, true, false, &[(1, Ok(course(&[])))]);
    let one = course(&[file(10, "a.pdf", 1)]);
    let (pending, _) = pass(&dir, 7, T + HOUR, true, true, &[(1, Ok(one))]);
    assert_eq!(pending.counts(), (0, 1));
    let two = course(&[file(10, "a.pdf", 1), file(11, "b.pdf", 1)]);
    let (pending, _) = pass(&dir, 7, T + 2 * HOUR, false, false, &[(1, Ok(two.clone()))]);
    assert_eq!(pending.counts(), (0, 0));
    assert_eq!(count(&dir, &[1]), 2);
    let (pending, _) = pass(&dir, 7, T + 3 * HOUR, true, false, &[(1, Ok(two))]);
    assert_eq!(pending.counts(), (0, 0));
}

#[test]
fn a_merged_group_counts_shared_items_once_and_another_account_starts_over() {
    let dir = Dir::new("group");
    let empty = course(&[]);
    pass(
        &dir,
        7,
        T,
        true,
        false,
        &[(1, Ok(empty.clone())), (2, Ok(empty))],
    );
    let lectures = course(&[file(10, "a.pdf", 1), url(12, "https://youtu.be/1")]);
    let labs = course(&[file(20, "a.pdf", 1), url(22, "https://youtu.be/2")]);
    pass(
        &dir,
        7,
        T + HOUR,
        true,
        false,
        &[(1, Ok(lectures.clone())), (2, Ok(labs))],
    );
    assert_eq!(count(&dir, &[1]), 2);
    assert_eq!(count(&dir, &[1, 2]), 3);
    let (pending, _) = pass(&dir, 8, T + 2 * HOUR, true, false, &[(1, Ok(lectures))]);
    assert!(told(&pending).is_empty());
}
