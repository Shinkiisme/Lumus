// Public news attachments only. The renderer and OCR process never receive a URL.
use super::*;
use personal::Hint;
use serde::{Deserialize, Serialize};
use std::{
    io::Write,
    process::{Command, Stdio},
    sync::{Mutex, Weak},
};

const MAX_CACHE: usize = 10_000_000;
const MAX_FILES: usize = 4;
const MAX_PAGES: usize = 8;
const PARTIAL: &str = "Chưa đọc hết PDF. Kiểm tra thêm trong tin gốc.";
#[cfg(not(target_os = "macos"))]
const TOOLS: &str =
    "Máy cần cài Poppler và Tesseract để đọc PDF dạng ảnh quét. Bạn vẫn có thể tự nhập hạn.";
#[cfg(target_os = "macos")]
const TOOLS: &str =
    "Máy Mac này chưa đọc được chữ tiếng Việt trong bản quét. Bạn vẫn có thể nhập hạn.";

// On macOS this program reads PDFs itself with PDFKit and Vision, in a child process.
#[cfg(target_os = "macos")]
pub(super) fn tool(name: &str) -> Option<Command> {
    let mut cmd = Command::new(std::env::current_exe().ok()?);
    cmd.arg(format!("--{name}"));
    Some(cmd)
}

#[cfg(not(target_os = "macos"))]
pub(super) fn tool(name: &str) -> Option<Command> {
    #[cfg(target_os = "android")]
    {
        let _ = name;
        None
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        // Android has no such tools in /usr/bin, so PDFs there are read without them.
        let system = std::path::PathBuf::from("/usr/bin").join(name);
        if system.is_file() {
            return Some(Command::new(system));
        }
        std::env::var_os("PATH").and_then(|paths| {
            std::env::split_paths(&paths).find_map(|dir| {
                let candidate = dir.join(name);
                let meta = candidate.metadata().ok()?;
                (meta.is_file() && (meta.permissions().mode() & 0o111) != 0)
                    .then(|| Command::new(candidate))
            })
        })
    }
    #[cfg(windows)]
    {
        let local = std::env::current_exe()
            .ok()?
            .with_file_name(format!("{name}.exe"));
        let bundled = local
            .with_file_name("pdf-tools")
            .join(format!("{name}.exe"));
        let path = if bundled.is_file() {
            bundled
        } else if name == "tesseract" && !local.is_file() {
            std::path::PathBuf::from(std::env::var_os("ProgramFiles")?)
                .join("Tesseract-OCR/tesseract.exe")
        } else {
            local
        };
        path.is_file().then(|| Command::new(path))
    }
}

pub(super) fn run(cmd: &mut Command, input: &[u8], limit: usize) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    let mut child = cmd
        .env("OMP_THREAD_LIMIT", "1")
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let stdout = child.stdout.take()?;
    std::thread::scope(|scope| {
        scope.spawn(move || {
            let _ = stdin.write_all(input);
        });
        let read = scope.spawn(move || {
            let mut result = Vec::new();
            stdout
                .take(limit as u64 + 1)
                .read_to_end(&mut result)
                .ok()?;
            (result.len() <= limit).then_some(result)
        });
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break,
                Ok(Some(_)) => return None,
                Ok(None) if start.elapsed() < Duration::from_secs(8) => {
                    std::thread::sleep(Duration::from_millis(20))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
            }
        }
        read.join().ok()?
    })
}

pub(super) fn download(url: &str, limit: u64, seconds: u64) -> Option<Vec<u8>> {
    let res = crate::client_with_timeout(Duration::from_secs(seconds))
        .ok()?
        .get(url)
        .send()
        .ok()?;
    read_pdf(res, limit)
}
pub(in crate::ui) fn read_pdf(res: reqwest::blocking::Response, limit: u64) -> Option<Vec<u8>> {
    if !res.status().is_success() || res.content_length().is_some_and(|n| n > limit) {
        return None;
    }
    let mut bytes = Vec::new();
    res.take(limit + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= limit && bytes.starts_with(b"%PDF-")).then_some(bytes)
}

pub(in crate::ui) fn target(link: &str) -> Option<String> {
    let url = Url::parse(link).ok()?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    let host = url.host_str()?;
    if super::sources::ALLOWED_HOSTS.contains(&host)
        && url.path().to_ascii_lowercase().ends_with(".pdf")
    {
        if host == "hcmus.edu.vn" && !url.path().starts_with("/wp-content/uploads/") {
            return None;
        }
        return Some(url.into());
    }
    if host == "drive.google.com" {
        let id = url.path().strip_prefix("/file/d/")?.strip_suffix("/view")?;
        if !(10..=128).contains(&id.len())
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return None;
        }
        return Some(format!(
            "https://drive.usercontent.google.com/download?id={id}&export=download"
        ));
    }
    None
}

