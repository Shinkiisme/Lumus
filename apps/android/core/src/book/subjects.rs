// The courses tab for Android: shared dedup/merge core behind plain UniFFI calls.
use super::*;
use crate::api::LumusError;
use std::sync::{Mutex, MutexGuard};

struct OpenGroup {
    id: String,
    raw_contents: Vec<(Subject, Detail)>,
    raw_contacts: Vec<(Subject, Detail)>,
    merged: merge::MergedDetail,
    class_marks: std::collections::BTreeMap<String, bool>,
}

#[derive(Default)]
struct Book {
    data: Catalog,
    classroom: crate::classroom::Data,
    merges: merge::MergeStore,
    groups: Vec<merge::SubjectGroup>,
    current: Term,
    open: Option<OpenGroup>,
}

static BOOK: Mutex<Option<Book>> = Mutex::new(None);

fn guard() -> MutexGuard<'static, Option<Book>> {
    BOOK.lock().unwrap_or_else(|e| e.into_inner())
}

// Documents were deleted, Classroom changed, or the account wiped behind this list.
pub(crate) fn forget() {
    *guard() = None;
}

#[derive(uniffi::Record)]
pub struct SubjectInfo {
    // Stable group id (first Moodle key or Classroom class key).
    pub id: String,
    // Display source summary, e.g. "FIT (2 lớp) · Classroom".
    pub site: String,
    pub name: String,
    pub short: String,
    pub list_code: String,
    // "25-26/1", or empty when the course does not say.
    pub term: String,
    pub saved: u32,
    // No lessons left. `closed` is the student's word that nothing else is to come either.
    pub ended: bool,
    pub closed: bool,
    pub classroom_work: u32,
    pub source_count: u32,
    pub search_text: String,
    // Documents and links found since the course was last opened.
    pub new_items: u32,
    // Course pages of its Courses members, as notices link them.
    pub pages: Vec<String>,
}

#[derive(uniffi::Record)]
pub struct SubjectList {
    pub subjects: Vec<SubjectInfo>,
    pub current: String,
    pub errors: Vec<String>,
}

#[derive(uniffi::Record)]
pub struct SubjectSource {
    pub key: String,
    pub label: String,
    pub detail: String,
    pub url: String,
    pub classroom: bool,
}

#[derive(uniffi::Record)]
pub struct ClassroomWorkInfo {
    pub id: u64,
    pub title: String,
    pub status: String,
    pub link: String,
    pub due: Option<i64>,
    pub source: String,
}

#[derive(uniffi::Record)]
pub struct DocInfo {
    pub index: u32,
    pub section: String,
    pub name: String,
    pub size: String,
    // The file on this phone, once downloaded.
    pub path: Option<String>,
    pub online: bool,
    pub source: String,
    // "Mới", "Đã cập nhật" or empty.
    pub mark: String,
}

#[derive(uniffi::Record)]
pub struct LinkInfo {
    pub section: String,
    pub name: String,
    pub url: String,
    pub source: String,
    pub mark: String,
}

#[derive(uniffi::Record)]
pub struct Teacher {
    pub name: String,
    pub email: Option<String>,
}

#[derive(uniffi::Record)]
pub struct SubjectDetail {
    pub id: String,
    pub name: String,
    pub page: String,
    pub docs: Vec<DocInfo>,
    pub links: Vec<LinkInfo>,
    pub teachers: Vec<Teacher>,
    pub errors: Vec<String>,
    pub sources: Vec<SubjectSource>,
    pub classroom_work: Vec<ClassroomWorkInfo>,
    pub can_end: bool,
}

fn term_name(term: Option<Term>) -> String {
    term.map(|t| portal::names(t).0).unwrap_or_default()
}

fn recompute_groups(book: &mut Book) {
    book.groups = merge::group_subjects(
        &book.data.subjects,
        &book.classroom.classes,
        book.current,
        &book.merges,
    );
}

fn load_unseen(book: &Book) -> updates::Unseen {
    updates::Unseen::load(
        &platform::data_dir(),
        &book.data.subjects,
        &book.classroom.classes,
    )
}

fn new_items(unseen: &updates::Unseen, g: &merge::SubjectGroup) -> u32 {
    unseen.count(&g.moodle, &g.classroom) as u32
}

