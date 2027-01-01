// The school news tab for Android: the desktop's feed, filters and bookmarks behind plain calls.
use super::*;
use crate::api::{LumusError, unix};
use std::sync::{Arc, Mutex, MutexGuard};

static NEWS: Mutex<Option<MobileNews>> = Mutex::new(None);
// What reading a post's attachments is doing now, for the reminder form.
pub(crate) static SCAN: Mutex<String> = Mutex::new(String::new());

#[uniffi::export(with_foreign)]
pub trait NewsPreview: Send + Sync {
    fn on_preview(&self, book: NewsBook);
}

#[derive(uniffi::Record)]
pub struct NewsPost {
    pub search_text: String,
    pub title: String,
    pub link: String,
    pub day: i64,
    pub topic: String,
    // Why the post is not for this student, such as "Chương trình khác".
    pub hidden: Option<String>,
    // Why it is, such as "Đúng khóa 2024".
    pub reason: Option<String>,
    pub saved: bool,
    pub ignored: bool,
    // The title without "Thông báo về việc" and the like, for a row.
    pub headline: String,
    pub due: Option<NewsDue>,
    // Most students it is for must act on it, unlike an event or a job.
    pub duty: bool,
    // "Hôm qua", "Tuần này"…
    pub group: String,
    pub unread: bool,
    pub audience: Option<String>,
    // The original has files to download.
    pub attached: bool,
}

/// The next deadline a post names, or the last one once all have passed.
#[derive(uniffi::Record)]
pub struct NewsDue {
    pub day: i64,
    pub time: String,
    pub expired: bool,
    pub quote: String,
}

#[derive(uniffi::Record)]
pub struct NewsBook {
    pub posts: Vec<NewsPost>,
    pub saved: Vec<NewsPost>,
    pub topics: Vec<String>,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub end: bool,
    // Feed pages read in this refresh; the first three make up the kept copy.
    pub pages: u32,
    pub initial: u32,
    pub year: Option<i32>,
}

#[derive(Default)]
struct Meta {
    hidden: Option<&'static str>,
    reason: Option<String>,
    due: Option<read::Due>,
}

#[derive(Default)]
struct MobileMetaSlot {
    day: chrono::NaiveDate,
    studies: Studies,
    year: Option<i32>,
    posts_rev: u64,
    len: usize,
    first_link: String,
    last_link: String,
    first_title: String,
    entries: Vec<Meta>,
}

impl MobileMetaSlot {
    fn meta_for<'a>(
        &'a mut self,
        posts: &[Post],
        studies: &Studies,
        year: Option<i32>,
        posts_rev: u64,
        now: NaiveDateTime,
    ) -> &'a [Meta] {
        let first_link = posts.first().map_or("", |p| p.link.as_str());
        let last_link = posts.last().map_or("", |p| p.link.as_str());
        let first_title = posts.first().map_or("", |p| p.title.as_str());
        let hit = self.posts_rev == posts_rev
            && self.day == now.date()
            && self.studies == *studies
            && self.year == year
            && self.len == posts.len()
            && self.first_link == first_link
            && self.last_link == last_link
            && self.first_title == first_title;
        if !hit {
            self.day = now.date();
            self.studies = *studies;
            self.year = year;
            self.posts_rev = posts_rev;
            self.len = posts.len();
            self.first_link = first_link.to_owned();
            self.last_link = last_link.to_owned();
            self.first_title = first_title.to_owned();
            self.entries = posts
                .iter()
                .map(|post| Meta {
                    hidden: post.hidden(studies, year),
                    reason: post
                        .reason(studies, year)
                        .or_else(|| sources::origin_label(&post.origin).map(str::to_owned)),
                    due: post.due(now),
                })
                .collect();
        }
        &self.entries
    }
}

struct MobileNews {
    state: State,
    posts_rev: u64,
    posts_meta: MobileMetaSlot,
    saved_meta: MobileMetaSlot,
}

impl MobileNews {
    fn from_state(state: State) -> Self {
        Self {
            state,
            posts_rev: 1,
            posts_meta: MobileMetaSlot::default(),
            saved_meta: MobileMetaSlot::default(),
        }
    }
}

pub(in crate::ui) fn change_posts() -> Vec<Post> {
    let mut posts = fs::read(platform::data_dir().join("news-front.json"))
        .map_or_else(|_| vec![], |b| unpack(&b));
    posts.extend(guard().as_ref().unwrap().state.posts.iter().cloned());
    posts
}

