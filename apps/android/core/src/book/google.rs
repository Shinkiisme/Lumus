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
        } else if s.kinds != Default::default() {
            let force = command == "sync:force";
            let is_sync = command == "sync" || force;
            let now = Local::now();
            let events = if is_sync {
                match wanted(now.naive_local(), &mut s.subject_colors, s.kinds) {
                    Ok(events) => events,
                    Err(e) => {
                        let mut previous = bridge::read()?;
                        previous.error = Some(e.into());
                        previous.tried = now.timestamp();
                        store(&previous)?;
                        return Err(e.into());
                    }
                }
            } else {
                vec![]
            };
            let digest = is_sync.then(|| {
                super::digest(
                    &serde_json::to_vec(
                        &events
                            .iter()
                            .map(|e| (&e.id, e.hash(), e.done, e.retired))
                            .collect::<Vec<_>>(),
                    )
                    .unwrap_or_default(),
                )
            });
            let since = |t: i64| now.timestamp() - t;
            let skip = is_sync
                && (s.calendar.is_empty()
                    || (!force && s.at == 0)
                    || (!force
                        && ((s.error.is_none()
                            && s.pushed == digest.as_deref().unwrap_or("")
                            && (0..super::RECHECK).contains(&since(s.at)))
                            || (s.error.is_some()
                                && (0..super::BACKOFF).contains(&since(s.tried))))));
            if !skip {
                s.tried = now.timestamp();
                let bridge_cmd = if is_sync { "sync" } else { command.as_str() };
                if let Err(e) = bridge::run(&mut s, &token, &events, bridge_cmd) {
                    let mut previous = bridge::read()?;
                    previous.error = Some(e.into());
                    previous.tried = now.timestamp();
                    store(&previous)?;
                    return Err(e.into());
                }
                if let Some(d) = digest {
                    s.pushed = d;
                    s.at = now.timestamp();
                }
                s.error = None;
                store(&s)?;
            }
        }
    }
    if s.book.detached || s.book.account.is_empty() {
        return Ok(json!({"kinds": s.kinds}).to_string());
    }
    Ok(json!({"email":s.book.email,"calendar":s.calendar,"at":s.at,"error":s.error,"kinds":s.kinds,"options":bridge::options(&s),"rows":s.book.rows.iter().map(|e|json!({"event":e,"source":s.book.name(&e.calendar)})).collect::<Vec<_>>()}).to_string())
}