fn build_subject_list(book: &Book, ended: &Ended) -> SubjectList {
    let unseen = load_unseen(book);
    SubjectList {
        subjects: book
            .groups
            .iter()
            .map(|g| {
                let end_keys = merge::group_end_keys(&g.moodle);
                let saved = book
                    .data
                    .local
                    .iter()
                    .filter(|r| g.moodle.iter().any(|s| s.same(&r.subject)))
                    .count() as u32;
                let classroom_work: usize = g.classroom.iter().map(|c| c.work.len()).sum();
                let short = g
                    .moodle
                    .first()
                    .map(|s| s.course.short.clone())
                    .unwrap_or_default();
                SubjectInfo {
                    id: g.id.clone(),
                    ended: ended.all(&end_keys),
                    closed: ended.closed(&end_keys),
                    site: g.source_label.clone(),
                    name: g.name.clone(),
                    short,
                    list_code: g.list_code.clone(),
                    term: term_name(g.term),
                    saved,
                    classroom_work: classroom_work as u32,
                    source_count: g.sources.len() as u32,
                    search_text: g.search_text.clone(),
                    new_items: new_items(&unseen, g),
                    pages: g
                        .moodle
                        .iter()
                        .map(|s| course_page(s.site, s.course.id))
                        .chain(g.classroom.iter().map(|c| c.link.clone()))
                        .filter(|page| !page.is_empty())
                        .collect(),
                }
            })
            .collect(),
        current: term_name(Some(book.current)),
        errors: book.data.errors.clone(),
    }
}

fn build_detail(book: &Book, group: &merge::SubjectGroup, open: &OpenGroup) -> SubjectDetail {
    let docs = open
        .merged
        .docs
        .iter()
        .enumerate()
        .map(|(i, gdoc)| {
            let path = book
                .data
                .local
                .iter()
                .find(|r| r.subject.same(&gdoc.subject) && r.doc.key == gdoc.doc.key)
                .map(|r| {
                    r.doc
                        .file(&r.doc.dir(&r.subject))
                        .to_string_lossy()
                        .into_owned()
                });
            DocInfo {
                index: i as u32,
                section: gdoc.section.clone(),
                name: gdoc.doc.name.clone(),
                size: merge::doc_version_label(gdoc, &open.merged.docs),
                path,
                online: !gdoc.doc.url.is_empty(),
                source: gdoc.source_tag.clone(),
                mark: updates::label(gdoc.mark).into(),
            }
        })
        .collect();
    let page = group
        .sources
        .iter()
        .find(|s| !s.url.is_empty())
        .map(|s| s.url.clone())
        .unwrap_or_default();
    SubjectDetail {
        id: group.id.clone(),
        name: group.name.clone(),
        page,
        docs,
        links: open
            .merged
            .links
            .iter()
            .map(|l| LinkInfo {
                section: l.section.clone(),
                name: l.name.clone(),
                url: l.url.clone(),
                source: l.source_tag.clone(),
                mark: updates::label(l.mark).into(),
            })
            .collect(),
        teachers: open
            .merged
            .teachers
            .iter()
            .map(|(name, email)| Teacher {
                name: name.clone(),
                email: email.clone(),
            })
            .collect(),
        errors: open.merged.errors.clone(),
        sources: group
            .sources
            .iter()
            .map(|s| SubjectSource {
                key: s.key.clone(),
                label: s.label.clone(),
                detail: s.detail.clone(),
                url: s.url.clone(),
                classroom: s.classroom,
            })
            .collect(),
        classroom_work: open
            .merged
            .classroom_work
            .iter()
            .map(|w| ClassroomWorkInfo {
                id: w.work.id,
                title: w.work.title.clone(),
                status: w.work.status.clone(),
                link: w.work.link.clone(),
                due: w.work.due,
                source: w.source.clone(),
            })
            .collect(),
        can_end: !group.moodle.is_empty(),
    }
}

fn current_detail(book: &Book) -> Option<SubjectDetail> {
    let open = book.open.as_ref()?;
    let group = book.groups.iter().find(|g| g.id == open.id)?;
    Some(build_detail(book, group, open))
}