pub(in crate::ui) fn links(html: &str) -> Vec<(String, String)> {
    links_with_base(html, None)
}

fn links_with_base(html: &str, base: Option<&str>) -> Vec<(String, String)> {
    let base_url = base.and_then(|b| Url::parse(b).ok());
    let mut out = Vec::new();
    for anchor in content(html).split("<a ").skip(1) {
        let Some((attrs, body)) = anchor.split_once('>') else {
            continue;
        };
        let Some(raw) = agenda::href(attrs) else {
            continue;
        };
        let clean_raw = raw.replace("&amp;", "&");
        let link = match &base_url {
            Some(b) => b.join(clean_raw.trim()).map_or(clean_raw, |u| u.into()),
            None => clean_raw,
        };
        if target(&link).is_none() || out.iter().any(|(l, _)| l == &link) {
            continue;
        }
        let label = plain(body.split("</a>").next().unwrap_or_default())
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let name = if link.starts_with("https://drive.google.com/") {
            if label.is_empty() || label.starts_with("http") {
                format!("Google Drive, PDF {}", out.len() + 1)
            } else {
                label
            }
        } else {
            let base = link
                .split(['?', '#'])
                .next()
                .unwrap_or_default()
                .rsplit('/')
                .next()
                .unwrap_or_default();
            percent_encoding::percent_decode_str(base)
                .decode_utf8_lossy()
                .into_owned()
        };
        out.push((link, name.chars().take(96).collect()));
    }
    out
}

fn ctsv_links(url: &str) -> Option<Vec<(String, String)>> {
    let slug = url
        .strip_prefix("https://ctsv.hcmus.edu.vn/news/")?
        .trim_matches('/');
    if slug.is_empty() || slug.contains(['/', '?', '#', '@']) {
        return None;
    }
    let api = format!("https://ctsv.hcmus.edu.vn/api/news/{slug}");
    let (_, raw) = super::sources::get_body(&api, 8, 1_500_000, "application/json")
        .filter(|(code, _)| *code == 200)?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let obj = if val["data"].is_object() {
        &val["data"]
    } else {
        &val
    };
    let base = Url::parse("https://ctsv.hcmus.edu.vn/").ok()?;
    let mut out: Vec<(String, String)> = Vec::new();
    for att in obj["attachments"].as_array().into_iter().flatten() {
        let Some(raw_path) = att["fileUrl"]
            .as_str()
            .or_else(|| att["filePath"].as_str())
            .or_else(|| att["url"].as_str())
        else {
            continue;
        };
        let Ok(joined) = base.join(raw_path.trim()) else {
            continue;
        };
        let Some(link) = target(joined.as_str()) else {
            continue;
        };
        if out.iter().any(|(l, _)| l == &link) {
            continue;
        }
        let name = att["fileName"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| {
                let tail = link.rsplit('/').next().unwrap_or_default();
                percent_encoding::percent_decode_str(tail)
                    .decode_utf8_lossy()
                    .into_owned()
            });
        out.push((link, name.chars().take(96).collect()));
    }
    if let Some(html) = obj["content"].as_str() {
        for (link, name) in links_with_base(html, Some(url)) {
            if !out.iter().any(|(l, _)| l == &link) {
                out.push((link, name));
            }
        }
    }
    Some(out)
}

fn is_ctda_url(url: &str) -> bool {
    Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
        .is_some_and(|h| matches!(h.as_str(), "www.ctda.hcmus.edu.vn" | "ctda.hcmus.edu.vn"))
}

fn digits_after<'a>(haystack: &'a str, needle: &str) -> Option<&'a str> {
    let mut rest = haystack;
    while let Some(pos) = rest.find(needle) {
        let after = &rest[pos + needle.len()..];
        let len = after
            .as_bytes()
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
        if len > 0 {
            return Some(&after[..len]);
        }
        rest = after;
    }
    None
}

fn ctda_post_id(html: &str) -> Option<u64> {
    ["wp/v2/posts/", "postid-", "id=\"post-", "id='post-"]
        .into_iter()
        .find_map(|marker| digits_after(html, marker))
        .and_then(|s| s.parse::<u64>().ok())
}

