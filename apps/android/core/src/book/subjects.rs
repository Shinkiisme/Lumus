// The courses tab for Android: the desktop's catalog, documents and downloads behind plain calls.
use super::*;
use crate::api::LumusError;
use std::sync::{Mutex, MutexGuard};

#[derive(Default)]
struct Book {
    data: Catalog,
    // The course shown in detail, with its documents in the order they were handed out.
    open: Option<(Subject, Detail)>,
}

static BOOK: Mutex<Option<Book>> = Mutex::new(None);

fn guard() -> MutexGuard<'static, Option<Book>> {
    BOOK.lock().unwrap_or_else(|e| e.into_inner())
}

// Documents were deleted or the account wiped behind this list; the next call reads the disk again.
pub(crate) fn forget() {
    *guard() = None;
}

#[derive(uniffi::Record)]
pub struct SubjectInfo {
    // Site key and Moodle course id, stable across reloads.
    pub id: String,
    pub site: String,
    pub name: String,
    pub short: String,
    pub list_code: String,
    // "25-26/1", or empty when the course does not say.
    pub term: String,
    pub saved: u32,
    pub ended: bool,
}

#[derive(uniffi::Record)]
pub struct SubjectList {
    pub subjects: Vec<SubjectInfo>,
    pub current: String,
    pub errors: Vec<String>,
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
}

#[derive(uniffi::Record)]
pub struct LinkInfo {
    pub section: String,
    pub name: String,
    pub url: String,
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
}

fn id(s: &Subject) -> String {
    format!("{}:{}", s.site.key, s.course.id)
}

fn term_name(term: Option<Term>) -> String {
    term.map(|t| portal::names(t).0).unwrap_or_default()
}

/// The courses of the signed-in Courses sites. `online` asks the sites again; otherwise the kept list.
#[uniffi::export]
pub fn subjects(online: bool) -> std::result::Result<SubjectList, LumusError> {
    let ep = crate::account::epoch();
    let studies = Studies::saved();
    let sites = crate::synced_sites(&studies, &crate::saved_off());
    let data = catalog(sites, online)?;
    if crate::account::epoch() != ep {
        return Err("Tài khoản vừa thay đổi. Hãy tải lại.".into());
    }
    let ended = Ended::load()?;
    let list = SubjectList {
        subjects: data
            .subjects
            .iter()
            .map(|s| SubjectInfo {
                id: id(s),
                ended: {
                    let (term, code) = s.end_key();
                    ended.contains(&term, code)
                },
                site: s.site.name.into(),
                name: s.course.name.clone(),
                short: s.course.short.clone(),
                list_code: s.course.list_code().into(),
                term: term_name(s.course.term),
                saved: data.local.iter().filter(|r| r.subject.same(s)).count() as u32,
            })
            .collect(),
        current: term_name(Some(portal::terms(Local::now().date_naive())[0])),
        errors: data.errors.clone(),
    };
    let mut book = guard();
    let open = book.take().and_then(|b| b.open);
    *book = Some(Book { data, open });
    Ok(list)
}

/// Five sample courses of the desktop preview with a document each; reads and writes nothing.
pub(crate) fn sample(today: NaiveDate) -> (SubjectList, Vec<SubjectDetail>) {
    let term = term_name(Some(portal::terms(today)[0]));
    let codes = ["CSC10002", "CSC10006", "CSC10008", "CSC14003", "CSC10007"];
    let mut list = SubjectList {
        subjects: vec![],
        current: term.clone(),
        errors: vec![],
    };
    let mut details = vec![];
    for (i, (code, name)) in codes.into_iter().zip(crate::preview::COURSES).enumerate() {
        let id = format!("fit:{}", 100 + i);
        list.subjects.push(SubjectInfo {
            id: id.clone(),
            site: "FIT".into(),
            name: name.into(),
            short: format!("{code}-24TN"),
            list_code: code.into(),
            term: term.clone(),
            saved: 0,
            ended: false,
        });
        details.push(SubjectDetail {
            id,
            name: name.into(),
            page: String::new(),
            docs: vec![DocInfo {
                index: 0,
                section: "Tuần 1".into(),
                name: "Bài giảng tuần 1.pdf".into(),
                size: "1,2 MB".into(),
                path: None,
                online: true,
            }],
            links: vec![],
            teachers: vec![Teacher {
                name: "Nguyễn An".into(),
                email: None,
            }],
            errors: vec![],
        });
    }
    (list, details)
}

fn info(book: &Book) -> Option<SubjectDetail> {
    let (s, detail) = book.open.as_ref()?;
    let docs = detail
        .docs
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let path = book
                .data
                .local
                .iter()
                .find(|r| r.subject.same(s) && r.doc.key == d.key)
                .map(|r| {
                    r.doc
                        .file(&r.doc.dir(&r.subject))
                        .to_string_lossy()
                        .into_owned()
                });
            DocInfo {
                index: i as u32,
                section: d.section.clone(),
                name: d.name.clone(),
                size: version_label(d, &detail.docs),
                path,
                online: !d.url.is_empty(),
            }
        })
        .collect();
    Some(SubjectDetail {
        id: id(s),
        name: s.course.name.clone(),
        page: format!("{}/course/view.php?id={}", s.site.url, s.course.id),
        docs,
        links: detail
            .links
            .iter()
            .map(|l| LinkInfo {
                section: l.section.clone(),
                name: l.name.clone(),
                url: l.url.clone(),
            })
            .collect(),
        teachers: detail
            .teachers
            .iter()
            .map(|(name, email)| Teacher {
                name: name.clone(),
                email: email.clone(),
            })
            .collect(),
        errors: detail.errors.clone(),
    })
}

