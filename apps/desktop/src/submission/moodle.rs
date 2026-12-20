use super::*;
use crate::{INFO, LIST, STATUS, account, check, login, reminders::html_text, request};
use reqwest::{
    Url,
    blocking::{
        Client,
        multipart::{Form, Part},
    },
    header::{COOKIE, HeaderMap, LOCATION, REFERER, SET_COOKIE},
};
use serde_json::Value;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    io::Read,
    sync::Mutex,
};
const SAVE: &str = "mod_assign_save_submission";
const SUBMIT: &str = "mod_assign_submit_for_grading";
const AUTOLOGIN: &str = "tool_mobile_get_autologin_key";
const MAX_FORM_BYTES: u64 = 4 * 1024 * 1024;
const NO: &str =
    "Bài chưa mở, đã khoá hoặc bạn không có quyền nộp. Hãy mở bài trên Courses để xem.";

#[derive(Clone, Debug, Default)]
struct WebSession {
    cookies: BTreeMap<String, String>,
}
impl WebSession {
    fn cookie_header(&self) -> String {
        self.cookies
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ")
    }
    fn apply_headers(&mut self, headers: &HeaderMap) {
        for raw in headers.get_all(SET_COOKIE).iter().filter_map(|v| v.to_str().ok()) {
            let mut parts = raw.split(';');
            let Some(pair) = parts.next() else {
                continue;
            };
            let Some((name, value)) = pair.split_once('=') else {
                continue;
            };
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            let value = value.trim();
            let expired = parts.any(|attr| {
                let lower = attr.trim().to_ascii_lowercase();
                lower == "max-age=0" || lower.starts_with("max-age=-")
            });
            if expired || value.is_empty() || value.eq_ignore_ascii_case("deleted") {
                self.cookies.remove(name);
            } else {
                self.cookies.insert(name.to_owned(), value.to_owned());
            }
        }
    }
}

struct CachedWebSession {
    site: Site,
    token_hash: [u8; 32],
    account: u64,
    session: WebSession,
}

static WEB_SESSIONS: Mutex<Vec<CachedWebSession>> = Mutex::new(Vec::new());

fn token_hash(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

fn cached_web_session(site: Site, hash: [u8; 32], account: u64) -> Option<WebSession> {
    WEB_SESSIONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|entry| entry.site == site && entry.token_hash == hash && entry.account == account)
        .map(|entry| entry.session.clone())
}

fn store_web_session(site: Site, hash: [u8; 32], account: u64, session: WebSession) {
    let mut cache = WEB_SESSIONS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(entry) = cache
        .iter_mut()
        .find(|entry| entry.site == site && entry.token_hash == hash && entry.account == account)
    {
        entry.session = session;
    } else {
        cache.push(CachedWebSession {
            site,
            token_hash: hash,
            account,
            session,
        });
    }
}

fn clear_web_session(site: Site, hash: [u8; 32], account: u64) {
    WEB_SESSIONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|entry| !(entry.site == site && entry.token_hash == hash && entry.account == account));
}