fn refresh_open(book: &mut Book) {
    let Some(open) = book.open.as_mut() else {
        return;
    };
    let Some(group) = book.groups.iter().find(|g| g.id == open.id) else {
        book.open = None;
        return;
    };
    open.merged = merge::merge_detail(
        group,
        &open.raw_contents,
        &open.raw_contacts,
        &book.data.local,
        &open.class_marks,
    );
}

/// The courses of the signed-in Courses sites merged with followed Classroom classes.
/// `online` asks Courses again; otherwise the kept list is returned.
#[uniffi::export]
pub fn subjects(online: bool) -> std::result::Result<SubjectList, LumusError> {
    let ep = crate::account::epoch();
    let studies = Studies::saved();
    let sites = crate::synced_sites(&studies, &crate::saved_off());
    let data = catalog(sites, online)?;
    if crate::account::epoch() != ep {
        return Err("Tài khoản vừa thay đổi. Hãy tải lại.".into());
    }
    let classroom = crate::classroom::data().unwrap_or_default();
    let merges = merge::MergeStore::load();
    let current = studies.term(Local::now().date_naive());
    let ended = Ended::load()?;
    let mut slot = guard();
    let open = slot.take().and_then(|b| b.open);
    let mut book = Book {
        data,
        classroom,
        merges,
        groups: vec![],
        current,
        open,
    };
    recompute_groups(&mut book);
    refresh_open(&mut book);
    let list = build_subject_list(&book, &ended);
    *slot = Some(book);
    Ok(list)
}

/// How many new items each listed course has now, for a list already on screen.
#[uniffi::export]
pub fn subject_new_items() -> std::collections::HashMap<String, u32> {
    let slot = guard();
    let Some(book) = slot.as_ref() else {
        return Default::default();
    };
    let unseen = load_unseen(book);
    book.groups
        .iter()
        .map(|g| (g.id.clone(), new_items(&unseen, g)))
        .collect()
}

/// The sample courses of the desktop preview with a document each; reads and writes nothing.
pub(crate) fn sample(today: NaiveDate) -> (SubjectList, Vec<SubjectDetail>) {
    let term = term_name(Some(portal::terms(today)[0]));
    let codes = [
        "CSC10002", "CSC10006", "CSC10008", "CSC14003", "CSC10007", "CSC10121", "CSC10004",
        "MTH00041",
    ];
    let mut list = SubjectList {
        subjects: vec![],
        current: term.clone(),
        errors: vec![],
    };
    let mut details = vec![];
    for (i, (code, name)) in codes.into_iter().zip(crate::preview::COURSES).enumerate() {
        let id = format!("moodle:fit:{}", 100 + i);
        let short = format!("{code}-24TN");
        list.subjects.push(SubjectInfo {
            id: id.clone(),
            site: "FIT".into(),
            name: name.into(),
            short: short.clone(),
            list_code: code.into(),
            term: term.clone(),
            saved: 0,
            ended: false,
            closed: false,
            classroom_work: 0,
            source_count: 1,
            search_text: format!("{name} {short}"),
            new_items: if i == 0 { 2 } else { 0 },
            pages: vec![],
        });
        details.push(SubjectDetail {
            id: id.clone(),
            name: name.into(),
            page: String::new(),
            docs: vec![DocInfo {
                index: 0,
                section: "Tuần 1".into(),
                name: "Bài giảng tuần 1.pdf".into(),
                size: "1,2 MB".into(),
                path: None,
                online: true,
                source: String::new(),
                mark: if i == 0 { "Đã cập nhật" } else { "" }.into(),
            }],
            // The first course also has what a Classroom class gives it.
            links: [
                (
                    "Tuần 1",
                    "Video buổi học đầu",
                    "https://example.edu/video",
                    "",
                    "Mới",
                ),
                (
                    "Slide chương 1",
                    "Xem bài đăng",
                    "https://example.edu/post",
                    "Classroom",
                    "",
                ),
                (
                    "Slide chương 1",
                    "Chuong-1.pdf",
                    "https://example.edu/slide",
                    "Classroom",
                    "Mới",
                ),
                (
                    "Bài đăng trên Classroom",
                    "Tuần sau học phòng E102",
                    "https://example.edu/news",
                    "Classroom",
                    "",
                ),
            ]
            .into_iter()
            .filter(|_| i == 0)
            .map(|(section, name, url, source, mark)| LinkInfo {
                section: section.into(),
                name: name.into(),
                url: url.into(),
                source: source.into(),
                mark: mark.into(),
            })
            .collect(),
            teachers: vec![Teacher {
                name: "Nguyễn An".into(),
                email: None,
            }],
            errors: vec![],
            sources: vec![SubjectSource {
                key: id,
                label: "Mở trên Courses".into(),
                detail: short,
                url: String::new(),
                classroom: false,
            }],
            classroom_work: vec![],
            can_end: true,
        });
    }
    (list, details)
}

