use super::*;
use crate::api::LumusError;
#[uniffi::export]
pub fn google_calendar(token: String, command: String) -> std::result::Result<String, LumusError> {
    let _guard = lock()?;
    let mut s = bridge::read()?;
    if command == "disconnect" {
        bridge::detach()?;
        return Ok("{}".into());
    }
    if command != "read" {
        if bridge::edit(&mut s, &command)? {
            store(&s)?;
        } else {
            let events = if command == "sync" {
                wanted(Local::now().naive_local(), &mut s.subject_colors)?
            } else {
                vec![]
            };
            if let Err(e) = bridge::run(&mut s, &token, &events, &command) {
                let mut previous = bridge::read()?;
                previous.error = Some(e.into());
                store(&previous)?;
                return Err(e.into());
            }
            if command == "sync" {
                s.at = Local::now().timestamp();
            }
            s.error = None;
            store(&s)?;
        }
    }
    if s.book.detached || s.book.account.is_empty() {
        return Ok("{}".into());
    }
    Ok(json!({"email":s.book.email,"calendar":s.calendar,"at":s.at,"error":s.error,"options":bridge::options(&s),"rows":s.book.rows.iter().map(|e|json!({"event":e,"source":s.book.name(&e.calendar)})).collect::<Vec<_>>()}).to_string())
}