pub fn inspect(site: Site, id: u64) -> Result<Snapshot> {
    let s = read(site, id)?;
    if s.web_form.is_some() && !s.web_editable || s.web_form.is_none() && !s.edit && !s.submit {
        return Err(NO);
    }
    Ok(s)
}
pub(super) fn read(site: Site, id: u64) -> Result<Snapshot> {
    Session::new(site, id)?.inspect()
}
pub(super) struct Session {
    client: Client,
    transfer: Client,
    token: String,
    site: Site,
    id: u64,
    latest_web_post: RefCell<Option<WebPost>>,
}
impl Session {
    pub(super) fn new(site: Site, id: u64) -> Result<Self> {
        Ok(Self {
            client: crate::client()?,
            transfer: crate::client_with_timeout(std::time::Duration::from_secs(240))?,
            token: login::saved(site)?.ok_or(crate::INVALID_TOKEN)?,
            site,
            id,
            latest_web_post: RefCell::new(None),
        })
    }
    fn autologin(&self, account: u64, private_token: &str) -> Result<WebSession> {
        let resp: Value = self
            .client
            .post(format!("{}/webservice/rest/server.php", self.site.url))
            .form(&[
                ("wstoken", self.token.as_str()),
                ("wsfunction", AUTOLOGIN),
                ("moodlewsrestformat", "json"),
                ("privatetoken", private_token),
            ])
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.json())
            .map_err(|_| INVALID)?;
        if resp.get("exception").is_some() || check(&resp).is_err() {
            return Err(INVALID);
        }
        let key = resp["key"].as_str().filter(|s| !s.is_empty()).ok_or(INVALID)?;
        let raw_url = resp["autologinurl"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or(INVALID)?;
        let mut current = Url::parse(raw_url).map_err(|_| INVALID)?;
        if current.origin().ascii_serialization() != self.site.url
            || !current.username().is_empty()
            || current.password().is_some()
            || !current.path().starts_with("/admin/tool/mobile/autologin.php")
        {
            return Err(INVALID);
        }
        let mut jar = WebSession::default();
        let mut response = self
            .client
            .post(current.clone())
            .form(&[
                ("userid", account.to_string()),
                ("key", key.to_owned()),
                ("urltogo", format!("{}/my/", self.site.url)),
            ])
            .send()
            .map_err(|_| INVALID)?;
        for _ in 0..5 {
            jar.apply_headers(response.headers());
            if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
                break;
            }
            let location = response
                .headers()
                .get(LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or(INVALID)?;
            let next = current.join(location).map_err(|_| INVALID)?;
            if next.origin().ascii_serialization() != self.site.url
                || !next.username().is_empty()
                || next.password().is_some()
                || next.path().contains("/login/")
            {
                return Err(INVALID);
            }
            current = next;
            let mut req = self.client.get(current.clone());
            let cookie = jar.cookie_header();
            if !cookie.is_empty() {
                req = req.header(COOKIE, cookie);
            }
            response = req.send().map_err(|_| INVALID)?;
        }
        jar.apply_headers(response.headers());
        if !response.status().is_success() || jar.cookies.is_empty() {
            return Err(INVALID);
        }
        store_web_session(self.site, token_hash(&self.token), account, jar.clone());
        Ok(jar)
    }
    fn fetch_web_form(
        &self,
        account: u64,
        cmid: u64,
        need_fitnhom: bool,
        allow_text: bool,
        need_statement: bool,
        private_token: &str,
    ) -> Result<(WebPost, Option<FitNhom>)> {
        let hash = token_hash(&self.token);
        let url = format!(
            "{}/mod/assign/view.php?id={cmid}&action=editsubmission",
            self.site.url
        );
        let mut jar = match cached_web_session(self.site, hash, account) {
            Some(saved) => saved,
            None => self.autologin(account, private_token)?,
        };
        let mut retried = false;
        loop {
            let response = self
                .client
                .get(&url)
                .header(COOKIE, jar.cookie_header())
                .send()
                .map_err(|_| INVALID)?;
            jar.apply_headers(response.headers());
            let status = response.status();
            if matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308) {
                let to_login = response
                    .headers()
                    .get(LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|loc| Url::parse(&url).ok()?.join(loc).ok())
                    .is_some_and(|next| next.path().contains("/login/"));
                if to_login && !retried {
                    clear_web_session(self.site, hash, account);
                    jar = self.autologin(account, private_token)?;
                    retried = true;
                    continue;
                }
                return Err(INVALID);
            }
            if !status.is_success() {
                return Err(INVALID);
            }
            store_web_session(self.site, hash, account, jar.clone());
            let mut bytes = Vec::new();
            response
                .take(MAX_FORM_BYTES + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| INVALID)?;
            if bytes.len() as u64 > MAX_FORM_BYTES {
                return Err(INVALID);
            }
            let html = String::from_utf8(bytes).map_err(|_| INVALID)?;
            return parse_web_form(
                self.site.url,
                cmid,
                account,
                &html,
                need_fitnhom,
                allow_text,
                need_statement,
            );
        }
    }
    fn save_web_form(&self, r: &Review, web: &WebPost, item: u64) -> Result<()> {
        let hash = token_hash(&self.token);
        let jar = cached_web_session(self.site, hash, r.snap.account).ok_or(CHANGED)?;
        let referer = format!(
            "{}/mod/assign/view.php?id={}&action=editsubmission",
            self.site.url, web.cmid
        );
        let mut fields = vec![
            ("id", web.cmid.to_string()),
            ("action", "savesubmission".into()),
            ("userid", r.snap.account.to_string()),
            ("sesskey", web.sesskey.clone()),
            ("lastmodified", web.lastmodified.clone()),
            ("_qf__mod_assign_submission_form", "1".into()),
        ];
        if let Some(exp) = &web.expanded {
            fields.push(("mform_isexpanded_id_submissionheader", exp.clone()));
        }
        if r.snap.max_files > 0 {
            let draft_item = if item > 0 {
                item
            } else if !r.snap.files.is_empty() {
                let form_item = web.form_draft_itemid.ok_or(INVALID)?;
                for name in &r.snap.files {
                    let resp: Value = self
                        .client
                        .post(format!(
                            "{}/repository/draftfiles_ajax.php?action=delete",
                            self.site.url
                        ))
                        .header(COOKIE, jar.cookie_header())
                        .header(REFERER, &referer)
                        .form(&[
                            ("sesskey", web.sesskey.as_str()),
                            ("itemid", &form_item.to_string()),
                            ("filepath", "/"),
                            ("filename", name.as_str()),
                        ])
                        .send()
                        .and_then(|res| res.error_for_status())
                        .and_then(|res| res.json())
                        .map_err(|_| INVALID)?;
                    if resp.get("error").is_some() {
                        return Err(INVALID);
                    }
                }
                form_item
            } else {
                web.form_draft_itemid.unwrap_or(0)
            };
            fields.push(("files_filemanager", draft_item.to_string()));
        }
        if r.snap.allow_text {
            let text = &r.draft.text;
            let (body, format) = if r.snap.text.as_ref() == Some(text) {
                r.snap.raw_text.clone().ok_or(INVALID)?
            } else {
                (text.clone(), 2)
            };
            fields.extend([
                ("onlinetext_editor[text]", body),
                ("onlinetext_editor[format]", format.to_string()),
                (
                    "onlinetext_editor[itemid]",
                    web.onlinetext_itemid.unwrap_or(0).to_string(),
                ),
            ]);
        }
        if web.has_fitnhom {
            let loai = match r.draft.fitnhom_kind {
                Some(FitNhomKind::Solo) => "MOT",
                Some(FitNhomKind::Group) => "NHOM",
                None => return Err(INVALID),
            };
            fields.push(("fitnhom_loai", loai.into()));
            fields.push(("fitnhom_tv", "_qf__force_multiselect_submission".into()));
            if r.draft.fitnhom_kind == Some(FitNhomKind::Group) {
                for &uid in &r.draft.fitnhom_members {
                    fields.push(("fitnhom_tv[]", uid.to_string()));
                }
            }
        }
        if web.has_statement {
            if r.snap.statement.is_none() {
                return Err(INVALID);
            }
            fields.push(("submissionstatement", "1".into()));
        }
        fields.push(("submitbutton", web.submit_label.clone()));
        let response = self
            .client
            .post(&web.action_url)
            .header(COOKIE, jar.cookie_header())
            .header(REFERER, &referer)
            .form(&fields)
            .send()
            .map_err(|_| INVALID)?;
        let status = response.status().as_u16();
        let location = response
            .headers()
            .get(LOCATION)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let mut next_jar = jar;
        next_jar.apply_headers(response.headers());
        store_web_session(self.site, hash, r.snap.account, next_jar);
        let result =
            check_web_save_response(self.site.url, web.cmid, status, location.as_deref());
        if result == Err(CHANGED) {
            clear_web_session(self.site, hash, r.snap.account);
        }
        result
    }
    fn write(&self, method: &str, fields: &[(&str, String)]) -> Result<()> {
        let response: Value = self
            .client
            .post(format!("{}/webservice/rest/server.php", self.site.url))
            .form(
                &[
                    ("wstoken", self.token.as_str()),
                    ("wsfunction", method),
                    ("moodlewsrestformat", "json"),
                    ("assignmentid", &self.id.to_string()),
                ]
                .into_iter()
                .chain(fields.iter().map(|(k, v)| (*k, v.as_str())))
                .collect::<Vec<_>>(),
            )
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.json())
            .map_err(|_| INVALID)?;
        if response.as_array().is_some_and(Vec::is_empty) {
            Ok(())
        } else {
            Err(INVALID)
        }
    }
}
fn check_web_save_response(
    site_url: &str,
    cmid: u64,
    status: u16,
    location: Option<&str>,
) -> Result<()> {
    if !matches!(status, 301 | 302 | 303 | 307 | 308) {
        return Err(INVALID);
    }
    let loc = location.ok_or(INVALID)?;
    let base = Url::parse(&format!("{site_url}/mod/assign/view.php")).map_err(|_| INVALID)?;
    let target = base.join(loc).map_err(|_| INVALID)?;
    if target.origin().ascii_serialization() != site_url
        || !target.username().is_empty()
        || target.password().is_some()
    {
        return Err(INVALID);
    }
    if target.path().contains("/login/") {
        return Err(CHANGED);
    }
    let id_ok = target
        .query_pairs()
        .any(|(k, v)| k == "id" && v == cmid.to_string());
    let editing = target
        .query_pairs()
        .any(|(k, v)| k == "action" && v == "editsubmission");
    if target.path() == "/mod/assign/view.php" && id_ok && !editing {
        Ok(())
    } else {
        Err(INVALID)
    }
}