/// A merged subject's documents, links, Classroom work and teachers.
#[uniffi::export]
pub fn subject_detail(subject: String) -> std::result::Result<SubjectDetail, LumusError> {
    static OPEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    use std::sync::atomic::Ordering;
    let request = OPEN.fetch_add(1, Ordering::Relaxed) + 1;
    let ep = crate::account::epoch();
    let group = guard()
        .as_ref()
        .and_then(|b| b.groups.iter().find(|g| g.id == subject).cloned())
        .ok_or("Không tìm thấy môn này. Hãy tải lại.")?;
    let mut raw_contents: Vec<(Subject, Detail)> = group
        .moodle
        .iter()
        .cloned()
        .map(|s| {
            let d = detail(&s, false).unwrap_or_else(|e| Detail {
                errors: vec![e.to_owned()],
                ..Detail::default()
            });
            (s, d)
        })
        .collect();
    if !group.moodle.is_empty() && crate::account::epoch() != ep {
        return Err("Tài khoản vừa thay đổi. Hãy tải lại.".into());
    }
    let mut slot = guard();
    if OPEN.load(Ordering::Relaxed) != request {
        return Err("Môn học đã đổi.".into());
    }
    // These contents reach the screen: from now on they are seen.
    let (dir, now) = (platform::data_dir(), chrono::Utc::now().timestamp());
    for (s, d) in &mut raw_contents {
        if d.errors.is_empty() {
            d.marks = updates::open(&dir, s, &d.docs, &d.links, now);
        }
    }
    // Disconnecting deletes these files: do not write one back behind it.
    let mut class_marks = Default::default();
    if !group.classroom.is_empty()
        && let Ok((_lock, account)) = crate::classroom::locked()
    {
        let classes: Vec<_> = group
            .classroom
            .iter()
            .filter(|c| c.account == account)
            .cloned()
            .collect();
        class_marks = updates::open_classes(&dir, &classes, now);
    }
    let book = slot
        .as_mut()
        .ok_or("Không tìm thấy môn này. Hãy tải lại.")?;
    let latest_group = book
        .groups
        .iter()
        .find(|g| g.id == subject)
        .cloned()
        .ok_or("Môn học đã đổi.")?;
    let merged = merge::merge_detail(
        &latest_group,
        &raw_contents,
        &[],
        &book.data.local,
        &class_marks,
    );
    let open = OpenGroup {
        id: subject,
        raw_contents,
        raw_contacts: vec![],
        merged,
        class_marks,
    };
    let out = build_detail(book, &latest_group, &open);
    book.open = Some(open);
    Ok(out)
}