// The saved news files were removed; the next call rebuilds the feed from disk.
pub(crate) fn forget() {
    *NEWS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn guard() -> MutexGuard<'static, Option<MobileNews>> {
    let mut news = NEWS.lock().unwrap_or_else(|e| e.into_inner());
    if news.is_none() {
        let mut state = State::new(false);
        state.posts = cached();
        state.year = saved_intake();
        *news = Some(MobileNews::from_state(state));
    }
    news
}

fn merge_preview_posts(existing: &mut Vec<Post>, incoming: Vec<Post>) {
    if incoming.is_empty() {
        return;
    }
    let prev = std::mem::take(existing);
    let mut merged = Vec::with_capacity(incoming.len() + prev.len());
    let mut seen = std::collections::BTreeSet::new();
    for post in incoming.into_iter().chain(prev) {
        if seen.insert(post.link.clone()) {
            merged.push(post);
        }
    }
    merged.sort_by_key(|p| std::cmp::Reverse(p.date));
    *existing = merged;
}

// The desktop's Loaded step: newer posts replace their older copies, keeping the cached tail.
fn loaded(mobile: &mut MobileNews, reset: bool, result: Result<(Vec<Post>, sources::FeedCursor)>) {
    let state = &mut mobile.state;
    state.loading = false;
    match result {
        Err(e) => {
            state.error = Some(e);
            state.retry_initial = reset;
        }
        Ok((posts, next_cursor)) => {
            state.error = None;
            if reset {
                state.fresh = 0;
                state.batches = 1;
            } else {
                state.batches = state.batches.saturating_add(1);
            }
            for post in posts {
                if let Some(i) = state.posts.iter().position(|p| p.link == post.link) {
                    if i < state.fresh {
                        continue;
                    }
                    state.posts.remove(i);
                }
                state.posts.insert(state.fresh, post);
                state.fresh += 1;
            }
            if reset {
                state.posts.truncate(state.fresh);
            }
            state.end = next_cursor.is_exhausted();
            if reset || state.posts.len() <= CACHE_LIMIT {
                save_snapshot(&state.posts, &next_cursor);
            }
            state.cursor = Some(next_cursor);
            mobile.posts_rev = mobile.posts_rev.wrapping_add(1);
        }
    }
}

fn fetch_cursor(
    reset: bool,
    prev: Option<sources::FeedCursor>,
    fetch_gen: u64,
    ep: u64,
    query: &str,
    preview: Option<&Arc<dyn NewsPreview>>,
) {
    let studies = Studies::saved();
    let result = if reset
        && prev.is_none()
        && let Some(cb) = preview
    {
        sources::fetch_initial_with_preview(&studies, |fast_posts| {
            if fast_posts.is_empty() {
                return;
            }
            let book = {
                let mut news = guard();
                let mobile = news.as_mut().unwrap();
                if crate::account::epoch() != ep
                    || mobile.state.fetch_gen != fetch_gen
                    || !mobile.state.loading
                {
                    return;
                }
                merge_preview_posts(&mut mobile.state.posts, fast_posts);
                mobile.posts_rev = mobile.posts_rev.wrapping_add(1);
                render_cached(mobile, &studies, query, Local::now().naive_local())
            };
            cb.on_preview(book);
        })
    } else {
        fetch_batch(prev.as_ref(), &studies)
    };
    let mut news = guard();
    let mobile = news.as_mut().unwrap();
    if crate::account::epoch() != ep {
        mobile.state.loading = false;
        return;
    }
    if mobile.state.fetch_gen != fetch_gen {
        return;
    }
    loaded(mobile, reset, result);
}

#[uniffi::export]
pub fn cached_news(query: String) -> NewsBook {
    view(&query)
}

fn view(query: &str) -> NewsBook {
    let mut news = guard();
    let mobile = news.as_mut().unwrap();
    render_cached(mobile, &Studies::saved(), query, Local::now().naive_local())
}

/// The desktop preview's posts as of `today`; reads and writes nothing.
pub(crate) fn sample(today: chrono::NaiveDate) -> NewsBook {
    let mut mobile = MobileNews::from_state(State::samples(today));
    let now = today.and_time(Local::now().time());
    render_cached(&mut mobile, &Studies::default(), "", now)
}

