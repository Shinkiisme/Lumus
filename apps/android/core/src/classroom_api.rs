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

#[uniffi::export]
pub fn classroom_disconnect() -> Result<(), LumusError> {
    let _pass = crate::reminders::lock()?;
    classroom::disconnect()?;
    crate::ui::subjects::mobile::forget();
    Ok(())
}

#[uniffi::export]
pub fn classroom_fail(error: String) {
    classroom::fail(&error);
}