fn decode_attr(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_owned();
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';')
            && semi <= 12
        {
            let entity = &after[..semi];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if entity.starts_with('#') => entity
                    .strip_prefix("#x")
                    .or_else(|| entity.strip_prefix("#X"))
                    .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                    .or_else(|| entity[1..].parse::<u32>().ok())
                    .and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

fn tag_name_eq(slice: &str, name: &str) -> bool {
    let Some(rest) = slice
        .get(..name.len())
        .filter(|prefix| prefix.eq_ignore_ascii_case(name))
        .and_then(|_| slice.get(name.len()..))
    else {
        return false;
    };
    rest.is_empty()
        || rest
            .as_bytes()
            .first()
            .is_some_and(|b| b.is_ascii_whitespace() || *b == b'>' || *b == b'/')
}

fn find_tag_end(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut quote = 0u8;
    for (i, &b) in bytes.iter().enumerate() {
        if quote != 0 {
            if b == quote {
                quote = 0;
            }
        } else if b == b'"' || b == b'\'' {
            quote = b;
        } else if b == b'>' {
            return Some(i);
        }
    }
    None
}

type Attr = (String, Option<String>);

fn parse_attrs(mut s: &str) -> Vec<Attr> {
    let mut attrs = Vec::new();
    loop {
        s = s.trim_start();
        if s.is_empty() || s == "/" {
            break;
        }
        let name_len = s
            .bytes()
            .take_while(|b| !b.is_ascii_whitespace() && *b != b'=' && *b != b'>' && *b != b'/')
            .count();
        if name_len == 0 {
            let step = s.chars().next().map_or(1, char::len_utf8);
            s = &s[step..];
            continue;
        }
        let name = s[..name_len].to_ascii_lowercase();
        s = s[name_len..].trim_start();
        if let Some(after_eq) = s.strip_prefix('=') {
            let after_eq = after_eq.trim_start();
            if let Some(&q @ (b'"' | b'\'')) = after_eq.as_bytes().first() {
                let inner = &after_eq[1..];
                let end = inner.find(q as char).unwrap_or(inner.len());
                attrs.push((name, Some(decode_attr(&inner[..end]))));
                s = inner.get(end + 1..).unwrap_or("");
            } else {
                let val_len = after_eq
                    .bytes()
                    .take_while(|b| !b.is_ascii_whitespace() && *b != b'>')
                    .count();
                attrs.push((name, Some(decode_attr(&after_eq[..val_len]))));
                s = &after_eq[val_len..];
            }
        } else {
            attrs.push((name, None));
        }
    }
    attrs
}

fn has_attr(attrs: &[Attr], name: &str) -> bool {
    attrs.iter().any(|(k, _)| k == name)
}

fn attr_val<'a>(attrs: &'a [Attr], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_deref().unwrap_or(""))
}

fn find_closing_tag(s: &str, name: &str) -> Option<(usize, usize)> {
    let mut pos = 0;
    while let Some(rel) = s[pos..].find("</") {
        let start = pos + rel;
        let after = &s[start + 2..];
        if tag_name_eq(after, name)
            && let Some(end) = after.find('>')
        {
            return Some((start, start + 2 + end + 1));
        }
        pos = start + 2;
    }
    None
}

fn find_submission_form(html: &str) -> Result<(Vec<Attr>, &str)> {
    let mut pos = 0;
    while let Some(rel) = html[pos..].find('<') {
        let start = pos + rel;
        let after = &html[start + 1..];
        if let Some(after_comment) = after.strip_prefix("!--") {
            pos = start + 4 + after_comment.find("-->").map_or(after_comment.len(), |i| i + 3);
            continue;
        }
        if tag_name_eq(after, "script") || tag_name_eq(after, "style") {
            let tag = if tag_name_eq(after, "script") {
                "script"
            } else {
                "style"
            };
            let open_end = find_tag_end(after).map_or(after.len(), |i| i + 1);
            let body = &after[open_end..];
            let close = find_closing_tag(body, tag).map_or(body.len(), |(_, end)| end);
            pos = start + 1 + open_end + close;
            continue;
        }
        if tag_name_eq(after, "form")
            && let Some(open_end) = find_tag_end(after)
        {
            let attr_str = &after[4..open_end];
            let inner_start = start + 1 + open_end + 1;
            let body = &html[inner_start..];
            let Some((close_rel, close_end)) = find_closing_tag(body, "form") else {
                return Err(INVALID);
            };
            let inner = &body[..close_rel];
            if inner.contains("_qf__mod_assign_submission_form") {
                return Ok((parse_attrs(attr_str), inner));
            }
            pos = inner_start + close_end;
            continue;
        }
        pos = start + 1;
    }
    Err(INVALID)
}

fn allowed_field_name(name: &str) -> bool {
    matches!(
        name,
        "id" | "action"
            | "userid"
            | "sesskey"
            | "lastmodified"
            | "_qf__mod_assign_submission_form"
            | "mdlscrollto"
            | "submitbutton"
            | "cancel"
            | "submissionstatement"
            | "fitnhom_loai"
            | "fitnhom_tv"
            | "fitnhom_tv[]"
            | "files_filemanager"
    ) || name.starts_with("mform_isexpanded_")
        || name.starts_with("onlinetext_editor[")
}

