// The school news tab for Android: the desktop's feed, filters and bookmarks behind plain calls.
use super::*;
use crate::api::{LumusError, unix};
use std::sync::{Mutex, MutexGuard};

static NEWS: Mutex<Option<State>> = Mutex::new(None);
// What reading a post's attachments is doing now, for the reminder form.
pub(crate) static SCAN: Mutex<String> = Mutex::new(String::new());

#[derive(uniffi::Record)]
pub struct NewsPost {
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

pub(in crate::ui) fn change_posts() -> Vec<Post> {
    let mut posts = fs::read(platform::data_dir().join("news-front.json"))
        .map_or_else(|_| vec![], |b| unpack(&b));
    posts.extend(guard().as_ref().unwrap().posts.iter().cloned());
    posts
}

// The saved news files were removed; the next call rebuilds the feed from disk.
pub(crate) fn forget() {
    *NEWS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn guard() -> MutexGuard<'static, Option<State>> {
    let mut news = NEWS.lock().unwrap_or_else(|e| e.into_inner());
    if news.is_none() {
        let mut state = State::new(false);
        state.posts = cached();
        state.year = saved_intake();
        *news = Some(state);
    }
    news
}

// The desktop's Loaded step: newer posts replace their older copies, keeping the cached tail.
fn loaded(
    state: &mut State,
    reset: bool,
    result: Result<(Vec<Post>, sources::FeedCursor)>,
) {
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
            if reset {
                let mut snapshot = state.posts.clone();
                for p in next_cursor.buffered() {
                    if !snapshot.iter().any(|existing| existing.link == p.link) {
                        snapshot.push(p.clone());
                    }
                }
                snapshot.sort_by_key(|p| std::cmp::Reverse(p.date));
                if fs::create_dir_all(platform::data_dir()).is_err()
                    || reminders::save(&cache_path(), &pack(&snapshot)).is_err()
                {
                    eprintln!("Không lưu được tin trường.");
                }
            }
            state.cursor = Some(next_cursor);
        }
    }
}

fn fetch_cursor(
    reset: bool,
    prev: Option<sources::FeedCursor>,
    fetch_gen: u64,
    ep: u64,
) {
    let studies = Studies::saved();
    let result = fetch_batch(prev.as_ref(), &studies);
    let mut news = guard();
    let state = news.as_mut().unwrap();
    if crate::account::epoch() != ep {
        state.loading = false;
        return;
    }
    if state.fetch_gen != fetch_gen {
        return;
    }
    loaded(state, reset, result);
}

#[uniffi::export]
pub fn cached_news(query: String) -> NewsBook {
    view(&query)
}

fn view(query: &str) -> NewsBook {
    render(guard().as_ref().unwrap(), &Studies::saved(), query)
}

/// The desktop preview's posts as of `today`; reads and writes nothing.
pub(crate) fn sample(today: chrono::NaiveDate) -> NewsBook {
    render(&State::samples(today), &Studies::default(), "")
}

fn render(state: &State, studies: &Studies, query: &str) -> NewsBook {
    let query = words(query);
    let saved: std::collections::BTreeSet<&str> =
        state.saved.iter().map(|p| p.link.as_str()).collect();
    let list = |posts: &[Post]| {
        let mut list: Vec<&Post> = posts.iter().filter(|p| p.matches(&query)).collect();
        if !query.is_empty() {
            list.sort_by_key(|p| std::cmp::Reverse(p.relevance(&query)));
        }
        list.into_iter()
            .map(|post| {
                let ignored = state.ignored.contains(&post.link);
                NewsPost {
                    title: post.title.clone(),
                    link: post.link.clone(),
                    day: unix(post.date.and_time(chrono::NaiveTime::MIN)),
                    topic: post.topic.into(),
                    hidden: if ignored {
                        Some("Không quan tâm".into())
                    } else {
                        post.hidden(studies, state.year).map(str::to_owned)
                    },
                    reason: post
                        .reason(studies, state.year)
                        .or_else(|| sources::origin_label(&post.origin).map(str::to_owned)),
                    saved: saved.contains(post.link.as_str()),
                    ignored,
                }
            })
            .collect()
    };
    let early = too_early(state.year, Local::now().date_naive());
    NewsBook {
        posts: list(&state.posts),
        saved: list(&state.saved),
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

/// School news. `refresh` fetches the latest cursor batch; otherwise the kept copy is shown.
#[uniffi::export]
pub fn news(refresh: bool, query: String) -> NewsBook {
    let ep = crate::account::epoch();
    let (first, fetch_gen, check) = {
        let mut news = guard();
        let state = news.as_mut().unwrap();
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
                    let state = news.as_mut().unwrap();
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
            fetch_cursor(true, None, fetch_gen, ep);
        }
    });
    view(&query)
}

/// Older posts, one cursor batch at a time.
#[uniffi::export]
pub fn news_more(query: String) -> NewsBook {
    let ep = crate::account::epoch();
    let next = {
        let mut news = guard();
        let state = news.as_mut().unwrap();
        (!state.loading && !state.end && state.batches > 0).then(|| {
            state.loading = true;
            state.error = None;
            (state.cursor.clone(), state.fetch_gen)
        })
    };
    if let Some((prev, fetch_gen)) = next {
        fetch_cursor(false, prev, fetch_gen, ep);
    }
    view(&query)
}

/// Saves a post for later, or forgets it.
#[uniffi::export]
pub fn news_bookmark(link: String) -> std::result::Result<(), LumusError> {
    let mut news = guard();
    let state = news.as_mut().unwrap();
    let mut saved = state.saved.clone();
    if let Some(i) = saved.iter().position(|p| p.link == link) {
        saved.remove(i);
    } else if let Some(post) = state.posts.iter().find(|p| p.link == link) {
        if saved.len() >= SAVED_LIMIT {
            return Err("Đã lưu 30 tin. Bỏ lưu một tin trước khi thêm.".into());
        }
        saved.insert(0, post.clone());
    }
    fs::create_dir_all(platform::data_dir()).map_err(|_| "Không lưu được tin.")?;
    reminders::save(&platform::data_dir().join("news-saved.json"), &pack(&saved))
        .map_err(|_| "Không lưu được tin.")?;
    state.saved = saved;
    Ok(())
}

/// Marks a post as not of interest, or takes that back.
#[uniffi::export]
pub fn news_ignore(link: String) -> std::result::Result<(), LumusError> {
    let mut news = guard();
    let state = news.as_mut().unwrap();
    let mut hidden = state.ignored.clone();
    if !hidden.remove(&link) {
        hidden.insert(link);
    }
    let bytes = serde_json::to_vec(&hidden).map_err(|_| "Không lưu được lựa chọn.")?;
    fs::create_dir_all(platform::data_dir()).map_err(|_| "Không lưu được lựa chọn.")?;
    reminders::save(&platform::data_dir().join("news-ignored.json"), &bytes)
        .map_err(|_| "Không lưu được lựa chọn.")?;
    state.ignored = hidden;
    Ok(())
}

/// The intake year read from the student number, for ranking a post's attachments.
pub(crate) fn year() -> Option<i32> {
    guard().as_ref().and_then(|s| s.year)
}

/// The deadlines a post's text mentions, for "Nhắc tôi".
pub(crate) fn post_source(link: &str) -> Option<(String, String)> {
    let news = guard();
    let state = news.as_ref()?;
    state
        .posts
        .iter()
        .chain(&state.saved)
        .find(|p| p.link == link)
        .map(|p| (p.title.clone(), p.source.clone()))
}
