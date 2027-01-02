// All methods run off the main thread. The Android host owns the Google grant.
use crate::{api::LumusError, classroom};

#[uniffi::export]
pub fn classroom_data() -> Result<String, LumusError> {
    serde_json::to_string(&classroom::data()?)
        .map_err(|_| "Không đọc được dữ liệu Classroom.".into())
}

#[uniffi::export]
pub fn classroom_sync(token: String, connect: bool) -> Result<String, LumusError> {
    if token.is_empty() {
        return Err("Kết nối lại Google Classroom để tiếp tục.".into());
    }
    classroom::sync(&token, connect)?;
    crate::ui::subjects::mobile::forget();
    classroom_data()
}

#[uniffi::export]
pub fn classroom_mode(id: String, mode: String) -> Result<String, LumusError> {
    classroom::set_mode(&id, &mode)?;
    crate::ui::subjects::mobile::forget();
    classroom_data()
}

// Background passes finish within this time; the test only checks that a busy one is respected.
const DISCONNECT_WAIT: std::time::Duration =
    std::time::Duration::from_secs(if cfg!(test) { 0 } else { 60 });

#[uniffi::export]
pub fn classroom_disconnect() -> Result<(), LumusError> {
    let _pass = crate::reminders::wait_lock(DISCONNECT_WAIT, || true)?
        .ok_or("Lumus đang đồng bộ. Đợi một chút rồi thử lại.")?;
    classroom::disconnect()?;
    crate::ui::subjects::mobile::forget();
    Ok(())
}

#[uniffi::export]
pub fn classroom_fail(error: String) {
    classroom::fail(&error);
}