fn parse_ctda_media(raw: &str) -> Vec<(String, String)> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    let mut out: Vec<(String, String)> = Vec::new();
    for item in val.as_array().into_iter().flatten() {
        let Some(raw_url) = item["source_url"].as_str() else {
            continue;
        };
        let mime = item["mime_type"].as_str().unwrap_or_default();
        if !mime.is_empty() && !mime.eq_ignore_ascii_case("application/pdf") {
            continue;
        }
        let Some(link) = target(raw_url.trim()) else {
            continue;
        };
        if out.iter().any(|(l, _)| l == &link) {
            continue;
        }
        let title = item["title"]["rendered"]
            .as_str()
            .map(plain)
            .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_default();
        let tail = link
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .rsplit('/')
            .next()
            .unwrap_or_default();
        let name = if title.is_empty() {
            percent_encoding::percent_decode_str(tail)
                .decode_utf8_lossy()
                .into_owned()
        } else {
            title
        };
        out.push((link, name.chars().take(96).collect()));
    }
    out
}

fn ctda_links(url: &str, html: &str) -> Vec<(String, String)> {
    let mut id = ctda_post_id(html);
    if id.is_none()
        && let Ok(parsed) = Url::parse(url)
        && let Some(slug) = parsed
            .path_segments()
            .and_then(|mut segs| segs.rfind(|s| !s.is_empty()))
        && let Ok(api) = Url::parse_with_params(
            "https://www.ctda.hcmus.edu.vn/wp-json/wp/v2/posts",
            &[("slug", slug), ("_fields", "id")],
        )
        && let Some((_, raw)) =
            super::sources::get_body(api.as_str(), 8, 250_000, "application/json")
                .filter(|(code, _)| *code == 200)
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
    {
        id = val
            .as_array()
            .and_then(|arr| arr.first())
            .and_then(|item| item["id"].as_u64());
    }
    let Some(post_id) = id else {
        return Vec::new();
    };
    let media_api = format!(
        "https://www.ctda.hcmus.edu.vn/wp-json/wp/v2/media?parent={post_id}&per_page=20&_fields=source_url,title,mime_type"
    );
    let Some((_, raw)) = super::sources::get_body(&media_api, 8, 1_000_000, "application/json")
        .filter(|(code, _)| *code == 200)
    else {
        return Vec::new();
    };
    parse_ctda_media(&raw)
}

fn needs_ocr(text: &str) -> bool {
    // The school's scanned notices often have a corrupt text layer with digits inside words.
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    let garbled = text
        .split_whitespace()
        .filter(|word| {
            word.as_bytes().windows(3).any(|w| {
                w[0].is_ascii_alphabetic() && w[1].is_ascii_digit() && w[2].is_ascii_alphabetic()
            })
        })
        .take(3)
        .count();
    letters < 40 || garbled >= 3 || text.contains('�')
}

#[cfg(target_os = "macos")]
fn recognize(bytes: &[u8], page: usize, _: &std::path::Path) -> Result<String> {
    if !crate::platform::ocr_ready() {
        return Err(TOOLS);
    }
    let text = run(
        tool("ocr").ok_or(TOOLS)?.arg(page.to_string()),
        bytes,
        128 * 1024,
    )
    .ok_or(PARTIAL)?;
    String::from_utf8(text).map_err(|_| PARTIAL)
}

#[cfg(not(target_os = "macos"))]
fn stage_model(model: &std::path::Path, parent: &std::path::Path) -> Result<()> {
    static STAGED: Mutex<Option<(std::path::PathBuf, u64)>> = Mutex::new(None);
    let data = include_bytes!("../assets/vie.traineddata");
    let expected_len = data.len() as u64;
    let mut staged = STAGED.lock().unwrap_or_else(|e| e.into_inner());
    if staged
        .as_ref()
        .is_some_and(|(path, len)| path == model && *len == expected_len)
        && fs::metadata(model).is_ok_and(|m| m.is_file() && m.len() == expected_len)
    {
        return Ok(());
    }
    if fs::read(model).ok().as_deref() != Some(data.as_slice()) {
        fs::create_dir_all(parent).map_err(|_| PARTIAL)?;
        reminders::save(model, data)?;
    }
    *staged = Some((model.to_path_buf(), expected_len));
    Ok(())
}

