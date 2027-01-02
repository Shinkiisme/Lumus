use super::*;
pub(super) fn enc(s: &str) -> String {
    percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC).to_string()
}
// Google says 403 both for "too fast" and for "not yours": only the reason tells them apart.
fn limited(status: u16, body: &Value) -> bool {
    status == 429
        || status == 403
            && body["error"]["errors"].as_array().is_some_and(|errors| {
                errors.iter().any(|e| {
                    matches!(
                        e["reason"].as_str(),
                        Some("rateLimitExceeded" | "userRateLimitExceeded" | "quotaExceeded")
                    )
                })
            })
}
// A write's answer. `LIMITED` means no further write can pass for now.
fn written(r: reqwest::blocking::Response) -> Result<Value> {
    let status = r.status().as_u16();
    if matches!(status, 403 | 429) {
        let body = r.json().unwrap_or(Value::Null);
        return Err(if limited(status, &body) {
            LIMITED
        } else {
            REFUSED
        });
    }
    ok(status)?;
    r.json().map_err(|_| OFFLINE)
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
                written(r)
            }
            409 | 412 => {
                Err("Sự kiện này vừa được sửa ở nơi khác. Đồng bộ lại để lấy bản mới nhất.")
            }
            _ => written(r),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_rate_limits_stop_the_pass() {
        let reason = |r: &str| json!({"error":{"errors":[{"reason":r}]}});
        assert!(limited(429, &Value::Null));
        assert!(limited(403, &reason("userRateLimitExceeded")));
        assert!(limited(403, &reason("rateLimitExceeded")));
        assert!(!limited(403, &reason("forbiddenForNonOrganizer")));
        assert!(!limited(403, &Value::Null));
        assert!(!limited(500, &reason("rateLimitExceeded")));
    }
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