#[allow(clippy::too_many_arguments)]
fn render_list(
    posts: &[Post],
    meta_slot: &mut MobileMetaSlot,
    studies: &Studies,
    year: Option<i32>,
    posts_rev: u64,
    saved: &std::collections::BTreeSet<&str>,
    ignored_set: &std::collections::BTreeSet<String>,
    opened: &[String],
    query: &str,
    now: NaiveDateTime,
) -> Vec<NewsPost> {
    let meta = meta_slot.meta_for(posts, studies, year, posts_rev, now);
    let day = |day: chrono::NaiveDate| unix(day.and_time(chrono::NaiveTime::MIN));
    let mut rows: Vec<(usize, &Post)> = posts
        .iter()
        .enumerate()
        .filter(|(_, p)| p.matches(query))
        .collect();
    if !query.is_empty() {
        rows.sort_by_key(|(_, p)| std::cmp::Reverse(p.relevance(query)));
    }
    rows.into_iter()
        .map(|(idx, post)| {
            let ignored = ignored_set.contains(&post.link);
            let meta = &meta[idx];
            NewsPost {
                search_text: post.chat_text(),
                title: post.title.clone(),
                link: post.link.clone(),
                day: day(post.date),
                topic: post.topic.into(),
                hidden: if ignored {
                    Some("Không quan tâm".into())
                } else {
                    meta.hidden.map(str::to_owned)
                },
                reason: meta.reason.clone(),
                saved: saved.contains(post.link.as_str()),
                ignored,
                headline: read::headline(&post.title),
                due: meta.due.as_ref().map(|due| NewsDue {
                    day: day(due.day),
                    time: due.time.clone(),
                    expired: due.expired,
                    quote: due.quote.clone(),
                }),
                duty: post.duty(),
                group: read::period(post.date, now.date()).into(),
                unread: meta.hidden.is_none() && !ignored && post.unread(opened, now.date()),
                audience: post.audience(),
                attached: !post.files.trim().is_empty(),
            }
        })
        .collect()
}

fn render_cached(
    mobile: &mut MobileNews,
    studies: &Studies,
    query: &str,
    now: NaiveDateTime,
) -> NewsBook {
    let query = words(query);
    let state = &mobile.state;
    let saved: std::collections::BTreeSet<&str> =
        state.saved.iter().map(|p| p.link.as_str()).collect();
    let posts = render_list(
        &state.posts,
        &mut mobile.posts_meta,
        studies,
        state.year,
        mobile.posts_rev,
        &saved,
        &state.ignored,
        &state.read,
        &query,
        now,
    );
    let saved_posts = render_list(
        &state.saved,
        &mut mobile.saved_meta,
        studies,
        state.year,
        mobile.posts_rev,
        &saved,
        &state.ignored,
        &state.read,
        &query,
        now,
    );
    let early = too_early(state.year, now.date());
    NewsBook {
        posts,
        saved: saved_posts,
        // Graduation news is only for students from year four on.
        topics: TOPICS
            .iter()
            .filter(|t| !(early && **t == TOPICS[2]))
            .map(|t| t.to_string())
            .collect(),
        error: state.error.map(str::to_owned),
        notice: state.preference_error.map(str::to_owned),
        end: state.end,
        pages: state.batches,
        initial: 1,
        year: state.year,
    }
}

fn news_inner(refresh: bool, query: String, preview: Option<Arc<dyn NewsPreview>>) -> NewsBook {
    let ep = crate::account::epoch();
    let (first, fetch_gen, check) = {
        let mut news = guard();
        let state = &mut news.as_mut().unwrap().state;
        let first = (refresh || state.batches == 0) && !state.loading;
        if first {
            state.fetch_gen += 1;
            state.loading = true;
            state.error = None;
        }
        let fetch_gen = state.fetch_gen;
        let check = !state.checked && state.year.is_none();
        if state.year.is_some() {
            state.checked = true;
        }
        (first, fetch_gen, check)
    };
    std::thread::scope(|scope| {
        if check {
            scope.spawn(|| {
                let studies = Studies::saved();
                let sites = crate::synced_sites(&studies, &crate::saved_off());
                if let Ok((found, answered)) = detect_with_status(sites)
                    && crate::account::epoch() == ep
                {
                    let mut news = guard();
                    let state = &mut news.as_mut().unwrap().state;
                    if let Some(year) = found {
                        state.year = Some(year);
                    }
                    if answered || found.is_some() {
                        state.checked = true;
                    }
                }
            });
        }
        if first {
            fetch_cursor(true, None, fetch_gen, ep, &query, preview.as_ref());
        }
    });
    view(&query)
}