#[cfg(all(not(target_os = "macos"), not(lumus_mobile)))]
fn recognize(bytes: &[u8], page: usize, dir: &std::path::Path) -> Result<String> {
    let mut engine = tool("tesseract").ok_or(TOOLS)?;
    stage_model(&dir.join("vie.traineddata"), dir)?;
    // A bounded grayscale page stays in memory. No PDF or page image is saved.
    let rendered;
    let image = if page == 0 {
        bytes
    } else {
        rendered = run(
            tool("pdftoppm").ok_or(TOOLS)?.args([
                "-singlefile",
                "-gray",
                "-scale-to",
                "3508",
                "-f",
                &page.to_string(),
                "-",
            ]),
            bytes,
            13_000_000,
        )
        .ok_or(PARTIAL)?;
        &rendered
    };
    let text = run(
        engine
            .args(["stdin", "stdout", "--tessdata-dir"])
            .arg(dir)
            .args(["-l", "vie"]),
        image,
        128 * 1024,
    )
    .ok_or(PARTIAL)?;
    String::from_utf8(text).map_err(|_| PARTIAL)
}

// Exam attachments use the same bounded, local text/OCR pipeline as school news.
// Page zero denotes a single raster image, never a PDF page.
pub(in crate::ui) fn exam_text(bytes: Vec<u8>) -> Option<String> {
    let pdf = bytes.starts_with(b"%PDF-");
    if !pdf && !bytes.starts_with(b"\x89PNG\r\n\x1a\n") && !bytes.starts_with(b"\xff\xd8\xff") {
        return None;
    }
    let dir = platform::data_dir();
    #[cfg(not(lumus_mobile))]
    let raw = if pdf {
        String::from_utf8(run(
            tool("pdftotext")?.args([
                "-layout",
                "-l",
                &MAX_PAGES.to_string(),
                "-enc",
                "UTF-8",
                "-",
                "-",
            ]),
            &bytes,
            512 * 1024,
        )?)
        .ok()?
    } else {
        return recognize(&bytes, 0, &dir).ok();
    };
    #[cfg(lumus_mobile)]
    let (_session, raw) = platform::PdfSession::open(bytes, if pdf { MAX_PAGES as u32 } else { 0 });
    #[cfg(lumus_mobile)]
    let raw = raw?;
    let mut out = String::new();
    for (i, layer) in raw.split_terminator('\x0c').take(MAX_PAGES).enumerate() {
        if needs_ocr(layer) {
            #[cfg(not(lumus_mobile))]
            let text = recognize(&bytes, i + 1, &dir).ok();
            #[cfg(lumus_mobile)]
            let text = prepare_model(&dir)
                .ok()
                .and_then(|_| platform::ocr_page((i + 1) as u32, &dir));
            out.push_str(text.as_deref().unwrap_or(layer));
        } else {
            out.push_str(layer)
        }
        out.push('\n');
    }
    Some(out)
}

// Android renders the page and runs Tesseract in the app, with the same Vietnamese model.
#[cfg(lumus_mobile)]
fn prepare_model(dir: &std::path::Path) -> Result<()> {
    let tessdata = dir.join("tessdata");
    stage_model(&tessdata.join("vie.traineddata"), &tessdata)
}

#[derive(Serialize, Deserialize)]
struct Document {
    link: String,
    name: String,
    pages: Vec<String>,
}
#[derive(Serialize, Deserialize)]
struct Cached {
    article: String,
    at: i64,
    docs: Vec<Document>,
    truncated: bool,
}
fn encode(cache: &[Cached], limit: usize) -> Vec<u8> {
    let mut bytes = vec![b'['];
    for entry in cache.iter().rev() {
        let row = serde_json::to_vec(entry).unwrap();
        if bytes.len() + row.len() + 2 > limit {
            break;
        }
        if bytes.len() > 1 {
            bytes.push(b',')
        }
        bytes.extend(row);
    }
    bytes.push(b']');
    bytes
}