/// A course's documents, links and teachers, read from Courses.
#[uniffi::export]
pub fn subject_detail(subject: String) -> std::result::Result<SubjectDetail, LumusError> {
    static OPEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    use std::sync::atomic::Ordering;
    let request = OPEN.fetch_add(1, Ordering::Relaxed) + 1;
    let subject = guard()
        .as_ref()
        .and_then(|b| b.data.subjects.iter().find(|s| id(s) == subject).cloned())
        .ok_or("Không tìm thấy môn này. Hãy tải lại.")?;
    let mut found = detail(&subject, false).unwrap_or_else(|e| Detail {
        errors: vec![e.to_owned()],
        ..Detail::default()
    });
    subject.token()?;
    let mut book = guard();
    if OPEN.load(Ordering::Relaxed) != request {
        return Err("Môn học đã đổi.".into());
    }
    let book = book.get_or_insert_with(Book::default);
    // Copies kept on the phone stay listed even when Courses no longer offers them.
    for r in &book.data.local {
        if r.subject.same(&subject) && !found.docs.iter().any(|d| d.key == r.doc.key) {
            found.docs.push(r.doc.clone());
        }
    }
    book.open = Some((subject, found));
    Ok(info(book).unwrap())
}

#[uniffi::export]
pub fn subject_contacts(subject: String) -> std::result::Result<SubjectDetail, LumusError> {
    let s = guard()
        .as_ref()
        .and_then(|b| b.open.as_ref())
        .filter(|(s, _)| id(s) == subject)
        .map(|(s, _)| s.clone())
        .ok_or("Môn học đã đổi.")?;
    let contacts = detail(&s, true)?;
    let mut book = guard();
    let book = book.as_mut().ok_or("Môn học đã đổi.")?;
    let (_, found) = book
        .open
        .as_mut()
        .filter(|(open, _)| open.same(&s))
        .ok_or("Môn học đã đổi.")?;
    found.teachers = contacts.teachers;
    found.errors.extend(contacts.errors);
    Ok(info(book).unwrap())
}

fn chosen(index: u32) -> std::result::Result<Saved, LumusError> {
    let book = guard();
    let (subject, detail) = book
        .as_ref()
        .and_then(|b| b.open.as_ref())
        .ok_or("Môn học chưa mở.")?;
    let doc = detail
        .docs
        .get(index as usize)
        .ok_or("Không tìm thấy tài liệu.")?;
    Ok(Saved {
        subject: subject.clone(),
        doc: doc.clone(),
    })
}

/// Downloads a document of the open course and returns the course again, with the file's path.
#[uniffi::export]
pub fn subject_download(
    subject: String,
    index: u32,
) -> std::result::Result<SubjectDetail, LumusError> {
    let item = chosen(index)?;
    if id(&item.subject) != subject {
        return Err("Môn học đã đổi.".into());
    }
    if item.doc.url.is_empty() {
        return Err("Tài liệu này không còn trên Courses.".into());
    }
    let expected = item.subject.clone();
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
        }
    }
    let book = guard();
    let current = book
        .as_ref()
        .filter(|b| b.open.as_ref().is_some_and(|(s, _)| s.same(&expected)));
    current
        .and_then(info)
        .ok_or_else(|| "Môn học đã đổi.".into())
}

/// Deletes the phone's copy of a document.
#[uniffi::export]
pub fn subject_remove(
    subject: String,
    index: u32,
) -> std::result::Result<SubjectDetail, LumusError> {
    let item = chosen(index)?;
    if id(&item.subject) != subject {
        return Err("Môn học đã đổi.".into());
    }
    remove_copy(&item.doc, &item.doc.dir(&item.subject))?;
    let mut book = guard();
    let b = book.as_mut().ok_or("Môn học đã đổi.")?;
    if b.open.as_ref().is_none_or(|(s, _)| id(s) != subject) {
        return Err("Môn học đã đổi.".into());
    }
    b.data
        .local
        .retain(|r| !(r.subject.same(&item.subject) && r.doc.key == item.doc.key));
    // A copy Courses no longer offers leaves the list with its file.
    if item.doc.url.is_empty()
        && let Some((_, detail)) = b.open.as_mut()
    {
        detail.docs.retain(|d| d.key != item.doc.key);
    }
    info(b).ok_or_else(|| "Môn học đã đổi.".into())
}

#[uniffi::export]
pub fn subject_set_ended(subject: String, ended: bool) -> std::result::Result<(), LumusError> {
    let book = guard();
    let s = book
        .as_ref()
        .and_then(|b| b.data.subjects.iter().find(|s| id(s) == subject))
        .ok_or("Môn học đã đổi.")?;
    let (term, code) = s.end_key();
    let mut saved = Ended::load()?;
    if saved.contains(&term, code) != ended {
        saved.toggle(term, code, Local::now().date_naive(), false)?;
        crate::ui::exams::mobile::forget();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn forget_drops_the_kept_catalog() {
        *super::guard() = Some(super::Book::default());
        super::forget();
        assert!(super::guard().is_none());
    }
}