/// School news. `refresh` fetches the latest cursor batch; otherwise the kept copy is shown.
#[uniffi::export]
pub fn news(refresh: bool, query: String) -> NewsBook {
    news_inner(refresh, query, None)
}

/// School news with incremental preview callbacks before the full initial batch resolves.
#[uniffi::export]
pub fn news_stream(refresh: bool, query: String, preview: Arc<dyn NewsPreview>) -> NewsBook {
    news_inner(refresh, query, Some(preview))
}

/// Older posts, one cursor batch at a time.
#[uniffi::export]
pub fn news_more(query: String) -> NewsBook {
    let ep = crate::account::epoch();
    let next = {
        let mut news = guard();
        let state = &mut news.as_mut().unwrap().state;
        (!state.loading && !state.end && state.batches > 0).then(|| {
            state.loading = true;
            state.error = None;
            (state.cursor.clone(), state.fetch_gen)
        })
    };
    if let Some((prev, fetch_gen)) = next {
        fetch_cursor(false, prev, fetch_gen, ep, &query, None);
    }
    view(&query)
}

/// Saves a post for later, or forgets it.
#[uniffi::export]
pub fn news_bookmark(link: String) -> std::result::Result<(), LumusError> {
    let mut news = guard();
    let mobile = news.as_mut().unwrap();
    let mut saved = mobile.state.saved.clone();
    if let Some(i) = saved.iter().position(|p| p.link == link) {
        saved.remove(i);
    } else if let Some(post) = mobile.state.posts.iter().find(|p| p.link == link) {
        if saved.len() >= SAVED_LIMIT {
            return Err("Đã lưu 30 tin. Bỏ lưu một tin trước khi thêm.".into());
        }
        saved.insert(0, post.clone());
    }
    save_bookmarks(&saved)?;
    mobile.state.saved = saved;
    mobile.posts_rev = mobile.posts_rev.wrapping_add(1);
    Ok(())
}

/// Marks a post as not of interest, or takes that back.
#[uniffi::export]
pub fn news_ignore(link: String) -> std::result::Result<(), LumusError> {
    let mut news = guard();
    let mobile = news.as_mut().unwrap();
    let mut hidden = mobile.state.ignored.clone();
    if !hidden.remove(&link) {
        hidden.insert(link);
    }
    save_ignored(&hidden)?;
    mobile.state.ignored = hidden;
    mobile.posts_rev = mobile.posts_rev.wrapping_add(1);
    Ok(())
}

/// Notes that a post was opened, so it no longer shows as new.
#[uniffi::export]
pub fn news_opened(link: String) {
    let mut news = guard();
    let state = &mut news.as_mut().unwrap().state;
    if read::open(&mut state.read, &link) {
        read::save_opened(&state.read);
    }
}

/// The intake year read from the student number, for ranking a post's attachments.
pub(crate) fn year() -> Option<i32> {
    guard().as_ref().and_then(|s| s.state.year)
}

/// A paragraph of an article, or a table when it has rows.
#[derive(uniffi::Record)]
pub struct NewsBlock {
    pub text: String,
    pub item: bool,
    // The name of a part of the article.
    pub head: bool,
    // The words in it that give the deadline.
    pub mark: Option<String>,
    pub rows: Vec<Vec<NewsCell>>,
    // Of each column, together wider than the screen when words need it.
    pub widths: Vec<u16>,
}
#[derive(uniffi::Record)]
pub struct NewsCell {
    pub text: String,
    pub span: u32,
    // The cell above reaches down here.
    pub joined: bool,
}

/// The article as its page lays it out, for a screen with this much room; empty if not read yet.
#[uniffi::export]
pub fn news_article(link: String, room: f32) -> Vec<NewsBlock> {
    let news = guard();
    let Some(mobile) = news.as_ref() else {
        return vec![];
    };
    let state = &mobile.state;
    let mut posts = state.posts.iter().chain(&state.saved);
    let Some(post) = posts.find(|p| p.link == link) else {
        return vec![];
    };
    let blocks = post.blocks();
    let due = post.due(Local::now().naive_local());
    let cited = due.and_then(|due| Post::cited(&blocks, &due));
    let cited = cited.map(|(i, words)| (i, words.to_owned()));
    blocks
        .into_iter()
        .enumerate()
        .map(|(i, block)| match block {
            Block::Line { text, item, head } => NewsBlock {
                text: text.into(),
                item,
                head,
                mark: cited.as_ref().filter(|c| c.0 == i).map(|c| c.1.clone()),
                rows: vec![],
                widths: vec![],
            },
            Block::Table { rows } => NewsBlock {
                text: String::new(),
                item: false,
                head: false,
                mark: None,
                widths: column_widths(&rows, room),
                rows: rows
                    .into_iter()
                    .map(|row| {
                        row.into_iter()
                            .map(|c| NewsCell {
                                text: c.text,
                                span: c.span as u32,
                                joined: c.joined,
                            })
                            .collect()
                    })
                    .collect(),
            },
        })
        .collect()
}

