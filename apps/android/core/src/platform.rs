// What the shared desktop modules expect from `crate::platform`, answered by the Android app.
pub use crate::login::saved;
use crate::{Result, Site};
use std::{path::PathBuf, sync::Arc, sync::OnceLock};

#[derive(uniffi::Record, Clone, Debug)]
pub struct WebCookieSnapshot {
    pub cookies: Option<String>,
    pub generation: u64,
}

/// Implemented in Kotlin: the login store (Android Keystore), system notifications and PDF reading.
#[uniffi::export(with_foreign)]
pub trait Host: Send + Sync {
    fn read_login(&self, site: String) -> Option<String>;
    fn save_login(&self, site: String, token: String) -> bool;
    fn clear_login(&self, site: String) -> bool;
    /// Cookies from the app's WebView CookieManager paired with the current authority generation.
    fn web_cookies_snapshot(&self, url: String) -> WebCookieSnapshot;
    /// Persists a Set-Cookie header only if the CookieManager generation still matches `expected_gen`.
    fn set_web_cookie_if(&self, url: String, header: String, expected_gen: u64) -> bool;
    /// `link` is the Courses link of one notice, or empty for a group.
    fn notify(&self, title: String, body: String, link: String, classroom: bool) -> bool;
    /// The text layer of the first `pages` pages, each followed by a form feed; empty pages
    /// when the phone cannot read text layers. None when the file is not a readable PDF.
    fn pdf_text(&self, pdf: Vec<u8>, pages: u32) -> Option<String>;
    /// Tesseract on page `page` (from 1), with `vie.traineddata` in `<data>/tessdata`.
    fn ocr_page(&self, page: u32, data: String) -> Option<String>;
    fn download_progress(&self, subject: String, index: u32, bytes: u64, total: u64);
    fn close_pdf(&self);
}

struct Setup {
    config: PathBuf,
    data: PathBuf,
    host: Arc<dyn Host>,
}
static SETUP: OnceLock<Setup> = OnceLock::new();

pub(crate) fn init(config: PathBuf, data: PathBuf, host: Arc<dyn Host>) {
    lumus_shared::store::set_data_dir(data_dir);
    // A second init from a restarted activity keeps the first; both point at the same app.
    let _ = SETUP.set(Setup { config, data, host });
}
fn setup() -> &'static Setup {
    SETUP.get().expect("lumus_core::init was not called")
}
pub(crate) fn host() -> &'static dyn Host {
    setup().host.as_ref()
}

pub fn config_dir() -> PathBuf {
    setup().config.clone()
}
pub fn data_dir() -> PathBuf {
    setup().data.clone()
}

const STORE_ERROR: &str = "Không truy cập được kho đăng nhập của Android.";
// There is no CourseFlow profile on Android, so the legacy key is always empty.
pub fn read_login(site: Site, legacy: bool) -> Result<Option<String>> {
    Ok(if legacy {
        None
    } else {
        host().read_login(site.key.into())
    })
}
pub fn clear_login(site: Site, legacy: bool) -> Result<()> {
    if legacy || host().clear_login(site.key.into()) {
        Ok(())
    } else {
        Err(STORE_ERROR)
    }
}
pub fn save(site: Site, token: &str) -> Result<()> {
    if host().save_login(site.key.into(), token.into()) {
        Ok(())
    } else {
        Err(STORE_ERROR)
    }
}
pub fn web_cookies_snapshot(url: &str) -> WebCookieSnapshot {
    host().web_cookies_snapshot(url.into())
}
pub fn set_web_cookie_if(url: &str, header: &str, expected_gen: u64) -> bool {
    host().set_web_cookie_if(url.into(), header.into(), expected_gen)
}
// The app opens the login page in its own WebView and hands the callback to `finish_login`.
pub fn browser(_site: Site) -> Result<String> {
    Err("Trên Android, đăng nhập trong ứng dụng.")
}

pub fn notice_id(notice: &crate::reminders::Notice) -> String {
    notice.3.clone()
}
pub fn notify(title: &str, body: &str, link: &str) -> Result<()> {
    notify_batch(title, body, link, false)
}
pub fn notify_batch(title: &str, body: &str, link: &str, classroom: bool) -> Result<()> {
    if host().notify(title.into(), body.into(), link.into(), classroom) {
        Ok(())
    } else {
        Err("Không gửi được thông báo.")
    }
}

// Only one high-resolution bitmap and OCR model at a time on mobile.
pub struct PdfSession {
    _guard: std::sync::MutexGuard<'static, ()>,
}
impl PdfSession {
    pub fn open(pdf: Vec<u8>, pages: u32) -> (Self, Option<String>) {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let session = Self {
            _guard: LOCK.lock().unwrap_or_else(|e| e.into_inner()),
        };
        (session, host().pdf_text(pdf, pages))
    }
}
impl Drop for PdfSession {
    fn drop(&mut self) {
        host().close_pdf();
    }
}
pub fn ocr_page(page: u32, data: &std::path::Path) -> Option<String> {
    host().ocr_page(page, data.to_string_lossy().into_owned())
}