#[derive(Clone, Debug)]
pub(in crate::ui) enum Update {
    Progress(String),
    Finished(Vec<Hint>, Option<&'static str>),
}

#[derive(Default, Clone, Copy)]
pub(in crate::ui) struct Audience {
    pub(in crate::ui) program: Option<crate::Program>,
    pub(in crate::ui) year: Option<i32>,
}

impl Audience {
    fn rank(&self, label: &str) -> (bool, bool, bool) {
        let name = words(label);
        let matching = match self.program {
            Some(TALENT) => name.contains("tai nang") || name.contains("dai tra"),
            Some(STANDARD) => name.contains("dai tra") || name.contains("ct chuan"),
            Some(ENGLISH) => {
                name.contains("tang cuong tieng anh")
                    || name.contains("tcta")
                    || name.contains("chat luong cao")
                    || name.contains("clc")
            }
            Some(ADVANCED) => {
                name.contains("tien tien") || name.contains("cttt") || name.contains("apcs")
            }
            _ => false,
        };
        let cohort = self
            .year
            .is_some_and(|year| cohorts(&name).contains(&format!("khoa {year}")));
        (
            !matching,
            !cohort,
            !name.starts_with("tb") && !name.contains("thong bao"),
        )
    }
}

struct Scan {
    audience: Audience,
    active: Weak<()>,
    #[cfg(not(lumus_mobile))]
    send: iced::futures::channel::mpsc::UnboundedSender<Update>,
}
impl Scan {
    #[cfg(not(lumus_mobile))]
    fn active(&self) -> bool {
        self.active.strong_count() > 0 && !self.send.is_closed()
    }
    #[cfg(not(lumus_mobile))]
    fn progress(&self, s: String) {
        let _ = self.send.unbounded_send(Update::Progress(s));
    }
    #[cfg(lumus_mobile)]
    fn active(&self) -> bool {
        self.active.strong_count() > 0
    }
    // The app polls this while the attachments are read.
    #[cfg(lumus_mobile)]
    fn progress(&self, s: String) {
        *super::mobile::SCAN
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = s;
    }
    fn read(
        &self,
        url: &str,
        dir: &std::path::Path,
    ) -> Result<(Vec<Document>, Option<&'static str>)> {
        let path = dir.join("news-ocr.json");
        let now = Local::now().timestamp();
        let mut cache: Vec<Cached> = fs::metadata(&path)
            .ok()
            .filter(|m| m.len() <= MAX_CACHE as u64)
            .and_then(|_| fs::read(&path).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        cache.retain(|e| (0..7 * 24 * 3600).contains(&now.saturating_sub(e.at)));
        if let Some(index) = cache.iter().position(|e| e.article == url) {
            let hit = cache.swap_remove(index);
            return Ok((hit.docs, hit.truncated.then_some(PARTIAL)));
        }
        cache.reverse();
        let mut files = if url.starts_with("https://ctsv.hcmus.edu.vn/news/") {
            ctsv_links(url).ok_or(PARTIAL)?
        } else {
            let html = article(&school_link(url).ok_or(PARTIAL)?).ok_or(PARTIAL)?;
            let mut found = links_with_base(&html, Some(url));
            if is_ctda_url(url) {
                for (link, name) in ctda_links(url, &html) {
                    if !found.iter().any(|(l, _)| l == &link) {
                        found.push((link, name));
                    }
                }
            }
            found
        };
        files.sort_by_key(|(_, name)| self.audience.rank(name));
        let mut truncated = files.len() > MAX_FILES;
        files.truncate(MAX_FILES);
        let mut issue = None;
        let mut docs = Vec::new();
        #[cfg(lumus_mobile)]
        let model = std::cell::OnceCell::new();
        for (i, (link, name)) in files.iter().enumerate() {
            if !self.active() {
                return Err(PARTIAL);
            }
            #[cfg(not(lumus_mobile))]
            let mut extractor = tool("pdftotext").ok_or(TOOLS)?;
            self.progress(format!("Đang tải PDF {}/{}", i + 1, files.len()));
            let Some(bytes) = download(&target(link).ok_or(PARTIAL)?, 12 * 1024 * 1024, 15) else {
                issue = Some(PARTIAL);
                continue;
            };
            #[cfg(not(lumus_mobile))]
            let raw = run(
                extractor.args([
                    "-layout",
                    "-l",
                    &(MAX_PAGES + 1).to_string(),
                    "-enc",
                    "UTF-8",
                    "-",
                    "-",
                ]),
                &bytes,
                512 * 1024,
            );
            // Pages end with a form feed, as pdftotext prints them.
            #[cfg(lumus_mobile)]
            let (_session, raw) = platform::PdfSession::open(bytes, (MAX_PAGES + 1) as u32);
            #[cfg(lumus_mobile)]
            let raw = raw.map(String::into_bytes);
            let Some(raw) = raw else {
                issue = Some(PARTIAL);
                continue;
            };
            let text = String::from_utf8_lossy(&raw);
            let mut pages: Vec<_> = text.split_terminator('\x0c').collect();
            truncated |= pages.len() > MAX_PAGES;
            pages.truncate(MAX_PAGES);
            if pages.is_empty() {
                issue = Some(PARTIAL);
                continue;
            }
            let mut doc = Document {
                link: link.clone(),
                name: name.clone(),
                pages: Vec::new(),
            };
            for (j, layer) in pages.iter().enumerate() {
                if !self.active() {
                    return Err(PARTIAL);
                }
                self.progress(format!(
                    "PDF {}/{}, đang đọc trang {}/{}",
                    i + 1,
                    files.len(),
                    j + 1,
                    pages.len()
                ));
                let mut text = layer.to_string();
                if needs_ocr(layer) {
                    #[cfg(not(lumus_mobile))]
                    let result = recognize(&bytes, j + 1, dir);
                    #[cfg(lumus_mobile)]
                    let result = model
                        .get_or_init(|| prepare_model(dir))
                        .and_then(|_| platform::ocr_page((j + 1) as u32, dir).ok_or(PARTIAL));
                    match result {
                        Ok(s) if !s.trim().is_empty() => text = s,
                        Ok(_) => {}
                        Err(e) => issue = Some(e),
                    }
                }
                doc.pages.push(text);
            }
            docs.push(doc);
        }
        if self.active() && issue.is_none() {
            cache.push(Cached {
                article: url.to_owned(),
                at: now,
                docs,
                truncated,
            });
            if fs::create_dir_all(dir).is_ok() {
                let _ = reminders::save(&path, &encode(&cache, MAX_CACHE));
            }
            docs = cache.pop().unwrap().docs;
        }
        Ok((docs, issue.or(truncated.then_some(PARTIAL))))
    }
}

impl Scan {
    // None when the reminder was closed before its turn came.
    fn hints(&self, url: &str, now: NaiveDateTime) -> Option<(Vec<Hint>, Option<&'static str>)> {
        // Keep requests serial even if another reminder opens while a page is finishing.
        static LOCK: Mutex<()> = Mutex::new(());
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        if !self.active() {
            return None;
        }
        let (mut found, notice) = match self.read(url, &platform::data_dir()) {
            Ok((docs, note)) => (hints(docs, now), note),
            Err(e) => (vec![], Some(e)),
        };
        found.sort_by_key(|h| self.audience.rank(&h.quote));
        Some((found, notice))
    }
}

// Reads a post's PDF attachments on the calling thread, for Android.
#[cfg(lumus_mobile)]
pub(in crate::ui) fn scan(
    url: &str,
    now: NaiveDateTime,
    audience: Audience,
) -> (Vec<Hint>, Option<&'static str>) {
    let keep = std::sync::Arc::new(());
    let scan = Scan {
        audience,
        active: std::sync::Arc::downgrade(&keep),
    };
    scan.hints(url, now).unwrap_or_default()
}

// Accept only rows with two complete dates and an explicit registration label.
// OCR often damages the hour in the column heading, so leave it for confirmation.
fn registration_rows(text: &str, now: NaiveDateTime, out: &mut Vec<Hint>) {
    static ROW: LazyLock<regex_lite::Regex> = LazyLock::new(|| {
        regex_lite::Regex::new(r"\b(\d{2}/\d{2}/20\d\d)\s*[|]?\s+(\d{2}/\d{2}/20\d\d)\b").unwrap()
    });
    for line in text.lines() {
        let Some(c) = ROW.captures(line) else {
            continue;
        };
        let name = words(line);
        if !name.contains("dkhp") && !name.contains("dang ky hoc phan") {
            continue;
        }
        let parse = |v: &str| NaiveDate::parse_from_str(v, "%d/%m/%Y").ok();
        if let (Some(start), Some(end)) = (parse(&c[1]), parse(&c[2]))
            && start <= end
        {
            out.push(Hint {
                expired: end < now.date(),
                date: c[2].to_owned(),
                time: String::new(),
                quote: line
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .chars()
                    .take(150)
                    .collect(),
                source: None,
                object: None,
            });
        }
    }
}

fn hints(docs: Vec<Document>, now: NaiveDateTime) -> Vec<Hint> {
    let mut result = Vec::new();
    for doc in docs {
        if target(&doc.link).is_none() {
            continue;
        }
        for (i, text) in doc.pages.iter().enumerate() {
            let page = i + 1;
            let mut link = doc.link.split('#').next().unwrap_or_default().to_owned();
            if link.starts_with("https://hcmus.edu.vn/") {
                link.push_str(&format!("#page={page}"))
            }
            let mut found = personal::deadlines("", text, now);
            registration_rows(text, now, &mut found);
            for mut hint in found {
                hint.source = Some((format!("{}, trang {page}", doc.name), link.clone()));
                result.push(hint);
            }
        }
    }
    result
}

#[cfg(not(lumus_mobile))]
pub(in crate::ui) fn start(
    url: String,
    active: Weak<()>,
    now: NaiveDateTime,
    audience: Audience,
) -> Task<Msg> {
    let (send, recv) = iced::futures::channel::mpsc::unbounded();
    let scan = Scan {
        audience,
        active: active.clone(),
        send,
    };
    std::thread::spawn(move || {
        if let Some((found, notice)) = scan.hints(&url, now) {
            let _ = scan.send.unbounded_send(Update::Finished(found, notice));
        }
    });
    Task::run(recv, move |update| {
        Msg::Personal(personal::Action::Pdf(active.clone(), update))
    })
}

#[cfg(all(test, not(lumus_mobile)))]
mod tests {
    use super::*;
    #[test]
    fn only_public_school_and_drive_files_are_downloaded() {
        let files = links(
            r#"<a href='https://drive.google.com/drive/folders/abcdefghijk'>Photos</a>
<a href="https://drive.google.com/file/d/abcDEF_12345/view?usp=sharing">Học phí</a>
<a href="https://hcmus.edu.vn/wp-content/uploads/Hoc%20phi.pdf">x</a>
<a href="https://hcmus.edu.vn/wp-content/uploads/Hoc%20phi.pdf">x</a>"#,
        );
        assert_eq!(files.len(), 2);
        assert_eq!(
            target(&files[0].0).unwrap(),
            "https://drive.usercontent.google.com/download?id=abcDEF_12345&export=download"
        );
        assert_eq!(files[1].1, "Hoc phi.pdf");
        for bad in [
            "https://hcmus.edu.vn.evil.invalid/wp-content/uploads/a.pdf",
            "https://drive.google.com/file/d/0123456789%26foo/view",
            "http://hcmus.edu.vn/wp-content/uploads/a.pdf",
            "https://drive.google.com@other.invalid/file/d/0123456789/view",
            "https://hcmus.edu.vn/khong-phai-upload.pdf",
            "https://www.fit.hcmus.edu.vn/uploads/bieu-mau.docx",
        ] {
            assert!(target(bad).is_none(), "{bad}");
        }
        for good in [
            "https://www.fit.hcmus.edu.vn/Resources/Docs/tb.pdf",
            "https://ctsv.hcmus.edu.vn/uploads/files/quyet-dinh.pdf",
            "https://www.ctda.hcmus.edu.vn/wp-content/uploads/2026/09/tkb.pdf",
            "https://chemistry.hcmus.edu.vn/files/thong-bao.PDF",
        ] {
            assert_eq!(target(good).as_deref(), Some(good), "{good}");
        }
        let rel_html =
            r#"<div class="entry-content"><a href="./uploads/ke-hoach.pdf">Tải về</a></div>"#;
        let resolved =
            links_with_base(rel_html, Some("https://www.fit.hcmus.edu.vn/tin-tuc/d/abc"));
        assert_eq!(resolved.len(), 1);
        assert_eq!(
            resolved[0].0,
            "https://www.fit.hcmus.edu.vn/tin-tuc/d/uploads/ke-hoach.pdf"
        );
    }
    #[test]
    fn scanned_text_and_bounded_cache() {
        assert!(needs_ocr(" "));
        assert!(needs_ocr(
            "Khoa h0c th0ng ba0 th0i gian l0p h0c hoc phi truong dai hoc hoc ky"
        ));
        assert!(!needs_ocr(
            "Sinh viên đăng ký và hoàn tất học phí trước ngày 20/12/2026. Vui lòng kiểm tra lại."
        ));
        let entries: Vec<_> = (0..4)
            .map(|i| Cached {
                article: i.to_string(),
                at: 0,
                docs: vec![],
                truncated: false,
            })
            .collect();
        let limit = encode(&entries[..2], 1024).len() + 1;
        let bytes = encode(&entries, limit);
        assert!(bytes.len() <= limit);
        let kept: Vec<Cached> = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].article, "3");
    }

