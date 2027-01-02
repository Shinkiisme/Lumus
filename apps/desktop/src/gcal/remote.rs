use super::*;
pub(super) fn enc(s: &str) -> String {
    percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC).to_string()
}
pub(super) struct Remote<'a> {
    pub http: crate::Http,
    pub token: &'a str,
}
fn collect(mut get: impl FnMut(&str) -> Result<Value>) -> Result<Vec<Value>> {
    let mut page = String::new();
    let mut out = vec![];
    let mut seen = std::collections::HashSet::new();
    loop {
        let v = get(&page)?;
        out.extend_from_slice(v["items"].as_array().ok_or(OFFLINE)?);
        match v.get("nextPageToken") {
            None => return Ok(out),
            Some(Value::String(s)) if !s.is_empty() && seen.insert(s.clone()) => page = s.clone(),
            _ => return Err(OFFLINE),
        }
    }
}
impl Remote<'_> {
    pub fn get(&self, url: &str) -> Result<Value> {
        let (status, v) = call(&self.http, self.token, Method::GET, url, None)?;
        ok(status)?;
        Ok(v)
    }
    pub fn list(&self, base: &str) -> Result<Vec<Value>> {
        collect(|page| {
            let mut url = reqwest::Url::parse(base).map_err(|_| OFFLINE)?;
            if !page.is_empty() {
                url.query_pairs_mut().append_pair("pageToken", page);
            }
            self.get(url.as_str())
        })
    }
    pub fn events(&self, id: &str) -> Result<Vec<Value>> {
        let today = Local::now().date_naive();
        let edge = |d: NaiveDate| {
            Local
                .from_local_datetime(&d.and_time(Default::default()))
                .earliest()
                .map(|t| enc(&t.to_rfc3339()))
                .ok_or(OFFLINE)
        };
        let start = edge(today - chrono::Days::new(DAYS_BACK))?;
        let end = edge(today + chrono::Days::new(DAYS_AHEAD + 1))?;
        self.list(&format!("{API}/calendars/{}/events?singleEvents=true&timeMin={start}&timeMax={end}&maxResults=2500&fields=nextPageToken,items(id,status,etag,summary,start,end,location,htmlLink,extendedProperties,recurringEventId,originalStartTime)",enc(id)))
    }
    pub fn write(&self, state: &State, id: &str, etag: &str, body: Option<Value>) -> Result<Value> {
        if state.calendar.is_empty()
            || state.book.account.is_empty()
            || state.book.detached
            || id.is_empty()
        {
            return Err(REVOKED);
        }
        let base = format!("{API}/calendars/{}/events", enc(&state.calendar));
        let mut req = if etag.is_empty() {
            if body.as_ref().is_none_or(|b| b["id"] != id) {
                return Err(OFFLINE);
            }
            self.http.post(&base)
        } else {
            self.http
                .request(
                    if body.is_some() {
                        Method::PATCH
                    } else {
                        Method::DELETE
                    },
                    format!("{base}/{}", enc(id)),
                )
                .header("If-Match", etag)
        };
        if let Some(b) = &body {
            req = req.json(b);
        }
        let r = req.bearer_auth(self.token).send().map_err(|_| OFFLINE)?;
        match r.status().as_u16() {
            204 => Ok(Value::Null),
            // The id already exists (e.g. a tombstone): revive it by id like v0.6.4 did.
            409 if etag.is_empty() => {
                let mut b = body.ok_or(OFFLINE)?;
                b["status"] = json!("confirmed");
                let r = self
                    .http
                    .put(format!("{base}/{}", enc(id)))
                    .json(&b)
                    .bearer_auth(self.token)
                    .send()
                    .map_err(|_| OFFLINE)?;
                ok(r.status().as_u16())?;
                r.json().map_err(|_| OFFLINE)
            }
            409 | 412 => {
                Err("Sự kiện này vừa được sửa ở nơi khác. Đồng bộ lại để lấy bản mới nhất.")
            }
            n => {
                ok(n)?;
                r.json().map_err(|_| OFFLINE)
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incomplete() {
        assert!(
            collect(|p| if p.is_empty() {
                Ok(json!({"items":[1],"nextPageToken":"b"}))
            } else {
                Err(OFFLINE)
            })
            .is_err()
        );
        assert_eq!(
            collect(|p| Ok(if p.is_empty() {
                json!({"items":[1],"nextPageToken":"b"})
            } else {
                json!({"items":[2]})
            }))
            .unwrap()
            .len(),
            2
        );
    }
}