fn parse_select_options(inner: &str, account: u64) -> (Vec<FitNhomMember>, Vec<u64>) {
    let mut options: Vec<FitNhomMember> = Vec::new();
    let mut selected = Vec::new();
    let mut pos = 0;
    while let Some(rel) = inner[pos..].find('<') {
        let start = pos + rel;
        let after = &inner[start + 1..];
        if let Some(after_comment) = after.strip_prefix("!--") {
            pos = start + 4 + after_comment.find("-->").map_or(after_comment.len(), |i| i + 3);
            continue;
        }
        if tag_name_eq(after, "option")
            && let Some(open_end) = find_tag_end(after)
        {
            let attrs = parse_attrs(&after[6..open_end]);
            let body_start = start + 1 + open_end + 1;
            let body = &inner[body_start..];
            let Some((close_rel, close_end)) = find_closing_tag(body, "option") else {
                break;
            };
            if let Some(id) = attr_val(&attrs, "value")
                .and_then(|v| v.trim().parse::<u64>().ok())
                .filter(|&id| id > 0 && id != account)
            {
                let label = html_text(&body[..close_rel]).trim().to_owned();
                if !options.iter().any(|m| m.id == id) {
                    options.push(FitNhomMember { id, label });
                }
                if has_attr(&attrs, "selected") && !selected.contains(&id) {
                    selected.push(id);
                }
            }
            pos = body_start + close_end;
            continue;
        }
        pos = start + 1;
    }
    selected.sort_unstable();
    selected.dedup();
    (options, selected)
}

