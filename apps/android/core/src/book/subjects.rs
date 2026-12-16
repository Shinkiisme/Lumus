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

#[derive(uniffi::Record)]
pub struct SubjectInfo {
    // Site key and Moodle course id, stable across reloads.
    pub id: String,
    pub site: String,
    pub name: String,
    pub short: String,
    // "25-26/1", or empty when the course does not say.
    pub term: String,
    pub saved: u32,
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
    let studies = Studies::saved();
    let sites = crate::synced_sites(&studies, &crate::saved_off());
    let data = catalog(sites, online)?;
    let list = SubjectList {
        subjects: data
            .subjects
            .iter()
            .map(|s| SubjectInfo {
                id: id(s),
                site: s.site.name.into(),
                name: s.course.name.clone(),
                short: s.course.short.clone(),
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
    let subject = guard()
        .as_ref()
        .and_then(|b| b.data.subjects.iter().find(|s| id(s) == subject).cloned())
        .ok_or("Không tìm thấy môn này. Hãy tải lại.")?;
    let mut found = detail(&subject, false).unwrap_or_else(|e| Detail {
        errors: vec![e.to_owned()],
        ..Detail::default()
    });
    match detail(&subject, true) {
        Ok(contacts) => {
            found.teachers = contacts.teachers;
            found.errors.extend(contacts.errors);
        }
        Err(e) => found.errors.push(e.into()),
    }
    let mut book = guard();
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
pub fn subject_download(index: u32) -> std::result::Result<SubjectDetail, LumusError> {
    let item = chosen(index)?;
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
        download(&item, |_| {})?;
        if let Some(b) = guard().as_mut() {
            b.data.local.push(item);
        }
    }
    let book = guard();
    Ok(info(book.as_ref().unwrap()).unwrap())
}

/// Deletes the phone's copy of a document.
#[uniffi::export]
pub fn subject_remove(index: u32) -> std::result::Result<SubjectDetail, LumusError> {
    let item = chosen(index)?;
    remove_copy(&item.doc, &item.doc.dir(&item.subject))?;
    let mut book = guard();
    let b = book.as_mut().unwrap();
    b.data
        .local
        .retain(|r| !(r.subject.same(&item.subject) && r.doc.key == item.doc.key));
    // A copy Courses no longer offers leaves the list with its file.
    if item.doc.url.is_empty()
        && let Some((_, detail)) = b.open.as_mut()
    {
        detail.docs.retain(|d| d.key != item.doc.key);
    }
    Ok(info(b).unwrap())
}