#[uniffi::export]
pub fn subject_contacts(subject: String) -> std::result::Result<SubjectDetail, LumusError> {
    let group = {
        let slot = guard();
        let book = slot.as_ref().ok_or("Môn học đã đổi.")?;
        if book.open.as_ref().is_none_or(|o| o.id != subject) {
            return Err("Môn học đã đổi.".into());
        }
        book.groups
            .iter()
            .find(|g| g.id == subject)
            .cloned()
            .ok_or("Môn học đã đổi.")?
    };
    if group.moodle.is_empty() {
        let slot = guard();
        let book = slot.as_ref().ok_or("Môn học đã đổi.")?;
        return current_detail(book).ok_or_else(|| "Môn học đã đổi.".into());
    }
    let ep = crate::account::epoch();
    let raw_contacts: Vec<(Subject, Detail)> = group
        .moodle
        .iter()
        .cloned()
        .map(|s| {
            let d = detail(&s, true).unwrap_or_else(|e| Detail {
                errors: vec![e.to_owned()],
                ..Detail::default()
            });
            (s, d)
        })
        .collect();
    if crate::account::epoch() != ep {
        return Err("Tài khoản vừa thay đổi. Hãy tải lại.".into());
    }
    let mut slot = guard();
    let book = slot.as_mut().ok_or("Môn học đã đổi.")?;
    let latest_group = book
        .groups
        .iter()
        .find(|g| g.id == subject)
        .cloned()
        .ok_or("Môn học đã đổi.")?;
    {
        let open = book
            .open
            .as_mut()
            .filter(|o| o.id == subject)
            .ok_or("Môn học đã đổi.")?;
        open.raw_contacts = raw_contacts;
        open.merged = merge::merge_detail(
            &latest_group,
            &open.raw_contents,
            &open.raw_contacts,
            &book.data.local,
            &open.class_marks,
        );
    }
    current_detail(book).ok_or_else(|| "Môn học đã đổi.".into())
}

fn chosen(subject: &str, index: u32) -> std::result::Result<Saved, LumusError> {
    let slot = guard();
    let book = slot.as_ref().ok_or("Môn học chưa mở.")?;
    let open = book
        .open
        .as_ref()
        .filter(|o| o.id == subject)
        .ok_or("Môn học đã đổi.")?;
    let gdoc = open
        .merged
        .docs
        .get(index as usize)
        .ok_or("Không tìm thấy tài liệu.")?;
    Ok(Saved {
        subject: gdoc.subject.clone(),
        doc: gdoc.doc.clone(),
    })
}

/// Downloads a document from its original Courses folder and returns the updated detail.
#[uniffi::export]
pub fn subject_download(
    subject: String,
    index: u32,
) -> std::result::Result<SubjectDetail, LumusError> {
    let item = chosen(&subject, index)?;
    if item.doc.url.is_empty() {
        return Err("Tài liệu này không còn trên Courses.".into());
    }
    let have = guard().as_ref().is_some_and(|b| {
        b.data
            .local
            .iter()
            .any(|r| r.subject.same(&item.subject) && r.doc.key == item.doc.key)
    });
    if !have {
        download(&item, |bytes| {
            platform::host().download_progress(subject.clone(), index, bytes, item.doc.bytes)
        })?;
        if let Some(b) = guard().as_mut() {
            b.data.local.push(item);
            refresh_open(b);
        }
    }
    let slot = guard();
    let book = slot
        .as_ref()
        .filter(|b| b.open.as_ref().is_some_and(|o| o.id == subject))
        .ok_or("Môn học đã đổi.")?;
    current_detail(book).ok_or_else(|| "Môn học đã đổi.".into())
}

/// Deletes the phone's copy of a document from its original course folder.
#[uniffi::export]
pub fn subject_remove(
    subject: String,
    index: u32,
) -> std::result::Result<SubjectDetail, LumusError> {
    let item = chosen(&subject, index)?;
    remove_copy(&item.doc, &item.doc.dir(&item.subject))?;
    let mut slot = guard();
    let b = slot.as_mut().ok_or("Môn học đã đổi.")?;
    if b.open.as_ref().is_none_or(|o| o.id != subject) {
        return Err("Môn học đã đổi.".into());
    }
    b.data
        .local
        .retain(|r| !(r.subject.same(&item.subject) && r.doc.key == item.doc.key));
    refresh_open(b);
    current_detail(b).ok_or_else(|| "Môn học đã đổi.".into())
}

#[uniffi::export]
pub fn subject_set_ended(subject: String, ended: bool) -> std::result::Result<(), LumusError> {
    let keys = end_keys(&subject)?;
    if keys.is_empty() {
        return Ok(());
    }
    Ended::load()?.set_all(&keys, ended, Local::now().date_naive(), false)?;
    Ok(())
}

/// Says that an ended course has no exam or work to wait for. Opening it again takes this back.
#[uniffi::export]
pub fn subject_close(subject: String) -> std::result::Result<(), LumusError> {
    let keys = end_keys(&subject)?;
    Ended::load()?.close(&keys, Local::now().date_naive(), false)?;
    Ok(())
}