/// The deadlines a post's text mentions, for "Nhắc tôi".
pub(crate) fn post_source(link: &str) -> Option<(String, String)> {
    let news = guard();
    let state = &news.as_ref()?.state;
    state
        .posts
        .iter()
        .chain(&state.saved)
        .find(|p| p.link == link)
        .map(|p| (p.title.clone(), p.text()))
}

#[cfg(test)]
pub(crate) fn verify_saved_news() {
    let dir = platform::data_dir();
    let partial = br#"[["unrecognized"]]"#;
    fs::write(dir.join("news-saved.json"), partial).unwrap();
    assert!(save_bookmarks(&[]).is_err());
    assert_eq!(fs::read(dir.join("news-saved.json")).unwrap(), partial);
    let hidden = std::collections::BTreeSet::from(["https://hcmus.edu.vn/article".to_string()]);
    save_ignored(&hidden).unwrap();
    assert_eq!(ignored(), hidden);
    fs::write(dir.join("news-ignored.json"), b"broken").unwrap();
    assert!(save_ignored(&hidden).is_err());
    assert_eq!(fs::read(dir.join("news-ignored.json")).unwrap(), b"broken");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_post(title: &str, link: &str, days_ago: u64, origin: &str) -> Post {
        let day =
            chrono::NaiveDate::from_ymd_opt(2026, 12, 18).unwrap() - chrono::Days::new(days_ago);
        let words = words(title);
        Post {
            title: title.into(),
            link: link.into(),
            date: day,
            topic: topic(&words),
            words,
            tags: String::new(),
            body: String::new(),
            complete: false,
            source: String::new(),
            files: String::new(),
            fetched: 1,
            origin: origin.into(),
        }
    }

    #[test]
    fn merge_preview_posts_deduplicates_and_sorts_newest_first() {
        let mut existing = vec![
            sample_post("Tin cũ", "https://hcmus.edu.vn/a", 5, "hcmus"),
            sample_post("Bản cũ hơn", "https://hcmus.edu.vn/shared", 3, "hcmus"),
        ];
        let incoming = vec![
            sample_post("Bản mới hơn", "https://hcmus.edu.vn/shared", 1, "hcmus"),
            sample_post("Tin khoa mới", "https://fit.hcmus.edu.vn/b", 0, "cntt"),
        ];
        merge_preview_posts(&mut existing, incoming);
        assert_eq!(existing.len(), 3);
        assert_eq!(existing[0].link, "https://fit.hcmus.edu.vn/b");
        assert_eq!(existing[1].title, "Bản mới hơn");
        assert_eq!(existing[2].link, "https://hcmus.edu.vn/a");
    }

    #[test]
    fn mobile_meta_cache_reuses_and_invalidates_on_revision_or_profile_change() {
        let posts = vec![sample_post(
            "Thông báo học vụ khóa 2024",
            "https://fit.hcmus.edu.vn/1",
            0,
            "cntt",
        )];
        let mut slot = MobileMetaSlot::default();
        let studies = Studies::default();
        let now = "2026-12-18T08:00:00".parse().unwrap();
        let first = slot.meta_for(&posts, &studies, Some(2024), 1, now);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].reason.as_deref(), Some("Đúng khóa 2024"));

        let second = slot.meta_for(&posts, &studies, Some(2024), 1, now);
        assert_eq!(second.len(), 1);

        let after_rev = slot.meta_for(&posts, &studies, Some(2024), 2, now);
        assert_eq!(after_rev.len(), 1);
        assert_eq!(slot.posts_rev, 2);

        let after_year = slot.meta_for(&posts, &studies, Some(2025), 2, now);
        assert_eq!(after_year[0].hidden, Some("Khóa khác"));
    }
}