    #[test]
    #[ignore = "reads two public HCMUS notices, requires Poppler and Tesseract"]
    fn live_pdf_deadlines() {
        let (send, mut rx) = iced::futures::channel::mpsc::unbounded();
        let active = std::sync::Arc::new(());
        let scan = Scan {
            audience: Audience::default(),
            active: std::sync::Arc::downgrade(&active),
            send,
        };
        let dir =
            std::path::PathBuf::from("target").join(format!("ocr-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let now = exams::typed("08:00 01/10/2026").unwrap();
        for (slug, expected) in [
            (
                "thong-bao-nop-don-xet-hoan-tat-chuong-trinh-dot-thang-12-nam-2026",
                "16/12/2026",
            ),
            (
                "thong-bao-nop-hoc-phi-hoc-ky-1-2026-2027-chuong-trinh-de-an",
                "25/11/2026",
            ),
        ] {
            let url = format!("https://hcmus.edu.vn/{slug}/");
            let (docs, notice) = scan.read(&url, &dir).unwrap();
            assert_eq!(notice, None);
            let found = hints(docs, now);
            println!(
                "{slug}: {:?}",
                found
                    .iter()
                    .map(|h| (&h.date, &h.time, &h.quote))
                    .collect::<Vec<_>>()
            );
            assert!(
                found
                    .iter()
                    .any(|h| h.date == expected && h.source.is_some())
            );
            while rx.try_recv().is_ok() {}
            assert_eq!(
                hints(scan.read(&url, &dir).unwrap().0, now).len(),
                found.len()
            );
            assert!(rx.try_recv().is_err());
        }
        for file in ["news-ocr.json", "vie.traineddata"] {
            fs::remove_file(dir.join(file)).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn ctda_post_id_and_media_attachments_extract_pdfs() {
        let html = r#"<link rel="alternate" type="application/json" href="https://www.ctda.hcmus.edu.vn/wp-json/wp/v2/posts/10326" /><body class="post-template-default single postid-10326">"#;
        assert_eq!(ctda_post_id(html), Some(10326));
        assert_eq!(ctda_post_id(r#"<article id="post-10455">"#), Some(10455));

        let raw = r#"[
            {"source_url":"https://www.ctda.hcmus.edu.vn/wp-content/uploads/2026/08/Schedule-term-1.pdf","title":{"rendered":"Schedule &amp; TKB"},"mime_type":"application/pdf"},
            {"source_url":"https://www.ctda.hcmus.edu.vn/wp-content/uploads/2026/08/banner.png","title":{"rendered":"Banner"},"mime_type":"image/png"}
        ]"#;
        let parsed = parse_ctda_media(raw);
        assert_eq!(parsed.len(), 1);
        assert_eq!(
            parsed[0],
            (
                "https://www.ctda.hcmus.edu.vn/wp-content/uploads/2026/08/Schedule-term-1.pdf"
                    .into(),
                "Schedule & TKB".into()
            )
        );
    }
}

#[test]
fn table_rows_keep_the_cohort_and_require_a_valid_end_date() {
    let now = exams::typed("10:00 15/12/2026").unwrap();
    let mut rows = Vec::new();
    registration_rows(
        "Từ 9h | Đến 21n\n05/01/2027 | 05/01/2027 K2025 ĐKHP\n07/01/2027 08/01/2027 Tất cả Điều chỉnh ĐKHP\n01/01/2027 099/01/2027 ĐKHP\n01/11/2026 06/11/2026 ĐKHP",
        now,
        &mut rows,
    );
    assert_eq!(rows.len(), 3);
    assert!(rows[2].expired);
    assert_eq!(rows[0].date, "05/01/2027");
    assert!(rows[0].time.is_empty());
    let audience = Audience {
        program: Some(TALENT),
        year: Some(2025),
    };
    assert!(audience.rank(&rows[0].quote) < audience.rank(&rows[1].quote));
    assert!(audience.rank("Đại trà và Tài năng") < audience.rank("Chất lượng cao"));
}

// Curriculum lookup runs off the UI thread. Only use a local PDF's text
// layer; never start an OCR pass or download a model during a chat.
pub(in crate::ui) fn curriculum_text(bytes: Vec<u8>) -> Option<String> {
    if !bytes.starts_with(b"%PDF-") {
        return None;
    }
    #[cfg(not(lumus_mobile))]
    {
        String::from_utf8(run(
            tool("pdftotext")?.args(["-layout", "-l", "40", "-enc", "UTF-8", "-", "-"]),
            &bytes,
            1024 * 1024,
        )?)
        .ok()
    }
    #[cfg(lumus_mobile)]
    {
        let (_session, text) = platform::PdfSession::open(bytes, 40);
        text
    }
}

#[cfg(all(test, not(lumus_mobile)))]
pub(super) fn replay_hints(docs: serde_json::Value, now: NaiveDateTime) -> Vec<Hint> {
    hints(serde_json::from_value(docs).unwrap(), now)
}