fn end_keys(subject: &str) -> Result<Vec<(String, String)>> {
    let slot = guard();
    let group = slot
        .as_ref()
        .and_then(|b| b.groups.iter().find(|g| g.id == subject))
        .ok_or("Môn học đã đổi.")?;
    Ok(merge::group_end_keys(&group.moodle))
}

/// Manually merges two subject groups in the same term and returns the resulting group id.
#[uniffi::export]
pub fn subject_merge(subject: String, target: String) -> std::result::Result<String, LumusError> {
    let mut slot = guard();
    let book = slot
        .as_mut()
        .ok_or("Không tìm thấy môn này. Hãy tải lại.")?;
    let cur = book
        .groups
        .iter()
        .find(|g| g.id == subject)
        .cloned()
        .ok_or("Không tìm thấy môn này. Hãy tải lại.")?;
    let tgt = book
        .groups
        .iter()
        .find(|g| g.id == target)
        .cloned()
        .ok_or("Không tìm thấy môn cần gộp.")?;
    if cur.id == tgt.id || cur.term != tgt.term {
        return Err("Chỉ có thể gộp hai môn khác nhau trong cùng học kỳ.".into());
    }
    let anchor = cur.source_keys()[0].clone();
    let mut next_merges = book.merges.clone();
    next_merges.merge_groups(cur.term, &cur.source_keys(), &tgt.source_keys());
    next_merges.save()?;
    book.merges = next_merges;
    recompute_groups(book);
    book.open = None;
    book.groups
        .iter()
        .find(|g| g.source_keys().contains(&anchor))
        .map(|g| g.id.clone())
        .ok_or_else(|| "Không tìm thấy nhóm sau khi gộp.".into())
}