fn parse_web_form(
    site_url: &str,
    cmid: u64,
    account: u64,
    html: &str,
    need_fitnhom: bool,
    allow_text: bool,
    need_statement: bool,
) -> Result<(WebPost, Option<FitNhom>)> {
    let (form_attrs, inner) = find_submission_form(html)?;
    let raw_action = attr_val(&form_attrs, "action").unwrap_or("");
    let base = Url::parse(&format!("{site_url}/mod/assign/view.php")).map_err(|_| INVALID)?;
    let action_url = if raw_action.is_empty() {
        base
    } else {
        base.join(raw_action).map_err(|_| INVALID)?
    };
    if action_url.origin().ascii_serialization() != site_url
        || !action_url.username().is_empty()
        || action_url.password().is_some()
        || action_url.path() != "/mod/assign/view.php"
    {
        return Err(INVALID);
    }
    let mut id_val = None;
    let mut action_val = None;
    let mut userid_val = None;
    let mut sesskey = String::new();
    let mut lastmodified = String::new();
    let mut expanded = None;
    let mut form_draft_itemid = None;
    let mut onlinetext_itemid = None;
    let mut has_statement_field = false;
    let mut has_onlinetext_text = false;
    let mut has_mot = false;
    let mut has_nhom = false;
    let mut selected_kind = None;
    let mut has_fitnhom_select = false;
    let mut options = Vec::new();
    let mut selected_members = Vec::new();
    let mut submit_label = String::new();

    let mut pos = 0;
    while let Some(rel) = inner[pos..].find('<') {
        let start = pos + rel;
        let after = &inner[start + 1..];
        if let Some(after_comment) = after.strip_prefix("!--") {
            pos = start + 4 + after_comment.find("-->").map_or(after_comment.len(), |i| i + 3);
            continue;
        }
        if tag_name_eq(after, "script") || tag_name_eq(after, "style") {
            let tag = if tag_name_eq(after, "script") {
                "script"
            } else {
                "style"
            };
            let open_end = find_tag_end(after).map_or(after.len(), |i| i + 1);
            let body = &after[open_end..];
            let close = find_closing_tag(body, tag).map_or(body.len(), |(_, end)| end);
            pos = start + 1 + open_end + close;
            continue;
        }
        if tag_name_eq(after, "input")
            && let Some(open_end) = find_tag_end(after)
        {
            let attrs = parse_attrs(&after[5..open_end]);
            if let Some(name) = attr_val(&attrs, "name").filter(|n| !n.is_empty()) {
                if !allowed_field_name(name) {
                    return Err(INVALID);
                }
                let val = attr_val(&attrs, "value").unwrap_or("");
                match name {
                    "id" => id_val = Some(val.to_owned()),
                    "action" => action_val = Some(val.to_owned()),
                    "userid" => userid_val = Some(val.to_owned()),
                    "sesskey" => sesskey = val.to_owned(),
                    "lastmodified" => lastmodified = val.to_owned(),
                    "mform_isexpanded_id_submissionheader" => expanded = Some(val.to_owned()),
                    "files_filemanager" => form_draft_itemid = val.parse::<u64>().ok(),
                    "onlinetext_editor[itemid]" => onlinetext_itemid = val.parse::<u64>().ok(),
                    "onlinetext_editor[text]" => has_onlinetext_text = true,
                    "submissionstatement" => has_statement_field = true,
                    "submitbutton" if submit_label.is_empty() && !val.trim().is_empty() => {
                        submit_label = val.trim().to_owned();
                    }
                    "fitnhom_loai" => match val {
                        "MOT" => {
                            has_mot = true;
                            if has_attr(&attrs, "checked") {
                                selected_kind = Some(FitNhomKind::Solo);
                            }
                        }
                        "NHOM" => {
                            has_nhom = true;
                            if has_attr(&attrs, "checked") {
                                selected_kind = Some(FitNhomKind::Group);
                            }
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
            pos = start + 1 + open_end + 1;
            continue;
        }
        if tag_name_eq(after, "textarea")
            && let Some(open_end) = find_tag_end(after)
        {
            let attrs = parse_attrs(&after[8..open_end]);
            if let Some(name) = attr_val(&attrs, "name").filter(|n| !n.is_empty()) {
                if !allowed_field_name(name) {
                    return Err(INVALID);
                }
                if name == "onlinetext_editor[text]" {
                    has_onlinetext_text = true;
                }
            }
            let body_start = start + 1 + open_end + 1;
            let body = &inner[body_start..];
            let close = find_closing_tag(body, "textarea").map_or(body.len(), |(_, end)| end);
            pos = body_start + close;
            continue;
        }
        if tag_name_eq(after, "select")
            && let Some(open_end) = find_tag_end(after)
        {
            let attrs = parse_attrs(&after[6..open_end]);
            if let Some(name) = attr_val(&attrs, "name").filter(|n| !n.is_empty())
                && !allowed_field_name(name)
            {
                return Err(INVALID);
            }
            let body_start = start + 1 + open_end + 1;
            let body = &inner[body_start..];
            let Some((close_rel, close_end)) = find_closing_tag(body, "select") else {
                return Err(INVALID);
            };
            if attr_val(&attrs, "id") == Some("id_fitnhom_tv") {
                if attr_val(&attrs, "name") != Some("fitnhom_tv[]") {
                    return Err(INVALID);
                }
                has_fitnhom_select = true;
                let (opts, sel) = parse_select_options(&body[..close_rel], account);
                options = opts;
                selected_members = sel;
            }
            pos = body_start + close_end;
            continue;
        }
        pos = start + 1;
    }

    if id_val.as_deref() != Some(&cmid.to_string())
        || action_val.as_deref() != Some("savesubmission")
        || userid_val.as_deref() != Some(&account.to_string())
        || sesskey.is_empty()
    {
        return Err(INVALID);
    }
    if (need_statement && !has_statement_field)
        || (allow_text && !has_onlinetext_text)
        || (need_fitnhom && (!has_mot || !has_nhom || !has_fitnhom_select))
    {
        return Err(INVALID);
    }
    if submit_label.is_empty() {
        submit_label = "Lưu những thay đổi".into();
    }
    let fitnhom = need_fitnhom.then_some(FitNhom {
        options,
        selected_kind,
        selected_members,
    });
    Ok((
        WebPost {
            cmid,
            action_url: action_url.to_string(),
            sesskey,
            lastmodified,
            expanded,
            form_draft_itemid,
            onlinetext_itemid,
            has_statement: has_statement_field,
            has_fitnhom: need_fitnhom,
            submit_label,
        },
        fitnhom,
    ))
}

fn fallback_web_form(site: Site, cmid: u64, fitnhom: bool, needs_relogin: bool, s: &mut Snapshot) {
    s.edit = false;
    s.submit = false;
    s.fitnhom = None;
    s.web_post = None;
    s.web_form = Some(WebForm {
        url: format!(
            "{}/mod/assign/view.php?id={cmid}&action=editsubmission",
            site.url
        ),
        fitnhom,
        needs_relogin,
    });
}

fn yes(v: &Value) -> bool {
    v == true || v == 1
}
fn no(v: &Value) -> bool {
    v == false || v == 0
}
fn parse_api(site: Site, a: &Value, info: &Value, last: &Value) -> Result<(Snapshot, bool, u64, bool)> {
    let id = a["id"].as_u64().ok_or(INVALID)?;
    let mut s = mock(site, id);
    s.mock = false;
    s.account = account(info)?;
    if !no(&a["nosubmissions"])
        || !yes(&last["submissionsenabled"])
        || [
            "teamsubmission",
            "submissiondrafts",
            "requiresubmissionstatement",
        ]
        .iter()
        .any(|key| !yes(&a[*key]) && !no(&a[*key]))
    {
        return Err(INVALID);
    }
    let team = yes(&a["teamsubmission"]);
    if team {
        s.group =
            Some(last["submissiongroup"].as_u64().filter(|i| *i > 0).ok_or(
                "Chưa rõ bạn thuộc nhóm nào của bài này. Hãy mở bài trên Courses để xem.",
            )?);
        s.pending = last["submissiongroupmemberswhoneedtosubmit"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .collect();
    }
    let sub = &last[if team { "teamsubmission" } else { "submission" }];
    if sub.is_object() {
        if team && sub["groupid"].as_u64() != s.group || !team && sub["userid"] != s.account {
            return Err(INVALID);
        }
        s.attempt = sub["attemptnumber"].as_u64().ok_or(INVALID)?;
    } else if !sub.is_null() {
        return Err(INVALID);
    }
    s.status = match sub["status"].as_str() {
        Some("draft") => Status::Draft,
        Some("submitted") => Status::Submitted,
        Some("new" | "reopened") => Status::Open,
        None if sub.is_null() => Status::Open,
        _ => return Err(INVALID),
    };
    s.draft_enabled = yes(&a["submissiondrafts"]);
    if yes(&a["requiresubmissionstatement"]) {
        let text = html_text(a["submissionstatement"].as_str().ok_or(INVALID)?);
        if text.is_empty() {
            return Err(INVALID);
        }
        s.statement = Some(text)
    }
    // FIT exposes the choice as a plugin, independently of Moodle team submissions.
    let fitnhom = ["submission", "teamsubmission"].iter().any(|key| {
        last[*key]["plugins"]
            .as_array()
            .is_some_and(|plugins| plugins.iter().any(|p| p["type"] == "fitnhom"))
    });
    let needs_web = fitnhom || (s.statement.is_some() && !s.draft_enabled);
    let cmid = a["cmid"].as_u64().unwrap_or(0);
    s.web_editable = yes(&last["canedit"]) && no(&last["locked"]);
    let configs = a["configs"].as_array().ok_or(INVALID)?;
    let cfg = |p: &str, k: &str| {
        configs
            .iter()
            .find(|v| v["subtype"] == "assignsubmission" && v["plugin"] == p && v["name"] == k)
            .and_then(|v| v["value"].as_str())
            .unwrap_or("")
    };
    if configs.iter().any(|v| {
        v["subtype"] == "assignsubmission"
            && v["name"] == "enabled"
            && v["value"] == "1"
            && !matches!(
                v["plugin"].as_str(),
                Some("file" | "onlinetext" | "comments" | "fitnhom")
            )
    }) {
        return Err(INVALID);
    }
    let has = |name: &str| {
        info["functions"]
            .as_array()
            .is_some_and(|f| f.iter().any(|v| v["name"] == name))
    };
    let has_autologin = has(AUTOLOGIN);
    let upload = cfg("file", "enabled") == "1";
    s.max_files = if upload {
        cfg("file", "maxfilesubmissions")
            .parse()
            .map_err(|_| INVALID)?
    } else {
        0
    };
    s.max_bytes = cfg("file", "maxsubmissionsizebytes").parse().unwrap_or(0);
    if let Some(cap) = info["usermaxuploadfilesize"].as_u64().filter(|n| *n > 0)
        && (s.max_bytes == 0 || cap < s.max_bytes)
    {
        s.max_bytes = cap;
    }
    s.extensions = cfg("file", "filetypeslist").to_string();
    s.allow_text = cfg("onlinetext", "enabled") == "1";
    if s.allow_text && cfg("onlinetext", "wordlimitenabled") == "1" {
        s.max_words = cfg("onlinetext", "wordlimit")
            .parse()
            .map_err(|_| INVALID)?;
    }
    if s.max_files == 0 && !s.allow_text {
        return Err(INVALID);
    }
    let extension = last["extensionduedate"].as_i64().unwrap_or(0);
    s.due = extension.max(a["duedate"].as_i64().ok_or(INVALID)?);
    let now = chrono::Utc::now().timestamp();
    let cutoff = a["cutoffdate"].as_i64().ok_or(INVALID)?;
    let ready = no(&last["locked"])
        && now >= a["allowsubmissionsfromdate"].as_i64().ok_or(INVALID)?
        && (cutoff == 0 || now < cutoff.max(extension))
        && last["timelimit"].as_i64().unwrap_or(0) == 0
        && a["timelimit"].as_i64().unwrap_or(0) == 0
        && (!s.draft_enabled || has(SUBMIT));
    s.edit = ready
        && yes(&last["canedit"])
        && (needs_web || has(SAVE))
        && (!upload || yes(&info["uploadfiles"]));
    s.submit = ready && s.draft_enabled && yes(&last["cansubmit"]);
    s.policy = Sha256::digest(serde_json::to_vec(a).map_err(|_| INVALID)?).to_vec();
    s.version = Sha256::digest(serde_json::to_vec(&(a, last)).map_err(|_| INVALID)?).to_vec();
    if sub.is_null() {
        return Ok((s, fitnhom, cmid, has_autologin));
    }
    let plugins = sub["plugins"].as_array().ok_or(INVALID)?;
    if upload
        && !plugins.iter().any(|p| {
            p["type"] == "file" && p["fileareas"].as_array().is_some_and(|a| !a.is_empty())
        })
        || s.allow_text
            && !plugins
                .iter()
                .any(|p| p["type"] == "onlinetext" && p["editorfields"].is_array())
    {
        return Err(INVALID);
    }
    for plugin in plugins {
        for area in plugin["fileareas"].as_array().into_iter().flatten() {
            for f in area["files"].as_array().ok_or(INVALID)? {
                if plugin["type"] != "file"
                    || !upload
                    || f["filepath"].as_str().is_some_and(|p| p != "/")
                {
                    return Err(INVALID);
                }
                let n = f["filename"].as_str().ok_or(INVALID)?;
                if name(std::path::Path::new(n))? != n
                    || s.files.iter().any(|old| old.eq_ignore_ascii_case(n))
                {
                    return Err(INVALID);
                }
                s.files.push(n.into());
                s.remote.push(Remote {
                    url: f["fileurl"].as_str().ok_or(INVALID)?.into(),
                    size: f["filesize"].as_u64().ok_or(INVALID)?,
                });
            }
        }
        for editor in plugin["editorfields"].as_array().into_iter().flatten() {
            let raw = editor["text"].as_str().ok_or(INVALID)?;
            if raw.is_empty() {
                continue;
            }
            if plugin["type"] != "onlinetext"
                || !s.allow_text
                || s.text.is_some()
                || raw.contains("@@PLUGINFILE@@")
            {
                return Err(INVALID);
            }
            let format = editor["format"].as_u64().ok_or(INVALID)?;
            let plain = match format {
                1 => html_text(raw),
                2 => raw.into(),
                _ => return Err(INVALID),
            };
            if plain.contains("[Ảnh]") || plain.trim().is_empty() {
                return Err(INVALID);
            }
            s.text = Some(plain);
            s.raw_text = Some((raw.into(), format));
        }
    }
    if matches!(s.status, Status::Submitted | Status::Draft)
        && s.text.is_none()
        && s.files.is_empty()
    {
        return Err(INVALID);
    }
    Ok((s, fitnhom, cmid, has_autologin))
}
fn uploaded(v: &Value, item: u64, n: &str, size: usize) -> Result<u64> {
    let f = &v[0];
    if !v.as_array().is_some_and(|v| v.len() == 1)
        || f["filename"] != n
        || f["filearea"] != "draft"
        || f["filepath"] != "/"
        || f["filesize"] != size
        || !f["error"].is_null()
    {
        return Err(INVALID);
    }
    f["itemid"]
        .as_u64()
        .filter(|i| *i != 0 && (item == 0 || *i == item))
        .ok_or(INVALID)
}
impl Courses for Session {
    fn inspect(&self) -> Result<Snapshot> {
        if login::saved(self.site)?.as_ref() != Some(&self.token) {
            return Err(CHANGED);
        }
        let fetch = |method, id| -> Result<Value> {
            let v = request(self.site, &self.client, &self.token, method, id)?;
            check(&v)?;
            Ok(v)
        };
        let info = fetch(INFO, None)?;
        let list = fetch(LIST, None)?;
        let a = list["courses"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .flat_map(|c| c["assignments"].as_array().into_iter().flatten())
            .find(|a| a["id"] == self.id)
            .ok_or(NO)?;
        let status = fetch(STATUS, Some(self.id))?;
        if login::saved(self.site)?.as_ref() != Some(&self.token) {
            return Err(CHANGED);
        }
        let (mut s, fitnhom, cmid, has_autologin) =
            parse_api(self.site, a, &info, &status["lastattempt"])?;
        *self.latest_web_post.borrow_mut() = None;
        let needs_web = fitnhom || (s.statement.is_some() && !s.draft_enabled);
        if needs_web {
            if cmid == 0 {
                return Err(INVALID);
            }
            if !s.edit && s.status == Status::Submitted {
                // Submitting locked further edits; leave web_form empty so post-submit verification matches.
                s.web_form = None;
                s.web_post = None;
                s.fitnhom = None;
            } else if s.edit && has_autologin {
                let priv_tok = login::private_token(self.site)?;
                match priv_tok {
                    Some(priv_tok) => match self.fetch_web_form(
                        s.account,
                        cmid,
                        fitnhom,
                        s.allow_text,
                        s.statement.is_some() && !s.draft_enabled,
                        &priv_tok,
                    ) {
                        Ok((web_post, fitnhom_form))
                            if !web_post.has_statement || s.statement.is_some() =>
                        {
                            *self.latest_web_post.borrow_mut() = Some(web_post.clone());
                            s.web_post = Some(web_post);
                            s.fitnhom = fitnhom_form;
                        }
                        _ => fallback_web_form(self.site, cmid, fitnhom, false, &mut s),
                    },
                    None => fallback_web_form(self.site, cmid, fitnhom, true, &mut s),
                }
            } else {
                fallback_web_form(self.site, cmid, fitnhom, false, &mut s);
            }
        }
        Ok(s)
    }
    fn download(&self, m: &Remote) -> Result<Vec<u8>> {
        let url = reqwest::Url::parse(&m.url).map_err(|_| INVALID)?;
        if url.origin().ascii_serialization() != self.site.url
            || url.password().is_some()
            || !url.username().is_empty()
            || !url.path().starts_with("/webservice/pluginfile.php/")
            || m.size > LIMIT
        {
            return Err(INVALID);
        }
        let mut buf = vec![];
        self.transfer
            .get(url)
            .query(&[("token", &self.token)])
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|_| INVALID)?
            .take(m.size + 1)
            .read_to_end(&mut buf)
            .map_err(|_| INVALID)?;
        if buf.len() as u64 != m.size {
            return Err(INVALID);
        }
        Ok(buf)
    }
    fn upload(&self, item: u64, n: &str, b: &[u8]) -> Result<u64> {
        let size = b.len();
        let form = Form::new()
            .text("token", self.token.clone())
            .text("itemid", item.to_string())
            .part("file_1", Part::bytes(b.to_vec()).file_name(n.to_owned()));
        let v: Value = self
            .transfer
            .post(format!("{}/webservice/upload.php", self.site.url))
            .multipart(form)
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.json())
            .map_err(|_| INVALID)?;
        uploaded(&v, item, n, size)
    }
    fn save(&self, r: &Review, item: u64) -> Result<()> {
        if r.snap.web_post.is_some() {
            let web = self
                .latest_web_post
                .borrow()
                .clone()
                .or_else(|| r.snap.web_post.clone())
                .ok_or(INVALID)?;
            return self.save_web_form(r, &web, item);
        }
        let mut f = vec![];
        if r.snap.max_files > 0 {
            f.push(("plugindata[files_filemanager]", item.to_string()));
        }
        if r.snap.allow_text {
            let text = &r.draft.text;
            let (body, format) = if r.snap.text.as_ref() == Some(text) {
                r.snap.raw_text.clone().ok_or(INVALID)?
            } else {
                (text.clone(), 2)
            };
            f.extend([
                ("plugindata[onlinetext_editor][text]", body),
                ("plugindata[onlinetext_editor][format]", format.to_string()),
                ("plugindata[onlinetext_editor][itemid]", "0".into()),
            ]);
        }
        self.write(SAVE, &f)
    }
    fn submit(&self, statement: bool) -> Result<()> {
        self.write(
            SUBMIT,
            &[("acceptsubmissionstatement", u8::from(statement).to_string())],
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn upload_requires_exact_draft_and_file() {
        let mut files = json!([{"itemid":52,"filearea":"draft","filepath":"/","filename":"Bài.zip","filesize":3}]);
        assert_eq!(uploaded(&files, 0, "Bài.zip", 3), Ok(52));
        assert_eq!(uploaded(&files, 52, "Bài.zip", 3), Ok(52));
        assert!(uploaded(&files, 62, "Bài.zip", 3).is_err());
        assert!(uploaded(&files, 52, "Bai.zip", 3).is_err());
        assert!(uploaded(&files, 52, "Bài.zip", 8).is_err());
        files[0]["error"] = json!("duplicate");
        assert!(uploaded(&files, 52, "Bài.zip", 3).is_err());
    }
    fn parse(site: Site, a: &Value, info: &Value, last: &Value) -> Result<Snapshot> {
        let (mut s, fitnhom, cmid, _) = parse_api(site, a, info, last)?;
        if fitnhom || (s.statement.is_some() && !s.draft_enabled) {
            if cmid == 0 {
                return Err(INVALID);
            }
            fallback_web_form(site, cmid, fitnhom, false, &mut s);
        }
        Ok(s)
    }
    #[test]
    fn fitnhom_needs_the_web_form_even_when_moodle_calls_it_individual() {
        let a = json!({"id":8,"cmid":42,"nosubmissions":0,"submissiondrafts":0,"teamsubmission":0,
            "requiresubmissionstatement":1,"submissionstatement":"<p>Cam kết</p>",
            "configs":[{"subtype":"assignsubmission","plugin":"file","name":"enabled","value":"1"},
                {"subtype":"assignsubmission","plugin":"file","name":"maxfilesubmissions","value":"1"}],
            "duedate":123,"cutoffdate":0,"allowsubmissionsfromdate":0});
        let info = json!({"userid":15,"uploadfiles":true,"functions":[{"name":AUTOLOGIN}]});
        let mut last = json!({"submissionsenabled":true,"canedit":true,"locked":false,
            "submission":{"userid":15,"attemptnumber":0,"status":"new","plugins":[{"type":"fitnhom"},{"type":"file","fileareas":[{"area":"submission_files","files":[]}]}]}});
        let site = crate::SITES[0];
        let snap = parse(site, &a, &info, &last).unwrap();
        assert!(snap.group.is_none());
        let form = snap.web_form.as_ref().unwrap();
        assert!(form.fitnhom);
        assert_eq!(
            form.url,
            "https://courses.fit.hcmus.edu.vn/mod/assign/view.php?id=42&action=editsubmission"
        );
        assert_eq!(snap.statement.as_deref(), Some("Cam kết"));
        assert!(
            review(
                snap,
                Draft {
                    text: "test".into(),
                    ..Default::default()
                }
            )
            .is_err()
        );
        last["locked"] = json!(true);
        assert!(!parse(site, &a, &info, &last).unwrap().web_editable);
    }
    #[test]
    fn parses_real_fitnhom_html_and_rejects_tampered_forms() {
        let site_url = "https://courses.fit.hcmus.edu.vn";
        let html = |checked_mot: &str, checked_nhom: &str, selected_opt: &str, extra: &str| {
            format!(
                r#"<html><body>
                <script>var tpl = '<input name="evil_script_field" value="1">';</script>
                <form action="{site_url}/mod/assign/view.php" method="post" class="mform">
                  <input type="hidden" name="id" value="42">
                  <input type="hidden" name="action" value="savesubmission">
                  <input type="hidden" name="userid" value="15001">
                  <input type="hidden" name="sesskey" value="abc123">
                  <input type="hidden" name="lastmodified" value="1700000000">
                  <input type="hidden" name="_qf__mod_assign_submission_form" value="1">
                  <input type="hidden" name="mform_isexpanded_id_submissionheader" value="1">
                  <input type="checkbox" name="submissionstatement" id="id_submissionstatement" value="1">
                  <input type="radio" name="fitnhom_loai" value="MOT" {checked_mot}>
                  <input type="radio" name="fitnhom_loai" value="NHOM" {checked_nhom}>
                  <input type="hidden" name="fitnhom_tv" value="_qf__force_multiselect_submission">
                  <select name="fitnhom_tv[]" id="id_fitnhom_tv" multiple="">
                    <option value="19682" {selected_opt}>CQ-CNTT – Nguyễn Văn A</option>
                    <option value="19925">CQ-CNTT – Trần Thị B</option>
                    <option value="15001">CQ-CNTT – Self</option>
                  </select>
                  <input type="text" id="form_autocomplete_input-1" placeholder="Gõ MSSV">
                  <textarea name="onlinetext_editor[text]"></textarea>
                  <input type="hidden" name="onlinetext_editor[format]" value="1">
                  <input type="hidden" name="onlinetext_editor[itemid]" value="777">
                  <input type="hidden" name="files_filemanager" value="888">
                  {extra}
                  <input type="submit" name="submitbutton" value="Lưu những thay đổi">
                  <input type="submit" name="cancel" value="Hủy">
                </form></body></html>"#
            )
        };
        let (web, fit) =
            parse_web_form(site_url, 42, 15001, &html("", "", "", ""), true, true, true).unwrap();
        assert_eq!(web.sesskey, "abc123");
        assert_eq!(web.form_draft_itemid, Some(888));
        assert_eq!(web.onlinetext_itemid, Some(777));
        assert_eq!(web.expanded.as_deref(), Some("1"));
        assert!(web.has_statement);
        assert!(web.has_fitnhom);
        assert_eq!(web.submit_label, "Lưu những thay đổi");
        let fit = fit.unwrap();
        assert_eq!(fit.selected_kind, None);
        assert!(fit.selected_members.is_empty());
        assert_eq!(fit.options.len(), 2);
        assert_eq!(fit.options[0].id, 19682);
        assert_eq!(fit.options[0].label, "CQ-CNTT – Nguyễn Văn A");

        let (_, mot) =
            parse_web_form(site_url, 42, 15001, &html("checked", "", "", ""), true, true, true)
                .unwrap();
        assert_eq!(mot.unwrap().selected_kind, Some(FitNhomKind::Solo));

        let (_, nhom) = parse_web_form(
            site_url,
            42,
            15001,
            &html("", "checked", "selected", ""),
            true,
            true,
            true,
        )
        .unwrap();
        let nhom = nhom.unwrap();
        assert_eq!(nhom.selected_kind, Some(FitNhomKind::Group));
        assert_eq!(nhom.selected_members, vec![19682]);

        // Reject unknown named fields, wrong userid, wrong cmid, missing sesskey, or wrong origin.
        assert!(
            parse_web_form(
                site_url,
                42,
                15001,
                &html("", "", "", r#"<input name="extra_required" value="x">"#),
                true,
                true,
                true,
            )
            .is_err()
        );
        assert!(parse_web_form(site_url, 42, 99999, &html("", "", "", ""), true, true, true).is_err());
        assert!(parse_web_form(site_url, 99, 15001, &html("", "", "", ""), true, true, true).is_err());
        assert!(
            parse_web_form(
                site_url,
                42,
                15001,
                &html("", "", "", "").replace(r#"value="abc123""#, r#"value="""#),
                true,
                true,
                true,
            )
            .is_err()
        );
        assert!(
            parse_web_form(
                site_url,
                42,
                15001,
                &html("", "", "", "").replace(site_url, "https://evil.example"),
                true,
                true,
                true,
            )
            .is_err()
        );
    }
    #[test]
    fn cookie_jar_and_save_response_checks() {
        let mut jar = WebSession::default();
        let mut headers = HeaderMap::new();
        headers.append(SET_COOKIE, "MoodleSession=abc123; Path=/; HttpOnly".parse().unwrap());
        headers.append(SET_COOKIE, "Old=gone; Max-Age=0".parse().unwrap());
        jar.apply_headers(&headers);
        assert_eq!(jar.cookie_header(), "MoodleSession=abc123");
        let mut del = HeaderMap::new();
        del.append(SET_COOKIE, "MoodleSession=deleted; Path=/".parse().unwrap());
        jar.apply_headers(&del);
        assert!(jar.cookies.is_empty());

        let site_url = "https://courses.fit.hcmus.edu.vn";
        assert!(
            check_web_save_response(site_url, 42, 303, Some("/mod/assign/view.php?id=42"))
                .is_ok()
        );
        assert!(
            check_web_save_response(
                site_url,
                42,
                303,
                Some("https://courses.fit.hcmus.edu.vn/mod/assign/view.php?id=42&rownum=0")
            )
            .is_ok()
        );
        assert!(check_web_save_response(site_url, 42, 200, None).is_err());
        assert!(
            check_web_save_response(
                site_url,
                42,
                303,
                Some("/mod/assign/view.php?id=42&action=editsubmission")
            )
            .is_err()
        );
        assert_eq!(
            check_web_save_response(site_url, 42, 303, Some("/login/index.php")),
            Err(CHANGED)
        );
        assert!(
            check_web_save_response(site_url, 42, 303, Some("https://evil.example/mod/assign/view.php?id=42"))
                .is_err()
        );
    }
    #[test]
    fn permissions_and_team_are_separate() {
        let mut a = json!({"id":8,"nosubmissions":0,"submissiondrafts":1,"teamsubmission":1,"requiresubmissionstatement":1,
      "submissionstatement":"<p>Cam kết</p>","configs":[{"subtype":"assignsubmission","plugin":"onlinetext","name":"enabled","value":"1"}],
      "duedate":1,"cutoffdate":0,"allowsubmissionsfromdate":0});
        let mut info = json!({"userid":15,"functions":[{"name":SAVE},{"name":SUBMIT}]});
        let mut last = json!({"submissionsenabled":true,"canedit":true,"locked":false,"extensionduedate":4,"submission":{"userid":15,"attemptnumber":0,"status":"new","plugins":[{"type":"onlinetext","editorfields":[]}]}});
        let site = crate::SITES[0];
        assert!(parse(site, &a, &info, &last).is_err());
        last["submissiongroup"] = json!(36);
        last["teamsubmission"] = json!({"status":"draft","attemptnumber":1,"groupid":36,"plugins":[{"type":"onlinetext","editorfields":[{"text":"<p>Team</p>","format":1}]}]});
        let s = parse(site, &a, &info, &last).unwrap();
        assert_eq!(s.group, Some(36));
        assert!(s.edit);
        assert_eq!(s.due, 4);
        assert_eq!(s.text.as_deref(), Some("Team"));
        assert_eq!(s.statement.as_deref(), Some("Cam kết"));
        last["locked"] = json!(true);
        assert!(!parse(site, &a, &info, &last).unwrap().edit);
        last["locked"] = json!(false);
        info["functions"] = json!([]);
        assert!(!parse(site, &a, &info, &last).unwrap().edit);
        a["submissiondrafts"] = json!(0);
        assert!(parse(site, &a, &info, &last).is_err());
        a["submissiondrafts"] = json!(1);
        a["teamsubmission"] = json!(0);
        assert_eq!(parse(site, &a, &info, &last).unwrap().status, Status::Open);
    }
}