/// Splits one source out of a merged subject group and returns the remaining group id.
#[uniffi::export]
pub fn subject_split(
    subject: String,
    source_key: String,
) -> std::result::Result<String, LumusError> {
    let mut slot = guard();
    let book = slot
        .as_mut()
        .ok_or("Không tìm thấy môn này. Hãy tải lại.")?;
    let cur = book
        .groups
        .iter()
        .find(|g| g.id == subject)
        .cloned()
        .ok_or("Không tìm thấy môn này. Hãy tải lại.")?;
    let others: Vec<String> = cur
        .source_keys()
        .into_iter()
        .filter(|k| k != &source_key)
        .collect();
    if others.is_empty() {
        return Err("Môn này chỉ có một nguồn.".into());
    }
    let anchor = others[0].clone();
    let mut next_merges = book.merges.clone();
    next_merges.split_member(&source_key, &others);
    next_merges.save()?;
    book.merges = next_merges;
    recompute_groups(book);
    book.open = None;
    book.groups
        .iter()
        .find(|g| g.source_keys().contains(&anchor))
        .map(|g| g.id.clone())
        .ok_or_else(|| "Không tìm thấy nhóm sau khi tách.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classroom::{ClassView, WorkView};

    fn make_subject(site: Site, id: u64, short: &str, name: &str, term: Term) -> Subject {
        Subject {
            site,
            owner: Owner {
                id: 1,
                session: [0; 32],
            },
            course: Course {
                id,
                name: name.into(),
                short: short.into(),
                term: Some(term),
            },
        }
    }

    #[test]
    fn forget_drops_the_kept_catalog() {
        *guard() = Some(Book::default());
        forget();
        assert!(guard().is_none());
    }

    #[test]
    fn standalone_classroom_detail_needs_no_moodle_and_hides_empty_link() {
        let t1 = (2026, 1);
        let cls = ClassView {
            id: "c1".into(),
            name: "Lớp độc lập".into(),
            section: String::new(),
            link: String::new(),
            foreign_term: false,
            group: "Đang học".into(),
            reason: String::new(),
            mode: "auto".into(),
            follow: true,
            work: vec![WorkView {
                id: 1,
                title: "Bài không hạn".into(),
                status: "Chưa nộp".into(),
                link: String::new(),
                due: None,
            }],
            ..Default::default()
        };
        let mut book = Book {
            classroom: crate::classroom::Data {
                classes: vec![cls],
                ..Default::default()
            },
            current: t1,
            ..Default::default()
        };
        recompute_groups(&mut book);
        *guard() = Some(book);
        let detail = subject_detail("classroom:c1".into()).unwrap();
        assert!(!detail.can_end);
        assert!(detail.page.is_empty());
        assert_eq!(detail.classroom_work.len(), 1);
        assert!(detail.sources[0].url.is_empty());
        let contacts = subject_contacts("classroom:c1".into()).unwrap();
        assert_eq!(contacts.classroom_work.len(), 1);
        forget();
    }

    #[test]
    fn grouped_merge_split_and_remove_restore_sibling_online_copy() {
        let dir = std::env::temp_dir().join(format!(
            "lumus-android-subjects-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let t1 = (2026, 1);
        let lt = make_subject(SITES[0], 1, "CQ2627HK1_CSC10007_LT", "CTDL LT", t1);
        let th = make_subject(SITES[0], 2, "CQ2627HK1_CSC10007_TH", "CTDL TH", t1);
        let doc_lt = Doc {
            section: "Tuần 1".into(),
            name: "Notes.pdf".into(),
            bytes: 12,
            key: [1; 32],
            url: "https://courses.fit.hcmus.edu.vn/webservice/pluginfile.php/1/a.pdf".into(),
            item: "1/a.pdf".into(),
            version: String::new(),
        };
        let doc_th = Doc {
            section: "tuan-1".into(),
            name: "notes.pdf".into(),
            bytes: 12,
            key: [2; 32],
            url: "https://courses.fit.hcmus.edu.vn/webservice/pluginfile.php/2/a.pdf".into(),
            item: "2/a.pdf".into(),
            version: String::new(),
        };
        let mut book = Book {
            data: Catalog {
                subjects: vec![lt.clone(), th.clone()],
                local: vec![Saved {
                    subject: th.clone(),
                    doc: doc_th.clone(),
                }],
                ..Default::default()
            },
            current: t1,
            ..Default::default()
        };
        recompute_groups(&mut book);
        assert_eq!(book.groups.len(), 1);
        let group = book.groups[0].clone();
        let raw_contents = vec![
            (
                lt.clone(),
                Detail {
                    docs: vec![doc_lt],
                    ..Default::default()
                },
            ),
            (
                th.clone(),
                Detail {
                    docs: vec![doc_th],
                    errors: vec!["Lỗi mạng TH".into()],
                    ..Default::default()
                },
            ),
        ];
        let merged = merge::merge_detail(
            &group,
            &raw_contents,
            &[],
            &book.data.local,
            &Default::default(),
        );
        assert_eq!(merged.docs.len(), 1);
        assert!(merged.docs[0].is_local);
        assert!(merged.docs[0].subject.same(&th));
        assert_eq!(merged.errors, vec!["[FIT TH] Lỗi mạng TH"]);

        book.open = Some(OpenGroup {
            id: group.id.clone(),
            raw_contents,
            raw_contacts: vec![],
            merged,
            class_marks: Default::default(),
        });
        // Simulate deleting TH's local copy and refreshing the open merged group.
        book.data.local.clear();
        refresh_open(&mut book);
        let updated = current_detail(&book).unwrap();
        assert_eq!(updated.docs.len(), 1);
        assert!(updated.docs[0].online);
        assert!(updated.docs[0].path.is_none());

        // Test rule persistence & split using an isolated directory.
        let mut merges = merge::MergeStore::default();
        let cls_k = merge::classroom_key("c9");
        merges.merge_groups(Some(t1), &group.source_keys(), std::slice::from_ref(&cls_k));
        merges.save_to(&dir).unwrap();
        assert!(dir.join("subject-merges.json").exists());
        merge::MergeStore::prune_classroom_in(&dir).unwrap();
        assert!(merge::MergeStore::load_from(&dir).merges.is_empty());

        let mut ended = Ended::default();
        let keys = merge::group_end_keys(&group.moodle);
        assert_eq!(keys.len(), 1);
        ended
            .set_all(&keys, true, Local::now().date_naive(), true)
            .unwrap();
        assert!(ended.contains(&keys[0].0, &keys[0].1));

        let _ = fs::remove_dir_all(dir);
    }
}
